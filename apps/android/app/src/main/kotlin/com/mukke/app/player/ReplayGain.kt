package com.mukke.app.player

import com.mukke.app.data.ReplayGain
import com.mukke.app.data.ReplayGainMode
import kotlin.math.pow

private const val MISSING_GAIN_DB = -6.0

fun ReplayGain.volume(mode: ReplayGainMode, albumQueue: Boolean): Float {
    if (mode == ReplayGainMode.OFF) return 1f
    val useAlbum = mode == ReplayGainMode.ALBUM || (mode == ReplayGainMode.AUTO && albumQueue)
    val gain = albumGain.takeIf { useAlbum } ?: trackGain ?: MISSING_GAIN_DB
    val peak = (albumPeak.takeIf { useAlbum } ?: trackPeak ?: 0.0).coerceAtLeast(1.0)
    return 10.0.pow(gain / 20).coerceAtMost(1 / peak).toFloat()
}
