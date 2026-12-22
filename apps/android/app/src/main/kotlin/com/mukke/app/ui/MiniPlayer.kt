package com.mukke.app.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.mukke.app.data.Track
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sign

private const val SWIPE_FRACTION = 0.3f
private const val FLING_REACH_SECONDS = 0.15f

@Composable
fun MiniPlayer(track: Track, wide: Boolean) {
    val ui = LocalUi.current
    val player = ui.app.playback
    val position by rememberPosition()
    val swipe = rememberSlide()
    Toned(artworkTone(track.artworkId, track.title).tone, inked = true) {
        val palette = LocalPalette.current
        val deck by animateColorAsState(palette.deck, gentle(), label = "deck")
        Box(
            Modifier.padding(start = 8.dp, end = 8.dp, top = 8.dp).fillMaxWidth().height(64.dp)
                .onGloballyPositioned { ui.sheet.bar = it.boundsInRoot() }
                .clip(RoundedCornerShape(16.dp)).background(deck).clickable { ui.playerOpen = true }
                .sheetDrag(ui.sheet)
                .draggable(
                    rememberDraggableState(swipe::drag),
                    Orientation.Horizontal,
                    onDragStopped = { velocity ->
                        val width = ui.sheet.bar.width
                        val reach = swipe.offset + velocity * FLING_REACH_SECONDS
                        swipe.release {
                            if (abs(reach) > width * SWIPE_FRACTION) {
                                slideTo(sign(reach) * width, velocity)
                                if (reach < 0) player.next() else player.previous()
                                jumpTo(-sign(reach) * width)
                            }
                            slideTo(0f)
                        }
                    },
                ),
        ) {
            Row(
                Modifier.fillMaxSize().offset { IntOffset(swipe.offset.roundToInt(), 0) }.padding(horizontal = 10.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Cover(
                    track.artworkId,
                    track.title,
                    Modifier.size(44.dp).onGloballyPositioned { ui.sheet.barCover = it.boundsInRoot() },
                )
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
