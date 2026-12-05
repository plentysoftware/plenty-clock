package org.plentysoftware.clock

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.View
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

/** A clock face: hour ticks, hands, and a second hand in the accent colour. */
@SuppressLint("ViewConstructor")
class AnalogClockView(context: Context, private val face: Int, private val hands: Int, private val ticks: Int, private val accent: Int) : View(context) {
    var zone: ZoneId = ZoneId.systemDefault()
    /** Shows the time this many ms from now (World's Compare times). */
    var shift = 0L
    private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND }

    override fun onDraw(canvas: Canvas) {
        val r = min(width, height) / 2f
        val cx = width / 2f
        val cy = height / 2f
        p.style = Paint.Style.FILL
        p.color = face
        canvas.drawCircle(cx, cy, r, p)
        p.style = Paint.Style.STROKE
        for (i in 0 until 12) {
            val a = Math.toRadians(i * 30.0 - 90)
            val big = i % 3 == 0
            p.color = if (big) accent else ticks
            p.strokeWidth = r * (if (big) 0.035f else 0.022f)
            val inner = r * (if (big) 0.78f else 0.84f)
            val outer = r * 0.9f
            canvas.drawLine(cx + inner * cos(a).toFloat(), cy + inner * sin(a).toFloat(), cx + outer * cos(a).toFloat(), cy + outer * sin(a).toFloat(), p)
        }
        val t = ZonedDateTime.now(zone).plusNanos(shift * 1_000_000)
        val hour = (t.hour % 12) * 30.0 + t.minute * 0.5
        val minute = t.minute * 6.0 + t.second * 0.1
        val second = t.second * 6.0
        fun hand(deg: Double, len: Float, w: Float, c: Int, back: Float = 0f) {
            val a = Math.toRadians(deg - 90)
            p.color = c
            p.strokeWidth = w
            canvas.drawLine(cx - back * cos(a).toFloat(), cy - back * sin(a).toFloat(), cx + len * cos(a).toFloat(), cy + len * sin(a).toFloat(), p)
        }
        hand(hour, r * 0.5f, r * 0.07f, hands)
        hand(minute, r * 0.74f, r * 0.045f, hands)
        hand(second, r * 0.8f, r * 0.02f, accent, back = r * 0.12f)
        p.style = Paint.Style.FILL
        p.color = accent
        canvas.drawCircle(cx, cy, r * 0.06f, p)
    }
}

/** A progress ring: [fraction] of the way round, starting at the top. */
@SuppressLint("ViewConstructor")
class RingView(context: Context, private val track: Int, private val fill: Int, private val thickness: Float) : View(context) {
    var fraction = 1f
        set(v) {
            field = v.coerceIn(0f, 1f)
            invalidate()
        }
    private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val box = RectF()

    override fun onDraw(canvas: Canvas) {
        val half = thickness / 2
        box.set(half, half, width - half, height - half)
        p.strokeWidth = thickness
        p.color = track
        canvas.drawArc(box, 0f, 360f, false, p)
        if (fraction > 0f) {
            p.color = fill
            canvas.drawArc(box, -90f, 360f * fraction, false, p)
        }
    }
}

/**
 * The sleep wheel for wake-up alarms: a 24-hour dial (midnight at the top) with a moon handle for bedtime and a sun
 * handle for waking up. The arc between them is the night's sleep: green for 7 to 9 hours or so (what Australia's
 * Sleep Health Foundation recommends), yellow a bit under, red well under. Drag either handle (five-minute steps).
 * Times are minutes after midnight.
 */
@SuppressLint("ViewConstructor")
class SleepWheel(
    context: Context,
    private val track: Int,
    private val ink: Int,
    private val muted: Int,
    private val handleFill: Int,
    var bed: Int,
    var wake: Int,
    private val onChange: (bed: Int, wake: Int) -> Unit,
) : View(context) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND }
    private val box = RectF()
    private var dragging = 0

    private val stroke get() = min(width, height) * 0.11f
    private val radius get() = min(width, height) / 2f - stroke / 2f - 2f

    val sleep get() = Math.floorMod(wake - bed, 1440).let { if (it == 0) 1440 else it }

    private fun angle(m: Int) = Math.toRadians(m / 1440.0 * 360.0 - 90.0)

    override fun onDraw(canvas: Canvas) {
        val cx = width / 2f
        val cy = height / 2f
        val r = radius
        box.set(cx - r, cy - r, cx + r, cy + r)
        p.style = Paint.Style.STROKE
        p.strokeWidth = stroke
        p.color = track
        canvas.drawArc(box, 0f, 360f, false, p)
        p.color = Sleep.colour(Sleep.zone(sleep))
        canvas.drawArc(box, (bed / 1440f * 360f) - 90f, sleep / 1440f * 360f, false, p)
        // the hours, inside the ring
        p.style = Paint.Style.FILL
        p.textAlign = Paint.Align.CENTER
        p.textSize = stroke * 0.42f
        p.color = muted
        val is24 = android.text.format.DateFormat.is24HourFormat(context)
        for (h in listOf(0, 3, 6, 9, 12, 15, 18, 21)) {
            val a = angle(h * 60)
            val rr = r - stroke * 1.15f
            val label = if (is24) "$h" else when (h) {
                0 -> "12am"
                12 -> "12pm"
                else -> "${h % 12}"
            }
            canvas.drawText(label, cx + rr * cos(a).toFloat(), cy + rr * sin(a).toFloat() + p.textSize / 3, p)
        }
        fun handle(m: Int, symbol: String) {
            val a = angle(m)
            val hx = cx + r * cos(a).toFloat()
            val hy = cy + r * sin(a).toFloat()
            p.color = handleFill
            canvas.drawCircle(hx, hy, stroke * 0.62f, p)
            p.color = ink
            p.textSize = stroke * 0.62f
            canvas.drawText(symbol, hx, hy + p.textSize / 3, p)
        }
        handle(bed, "☾")
        handle(wake, "☀")
    }

    private fun minuteAt(x: Float, y: Float): Int {
        val a = Math.toDegrees(kotlin.math.atan2((y - height / 2f).toDouble(), (x - width / 2f).toDouble())) + 90.0
        val m = (Math.floorMod(Math.round(a / 360.0 * 1440.0).toInt(), 1440))
        return (m / 5) * 5
    }

    private fun near(x: Float, y: Float, m: Int): Float {
        val a = angle(m)
        val hx = width / 2f + radius * cos(a).toFloat()
        val hy = height / 2f + radius * sin(a).toFloat()
        return kotlin.math.hypot(x - hx, y - hy)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: android.view.MotionEvent): Boolean {
        when (e.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN -> {
                val db = near(e.x, e.y, bed)
                val dw = near(e.x, e.y, wake)
                dragging = when {
                    min(db, dw) > stroke * 1.6f -> 0
                    db < dw -> 1
                    else -> 2
                }
                if (dragging != 0) parent?.requestDisallowInterceptTouchEvent(true)
                return dragging != 0
            }
            android.view.MotionEvent.ACTION_MOVE -> if (dragging != 0) {
                val m = minuteAt(e.x, e.y)
                if (dragging == 1) bed = m else wake = m
                invalidate()
                onChange(bed, wake)
            }
            android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL -> dragging = 0
        }
        return true
    }
}
