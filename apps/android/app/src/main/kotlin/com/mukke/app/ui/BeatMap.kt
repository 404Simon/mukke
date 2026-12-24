package com.mukke.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.Infinity
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.ApiException
import com.mukke.app.data.EternalTrack
import com.mukke.app.data.Track
import com.mukke.app.player.Beat
import com.mukke.app.player.EternalStatus
import com.mukke.app.player.after
import com.mukke.app.player.beatAt
import java.io.IOException
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.delay

private const val FRAME_MS = 50L
private const val RECENT_JUMPS = 5
private const val CENTRE_PULL = 0.65f

@Composable
fun EternalToggle() {
    val playback = LocalPlayback.current
    val player = LocalUi.current.app.playback
    ToggleAction(Lucide.Infinity, "Eternal mode", playback.eternal.enabled) {
        player.setEternal(!playback.eternal.enabled)
    }
}

@Composable
fun BeatMap(track: Track) {
    val player = LocalUi.current.app.playback
    val isRemote = LocalConnect.current.remote != null
    val playback = LocalPlayback.current
    when {
        !playback.eternal.enabled -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
            EmptyState(
                Lucide.Infinity,
                "Eternal mode is off",
                "Turn it on to loop this track with seamless jumps between similar passages.",
            )
            Pill("Turn on eternal mode", { player.setEternal(true) })
        }
        isRemote -> RemoteRing(track)
        playback.eternalStatus == EternalStatus.UNAVAILABLE -> EmptyState(
            Lucide.Infinity,
            "Eternal mode is unavailable",
            if (LocalOnline.current) "Tracks over 15 minutes and some files can't be looped."
            else "The jumps for this track aren't on this device yet.",
        )
        else -> player.local.eternalMap?.let { map -> Ring(map) { player.local.eternalBeat } } ?: FindingJumps()
    }
}

@Composable
private fun FindingJumps() = Column(
    verticalArrangement = Arrangement.spacedBy(12.dp),
    horizontalAlignment = Alignment.CenterHorizontally,
) {
    Spinner()
    Text("Finding jumps", style = Strong)
}

@Composable
private fun RemoteRing(track: Track) {
    val app = LocalUi.current.app
    var failed by remember(track.id) { mutableStateOf(false) }
    val map by produceState<EternalTrack?>(null, track.id) {
        value = null
        try {
            value = app.files.eternalMap(track)
        } catch (_: IOException) {
            failed = true
        } catch (_: ApiException) {
            failed = true
        }
    }
    val connect = app.playback.connect
    when {
        failed -> EmptyState(Lucide.Infinity, "Couldn't load the beat map", "Try again when the server can be reached.")
        else -> map?.let { map ->
            Ring(map) { map.beatAt(connect.positionMs)?.after(connect.state.value.eternal.jump) }
        } ?: FindingJumps()
    }
}

@Composable
private fun Ring(track: EternalTrack, beatNow: () -> Beat?) {
    val palette = LocalPalette.current
    val count = track.analysis.beats.size
    val branches = track.graph.branches
    var current by remember(track) { mutableStateOf<Beat?>(null) }
    val jumps = remember(track) { mutableStateListOf<Beat>() }
    LaunchedEffect(track) {
        while (true) {
            val beat = beatNow()
            if (beat != current) {
                current = beat
                if (beat?.jumpedFrom != null) jumps += beat
                if (jumps.size > RECENT_JUMPS) jumps.removeAt(0)
            }
            delay(FRAME_MS)
        }
    }
    Column(
        Modifier.fillMaxSize().padding(16.dp),
        Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Canvas(Modifier.weight(1f, fill = false).aspectRatio(1f)) {
            drawCircle(palette.foreground.copy(alpha = 0.2f), size.minDimension / 2 - 8.dp.toPx(), style = Stroke(1.dp.toPx()))
            branches.forEachIndexed { source, targets ->
                targets.forEach { drawJump(source, it.destination, count, palette.foreground.copy(alpha = 0.12f), 1.dp.toPx()) }
            }
            jumps.forEachIndexed { age, jump ->
                val alpha = (age + 1f) / jumps.size
                drawJump(jump.jumpedFrom ?: 0, jump.index, count, palette.tint.copy(alpha = alpha), 2.5.dp.toPx())
            }
            current?.let { drawCircle(palette.tint, 7.dp.toPx(), beatAt(it.index, count)) }
        }
        Text(
            joinFacts("${track.analysis.tempo.roundToInt()} BPM", formatCount(count, "beat"), formatCount(branches.sumOf { it.size }, "jump")),
            color = palette.mutedForeground,
            style = Small,
        )
    }
}

private fun DrawScope.beatAt(index: Int, count: Int): Offset {
    val angle = 2 * PI * index / count - PI / 2
    val radius = size.minDimension / 2 - 8.dp.toPx()
    return center + Offset((cos(angle) * radius).toFloat(), (sin(angle) * radius).toFloat())
}

private fun DrawScope.drawJump(from: Int, to: Int, count: Int, color: Color, width: Float) {
    val start = beatAt(from, count)
    val end = beatAt(to, count)
    val control = (start + end) / 2f * (1 - CENTRE_PULL) + center * CENTRE_PULL
    val path = Path().apply {
        moveTo(start.x, start.y)
        quadraticTo(control.x, control.y, end.x, end.y)
    }
    drawPath(path, color, style = Stroke(width, cap = StrokeCap.Round))
}
