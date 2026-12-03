package org.plentysoftware.clock

import android.app.Activity
import android.content.Context
import android.content.Intent

/**
 * Waking up to Plenty Music. An alarm's sound is "plentymusic:<what>", where <what> is "liked", "mix" or
 * "playlist:<key>", as Plenty Music's own picker hands it back. When the alarm rings, the ringing screen asks
 * Plenty Music to play it, getting louder slowly. If Plenty Music isn't there, or has nothing it can play, the
 * alarm's usual sound rings instead, so an alarm is never silent.
 */
object WakeMusic {
    const val PACKAGE = "org.plentysoftware.music"
    const val PREFIX = "plentymusic:"
    const val ACTION_PICK = "org.plentysoftware.music.action.PICK_WAKE"
    const val ACTION_PLAY = "org.plentysoftware.music.action.WAKE_PLAY"
    const val ACTION_PAUSE = "org.plentysoftware.music.action.WAKE_PAUSE"
    const val REQUEST = 4417

    /** How long the ringing waits for the music before it rings the usual sound. */
    const val WAIT_MS = 15_000L

    fun isMusic(sound: String?) = sound?.startsWith(PREFIX) == true

    fun available(context: Context) =
        Intent(ACTION_PICK).setPackage(PACKAGE).resolveActivity(context.packageManager) != null

    /** From the ringing screen: start the music. The answer comes back to its onActivityResult. */
    fun play(activity: Activity, sound: String, fadeSeconds: Int): Boolean = try {
        activity.startActivityForResult(
            Intent(ACTION_PLAY).setPackage(PACKAGE)
                .putExtra("play", sound.removePrefix(PREFIX))
                .putExtra("fade_seconds", fadeSeconds), REQUEST)
        true
    } catch (_: Exception) {
        false
    }

    /** Snoozed: pause the music, so it can start again when the alarm rings again. */
    fun pause(context: Context) {
        try {
            context.sendBroadcast(Intent(ACTION_PAUSE).setPackage(PACKAGE))
        } catch (_: Exception) {
        }
    }
}
