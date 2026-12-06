package org.plentysoftware.clock

import android.app.Activity
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.service.dreams.DreamService
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.RemoteViews
import android.widget.TextClock
import android.widget.TextView
import java.time.Instant
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Locale

/**
 * Nightstand: a big, dim clock for the bedside while the phone charges, with the next alarm under it. Red numbers
 * (kinder on the eyes in the dark) and how bright it is are in Settings. The same view is the phone's screen saver
 * ("Plenty Clock" in Android's Screen saver settings).
 */
object Nightstand {
    fun view(c: Context, onTap: (() -> Unit)? = null): View {
        val p = ClockPrefs(c)
        val ink = if (p.nightRed) Color.rgb(200, 40, 30) else Color.rgb(220, 220, 220)
        val dim = Color.argb(255, Color.red(ink) * 6 / 10, Color.green(ink) * 6 / 10, Color.blue(ink) * 6 / 10)
        val root = FrameLayout(c).apply { setBackgroundColor(Color.BLACK) }
        val col = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER }
        val big = TextClock(c).apply {
            // 12- or 24-hour as in Settings › Format (TextClock would follow the phone's switch)
            val f = if (ClockFormat.is24(c)) (if (p.nightSeconds) "H:mm:ss" else "H:mm") else (if (p.nightSeconds) "h:mm:ss" else "h:mm")
            format12Hour = f
            format24Hour = f
            setTextColor(ink)
            typeface = Typeface.create("sans-serif-thin", Typeface.NORMAL)
            gravity = Gravity.CENTER
            fitText(this, 160f)
        }
        col.addView(big, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(c, 160f)))
        col.addView(TextClock(c).apply {
            format12Hour = "EEEE d MMMM"
            format24Hour = "EEEE d MMMM"
            setTextColor(dim)
            textSize = 20f
            gravity = Gravity.CENTER
        })
        val next = Alarms.next(c)
        col.addView(TextView(c).apply {
            text = next?.let { (a, at) ->
                val t = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
                "⏰ " + t.dayOfWeek.getDisplayName(TextStyle.SHORT, Locale.getDefault()) + " " + Readout.spokenTime(c, t.hour, t.minute).replace("a.m.", "am").replace("p.m.", "pm") +
                    (if (a.label.isNotBlank()) " · " + a.label else "")
            } ?: c.getString(R.string.clk_no_alarms_on)
            setTextColor(dim)
            textSize = 18f
            gravity = Gravity.CENTER
            setPadding(0, PlentyDp.of(c, 14), 0, 0)
        })
        root.addView(col, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        if (onTap != null) root.setOnClickListener { onTap() }
        // no screen burn-in: the clock drifts a little every minute
        val h = android.os.Handler(android.os.Looper.getMainLooper())
        h.postDelayed(object : Runnable {
            override fun run() {
                if (!root.isAttachedToWindow) return
                col.translationX = ((Math.random() - 0.5) * PlentyDp.of(c, 40)).toFloat()
                col.translationY = ((Math.random() - 0.5) * PlentyDp.of(c, 60)).toFloat()
                h.postDelayed(this, 60_000)
            }
        }, 60_000)
        return root
    }

    fun brightness(c: Context) = (ClockPrefs(c).nightBright.coerceIn(1, 100) / 100f)
}

object PlentyDp {
    fun of(c: Context, v: Int) = (v * c.resources.displayMetrics.density).toInt()
}

class NightstandActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (Build.VERSION.SDK_INT >= 27) setShowWhenLocked(true)
        window.attributes = window.attributes.apply { screenBrightness = Nightstand.brightness(this@NightstandActivity) }
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        setContentView(Nightstand.view(this) { android.widget.Toast.makeText(this, R.string.clk_night_leave, android.widget.Toast.LENGTH_SHORT).show() })
    }
}

class NightstandDream : DreamService() {
    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        isInteractive = false
        isFullscreen = true
        isScreenBright = false
        setContentView(Nightstand.view(this))
    }
}

/** The Quick Settings tile: the next alarm; tap to open Alarms. */
class NextAlarmTile : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        val t = qsTile ?: return
        val next = try { Alarms.next(this) } catch (_: Exception) { null }
        t.label = getString(R.string.clk_tile_next)
        val words = next?.let { (_, at) ->
            val z = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
            z.dayOfWeek.getDisplayName(TextStyle.SHORT, Locale.getDefault()) + " " + ClockFormat.time(this, java.util.Date(at))
        } ?: getString(R.string.clk_none)
        if (Build.VERSION.SDK_INT >= 29) t.subtitle = words else t.label = getString(R.string.clk_tile_next) + ": " + words
        t.state = if (next != null) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        t.updateTile()
    }

    override fun onClick() {
        super.onClick()
        val i = Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.ALARMS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= 34) startActivityAndCollapse(PendingIntent.getActivity(this, 40, i, PendingIntent.FLAG_IMMUTABLE))
        else @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated") startActivityAndCollapse(i)
    }
}

/**
 * Home-screen widgets: a clock with the date and the next alarm, and a world clock (your first three cities). The
 * clocks keep themselves up to date; the next alarm and the cities are written again whenever alarms change.
 */
object ClockWidgets {
    /** What the widgets and tile last showed: they're only redrawn when it changes (not on every alarm change). */
    @Volatile private var shown: String? = null

    fun update(c: Context) {
        val now = try { nextText(c) + "|" + ClockFormat.is24(c) + "|" + (if (Locked.unlocked(c)) ClockStore.get(c).cities().take(3).joinToString { it.zone + it.name } else "") } catch (_: Exception) { "" }
        if (now == shown) return
        shown = now
        try {
            val m = AppWidgetManager.getInstance(c)
            ClockWidget.draw(c, m, m.getAppWidgetIds(ComponentName(c, ClockWidget::class.java)))
            WorldWidget.draw(c, m, m.getAppWidgetIds(ComponentName(c, WorldWidget::class.java)))
        } catch (_: Exception) {
        }
        try {
            TileService.requestListeningState(c, ComponentName(c, NextAlarmTile::class.java))
        } catch (_: Exception) {
        }
        Shortcuts.update(c)
    }

    /** A widget's clock in 12- or 24-hour time as Settings › Format says (a TextClock alone follows the phone's switch). */
    fun hours(v: RemoteViews, c: Context, id: Int, twelve: String, twentyFour: String) {
        val f = if (ClockFormat.is24(c)) twentyFour else twelve
        v.setCharSequence(id, "setFormat12Hour", f)
        v.setCharSequence(id, "setFormat24Hour", f)
    }

    fun open(c: Context, tab: String, req: Int): PendingIntent = PendingIntent.getActivity(
        c, req, Intent(c, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, tab).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    fun nextText(c: Context): String = Alarms.next(c)?.let { (a, at) ->
        val z = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
        "⏰ " + z.dayOfWeek.getDisplayName(TextStyle.SHORT, Locale.getDefault()) + " " + ClockFormat.time(c, java.util.Date(at)) +
            if (a.label.isNotBlank()) " · " + a.label else ""
    } ?: c.getString(R.string.clk_no_alarms_on)
}

class ClockWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = draw(context, manager, ids)

    companion object {
        fun draw(c: Context, m: AppWidgetManager, ids: IntArray) {
            if (ids.isEmpty()) return
            val v = RemoteViews(c.packageName, R.layout.clk_widget_clock)
            v.setTextViewText(R.id.clk_widget_next, ClockWidgets.nextText(c))
            ClockWidgets.hours(v, c, R.id.clk_widget_time, "h:mm", "H:mm")
            v.setOnClickPendingIntent(R.id.clk_widget_root, ClockWidgets.open(c, MainActivity.ALARMS, 41))
            ids.forEach { m.updateAppWidget(it, v) }
        }
    }
}

class WorldWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = draw(context, manager, ids)

    companion object {
        private val ROWS = listOf(
            Triple(R.id.clk_world_1, R.id.clk_world_1_name, R.id.clk_world_1_time),
            Triple(R.id.clk_world_2, R.id.clk_world_2_name, R.id.clk_world_2_time),
            Triple(R.id.clk_world_3, R.id.clk_world_3_name, R.id.clk_world_3_time),
        )

        fun draw(c: Context, m: AppWidgetManager, ids: IntArray) {
            if (ids.isEmpty()) return
            val v = RemoteViews(c.packageName, R.layout.clk_widget_world)
            val cities = if (Locked.unlocked(c)) ClockStore.get(c).cities().take(3) else emptyList()
            v.setViewVisibility(R.id.clk_world_empty, if (cities.isEmpty()) View.VISIBLE else View.GONE)
            ROWS.forEachIndexed { i, (row, name, time) ->
                val city = cities.getOrNull(i)
                v.setViewVisibility(row, if (city == null) View.GONE else View.VISIBLE)
                if (city != null) {
                    v.setTextViewText(name, city.name)
                    v.setString(time, "setTimeZone", city.zone)
                    ClockWidgets.hours(v, c, time, "h:mm a", "H:mm")
                }
            }
            v.setOnClickPendingIntent(R.id.clk_widget_root, ClockWidgets.open(c, MainActivity.WORLD, 42))
            ids.forEach { m.updateAppWidget(it, v) }
        }
    }
}

/** Long-press shortcuts on the app icon: new alarm, stopwatch and nightstand, plus your first saved timers. */
object Shortcuts {
    const val ACTION = "org.plentysoftware.clock.SHORTCUT"

    /** The saved timers the shortcuts last had: Android's shortcuts are only set again when they change. */
    @Volatile private var shown: String? = null

    fun update(c: Context) {
        if (!Locked.unlocked(c)) return
        val sig = ClockStore.get(c).presets().take(2).joinToString { "${it.seconds}/${it.label}" }
        if (sig == shown) return
        shown = sig
        try {
            val sm = c.getSystemService(ShortcutManager::class.java) ?: return
            fun fixed(id: String, label: Int, icon: Int, what: String, rank: Int) = ShortcutInfo.Builder(c, id)
                .setShortLabel(c.getString(label))
                .setIcon(Icon.createWithResource(c, icon))
                .setIntent(Intent(c, MainActivity::class.java).setAction(ACTION).putExtra("do", what).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP))
                .setRank(rank)
                .build()
            val most = minOf(sm.maxShortcutCountPerActivity, 4)
            val list = arrayListOf(
                fixed("new_alarm", R.string.clk_shortcut_new_alarm, R.drawable.clk_ic_alarm, "new_alarm", 0),
                fixed("stopwatch", R.string.clk_shortcut_stopwatch, R.drawable.clk_ic_stopwatch, "stopwatch", 1),
                fixed("nightstand", R.string.clk_shortcut_nightstand, R.drawable.clk_ic_moon, "nightstand", 2),
            )
            ClockStore.get(c).presets().take((most - list.size).coerceAtLeast(0)).forEachIndexed { i, p ->
                val label = (p.label.ifBlank { null }?.let { "$it · " } ?: "") + minutes(c, p.seconds)
                list.add(ShortcutInfo.Builder(c, "timer_$i")
                    .setShortLabel(label.take(24))
                    .setLongLabel(c.getString(R.string.clk_start_timer, label))
                    .setIcon(Icon.createWithResource(c, R.drawable.clk_ic_timer))
                    .setIntent(Intent(c, MainActivity::class.java).setAction(ACTION).putExtra("do", "timer").putExtra("seconds", p.seconds).putExtra("label", p.label)
                        .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP))
                    .setRank(10 + i)
                    .build())
            }
            sm.setDynamicShortcuts(list.take(most))
        } catch (_: Exception) {
        }
    }

    private fun minutes(c: Context, s: Int) = when {
        s % 3600 == 0 -> c.getString(R.string.clk_h, s / 3600)
        s % 60 == 0 -> c.getString(R.string.clk_min, s / 60)
        else -> "%d:%02d".format(s / 60, s % 60)
    }
}
