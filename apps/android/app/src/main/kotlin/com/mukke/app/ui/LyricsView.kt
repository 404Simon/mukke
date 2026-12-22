package com.mukke.app.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.MicVocal
import com.mukke.app.data.ApiException
import com.mukke.app.data.LyricLine
import com.mukke.app.data.Lyrics
import com.mukke.app.data.Track
import java.io.IOException

private val LineStyle = Body.copy(fontSize = 21.sp, fontWeight = FontWeight.Bold)

private sealed interface LyricsState {
    data object Loading : LyricsState
    data class Missing(val title: String, val description: String) : LyricsState
    data class Ready(val lyrics: Lyrics) : LyricsState
}

@Composable
fun LyricsView(track: Track) {
    val files = LocalUi.current.app.files
    val state by produceState<LyricsState>(LyricsState.Loading, track.id) {
        val none = LyricsState.Missing("No lyrics", "This track has no lyrics.")
        value = LyricsState.Loading
        value = try {
            if (track.hasLyrics) LyricsState.Ready(files.lyrics(track)) else none
        } catch (_: IOException) {
            LyricsState.Missing("Couldn't load lyrics", "Try again when the server can be reached.")
        } catch (_: ApiException) {
            none
        }
    }
    when (val current = state) {
        LyricsState.Loading -> Spinner()
        is LyricsState.Missing -> EmptyState(Lucide.MicVocal, current.title, current.description)
        is LyricsState.Ready -> LyricLines(current.lyrics)
    }
}

fun activeLine(lines: List<LyricLine>, positionMs: Long) =
    lines.indexOfLast { line -> line.timeMs?.let { it <= positionMs } == true }

@Composable
private fun LyricLines(lyrics: Lyrics) {
    val player = LocalUi.current.app.playback.player
    val palette = LocalPalette.current
    val position by rememberPosition()
    val list = rememberLazyListState()
    val dragged by list.interactionSource.collectIsDraggedAsState()
    val active = if (lyrics.synced) activeLine(lyrics.lines, position) else -1
    BoxWithConstraints(Modifier.fillMaxSize().fadingEdges(), Alignment.Center) {
        val margin = if (lyrics.synced) maxHeight * 0.4f else 48.dp
        LaunchedEffect(active) {
            if (active >= 0 && !dragged) list.animateScrollToItem(active)
        }
        LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(vertical = margin)) {
            itemsIndexed(lyrics.lines) { index, line ->
                val lit = !lyrics.synced || index == active
                val color by animateColorAsState(palette.foreground.copy(alpha = if (lit) 1f else 0.5f), label = "line")
                val time = line.timeMs
                val seek = if (time == null) Modifier else Modifier.clickable { player.seekTo(time) }
                Text(line.text, Modifier.fillMaxWidth().then(seek).padding(12.dp, 8.dp), color, style = LineStyle)
            }
        }
    }
}

private fun Modifier.fadingEdges() = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
    .drawWithContent {
        clipRect(bottom = size.height - 1f) { this@drawWithContent.drawContent() }
        drawRect(
            Brush.verticalGradient(0f to Color.Transparent, 0.12f to Color.Black, 0.88f to Color.Black, 1f to Color.Transparent),
            blendMode = BlendMode.DstIn,
        )
    }
