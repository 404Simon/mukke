package com.mukke.app.ui

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.Crossfade
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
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
import kotlinx.coroutines.CancellationException

private const val LONG_TITLE = 22
private val ShortHeight = 480.dp

@Composable
fun NowPlaying(track: Track, close: () -> Unit) {
    val ui = LocalUi.current
    val artwork = artworkTone(track.artworkId, track.title)
    val tabletop = currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    Toned(artwork.tone, inked = true) {
        BoxWithConstraints(Modifier.fillMaxSize().background(LocalPalette.current.background)) {
            val short = maxHeight < ShortHeight
            val twoPane = !tabletop && !short && maxWidth * 6 > maxHeight * 5
            val back = { if (twoPane || ui.panel == null) close() else ui.panel = null }
            PredictiveBackHandler(ui.playerOpen) { gesture ->
                try {
                    gesture.collect { if (twoPane || ui.panel == null) ui.sheet.peek(it.progress) }
                    back()
                } catch (cancelled: CancellationException) {
                    ui.sheet.settle(open = true)
                    throw cancelled
                }
            }
            Crossfade(artwork.thumbnail, animationSpec = gentle(), label = "backdrop") { Backdrop(it) }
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
                        PanelTabs(panel, Modifier.align(Alignment.CenterHorizontally).fadesWithSheet(ui.sheet))
                        PanelContent(panel, track, Modifier.weight(1f).fillMaxWidth().fadesWithSheet(ui.sheet))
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
    Row(Modifier.fillMaxWidth().fadesWithSheet(ui.sheet), verticalAlignment = Alignment.CenterVertically) {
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
    val ui = LocalUi.current
    AnimatedContent(ui.panel, modifier, { swap() }, label = "stage") { panel ->
        if (panel == null) Artwork(track, Modifier.fillMaxSize())
        else PanelContent(panel, track, Modifier.fillMaxSize().fadesWithSheet(ui.sheet))
    }
}

@Composable
private fun Artwork(track: Track, modifier: Modifier) = BoxWithConstraints(modifier, Alignment.Center) {
    val shape = RoundedCornerShape(16.dp)
    val sheet = LocalUi.current.sheet
    AnimatedContent(track, transitionSpec = { swap() }, contentKey = Track::albumId, label = "artwork") {
        Cover(
            it.artworkId,
            it.title,
            Modifier.size(min(maxWidth, maxHeight)).morphsFromBar(sheet).shadow(24.dp, shape),
            shape,
        )
    }
}

@Composable
private fun Controls(track: Track, panels: Boolean = false, titleLines: Int = 2) {
    val playback = LocalPlayback.current
    val ui = LocalUi.current
    val player = ui.app.playback
    Column(Modifier.fadesWithSheet(ui.sheet), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.padding(top = 12.dp), Arrangement.spacedBy(16.dp), Alignment.Bottom) {
            AnimatedContent(
                track,
                Modifier.weight(1f),
                { fadeIn(gentle()) togetherWith fadeOut(gentle()) },
                contentKey = Track::id,
                label = "title",
            ) { TrackTitle(it, titleLines) }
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
                PanelToggle(Panel.SIMILAR)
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
private fun TrackTitle(track: Track, lines: Int) = Column(Modifier.fillMaxWidth()) {
    val library = LocalLibrary.current
    Text(
        track.title,
        style = poster(if (track.title.length > LONG_TITLE) 36.sp else 48.sp),
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
    )
    Text(
        joinFacts(library.artistNames(track), library.albums[track.albumId]?.title),
        Modifier.padding(top = 4.dp),
        LocalPalette.current.foreground.copy(alpha = 0.8f),
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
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
