package com.mukke.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.dp
import com.mukke.app.data.ApiException
import com.mukke.app.data.Track
import java.io.IOException
import kotlin.math.pow
import kotlinx.coroutines.delay

private const val MIN_LEVEL = 0.08f
private const val POSITION_INTERVAL_MS = 200L
private val BarWidth = 3.dp
private val BarGap = 2.5.dp

@Composable
fun rememberPosition(): State<Long> {
    val player = LocalUi.current.app.playback.player
    val playback = LocalPlayback.current
    return produceState(player.currentPosition, playback) {
        do {
            value = player.currentPosition
            delay(POSITION_INTERVAL_MS)
        } while (playback.playing)
    }
}

@Composable
fun SeekBar(track: Track, modifier: Modifier = Modifier, compact: Boolean = false) {
    val app = LocalUi.current.app
    val palette = LocalPalette.current
    val position by rememberPosition()
    var preview by remember(track.id) { mutableStateOf<Float?>(null) }
    val peaks by produceState<ByteArray?>(null, track.contentHash) {
        value = try {
            app.files.waveform(track)
        } catch (_: IOException) {
            null
        } catch (_: ApiException) {
            null
        }
    }
    val seek = { ratio: Float -> app.playback.player.seekTo((ratio * track.durationMs).toLong()) }
    val ratio = preview ?: (position.toFloat() / track.durationMs.coerceAtLeast(1)).coerceIn(0f, 1f)
    Column(modifier) {
        Canvas(
            Modifier.fillMaxWidth().height(if (compact) 36.dp else 64.dp)
                .semantics {
                    contentDescription = "Seek"
                    progressBarRangeInfo = ProgressBarRangeInfo(ratio, 0f..1f)
                    setProgress {
                        seek(it)
                        true
                    }
                }
                .pointerInput(track.id) {
                    fun ratioAt(x: Float) = (x / size.width).coerceIn(0f, 1f)
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        down.consume()
                        preview = ratioAt(down.position.x)
                        val finished = horizontalDrag(down.id) {
                            it.consume()
                            preview = ratioAt(it.position.x)
                        }
                        if (finished) preview?.let(seek)
                        preview = null
                    }
                },
        ) {
            drawWaveform(peaks, palette.foreground.copy(alpha = 0.3f))
            clipRect(right = size.width * ratio) { drawWaveform(peaks, palette.primary) }
        }
        if (!compact) Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            val color = palette.foreground.copy(alpha = 0.8f)
            Text(formatDuration((ratio * track.durationMs).toLong()), color = color, style = Small)
            Text(formatDuration(track.durationMs), color = color, style = Small)
        }
    }
}

private fun DrawScope.drawWaveform(peaks: ByteArray?, color: Color) {
    val bar = BarWidth.toPx()
    val gap = BarGap.toPx()
    val count = ((size.width + gap) / (bar + gap)).toInt().coerceAtLeast(1)
    val step = (size.width + gap) / count
    barLevels(peaks, count).forEachIndexed { index, level ->
        val height = (level * size.height).coerceAtLeast(bar)
        drawRect(color, Offset(index * step, (size.height - height) / 2), Size(bar, height))
    }
}

fun barLevels(peaks: ByteArray?, count: Int): List<Float> = List(count) { bar ->
    if (peaks == null || peaks.isEmpty()) return@List MIN_LEVEL
    val start = bar * peaks.size / count
    val end = ((bar + 1) * peaks.size / count).coerceAtLeast(start + 1)
    val peak = (start until end).maxOf { peaks[it].toUByte().toInt() } / 255f
    peak.pow(1.4f).coerceAtLeast(MIN_LEVEL)
}
