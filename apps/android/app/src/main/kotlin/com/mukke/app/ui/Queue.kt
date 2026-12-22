package com.mukke.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.GripVertical
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.X
import com.mukke.app.data.Track
import sh.calvin.reorderable.ReorderableItem
import sh.calvin.reorderable.rememberReorderableLazyListState

@Composable
fun Queue(leading: @Composable () -> Unit = {}) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val playback = LocalPlayback.current
    val player = ui.app.playback.player
    val list = rememberLazyListState(playback.index)
    val reorder = rememberReorderableLazyListState(list) { from, to -> player.moveMediaItem(from.index, to.index) }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            leading()
            Column(Modifier.weight(1f)) {
                Text("Queue", style = poster(30.sp))
                Line(joinFacts(playback.label, formatCount(playback.queue.size, "track")), muted = true)
            }
            Pill("Clear", {
                ui.app.playback.clear()
                ui.playerOpen = false
                ui.panel = null
            }, style = ButtonStyle.OUTLINE)
        }
        LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(8.dp)) {
            itemsIndexed(playback.queue, { _, item -> item.key }) { index, item ->
                val track = library.tracks[item.trackId] ?: return@itemsIndexed
                ReorderableItem(reorder, item.key) {
                    QueueRow(
                        track,
                        index == playback.index,
                        { ui.app.playback.jump(index) },
                        { player.removeMediaItem(playback.queue.indexOfFirst { it.key == item.key }) },
                    ) {
                        Icon(
                            Lucide.GripVertical,
                            "Move ${track.title}",
                            Modifier.draggableHandle().size(44.dp).padding(13.dp),
                            LocalPalette.current.mutedForeground,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun QueueRow(
    track: Track,
    current: Boolean,
    jump: () -> Unit,
    remove: () -> Unit,
    handle: @Composable () -> Unit,
) {
    val palette = LocalPalette.current
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp))
            .background(if (current) palette.foreground.copy(alpha = 0.1f) else Color.Transparent)
            .clickable(onClick = jump).height(64.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        handle()
        Cover(track.artworkId, track.title, Modifier.size(44.dp))
        Column(Modifier.weight(1f)) {
            Text(
                track.title,
                color = if (current) palette.tint else palette.foreground,
                style = Body.copy(fontWeight = FontWeight.Medium),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Line(LocalLibrary.current.artistNames(track), muted = true)
        }
        IconAction(Lucide.X, "Remove ${track.title} from queue", remove, color = palette.mutedForeground)
    }
}
