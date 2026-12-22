package com.mukke.app.player

import android.content.Context
import android.media.AudioManager
import android.media.AudioManager.STREAM_MUSIC
import androidx.core.content.getSystemService
import kotlin.math.roundToInt

class SystemVolume(context: Context) : Volume {
    private val audio = requireNotNull(context.getSystemService<AudioManager>())
    private val maximum = audio.getStreamMaxVolume(STREAM_MUSIC)

    override var level: Double
        get() = audio.getStreamVolume(STREAM_MUSIC).toDouble() / maximum
        set(value) = audio.setStreamVolume(STREAM_MUSIC, (value * maximum).roundToInt(), 0)
}
