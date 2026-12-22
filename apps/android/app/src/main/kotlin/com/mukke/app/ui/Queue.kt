package com.mukke.app.ui

import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Trash2
import com.composables.icons.lucide.X
import com.mukke.app.data.Track
import com.mukke.app.player.QueueItem
import sh.calvin.reorderable.ReorderableItem
import sh.calvin.reorderable.rememberReorderableLazyListState

private const val LIFTED_GROWTH = 0.03f
private val LiftedElevation = 12.dp
private val RowShape = RoundedCornerShape(10.dp)

@Composable
fun Queue(leading: @Composable () -> Unit = {}) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val playback = LocalPlayback.current
    val player = ui.app.playback
    val list = rememberLazyListState(playback.index)
    val haptics = LocalHapticFeedback.current
    var items by remember(playback.queue) { mutableStateOf(playback.queue) }
    val reorder = rememberReorderableLazyListState(list) { from, to ->
        items = items.toMutableList().apply { add(to.index, removeAt(from.index)) }
        haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
    }
    val drop = { item: QueueItem ->
        haptics.performHapticFeedback(HapticFeedbackType.GestureEnd)
        val from = playback.queue.indexOf(item)
        val to = items.indexOf(item)
        if (from >= 0 && from != to) player.move(from, to)
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            leading()
            Column(Modifier.weight(1f)) {
                Text("Queue", style = poster(30.sp))
                Line(joinFacts(playback.label, formatCount(playback.queue.size, "track")), muted = true)
            }
            Pill("Clear", {
                player.clear()
                ui.playerOpen = false
                ui.panel = null
            }, style = ButtonStyle.OUTLINE)
        }
        LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(8.dp)) {
            itemsIndexed(items, { _, item -> item.id }) { index, item ->
                val track = library.tracks[item.trackId] ?: return@itemsIndexed
                ReorderableItem(reorder, item.id) { lifted ->
                    val remove = { player.remove(playback.queue.indexOf(item)) }
                    QueueRow(
                        track,
                        current = item.id == playback.current?.id,
                        lifted,
                        jump = { player.jump(playback.queue.indexOf(item)) },
                        remove,
                        Modifier.longPressDraggableHandle(
                            onDragStarted = { haptics.performHapticFeedback(HapticFeedbackType.LongPress) },
                            onDragStopped = { drop(item) },
                        ).semantics {
                            customActions = listOfNotNull(
                                moveAction("Move up", index - 1, items) { player.move(index, it) },
                                moveAction("Move down", index + 1, items) { player.move(index, it) },
                            )
                        },
                    )
                }
            }
        }
    }
}

private fun moveAction(label: String, target: Int, items: List<QueueItem>, move: (Int) -> Unit) =
    CustomAccessibilityAction(label) {
        move(target)
        true
    }.takeIf { target in items.indices }

@Composable
private fun QueueRow(
    track: Track,
    current: Boolean,
    lifted: Boolean,
    jump: () -> Unit,
    remove: () -> Unit,
    modifier: Modifier,
) {
    val palette = LocalPalette.current
    val lift by animateFloatAsState(if (lifted) 1f else 0f, lively(), label = "lift")
    val resting = if (current) palette.foreground.copy(alpha = 0.1f).compositeOver(palette.background) else palette.background
    Swipeable(right = null, left = SwipeAction(Lucide.Trash2, "Remove from queue", dismisses = true, run = remove)) {
        Row(
            Modifier.graphicsLayer {
                scaleX = 1f + LIFTED_GROWTH * lift
                scaleY = scaleX
                shadowElevation = LiftedElevation.toPx() * lift
                shape = RowShape
            }.fillMaxWidth().clip(RowShape)
                .background(lerp(resting, palette.popover, lift.coerceIn(0f, 1f)).copy(alpha = if (current) 1f else lift.coerceIn(0f, 1f)))
                .clickable(onClick = jump).then(modifier).height(64.dp).padding(start = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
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
}
