package com.mukke.app.ui.screens

import android.text.format.Formatter
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Shuffle
import com.mukke.app.data.Album
import com.mukke.app.data.DownloadState
import com.mukke.app.data.PinKind
import com.mukke.app.data.Playlist
import com.mukke.app.ui.AlbumCard
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.LikedRoute
import com.mukke.app.ui.LocalDownloads
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalOnline
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Pill
import com.mukke.app.ui.PlaylistCard
import com.mukke.app.ui.Prompt
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.Strong
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.joinFacts
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide

@Composable
fun DownloadsScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val downloads = LocalDownloads.current
    val context = LocalContext.current
    val ids = downloads.pins.groupBy({ it.kind }, { it.id })
    val playlists = ids[PinKind.PLAYLIST].orEmpty().mapNotNull(library::playlist)
    val albums = ids[PinKind.ALBUM].orEmpty().mapNotNull(library.albums::get)
    val tracks = ids[PinKind.TRACK].orEmpty().mapNotNull(library.tracks::get)
    val ready = remember(downloads) { downloads.wanted.filter(downloads::isReady) }

    Page("Downloads", root = true) {
        wide {
            val size = Formatter.formatShortFileSize(context, downloads.bytes).takeIf { ready.isNotEmpty() }
            PageHeader("Downloads", root = true, meta = joinFacts(formatCount(ready.size, "track"), size)) {
                if (ready.isNotEmpty()) {
                    Pill("Shuffle downloads", { ui.app.playback.play(ready, "Downloads", shuffle = true) }, icon = Lucide.Shuffle)
                }
                if (downloads.pins.isNotEmpty()) {
                    Pill("Remove all", {
                        ui.prompt = Prompt.Confirm(
                            "Remove all downloads?",
                            "Everything will need the server again to play.",
                            "Remove",
                        ) { ui.app.attempt { ui.app.downloads.clear() } }
                    }, style = ButtonStyle.OUTLINE)
                }
            }
        }
        if (downloads.pins.isEmpty()) {
            wide {
                EmptyState(
                    Lucide.CircleArrowDown,
                    "Nothing downloaded",
                    "Tap the arrow on an album or playlist, or use a track's menu, to play it without the server.",
                )
            }
            return@Page
        }
        if (downloads.pending.isNotEmpty()) wide { PendingDownloads(downloads) }
        if (PinKind.LIKED in ids) {
            wide {
                Row(Modifier.padding(top = 8.dp)) {
                    Pill("Liked tracks", { ui.open(LikedRoute) }, icon = Lucide.Heart, style = ButtonStyle.OUTLINE)
                }
            }
        }
        if (playlists.isNotEmpty()) {
            wide { SectionTitle("Playlists") }
            items(playlists, Playlist::id) { PlaylistCard(it) }
        }
        if (albums.isNotEmpty()) {
            wide { SectionTitle("Albums") }
            items(albums, Album::id) { AlbumCard(it) }
        }
        if (tracks.isNotEmpty()) {
            wide { SectionTitle("Tracks") }
            trackRows(tracks, "Downloads")
        }
    }
}

@Composable
private fun PendingDownloads(downloads: DownloadState) {
    val palette = LocalPalette.current
    val app = LocalUi.current.app
    val problem by app.downloads.problem.collectAsStateWithLifecycle()
    val settings by app.settings.flow.collectAsStateWithLifecycle()
    val hint = problem ?: when {
        !LocalOnline.current -> "Continues when the server can be reached"
        settings.downloadOnWifiOnly -> "Downloads run on Wi-Fi only"
        else -> null
    }
    Column(
        Modifier.background(palette.foreground.copy(alpha = 0.08f), RoundedCornerShape(12.dp)).padding(16.dp),
        Arrangement.spacedBy(10.dp),
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Text("Downloading", style = Strong)
            Text(
                "${downloads.wanted.size - downloads.pending.size} of ${downloads.wanted.size}",
                color = palette.mutedForeground,
                style = Small,
            )
        }
        LinearProgressIndicator(
            { downloads.progress(downloads.wanted) },
            Modifier.fillMaxWidth(),
            palette.primary,
            palette.foreground.copy(alpha = 0.15f),
            drawStopIndicator = {},
        )
        hint?.let { Text(it, color = palette.mutedForeground, style = Small) }
    }
}
