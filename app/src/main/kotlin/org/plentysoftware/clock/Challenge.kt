package org.plentysoftware.clock

import android.app.Activity
import android.graphics.Typeface
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/**
 * Prove you're awake (Settings, Waking up; or the alarm's own choice): before an alarm stops, type a word shown on
 * the screen, or shake the phone. Snooze still works as usual. It keeps ringing until it's done.
 */
object Challenge {
    fun view(a: Activity, id: String, bar: Int, on: Int, accent: Int, look: Locked.Look, done: () -> Unit): View {
        fun dp(v: Int) = PlentyUi.dp(a, v)
        val big = ClockPrefs(a).bigRinging
        val col = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL }
        fun words(t: String, size: Float, bold: Boolean = false, colour: Int = on) = TextView(a).apply {
            text = t
            textSize = size * if (big) 1.25f else 1f
            setTextColor(colour)
            gravity = Gravity.CENTER
            if (bold) setTypeface(typeface, Typeface.BOLD)
        }
        fun button(label: String, filled: Boolean, onClick: () -> Unit) = TextView(a).apply {
            text = label
            gravity = Gravity.CENTER
            textSize = if (big) 24f else 19f
            setTypeface(typeface, Typeface.BOLD)
            val bg = if (filled) accent else PlentyTheme.mix(bar, on, 0.16f)
            setTextColor(PlentyTheme.onColor(bg))
            background = android.graphics.drawable.GradientDrawable().apply { setColor(bg); cornerRadius = look.corner(a) }
            minHeight = dp(if (big) 84 else 64)
            isClickable = true
            setOnClickListener { onClick() }
        }
        val wide = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        if (Ringing.challengeFor(a, id) == "shake") {
            val need = ClockPrefs(a).shakes.coerceIn(5, 100)
            col.addView(words(a.getString(R.string.clk_challenge_shake_title), 20f, bold = true), wide)
            val count = words(a.getString(R.string.clk_challenge_shakes, 0, need), 17f)
            col.addView(count, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
            val bar2 = ProgressBar(a, null, android.R.attr.progressBarStyleHorizontal).apply {
                max = need
                progressTintList = android.content.res.ColorStateList.valueOf(accent)
            }
            col.addView(bar2, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(16)).apply { topMargin = dp(12) })
            val counter = ShakeCounter(a) { n ->
                a.runOnUiThread {
                    bar2.progress = n
                    count.text = a.getString(R.string.clk_challenge_shakes, minOf(n, need), need)
                    if (n >= need && Ringing.stop(a, force = true)) done()
                }
            }
            col.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) {
                    if (!counter.start()) {
                        // no motion sensor: typing a word instead
                        count.text = a.getString(R.string.clk_challenge_no_sensor)
                    }
                }
                override fun onViewDetachedFromWindow(v: View) = counter.stop()
            })
        } else {
            val word = Ringing.word ?: Words.pick().also { Ringing.word = it }
            col.addView(words(a.getString(R.string.clk_challenge_type_title), 18f, bold = true), wide)
            col.addView(words(word, 40f, bold = true, colour = PlentyTheme.readableAccent(accent, bar, true)).apply {
                contentDescription = a.getString(R.string.clk_challenge_word_is, word.toCharArray().joinToString(" "))
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(6); bottomMargin = dp(10) })
            val wrong = words("", 15f)
            val field = EditText(a).apply {
                hint = a.getString(R.string.clk_challenge_hint)
                setTextColor(PlentyTheme.onColor(PlentyTheme.mix(bar, on, 0.12f)))
                // hint words that read at 4.5:1 on the field's own colour
                setHintTextColor(PlentyTheme.readableHint(PlentyTheme.onColor(PlentyTheme.mix(bar, on, 0.12f)), PlentyTheme.mix(bar, on, 0.12f)))
                contentDescription = a.getString(R.string.clk_challenge_hint)
                textSize = if (big) 26f else 22f
                gravity = Gravity.CENTER
                isSingleLine = true
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                imeOptions = EditorInfo.IME_ACTION_DONE
                // the no-suggestions input type picks a typewriter font: back to the usual one
                typeface = Typeface.DEFAULT
                background = android.graphics.drawable.GradientDrawable().apply { setColor(PlentyTheme.mix(bar, on, 0.12f)); cornerRadius = look.corner(a) / 2 }
                setPadding(dp(16), dp(12), dp(16), dp(12))
                minHeight = dp(60)
            }
            fun check() {
                if (Words.matches(word, field.text.toString())) {
                    PlentyUi.hideKeyboard(field)
                    if (Ringing.stop(a, force = true)) done()
                } else {
                    wrong.text = a.getString(R.string.clk_challenge_wrong)
                    field.setText("")
                }
            }
            field.setOnEditorActionListener { _, action, _ -> if (action == EditorInfo.IME_ACTION_DONE) { check(); true } else false }
            col.addView(field, wide)
            col.addView(wrong, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(6) })
            col.addView(button(a.getString(R.string.clk_stop), true) { check() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
            field.post { field.requestFocus() }
        }
        if (Ringing.canSnooze(a, id)) col.addView(button(a.getString(R.string.clk_snooze_for, Ringing.snoozeMinutes(a, id)), false) {
            if (Ringing.snooze(a)) done()
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        return col
    }
}
