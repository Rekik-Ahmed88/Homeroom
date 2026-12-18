package com.homeroom.app

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Reminders for a closed app. No reminder rules live here: the Rust app writes a plan
 * (`alarms.json`, see src/background.rs) and this file only sets one alarm per entry and shows the
 * notification when it fires. Everything it exchanges with the app is a small file in the app's
 * data folder, so the receiver works even when the app's process is gone.
 */
object Background {
    const val APP_ID = "com.homeroom.app"
    const val EXTRA_KIND = "hr.kind"
    const val EXTRA_ID = "hr.id"
    private const val PREFS = "homeroom.background"
    private const val PREF_CODES = "armed_codes"
    private const val CHANNEL = "homeroom-reminders"

    /** The same folder Rune's `AppDirs::data()` gives the Rust side. */
    fun dir(ctx: Context): File = File(ctx.filesDir, "data/$APP_ID")

    /** Cancels what was armed before and arms every future entry of the plan. */
    fun arm(ctx: Context) {
        val am = ctx.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        for (code in prefs.getStringSet(PREF_CODES, emptySet()) ?: emptySet()) {
            val old = PendingIntent.getBroadcast(
                ctx, code.toInt(), Intent(ctx, ReminderReceiver::class.java),
                PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
            )
            if (old != null) {
                am.cancel(old)
                old.cancel()
            }
        }
        val plan = try {
            JSONArray(File(dir(ctx), "alarms.json").readText())
        } catch (e: Exception) {
            JSONArray()
        }
        val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || am.canScheduleExactAlarms()
        val now = System.currentTimeMillis()
        val armed = HashSet<String>()
        var inexactFallback = false
        var next = 0L
        for (i in 0 until plan.length()) {
            val e = plan.getJSONObject(i)
            val at = e.getLong("at")
            if (at <= now) continue
            val code = (e.getString("key") + "@" + at).hashCode()
            val intent = Intent(ctx, ReminderReceiver::class.java)
                .putExtra("key", e.getString("key"))
                .putExtra("stamp", e.getString("stamp"))
                .putExtra(EXTRA_KIND, e.getString("kind"))
                .putExtra(EXTRA_ID, e.getString("id"))
                .putExtra("title", e.getString("title"))
                .putExtra("body", e.getString("body"))
            val pi = PendingIntent.getBroadcast(
                ctx, code, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            try {
                if (exact) {
                    am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                } else {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                }
            } catch (e: SecurityException) {
                // Exact alarms were revoked meanwhile: an inexact one is better than none.
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                inexactFallback = true
            }
            armed.add(code.toString())
            if (next == 0L || at < next) next = at
        }
        prefs.edit().putStringSet(PREF_CODES, armed).apply()
        try {
            File(dir(ctx), "alarm-status.txt").writeText(
                "${armed.size} alarm(s), ${if (exact && !inexactFallback) "exact" else "inexact (can be late)"}"
            )
        } catch (e: Exception) {
        }
    }

    /** The bell drawable in `res/drawable`, or 0 if it is missing (then Android's default is used). */
    fun smallIcon(ctx: Context): Int = ctx.resources.getIdentifier("ic_stat_homeroom", "drawable", ctx.packageName)

    /** Is the app on screen right now? (Only meaningful while its process is alive.) */
    @Volatile
    var resumed = false

    fun channel(ctx: Context, nm: NotificationManager) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            nm.createNotificationChannel(
                NotificationChannel(CHANNEL, "Reminders", NotificationManager.IMPORTANCE_HIGH)
            )
        }
    }
}

/** Shows one planned reminder when its alarm fires. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        val key = intent.getStringExtra("key") ?: return
        val stamp = intent.getStringExtra("stamp") ?: ""
        val kind = intent.getStringExtra(Background.EXTRA_KIND) ?: ""
        val id = intent.getStringExtra(Background.EXTRA_ID) ?: ""
        val dir = Background.dir(ctx)

        // The app showed it already (it was open, or running in the background)?
        if (Background.resumed) return
        try {
            val seen = JSONObject(File(dir, "reminders-seen.json").readText())
            if (seen.optString(key) == stamp) return
        } catch (e: Exception) {
            // No seen file yet: nothing was shown.
        }

        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (!nm.areNotificationsEnabled()) return
        Background.channel(ctx, nm)

        val open = Intent(ctx, HomeroomActivity::class.java)
            .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .putExtra(Background.EXTRA_KIND, kind)
            .putExtra(Background.EXTRA_ID, id)
        val tap = PendingIntent.getActivity(
            ctx, (key + stamp).hashCode(), open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val title = intent.getStringExtra("title") ?: "Homeroom reminder"
        val body = intent.getStringExtra("body") ?: ""
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            android.app.Notification.Builder(ctx, "homeroom-reminders")
        } else {
            @Suppress("DEPRECATION") android.app.Notification.Builder(ctx)
        }
        val n = builder
            .setSmallIcon(Background.smallIcon(ctx).takeIf { it != 0 } ?: android.R.drawable.sym_def_app_icon)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(android.app.Notification.BigTextStyle().bigText(body))
            .setAutoCancel(true)
            .setContentIntent(tap)
            .build()
        // Same tag as the in-app notification of the same item, so the two never stack.
        nm.notify("$kind:$id", 0, n)

        // Tell the app, so it doesn't show this one again when it is opened.
        try {
            dir.mkdirs()
            File(dir, "fired-${System.nanoTime()}.txt").writeText("$key\t$stamp\n")
        } catch (e: Exception) {
        }
    }
}

/** After a reboot or an app update Android forgets alarms: arm the plan again. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) {
        Background.arm(ctx)
    }
}
