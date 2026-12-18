package com.homeroom.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.widget.Toast
import dev.rune.RuneActivity
import java.io.File

/**
 * Rune's activity plus what the app needs from the host:
 *  - `rune-notify` must be told which Activity is live (to show the notification permission dialog)
 *    and what the dialog answered; Rune's own host does neither.
 *  - Closed-app reminders: arm the plan (`Background.kt`) whenever the app is left, and pass a tapped
 *    notification on to the Rust app.
 *  - LAN sync: a pairing QR code arrives either from the phone's camera app (a `homeroom-sync://`
 *    link opens this Activity) or from the in-app scanner (`QrScanner.kt`, started by Settings).
 * The Rust side of the native calls is in `src/os.rs`.
 */
class HomeroomActivity : RuneActivity() {
    private val scanner = QrScanner(this)
    private val ui = Handler(Looper.getMainLooper())

    /** While the app is showing, ask the Rust side every so often whether "Scan QR code" was pressed. */
    private val scanPoll = object : Runnable {
        override fun run() {
            try {
                if (!scanner.showing && nativeTakeScanRequest()) startScan()
            } catch (e: UnsatisfiedLinkError) {
                return // no native library (never in a real run): stop asking
            }
            ui.postDelayed(this, SCAN_POLL_MS)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState) // loads the native library
        nativeActivity(true)
        // A plain white bell for the status bar instead of the (coloured) launcher icon.
        val icon = Background.smallIcon(this)
        if (icon != 0) {
            try {
                nativeSmallIcon(icon)
            } catch (e: UnsatisfiedLinkError) {
            }
        }
        handleTap(intent)
        handleLink(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleTap(intent)
        handleLink(intent)
    }

    override fun onResume() {
        super.onResume()
        Background.resumed = true
        ui.post(scanPoll)
    }

    override fun onPause() {
        Background.resumed = false
        ui.removeCallbacks(scanPoll)
        scanner.close() // the camera is never held while the app is out of sight
        // The app wrote its latest plan before this point (it does so after every change).
        try {
            Background.arm(applicationContext)
        } catch (e: Exception) {
        }
        super.onPause()
    }

    override fun onDestroy() {
        nativeActivity(false)
        super.onDestroy()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == CAMERA_REQUEST) {
            if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                scanner.show()
            } else {
                Toast.makeText(
                    this,
                    "Homeroom needs the camera to scan. Allow it in the system settings, or type the address and code.",
                    Toast.LENGTH_LONG,
                ).show()
            }
            return
        }
        // 0 = granted, -1 = denied, -2 = the dialog was interrupted (empty result arrays).
        val code = if (grantResults.isEmpty()) -2 else if (grantResults[0] == 0) 0 else -1
        nativePermissionResult(requestCode, code)
    }

    @Deprecated("Deprecated in Android 13; kept for API < 33 fallback.")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (scanner.showing) scanner.close() else super.onBackPressed()
    }

    /** "Scan QR code" in Settings: the camera permission first (asked the first time), then the scanner. */
    private fun startScan() {
        if (Build.VERSION.SDK_INT >= 23 && checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.CAMERA), CAMERA_REQUEST)
        } else {
            scanner.show()
        }
    }

    /** One brightness frame is in `scan-frame.raw`: 1 = pairing code found, 2 = another QR code, 0 = none. */
    fun decodeFrame(w: Int, h: Int): Int = nativeScanFrame(w, h)

    /** A tap on a notification shown by the receiver carries what it was about. */
    private fun handleTap(intent: Intent?) {
        val kind = intent?.getStringExtra(Background.EXTRA_KIND) ?: return
        val id = intent.getStringExtra(Background.EXTRA_ID) ?: return
        intent.removeExtra(Background.EXTRA_KIND)
        try {
            val dir = Background.dir(applicationContext)
            dir.mkdirs()
            File(dir, "open-request.txt").writeText("$kind\t$id\n")
            nativeOpenRequested()
        } catch (e: Exception) {
        }
    }

    /**
     * The host's pairing QR code is a `homeroom-sync://pair?...` link; the phone's camera app opens it
     * with this Activity. Hand it to the Rust app, which fills in the join form (it doesn't pair by
     * itself: the person confirms).
     */
    private fun handleLink(intent: Intent?) {
        val uri = intent?.data ?: return
        if (intent.action != Intent.ACTION_VIEW || uri.scheme != "homeroom-sync") return
        intent.data = null // once only: a rotation or a later resume must not re-run it
        try {
            val dir = Background.dir(applicationContext)
            dir.mkdirs()
            File(dir, "sync-link.txt").writeText(uri.toString())
            nativeOpenRequested()
        } catch (e: Exception) {
        }
    }

    private external fun nativeActivity(live: Boolean)
    private external fun nativeSmallIcon(resId: Int)
    private external fun nativePermissionResult(requestCode: Int, result: Int)
    private external fun nativeOpenRequested()
    private external fun nativeTakeScanRequest(): Boolean
    private external fun nativeScanFrame(w: Int, h: Int): Int

    private companion object {
        const val SCAN_POLL_MS = 250L
        /** Not the code `rune-notify` uses for the notification permission. */
        const val CAMERA_REQUEST = 4242
    }
}
