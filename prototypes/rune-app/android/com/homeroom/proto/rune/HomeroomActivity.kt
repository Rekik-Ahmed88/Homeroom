package com.homeroom.proto.rune

import android.os.Bundle
import dev.rune.RuneActivity

/**
 * Rune's activity plus two hooks `rune-notify` needs and Rune's own host doesn't provide: it must be
 * told which Activity is live (to show the notification permission dialog), and it must be told the
 * dialog's answer. Both go to the Rust library (see `android_glue` in lib.rs).
 */
class HomeroomActivity : RuneActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState) // loads the native library
        nativeActivity(true)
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

    private external fun nativeActivity(live: Boolean)
    private external fun nativePermissionResult(requestCode: Int, result: Int)
}
