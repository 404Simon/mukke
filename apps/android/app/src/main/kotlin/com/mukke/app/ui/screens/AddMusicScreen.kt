package com.mukke.app.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.GetMultipleContents
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.composables.icons.lucide.Check
import com.composables.icons.lucide.ChevronRight
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.CirclePlus
import com.composables.icons.lucide.CloudOff
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Download
import com.composables.icons.lucide.Link2
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.RotateCcw
import com.composables.icons.lucide.Upload
import com.composables.icons.lucide.X
import com.mukke.app.data.ApiException
import com.mukke.app.data.IngestAlbumTrack
import com.mukke.app.data.IngestJob
import com.mukke.app.data.IngestKind
import com.mukke.app.data.IngestResult
import com.mukke.app.data.IngestSource
import com.mukke.app.data.IngestStatus
import com.mukke.app.data.Playlist
import com.mukke.app.ui.AlbumRoute
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalOnline
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Picker
import com.mukke.app.ui.Pill
import com.mukke.app.ui.SearchField
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.Spinner
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.formatDuration
import com.mukke.app.ui.joinFacts
import com.mukke.app.ui.poster
import com.mukke.app.ui.wide
import java.io.IOException
import kotlinx.coroutines.delay

private const val SEARCH_DELAY_MS = 250L
private val LINK = Regex("^([a-z][a-z\\d+.-]*://|www\\.)\\S+$", RegexOption.IGNORE_CASE)

private sealed interface Search {
    data object Idle : Search
    data object Running : Search
    data class Found(val results: List<IngestResult>) : Search
    data class Failed(val message: String) : Search
}

@Composable
fun AddMusicScreen() {
    val ui = LocalUi.current
    val ingest = ui.app.ingest
    val playlists = LocalLibrary.current.playlists
    val jobs by ingest.jobs.collectAsStateWithLifecycle()
    val nextCursor by ingest.nextCursor.collectAsStateWithLifecycle()
    val upload by ingest.uploadProgress.collectAsStateWithLifecycle()
    val field = rememberTextFieldState()
    val query = field.text.trim().toString()
    val isLink = LINK.matches(query)
    var kind by rememberSaveable { mutableStateOf(IngestKind.SONG) }
    var playlistId by rememberSaveable { mutableStateOf<String?>(null) }
    var preview by remember { mutableStateOf<IngestResult?>(null) }
    var added by remember { mutableStateOf(emptySet<String>()) }
    val online = LocalOnline.current
    val search by produceState<Search>(Search.Idle, query, kind, online) {
        value = Search.Idle
        if (query.isEmpty() || isLink) return@produceState
        value = Search.Running
        delay(SEARCH_DELAY_MS)
        value = try {
            Search.Found(ingest.search(query, kind))
        } catch (_: IOException) {
            Search.Failed("The server can't be reached")
        } catch (error: ApiException) {
            Search.Failed(error.message.orEmpty())
        }
    }
    val add = { source: IngestSource, id: String ->
        added += id
        ui.app.attempt {
            try {
                ingest.add(source, playlistId)
            } catch (error: Exception) {
                added -= id
                throw error
            }
        }
    }
    val picker = rememberLauncherForActivityResult(GetMultipleContents()) { files ->
        if (files.isNotEmpty()) {
            ui.app.messages.tryEmit("Uploading ${formatCount(files.size, "file")}")
            ui.app.attempt { ingest.upload(files, playlistId) }
        }
    }
    LaunchedEffect(online) { if (online) ui.app.attempt { ingest.load() } }

    Page("Add music") {
        wide("header") {
            PageHeader("Add music") {
                Pill("Upload files", { picker.launch("audio/*") }, icon = Lucide.Upload, style = ButtonStyle.OUTLINE)
                val target = playlists.find { it.id == playlistId }
                Picker(target, listOf<Playlist?>(null) + playlists, { it?.name ?: "Library only" }) { playlistId = it?.id }
            }
        }
        wide("search") {
            Column(Modifier.padding(bottom = 12.dp), Arrangement.spacedBy(12.dp)) {
                SearchField(field, "Song, album or link")
                if (isLink) {
                    Pill("Import this link", {
                        add(IngestSource.Url(query), query)
                        field.clearText()
                    }, icon = Lucide.Link2)
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        IngestKind.entries.forEach {
                            Pill(it.label, { kind = it }, style = if (it == kind) ButtonStyle.PRIMARY else ButtonStyle.GHOST)
                        }
                    }
                }
            }
        }
        when (val current = search) {
            Search.Idle -> {}
            Search.Running -> wide { Row(Modifier.padding(16.dp), Arrangement.Center) { Spinner() } }
            is Search.Failed -> wide { EmptyState(Lucide.CloudOff, "Couldn't search", current.message) }
            is Search.Found -> {
                if (current.results.isEmpty()) wide { Text("No results for “$query”.", color = LocalPalette.current.mutedForeground) }
                items(current.results, { "result-${it.kind}-${it.sourceId}" }, { GridItemSpan(maxLineSpan) }) { result ->
                    ResultRow(result, result.sourceId in added) {
                        if (result.kind == IngestKind.ALBUM) preview = result
                        else add(IngestSource.YouTubeMusic(result.kind, result.sourceId), result.sourceId)
                    }
                }
            }
        }
        upload?.let { progress -> wide("upload") { UploadProgress(progress) } }
        val (active, finished) = jobs.partition(IngestJob::isActive)
        if (jobs.isEmpty() && query.isEmpty()) {
            wide {
                EmptyState(
                    Lucide.CirclePlus,
                    "Nothing added yet",
                    "Search, paste a link or upload audio files. They arrive tagged, with cover and lyrics.",
                )
            }
        }
        if (active.isNotEmpty()) {
            wide("running") { SectionTitle("Running") }
            items(active.sortedBy(IngestJob::createdAt), IngestJob::id, { GridItemSpan(maxLineSpan) }) { JobCard(it) }
        }
        if (finished.isNotEmpty()) {
            wide("finished") {
                SectionTitle("Finished") {
                    Pill("Clear", { ui.app.attempt { ingest.clearFinished() } }, style = ButtonStyle.GHOST)
                }
            }
            items(finished.sortedByDescending(IngestJob::createdAt), IngestJob::id, { GridItemSpan(maxLineSpan) }) { JobCard(it) }
            if (nextCursor != null) {
                wide("more") { Pill("Show more", { ui.app.attempt { ingest.loadMore() } }, style = ButtonStyle.OUTLINE) }
            }
        }
    }
    preview?.let { album ->
        AlbumPreview(album, close = { preview = null }) {
            add(IngestSource.YouTubeMusic(album.kind, album.sourceId), album.sourceId)
            preview = null
        }
    }
}

@Composable
private fun ResultRow(result: IngestResult, added: Boolean, onClick: () -> Unit) {
    val ui = LocalUi.current
    val palette = LocalPalette.current
    val known = LocalLibrary.current.run { result.inLibrary?.let { it.albumId ?: tracks[it.trackId]?.albumId } }
    Row(
        Modifier.clip(RoundedCornerShape(8.dp)).clickable(enabled = !added, onClick = onClick).fillMaxWidth()
            .padding(vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        AsyncImage(
            result.thumbnailUrl,
            null,
            Modifier.size(56.dp).clip(RoundedCornerShape(6.dp)).background(palette.foreground.copy(alpha = 0.08f)),
            contentScale = ContentScale.Crop,
        )
        Column(Modifier.weight(1f)) {
            Line(result.title)
            Line(result.artists.joinToString(), muted = true)
            Line(
                joinFacts(
                    result.album,
                    result.year,
                    result.durationMs?.let(::formatDuration),
                    result.trackCount?.let { formatCount(it, "track") },
                ),
                muted = true,
            )
        }
        if (known != null) Pill("In library", { ui.open(AlbumRoute(known)) }, style = ButtonStyle.OUTLINE)
        val icon = when {
            added -> Lucide.Check
            result.kind == IngestKind.ALBUM -> Lucide.ChevronRight
            else -> Lucide.Download
        }
        Icon(icon, if (added) "Added" else "Add ${result.title}", Modifier.padding(10.dp).size(20.dp), palette.tint)
    }
}

@Composable
private fun AlbumPreview(album: IngestResult, close: () -> Unit, add: () -> Unit) {
    val ingest = LocalUi.current.app.ingest
    var failure by remember(album) { mutableStateOf<String?>(null) }
    val tracks by produceState<List<IngestAlbumTrack>?>(null, album) {
        try {
            value = ingest.albumTracks(album.sourceId)
        } catch (_: IOException) {
            failure = "The server can't be reached"
        } catch (error: ApiException) {
            failure = error.message
        }
    }
    AlertDialog(
        close,
        title = { Text(album.title, style = poster(32.sp)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(joinFacts(album.artists.joinToString(), album.year))
                failure?.let { Text(it, color = LocalPalette.current.danger) }
                if (tracks == null && failure == null) Spinner()
                LazyColumn(Modifier.heightIn(max = 360.dp)) {
                    items(tracks.orEmpty(), IngestAlbumTrack::sourceId) { track ->
                        Row(Modifier.padding(vertical = 6.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Line(track.title, Modifier.weight(1f))
                            track.durationMs?.let { Text(formatDuration(it), style = Small) }
                        }
                    }
                }
            }
        },
        confirmButton = { Pill("Add album", add, icon = Lucide.CircleArrowDown) },
        dismissButton = { Pill("Cancel", close, style = ButtonStyle.GHOST) },
    )
}

@Composable
private fun Progress(progress: Float) = LinearProgressIndicator(
    { progress },
    Modifier.fillMaxWidth(),
    LocalPalette.current.primary,
    LocalPalette.current.foreground.copy(alpha = 0.15f),
    drawStopIndicator = {},
)

@Composable
private fun UploadProgress(progress: Float) = Column(
    Modifier.padding(bottom = 8.dp).background(LocalPalette.current.foreground.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
        .fillMaxWidth().padding(16.dp),
    Arrangement.spacedBy(8.dp),
) {
    Line("Uploading ${(progress * 100).toInt()} %")
    Progress(progress)
}

@Composable
private fun JobCard(job: IngestJob) {
    val ui = LocalUi.current
    val ingest = ui.app.ingest
    val library = LocalLibrary.current
    val palette = LocalPalette.current
    val tracks = job.items.mapNotNull { library.tracks[it.trackId ?: it.duplicateOf] }
    Column(
        Modifier.padding(bottom = 8.dp).background(palette.foreground.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
            .fillMaxWidth().padding(16.dp, 10.dp),
        Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Line(job.title)
                Text(
                    job.stage?.label.takeIf { job.status == IngestStatus.RUNNING } ?: job.status.label,
                    color = if (job.status == IngestStatus.FAILED) palette.danger else palette.mutedForeground,
                    style = Small,
                )
            }
            IconAction(
                Lucide.X,
                if (job.isActive) "Cancel ${job.title}" else "Dismiss ${job.title}",
                { ui.app.attempt { ingest.dismiss(job) } },
                color = palette.mutedForeground,
            )
        }
        if (job.isActive) {
            Progress(job.progress.coerceIn(0f, 1f))
            return@Column
        }
        (job.error ?: job.items.firstNotNullOfOrNull { it.error })?.let { Text(it, style = Small) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (job.status == IngestStatus.FAILED || job.status == IngestStatus.CANCELLED) {
                Pill("Retry", { ui.app.attempt { ingest.retry(job) } }, icon = Lucide.RotateCcw, style = ButtonStyle.OUTLINE)
            }
            if (job.status == IngestStatus.DUPLICATE) {
                Pill(
                    "Add anyway",
                    { ui.app.attempt { ingest.add(job.source, job.playlistId, force = true) } },
                    icon = Lucide.Download,
                    style = ButtonStyle.OUTLINE,
                )
            }
            if (tracks.isNotEmpty()) {
                Pill("Play", { ui.app.playback.play(tracks, job.title) }, icon = Lucide.Play, style = ButtonStyle.OUTLINE)
                Pill("Album", { ui.open(AlbumRoute(tracks.first().albumId)) }, icon = Lucide.Disc3, style = ButtonStyle.OUTLINE)
            }
        }
    }
}
