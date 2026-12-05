package org.plentysoftware.clock

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import kotlin.math.sqrt

/**
 * Slide to stop: a track with a round handle that has to be slid most of the way across, so an alarm isn't stopped
 * by a sleepy tap (tapping Snooze is the easy one). With TalkBack, a double tap stops it (an action named Stop).
 */
@SuppressLint("ViewConstructor")
class SlideToStop(
    context: Context,
    private val label: String,
    private val track: Int,
    private val thumb: Int,
    private val onThumb: Int,
    private val onTrack: Int,
    private val textSp: Float,
    private val onDone: () -> Unit,
) : View(context) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = RectF()
    private var x = 0f
    private var dragging = false
    private var done = false
    private var startX = 0f

    init {
        contentDescription = label
        isFocusable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    private val radius get() = height / 2f
    private val travel get() = (width - height).toFloat().coerceAtLeast(1f)

    override fun onDraw(canvas: Canvas) {
        val r = radius
        box.set(0f, 0f, width.toFloat(), height.toFloat())
        p.style = Paint.Style.FILL
        p.color = track
        canvas.drawRoundRect(box, r, r, p)
        // the words, fading as the handle moves over them
        p.color = onTrack
        p.alpha = (255 * (1f - (x / travel)).coerceIn(0.15f, 1f)).toInt()
        p.textSize = textSp * resources.displayMetrics.scaledDensity
        p.typeface = Typeface.DEFAULT_BOLD
        p.textAlign = Paint.Align.CENTER
        val ty = height / 2f - (p.descent() + p.ascent()) / 2
        canvas.drawText(label + "  ›››", (width + height) / 2f, ty, p)
        p.alpha = 255
        // the handle
        p.color = thumb
        val cx = r + x
        canvas.drawCircle(cx, r, r - dp(5f), p)
        // an arrow on it
        p.color = onThumb
        p.strokeWidth = dp(3.5f)
        p.strokeCap = Paint.Cap.ROUND
        p.style = Paint.Style.STROKE
        val a = r * 0.28f
        canvas.drawLine(cx - a, r, cx + a, r, p)
        canvas.drawLine(cx + a * 0.15f, r - a * 0.85f, cx + a, r, p)
        canvas.drawLine(cx + a * 0.15f, r + a * 0.85f, cx + a, r, p)
    }

    private fun dp(v: Float) = v * resources.displayMetrics.density

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (done) return true
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // only from the handle
                dragging = e.x <= x + height * 1.2f
                startX = e.x - x
                parent?.requestDisallowInterceptTouchEvent(true)
                return dragging
            }
            MotionEvent.ACTION_MOVE -> if (dragging) {
                x = (e.x - startX).coerceIn(0f, travel)
                invalidate()
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (dragging && x >= travel * 0.8f) finish() else {
                    x = 0f
                    invalidate()
                }
                dragging = false
            }
        }
        return true
    }

    private fun finish() {
        done = true
        x = travel
        invalidate()
        performHapticFeedback(android.view.HapticFeedbackConstants.CONFIRM)
        onDone()
    }

    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        info.className = android.widget.Button::class.java.name
        info.addAction(AccessibilityNodeInfo.AccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, label))
    }

    override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean {
        if (action == AccessibilityNodeInfo.ACTION_CLICK) {
            if (!done) finish()
            return true
        }
        return super.performAccessibilityAction(action, arguments)
    }
}

/**
 * Counts shakes with the phone's motion sensor: a firm shake (well over the pull of gravity), at most one every
 * quarter of a second. [onShake] gets the count so far.
 */
class ShakeCounter(context: Context, private val strength: Float = 2.3f, private val onShake: (Int) -> Unit) : SensorEventListener {
    private val sm = context.getSystemService(SensorManager::class.java)
    private var last = 0L
    var count = 0
        private set

    fun start(): Boolean {
        val s = sm?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) ?: return false
        return sm.registerListener(this, s, SensorManager.SENSOR_DELAY_GAME)
    }

    fun stop() {
        try {
            sm?.unregisterListener(this)
        } catch (_: Exception) {
        }
    }

    override fun onSensorChanged(e: SensorEvent) {
        val g = sqrt(e.values[0] * e.values[0] + e.values[1] * e.values[1] + e.values[2] * e.values[2]) / SensorManager.GRAVITY_EARTH
        val now = System.currentTimeMillis()
        if (g > strength && now - last > 250) {
            last = now
            count++
            onShake(count)
        }
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}

/** Notices the phone turned face down (screen to the table) and kept there for a moment. */
class FlipWatcher(context: Context, private val onFlip: () -> Unit) : SensorEventListener {
    private val sm = context.getSystemService(SensorManager::class.java)
    private var faceUpSeen = false
    private var downSince = 0L
    private var fired = false

    fun start() {
        val s = sm?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) ?: return
        sm.registerListener(this, s, SensorManager.SENSOR_DELAY_NORMAL)
    }

    fun stop() {
        try {
            sm?.unregisterListener(this)
        } catch (_: Exception) {
        }
    }

    override fun onSensorChanged(e: SensorEvent) {
        if (fired) return
        val z = e.values[2]
        // it has to be turned over: already face down when it started ringing doesn't count
        if (z > -3f) {
            faceUpSeen = true
            downSince = 0
            return
        }
        if (!faceUpSeen || z > -8.5f) return
        val now = System.currentTimeMillis()
        if (downSince == 0L) downSince = now
        else if (now - downSince > 800) {
            fired = true
            onFlip()
        }
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}
