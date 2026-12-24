package com.mukke.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.Ellipsis
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.HistoryItem
import com.mukke.app.data.Library
import com.mukke.app.data.LikeKind
import com.mukke.app.data.Pin
import com.mukke.app.data.PinKind
import com.mukke.app.data.PlaylistEntry
import com.mukke.app.data.Track

fun LazyGridScope.trackRows(tracks: List<Track>, label: String, numbered: Boolean = false) =
    itemsIndexed(tracks, { _, track -> track.id }, { _, _ -> GridItemSpan(maxLineSpan) }) { index, track ->
        TrackRow(track, index, tracks, label, Modifier.animateItem(), number = track.trackNo.takeIf { numbered })
    }

fun LazyGridScope.playlistRows(entries: List<PlaylistEntry>, label: String) {
    val tracks = entries.map(PlaylistEntry::track)
    itemsIndexed(entries, { _, entry -> entry.item.id }, { _, _ -> GridItemSpan(maxLineSpan) }) { index, entry ->
        TrackRow(entry.track, index, tracks, label, Modifier.animateItem(), entry = entry)
    }
}

fun LazyGridScope.playRows(plays: List<HistoryItem>, library: Library) =
    items(plays, HistoryItem::id, { GridItemSpan(maxLineSpan) }) { play ->
        val track = library.tracks[play.trackId] ?: return@items
        val skipped = "skipped after ${formatDuration(play.playedMs)}".takeUnless { play.completed }
        val note = joinFacts(formatTime(play.startedAt), skipped)
        TrackRow(track, 0, listOf(track), "History", Modifier.animateItem(), note = note)
    }

@Composable
private fun TrackRow(
    track: Track,
    index: Int,
    tracks: List<Track>,
    label: String,
    modifier: Modifier,
    number: Int? = null,
    entry: PlaylistEntry? = null,
    note: String? = null,
) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val palette = LocalPalette.current
    val playback = LocalPlayback.current
    val ready = LocalDownloads.current.isReady(track)
    val playable = ready || LocalOnline.current
    val current = playback.current?.trackId == track.id
    val artists = library.artistNames(track)
    val play = { ui.app.playback.play(tracks, label, start = index) }
    val openMenu = {
        ui.menu = TrackMenu(
            track.title, artists, track.artworkId, listOf(track),
            LikeKind.TRACK to track.id, Pin(PinKind.TRACK, track.id), entry, play,
        )
    }
    SwipeToQueue({ listOf(track) }, modifier.bleed(8.dp)) {
        Row(
            Modifier.clip(RoundedCornerShape(8.dp))
                .combinedClickable(onLongClick = openMenu, onClick = play)
                .height(64.dp).padding(start = 8.dp)
                .graphicsLayer { alpha = if (playable) 1f else 0.4f },
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            if (number == null) {
                Box(Modifier.size(50.dp), Alignment.Center) {
                    Cover(track.artworkId, track.title, Modifier.fillMaxSize())
                    if (current) {
                        Box(Modifier.fillMaxSize().clip(RoundedCornerShape(6.dp)).background(Color.Black.copy(alpha = 0.55f)))
                        PlayingBars(playback.playing, Color.White)
                    }
                }
            } else {
                Box(Modifier.size(32.dp), Alignment.Center) {
                    if (current) PlayingBars(playback.playing, palette.tint)
                    else Text("$number", color = palette.mutedForeground, style = Small)
                }
            }
            Column(Modifier.weight(1f)) {
                Text(
                    track.title,
                    color = if (current) palette.tint else palette.foreground,
                    style = Body.copy(fontWeight = FontWeight.Medium),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
                    if (ready) Icon(Lucide.CircleArrowDown, "Downloaded", Modifier.size(14.dp), palette.tint)
                    Line(joinFacts(note, artists), muted = true)
                }
            }
            if (LocalWide.current) {
                if (number == null) Line(library.albums[track.albumId]?.title.orEmpty(), Modifier.weight(0.7f), muted = true)
                Text(
                    formatDuration(track.durationMs),
                    Modifier.widthIn(min = 44.dp),
                    palette.mutedForeground,
                    style = Small,
                    textAlign = TextAlign.End,
                )
            }
            IconAction(Lucide.Ellipsis, "Actions for ${track.title}", openMenu, color = palette.mutedForeground)
        }
    }
}
