package com.homeroom.app

import android.app.Activity
import android.content.pm.ActivityInfo
import android.graphics.Color
import android.graphics.SurfaceTexture
import android.hardware.Camera
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.Surface
import android.view.TextureView
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import java.io.File

/**
 * A full-screen camera view over the app that looks for the host's pairing QR code.
 *
 * Rune has no camera, and the build has no AndroidX, so this uses the platform's own (old but
 * universal) `android.hardware.Camera` with a [TextureView] preview. Five frames a second, the
 * brightness bytes go to the Rust app (`scan-frame.raw` + [HomeroomActivity.decodeFrame]), which
 * does the decoding and fills in the join form. The camera is only open while this is showing.
 */
@Suppress("DEPRECATION")
class QrScanner(private val activity: HomeroomActivity) {
    private var root: FrameLayout? = null
    private var camera: Camera? = null
    private var worker: HandlerThread? = null
    private var oldOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    private var backCallback: Any? = null
    private val ui = Handler(Looper.getMainLooper())

    @Volatile private var live = false
    private var lastFrame = 0L

    val showing: Boolean get() = root != null

    fun show() {
        if (root != null) return
        val dp = activity.resources.displayMetrics.density
        val layer = FrameLayout(activity)
        layer.setBackgroundColor(Color.BLACK)
        layer.isClickable = true // keeps touches from reaching the app underneath
        val view = TextureView(activity)
        layer.addView(view, FrameLayout.LayoutParams(1, 1, Gravity.CENTER))
        val hint = TextView(activity)
        hint.setTextColor(Color.WHITE)
        hint.textSize = 16f
        hint.gravity = Gravity.CENTER
        hint.text = HINT
        layer.addView(
            hint,
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP)
                .also { it.setMargins((24 * dp).toInt(), (32 * dp).toInt(), (24 * dp).toInt(), 0) },
        )
        val cancel = Button(activity)
        cancel.text = "Cancel"
        cancel.setOnClickListener { close() }
        layer.addView(
            cancel,
            FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL)
                .also { it.bottomMargin = (32 * dp).toInt() },
        )
        // Stay clear of the status and navigation bars, whatever the window does about them.
        layer.setOnApplyWindowInsetsListener { v, insets ->
            v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            insets
        }
        root = layer
        oldOrientation = activity.requestedOrientation
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_LOCKED
        activity.addContentView(layer, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        layer.requestApplyInsets()
        listenForBack()

        val thread = HandlerThread("homeroom-scan").also { it.start() }
        worker = thread
        live = true
        val camThread = Handler(thread.looper)
        view.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) {
                camThread.post { open(st, view, layer, hint) }
            }

            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) {}

            override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean = true

            override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
        }
    }

    /** On the worker thread, so the preview callbacks (and the decoding they trigger) come here too. */
    private fun open(st: SurfaceTexture, view: TextureView, layer: FrameLayout, hint: TextView) {
        if (!live) return
        try {
            val info = Camera.CameraInfo()
            var index = 0
            for (i in 0 until Camera.getNumberOfCameras()) {
                Camera.getCameraInfo(i, info)
                if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) {
                    index = i
                    break
                }
            }
            Camera.getCameraInfo(index, info)
            val cam = Camera.open(index)
            val params = cam.parameters
            // Big enough to read a code from arm's length, small enough to decode five times a second.
            val size = params.supportedPreviewSizes
                .filter { it.width <= 1280 }
                .maxByOrNull { it.width * it.height }
                ?: params.supportedPreviewSizes.first()
            params.setPreviewSize(size.width, size.height)
            if (params.supportedFocusModes?.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE) == true) {
                params.focusMode = Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE
            }
            cam.parameters = params
            val degrees = when (activity.windowManager.defaultDisplay.rotation) {
                Surface.ROTATION_90 -> 90
                Surface.ROTATION_180 -> 180
                Surface.ROTATION_270 -> 270
                else -> 0
            }
            val turn = (info.orientation - degrees + 360) % 360
            cam.setDisplayOrientation(turn)
            cam.setPreviewTexture(st)
            val dir = Background.dir(activity.applicationContext)
            dir.mkdirs()
            val frameFile = File(dir, "scan-frame.raw")
            val (w, h) = size.width to size.height
            // One buffer, handed back when the frame is dealt with: while a decode runs the camera has
            // nothing to fill and drops frames, so a slow phone can't build a queue of them.
            cam.addCallbackBuffer(ByteArray(w * h * 3 / 2))
            cam.setPreviewCallbackWithBuffer { data, c ->
                try {
                    val now = SystemClock.uptimeMillis()
                    if (live && now - lastFrame >= FRAME_GAP_MS && data.size >= w * h) {
                        lastFrame = now
                        frameFile.writeBytes(data.copyOfRange(0, w * h)) // the brightness plane
                        when (activity.decodeFrame(w, h)) {
                            1 -> ui.post { close() }
                            2 -> ui.post { hint.text = FOREIGN }
                            else -> {}
                        }
                    }
                } catch (e: Exception) {
                } finally {
                    if (live) c.addCallbackBuffer(data)
                }
            }
            camera = cam
            cam.startPreview()
            // Fit the picture (its sides swap when the sensor is turned a quarter) inside the screen.
            val (vw, vh) = if (turn % 180 == 90) size.height to size.width else size.width to size.height
            ui.post {
                val sw = layer.width - layer.paddingLeft - layer.paddingRight
                val sh = layer.height - layer.paddingTop - layer.paddingBottom
                if (sw > 0 && sh > 0) {
                    val k = minOf(sw.toFloat() / vw, sh.toFloat() / vh)
                    view.layoutParams = FrameLayout.LayoutParams((vw * k).toInt(), (vh * k).toInt(), Gravity.CENTER)
                }
            }
        } catch (e: Exception) {
            ui.post {
                android.widget.Toast.makeText(activity, "The camera couldn't be opened", android.widget.Toast.LENGTH_LONG).show()
                close()
            }
        }
    }

    fun close() {
        live = false
        val layer = root ?: return
        root = null
        stopListeningForBack()
        (layer.parent as? ViewGroup)?.removeView(layer)
        activity.requestedOrientation = oldOrientation
        val thread = worker
        worker = null
        if (thread != null) {
            // Release on the thread that opened it (after the open and any frame being decoded, which
            // is why `camera` is read there and not here); then stop the thread.
            Handler(thread.looper).post {
                val cam = camera
                camera = null
                try {
                    cam?.setPreviewCallbackWithBuffer(null)
                    cam?.stopPreview()
                    cam?.release()
                } catch (e: Exception) {
                }
            }
            thread.quitSafely()
        }
    }

    /** Back closes the scanner, not the app (Rune's own Back handling would otherwise get it). */
    private fun listenForBack() {
        if (Build.VERSION.SDK_INT < 33) return // onBackPressed covers older versions
        val cb = OnBackInvokedCallback { close() }
        backCallback = cb
        try {
            activity.onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_OVERLAY, cb)
        } catch (e: Exception) {
            backCallback = null
        }
    }

    private fun stopListeningForBack() {
        if (Build.VERSION.SDK_INT < 33) return
        val cb = backCallback as? OnBackInvokedCallback ?: return
        backCallback = null
        try {
            activity.onBackInvokedDispatcher.unregisterOnBackInvokedCallback(cb)
        } catch (e: Exception) {
        }
    }

    private companion object {
        const val FRAME_GAP_MS = 200L
        const val HINT = "Point the camera at the QR code on the other device"
        const val FOREIGN = "That QR code isn't from Homeroom"
    }
}
