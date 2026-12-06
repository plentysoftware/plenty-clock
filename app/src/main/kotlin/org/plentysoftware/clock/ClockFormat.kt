package org.plentysoftware.clock

import android.content.Context
import org.plentysoftware.theme.PlentyRegion

/**
 * Times and weeks the way Settings › Format says (12- or 24-hour, the first day of the week), like every Plenty app.
 * Each follows the region (or the phone) until it's changed there. Before the phone is unlocked after a restart the
 * app's settings can't be read, so the phone's own 12/24-hour switch is used then.
 */
object ClockFormat {
    fun is24(c: Context): Boolean = try {
        if (Locked.unlocked(c)) PlentyRegion.use24Hour(c) else android.text.format.DateFormat.is24HourFormat(c)
    } catch (_: Exception) {
        android.text.format.DateFormat.is24HourFormat(c)
    }

    /** A time of day as words on a notification or widget ("6:30 am", "18:30"). */
    fun time(c: Context, at: Long): String =
        java.text.SimpleDateFormat(if (is24(c)) "H:mm" else "h:mm a", java.util.Locale.getDefault()).format(java.util.Date(at))

    fun time(c: Context, at: java.util.Date): String = time(c, at.time)

    /** The week's days in Clock's numbers (1 Monday to 7 Sunday), from the first day of the week in Format. */
    fun weekDays(c: Context): List<Int> {
        val calendarDay = try {
            if (Locked.unlocked(c)) PlentyRegion.firstDayOfWeek(c) else java.util.Calendar.getInstance().firstDayOfWeek
        } catch (_: Exception) {
            java.util.Calendar.MONDAY
        }
        return weekFrom(calendarDay)
    }

    /** [calendarDay] is java.util.Calendar's (1 Sunday to 7 Saturday). */
    fun weekFrom(calendarDay: Int): List<Int> {
        val first = if (calendarDay == java.util.Calendar.SUNDAY) 7 else (calendarDay - 1).coerceIn(1, 6)
        return (0 until 7).map { (first - 1 + it) % 7 + 1 }
    }
}
