package com.mukke.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.ArrowLeft
import com.composables.icons.lucide.ChevronDown
import com.composables.icons.lucide.Ellipsis
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Repeat
import com.composables.icons.lucide.Repeat1
import com.composables.icons.lucide.Shuffle
import com.mukke.app.data.LikeKind
import com.mukke.app.data.Pin
import com.mukke.app.data.PinKind
import com.mukke.app.data.Repeat
import com.mukke.app.data.Track
import kotlinx.coroutines.launch

private const val LONG_TITLE = 22
private val DismissDistance = 120.dp

private val ShortHeight = 480.dp

@Composable
fun NowPlaying(track: Track, close: () -> Unit) {
    val ui = LocalUi.current
    val offset = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val artwork = artworkTone(track.artworkId, track.title)
    val dismissDistance = with(LocalDensity.current) { DismissDistance.toPx() }
    val tabletop = currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    Toned(artwork.tone, inked = true) {
        BoxWithConstraints(
            Modifier.fillMaxSize().graphicsLayer { translationY = offset.value }
                .background(LocalPalette.current.background)
                .draggable(
                    rememberDraggableState { delta ->
                        scope.launch { offset.snapTo((offset.value + delta).coerceAtLeast(0f)) }
                    },
                    Orientation.Vertical,
                    onDragStopped = {
                        if (offset.value > dismissDistance) close() else offset.animateTo(0f)
                    },
                ),
        ) {
            val short = maxHeight < ShortHeight
            val twoPane = !tabletop && !short && maxWidth * 6 > maxHeight * 5
            val back = { if (twoPane || ui.panel == null) close() else ui.panel = null }
            BackHandler(onBack = back)
            Backdrop(artwork.thumbnail)
            val pane = Modifier.padding(20.dp, 8.dp)
            when {
                twoPane -> Row(Modifier.fillMaxSize().safeDrawingPadding()) {
                    Column(Modifier.weight(1f).then(pane)) {
                        TopRow(track, close)
                        Artwork(track, Modifier.weight(1f).fillMaxWidth())
                        Controls(track)
                    }
                    Column(Modifier.weight(1f).then(pane)) {
                        val panel = ui.panel ?: Panel.LYRICS
                        PanelTabs(panel, Modifier.align(Alignment.CenterHorizontally))
                        PanelContent(panel, track, Modifier.weight(1f).fillMaxWidth())
                    }
                }
                tabletop -> Column(Modifier.fillMaxSize().safeDrawingPadding()) {
                    Stage(track, Modifier.weight(1f).fillMaxWidth().then(pane))
                    Column(Modifier.weight(1f).then(pane)) {
                        TopRow(track, close)
                        Controls(track, panels = true)
                    }
                }
                short -> Row(Modifier.fillMaxSize().safeDrawingPadding(), verticalAlignment = Alignment.CenterVertically) {
                    Stage(track, Modifier.weight(1f).fillMaxHeight().then(pane))
                    Column(Modifier.weight(1f).then(pane)) {
                        TopRow(track, close)
                        Controls(track, panels = true, titleLines = 1)
                    }
                }
                ui.panel == Panel.QUEUE ->
                    Box(Modifier.fillMaxSize().background(LocalPalette.current.background).safeDrawingPadding()) {
                        Queue { IconAction(Lucide.ArrowLeft, "Back to player", back) }
                    }
                else -> Column(Modifier.fillMaxSize().safeDrawingPadding().then(pane)) {
                    TopRow(track, close)
                    Stage(track, Modifier.weight(1f).fillMaxWidth())
                    Controls(track, panels = true)
                }
            }
        }
    }
}

@Composable
private fun Backdrop(thumbnail: ImageBitmap?) {
    if (thumbnail == null) return
    Image(
        thumbnail,
        null,
        Modifier.fillMaxSize().graphicsLayer {
            scaleX = 1.5f
            scaleY = 1.5f
        },
        contentScale = ContentScale.Crop,
        alpha = 0.55f,
        filterQuality = FilterQuality.High,
    )
    Box(Modifier.fillMaxSize().background(LocalPalette.current.background.copy(alpha = 0.45f)))
}

@Composable
private fun TopRow(track: Track, close: () -> Unit) {
    val ui = LocalUi.current
    val playback = LocalPlayback.current
    val artists = LocalLibrary.current.artistNames(track)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        IconAction(Lucide.ChevronDown, "Close player", close, iconSize = 24.dp)
        Line(playback.label ?: "Now playing", Modifier.weight(1f), center = true)
        IconAction(Lucide.Ellipsis, "Track actions", {
            ui.menu = TrackMenu(
                track.title, artists, track.artworkId, listOf(track),
                LikeKind.TRACK to track.id, Pin(PinKind.TRACK, track.id),
            ) { ui.app.playback.jump(playback.index) }
        })
    }
}

@Composable
private fun Stage(track: Track, modifier: Modifier) {
    LocalUi.current.panel?.let { PanelContent(it, track, modifier) } ?: Artwork(track, modifier)
}

@Composable
private fun Artwork(track: Track, modifier: Modifier) = BoxWithConstraints(modifier, Alignment.Center) {
    val shape = RoundedCornerShape(16.dp)
    Cover(track.artworkId, track.title, Modifier.size(min(maxWidth, maxHeight)).shadow(24.dp, shape), shape)
}

@Composable
private fun Controls(track: Track, panels: Boolean = false, titleLines: Int = 2) {
    val playback = LocalPlayback.current
    val player = LocalUi.current.app.playback
    val library = LocalLibrary.current
    val palette = LocalPalette.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.padding(top = 12.dp), Arrangement.spacedBy(16.dp), Alignment.Bottom) {
            Column(Modifier.weight(1f)) {
                Text(
                    track.title,
                    style = poster(if (track.title.length > LONG_TITLE) 36.sp else 48.sp),
                    maxLines = titleLines,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    joinFacts(library.artistNames(track), library.albums[track.albumId]?.title),
                    Modifier.padding(top = 4.dp),
                    palette.foreground.copy(alpha = 0.8f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            LikeButton(LikeKind.TRACK, track.id, iconSize = 28.dp)
        }
        SeekBar(track)
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            ToggleAction(Lucide.Shuffle, "Shuffle", playback.shuffle) { player.setShuffle(!playback.shuffle) }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                IconAction(FilledIcons.SkipBack, "Previous track", player::previous, size = 56.dp, iconSize = 28.dp)
                PlayButton(72, 32)
                IconAction(FilledIcons.SkipForward, "Next track", player::next, size = 56.dp, iconSize = 28.dp)
            }
            val one = playback.repeat == Repeat.ONE
            ToggleAction(
                if (one) Lucide.Repeat1 else Lucide.Repeat,
                if (one) "Repeat one" else "Repeat",
                playback.repeat != Repeat.OFF,
            ) { player.setRepeat(playback.repeat.next()) }
        }
        if (panels) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                PanelToggle(Panel.LYRICS)
                PanelToggle(Panel.BEATS)
                EternalToggle()
                DevicesButton()
                PanelToggle(Panel.QUEUE)
            }
        } else {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                EternalToggle()
                DevicesButton()
            }
        }
    }
}

@Composable
fun PlayButton(size: Int, iconSize: Int) {
    val playback = LocalPlayback.current
    val player = LocalUi.current.app.playback
    Box(contentAlignment = Alignment.Center) {
        IconAction(
            if (playback.playing) FilledIcons.Pause else FilledIcons.Play,
            if (playback.playing) "Pause" else "Play",
            player::toggle,
            size = size.dp,
            iconSize = iconSize.dp,
            style = ButtonStyle.PRIMARY,
        )
        if (playback.buffering) Spinner(LocalPalette.current.primaryForeground, (size - 8).dp)
    }
}

private fun Repeat.next() = when (this) {
    Repeat.OFF -> Repeat.ALL
    Repeat.ALL -> Repeat.ONE
    Repeat.ONE -> Repeat.OFF
}
