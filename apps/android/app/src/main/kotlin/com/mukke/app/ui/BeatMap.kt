package com.mukke.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.runtime.saveable.rememberSaveable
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
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt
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
    var timeline by rememberSaveable { mutableStateOf(false) }
    val shape = if (timeline) 2f else 1f
    Column(
        Modifier.fillMaxSize().padding(16.dp),
        Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Canvas(Modifier.weight(1f, fill = false).aspectRatio(shape)) {
            val outline = palette.foreground.copy(alpha = 0.2f)
            if (timeline) drawLine(outline, beatAt(0, count, true), beatAt(count, count, true), 1.dp.toPx())
            else drawCircle(outline, size.minDimension / 2 - 8.dp.toPx(), style = Stroke(1.dp.toPx()))
            branches.forEachIndexed { source, targets ->
                targets.forEach { drawJump(source, it.destination, count, timeline, palette.foreground.copy(alpha = 0.12f), 1.dp.toPx()) }
            }
            jumps.forEachIndexed { age, jump ->
                val alpha = (age + 1f) / jumps.size
                drawJump(jump.jumpedFrom ?: 0, jump.index, count, timeline, palette.tint.copy(alpha = alpha), 2.5.dp.toPx())
            }
            current?.let { drawCircle(palette.tint, 7.dp.toPx(), beatAt(it.index, count, timeline)) }
        }
        Text(
            joinFacts("${track.analysis.tempo.roundToInt()} BPM", formatCount(count, "beat"), formatCount(branches.sumOf { it.size }, "jump")),
            color = palette.mutedForeground,
            style = Small,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Pill("Ring", { timeline = false }, style = if (timeline) ButtonStyle.GHOST else ButtonStyle.OUTLINE)
            Pill("Timeline", { timeline = true }, style = if (timeline) ButtonStyle.OUTLINE else ButtonStyle.GHOST)
        }
    }
}

private fun DrawScope.beatAt(index: Int, count: Int, timeline: Boolean): Offset {
    if (timeline) {
        val margin = 8.dp.toPx()
        return Offset(margin + (size.width - 2 * margin) * index / count, size.height - margin)
    }
    val angle = 2 * PI * index / count - PI / 2
    val radius = size.minDimension / 2 - 8.dp.toPx()
    return center + Offset((cos(angle) * radius).toFloat(), (sin(angle) * radius).toFloat())
}

private fun DrawScope.drawJump(from: Int, to: Int, count: Int, timeline: Boolean, color: Color, width: Float) {
    val start = beatAt(from, count, timeline)
    val end = beatAt(to, count, timeline)
    val control = if (timeline) {
        val span = abs(end.x - start.x) / size.width
        Offset((start.x + end.x) / 2, size.height * (1 - 2 * sqrt(span)))
    } else {
        (start + end) / 2f * (1 - CENTRE_PULL) + center * CENTRE_PULL
    }
    val path = Path().apply {
        moveTo(start.x, start.y)
        quadraticTo(control.x, control.y, end.x, end.y)
    }
    drawPath(path, color, style = Stroke(width, cap = StrokeCap.Round))
}
