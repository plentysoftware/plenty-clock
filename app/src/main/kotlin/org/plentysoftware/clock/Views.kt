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
        val t = ZonedDateTime.now(zone)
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
