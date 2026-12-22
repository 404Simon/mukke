package com.mukke.app.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.mukke.app.data.Track
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

private val SwipeDistance = 48.dp

@Composable
fun MiniPlayer(track: Track, wide: Boolean, open: () -> Unit) {
    val player = LocalUi.current.app.playback
    val position by rememberPosition()
    val slide = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    Toned(artworkTone(track.artworkId, track.title).tone, inked = true) {
        val palette = LocalPalette.current
        Box(
            Modifier.padding(start = 8.dp, end = 8.dp, top = 8.dp).fillMaxWidth().height(64.dp)
                .clip(RoundedCornerShape(16.dp)).background(palette.deck).clickable(onClick = open)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        var x = 0f
                        var y = 0f
                        val down = awaitFirstDown(requireUnconsumed = false)
                        drag(down.id) {
                            x += it.positionChange().x
                            y += it.positionChange().y
                            if (maxOf(abs(x), abs(y)) > viewConfiguration.touchSlop) it.consume()
                            scope.launch { slide.snapTo(x) }
                        }
                        scope.launch { slide.animateTo(0f) }
                        val threshold = SwipeDistance.toPx()
                        when {
                            y < -threshold && abs(y) >= abs(x) -> open()
                            x < -threshold -> player.next()
                            x > threshold -> player.previous()
                        }
                    }
                },
        ) {
            Row(
                Modifier.fillMaxSize().offset { IntOffset(slide.value.roundToInt(), 0) }.padding(horizontal = 10.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Cover(track.artworkId, track.title, Modifier.size(44.dp))
                Column(Modifier.weight(1f).padding(start = 4.dp)) {
                    Line(track.title)
                    val remote = LocalConnect.current.remote
                    Line(remote?.let { "Playing on ${it.name}" } ?: LocalLibrary.current.artistNames(track), muted = true)
                }
                if (wide) IconAction(FilledIcons.SkipBack, "Previous track", player::previous)
                PlayButton(44, 20)
                IconAction(FilledIcons.SkipForward, "Next track", player::next)
                if (wide) {
                    SeekBar(track, Modifier.weight(1.4f).padding(horizontal = 8.dp), compact = true)
                    Panel.entries.forEach { PanelToggle(it) }
                    DevicesButton()
                }
            }
            if (!wide) Box(
                Modifier.align(Alignment.BottomStart).fillMaxWidth().height(3.dp).drawBehind {
                    drawRect(palette.foreground.copy(alpha = 0.3f))
                    val ratio = position.toFloat() / track.durationMs.coerceAtLeast(1)
                    drawRect(palette.foreground, size = Size(size.width * ratio.coerceIn(0f, 1f), size.height))
                },
            )
        }
    }
}
