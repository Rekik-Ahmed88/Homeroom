package com.homeroom.app

import android.content.Intent
import android.os.Bundle
import dev.rune.RuneActivity
import java.io.File

/**
 * Rune's activity plus what the app needs from the host:
 *  - `rune-notify` must be told which Activity is live (to show the notification permission dialog)
 *    and what the dialog answered; Rune's own host does neither.
 *  - Closed-app reminders: arm the plan (`Background.kt`) whenever the app is left, and pass a tapped
 *    notification on to the Rust app.
 *  - LAN sync: a scanned pairing QR code opens the app with a `homeroom-sync://` link.
 * The Rust side of the native calls is in `src/os.rs`.
 */
class HomeroomActivity : RuneActivity() {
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
    }

    override fun onPause() {
        Background.resumed = false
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
        // 0 = granted, -1 = denied, -2 = the dialog was interrupted (empty result arrays).
        val code = if (grantResults.isEmpty()) -2 else if (grantResults[0] == 0) 0 else -1
        nativePermissionResult(requestCode, code)
    }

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
}
