package com.mukke.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.ChartBar
import com.composables.icons.lucide.CloudOff
import com.composables.icons.lucide.History
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.ActivityPeriod
import com.mukke.app.data.ApiException
import com.mukke.app.data.HistoryPage
import com.mukke.app.data.Library
import com.mukke.app.data.LikeKind
import com.mukke.app.data.TopStat
import com.mukke.app.ui.ActivityTable
import com.mukke.app.ui.AlbumRoute
import com.mukke.app.ui.ArtistRoute
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.Cover
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalOnline
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Pill
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.Spinner
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.formatDay
import com.mukke.app.ui.formatLongDuration
import com.mukke.app.ui.playRows
import com.mukke.app.ui.poster
import com.mukke.app.ui.pressable
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide
import java.io.IOException

private enum class HistoryTab(val label: String) { PLAYS("Plays"), STATS("Stats") }

private enum class Range(val label: String, val value: String) {
    WEEK("7 days", "7d"), MONTH("30 days", "30d"), YEAR("Year", "365d"), ALL("All time", "all")
}

private val KINDS = mapOf(
    LikeKind.TRACK to "Top tracks",
    LikeKind.ALBUM to "Top albums",
    LikeKind.ARTIST to "Top artists",
)

@Composable
fun HistoryScreen() {
    val app = LocalUi.current.app
    val library = LocalLibrary.current
    val online = LocalOnline.current
    val recent by app.history.flow.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(HistoryTab.PLAYS) }
    var range by rememberSaveable { mutableStateOf(Range.WEEK) }
    var history by remember { mutableStateOf<HistoryPage?>(null) }
    val loadMore: suspend () -> Unit = {
        val known = history
        val page = app.repository.plays(known?.nextCursor)
        history = page.copy(items = known?.items.orEmpty() + page.items)
    }
    LaunchedEffect(online) { if (online && history == null) app.attempt(loadMore) }
    val stats by produceState<Result<Map<LikeKind, List<TopStat>>>?>(null, tab, range, online) {
        if (tab != HistoryTab.STATS) return@produceState
        value = null
        value = fetch { KINDS.keys.associateWith { app.repository.top(it, range.value) } }
    }
    val activity by produceState(emptyList<ActivityPeriod>(), tab, online) {
        if (tab == HistoryTab.STATS) fetch { app.repository.activity() }.onSuccess { value = it }
    }
    Page("History") {
        wide("header") {
            PageHeader("History") {
                HistoryTab.entries.forEach {
                    Pill(it.label, { tab = it }, style = if (tab == it) ButtonStyle.PRIMARY else ButtonStyle.OUTLINE)
                }
            }
        }
        when (tab) {
            HistoryTab.PLAYS -> {
                val known = history
                if (known == null) trackRows(recent.mapNotNull(library.tracks::get), "History")
                else plays(known, library) { app.attempt(loadMore) }
                if (recent.isEmpty() && known?.items.isNullOrEmpty()) {
                    wide { EmptyState(Lucide.History, "No listening history yet", "Tracks you play appear here.") }
                }
            }
            HistoryTab.STATS -> {
                if (activity.isNotEmpty()) {
                    wide("activity-title") { SectionTitle("Your songs") }
                    wide("activity") { ActivityTable(activity, Modifier.padding(bottom = 24.dp)) }
                }
                wide("ranges") {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Range.entries.forEach {
                            Pill(it.label, { range = it }, style = if (range == it) ButtonStyle.PRIMARY else ButtonStyle.GHOST)
                        }
                    }
                }
                topStats(stats, library)
            }
        }
    }
}

private inline fun <T> fetch(load: () -> T): Result<T> = try {
    Result.success(load())
} catch (error: IOException) {
    Result.failure(error)
} catch (error: ApiException) {
    Result.failure(error)
}

private fun LazyGridScope.plays(history: HistoryPage, library: Library, loadMore: () -> Unit) {
    history.items.groupBy { formatDay(it.startedAt) }.forEach { (day, plays) ->
        wide("day-$day") { SectionTitle(day) }
        playRows(plays, library)
    }
    history.nextCursor?.let { cursor ->
        wide("more-$cursor") {
            LaunchedEffect(cursor) { loadMore() }
            Box(Modifier.fillMaxWidth().padding(16.dp), Alignment.Center) { Spinner() }
        }
    }
}

private fun LazyGridScope.topStats(stats: Result<Map<LikeKind, List<TopStat>>>?, library: Library) {
    if (stats == null) {
        wide { Box(Modifier.fillMaxWidth().padding(48.dp), Alignment.Center) { Spinner() } }
        return
    }
    val top = stats.getOrNull()
    if (top == null) {
        wide { EmptyState(Lucide.CloudOff, "Couldn't load stats", "Try again when the server can be reached.") }
        return
    }
    if (top.values.all(List<TopStat>::isEmpty)) {
        wide { EmptyState(Lucide.ChartBar, "No plays yet", "Listen to music to see your favorites here.") }
        return
    }
    KINDS.forEach { (kind, title) ->
        val list = top.getValue(kind)
        val most = list.maxOfOrNull(TopStat::plays) ?: return@forEach
        wide { SectionTitle(title) }
        list.forEachIndexed { index, stat ->
            val shown = describe(kind, stat, library) ?: return@forEachIndexed
            wide("$kind-${stat.id}") { StatRow(index + 1, shown, stat.plays, stat.plays.toFloat() / most) }
        }
    }
}

private class Shown(val title: String, val subtitle: String, val artworkId: String?, val route: Any)

private fun describe(kind: LikeKind, stat: TopStat, library: Library): Shown? = when (kind) {
    LikeKind.TRACK -> library.tracks[stat.id]?.let {
        Shown(it.title, library.artistNames(it), it.artworkId, AlbumRoute(it.albumId))
    }
    LikeKind.ALBUM -> library.albums[stat.id]?.let {
        Shown(it.title, library.artistName(it.artistId), it.artworkId, AlbumRoute(it.id))
    }
    LikeKind.ARTIST -> library.artists[stat.id]?.let {
        Shown(it.name, formatLongDuration(stat.playedMs), library.artistArtwork(it), ArtistRoute(it.id))
    }
}

@Composable
private fun StatRow(rank: Int, shown: Shown, plays: Int, share: Float) {
    val ui = LocalUi.current
    val palette = LocalPalette.current
    Box(Modifier.pressable(RoundedCornerShape(8.dp)) { ui.open(shown.route) }.fillMaxWidth().height(64.dp)) {
        Box(Modifier.fillMaxWidth(share).height(64.dp).background(palette.foreground.copy(alpha = 0.08f)))
        Row(
            Modifier.fillMaxWidth().height(64.dp).padding(horizontal = 12.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Text("$rank", Modifier.width(28.dp), palette.tint, style = poster(30.sp), textAlign = TextAlign.Center)
            Cover(shown.artworkId, shown.title, Modifier.size(44.dp))
            Column(Modifier.weight(1f)) {
                Line(shown.title)
                Line(shown.subtitle, muted = true)
            }
            Text(formatCount(plays, "play"), style = Small)
        }
    }
}
