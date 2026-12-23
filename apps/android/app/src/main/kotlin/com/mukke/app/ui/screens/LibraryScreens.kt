package com.mukke.app.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.ChevronRight
import com.composables.icons.lucide.CirclePlus
import com.composables.icons.lucide.Compass
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.History
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.MicVocal
import com.composables.icons.lucide.Music2
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.Plus
import com.composables.icons.lucide.SearchX
import com.composables.icons.lucide.Shuffle
import com.composables.icons.lucide.UserRound
import com.mukke.app.data.Album
import com.mukke.app.data.AlbumSort
import com.mukke.app.data.Artist
import com.mukke.app.data.ArtistSort
import com.mukke.app.data.Pin
import com.mukke.app.data.PinKind
import com.mukke.app.data.Playlist
import com.mukke.app.data.TrackSort
import com.mukke.app.data.foldText
import com.mukke.app.ui.AddMusicRoute
import com.mukke.app.ui.AlbumCard
import com.mukke.app.ui.AlbumsRoute
import com.mukke.app.ui.ArtistCard
import com.mukke.app.ui.ArtistsRoute
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.DiscoverRoute
import com.mukke.app.ui.DownloadButton
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.HistoryRoute
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.LikedRoute
import com.mukke.app.ui.LocalGuest
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalSimilarity
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Picker
import com.mukke.app.ui.Pill
import com.mukke.app.ui.PlaylistCard
import com.mukke.app.ui.PlaylistsRoute
import com.mukke.app.ui.SearchField
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.Strong
import com.mukke.app.ui.SwipeToQueue
import com.mukke.app.ui.TracksRoute
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide

private val ArtistColumns = GridCells.Adaptive(108.dp)

@Composable
fun LibraryScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val guest = LocalGuest.current
    val similarity = LocalSimilarity.current
    Page("Library", root = true) {
        wide { PageHeader("Library", root = true) }
        wide { LibraryLink(Lucide.Disc3, "Albums", library.albums.size, AlbumsRoute) }
        wide { LibraryLink(Lucide.MicVocal, "Artists", library.artists.size, ArtistsRoute) }
        wide { LibraryLink(Lucide.Music2, "Tracks", library.tracks.size, TracksRoute) }
        if (guest) return@Page
        if (similarity) wide { LibraryLink(Lucide.Compass, "Discover", null, DiscoverRoute) }
        wide { LibraryLink(Lucide.ListMusic, "Playlists", library.playlists.size, PlaylistsRoute) }
        wide { LibraryLink(Lucide.Heart, "Liked", library.likedTracks().size, LikedRoute) }
        wide { LibraryLink(Lucide.History, "History", null, HistoryRoute) }
        wide { LibraryLink(Lucide.CirclePlus, "Add music", null, AddMusicRoute) }
        wide {
            SectionTitle("Your playlists") {
                IconAction(Lucide.Plus, "New playlist", { ui.newPlaylist() }, style = ButtonStyle.OUTLINE)
            }
        }
        items(library.playlists, Playlist::id) { playlist ->
            SwipeToQueue({ library.tracksOfPlaylist(playlist.id) }, Modifier.animateItem()) { PlaylistCard(playlist) }
        }
    }
}

@Composable
private fun LibraryLink(icon: ImageVector, label: String, count: Int?, route: Any) {
    val ui = LocalUi.current
    val palette = LocalPalette.current
    Row(
        Modifier.clip(RoundedCornerShape(8.dp)).clickable { ui.open(route) }.fillMaxWidth().height(56.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Icon(icon, null, Modifier.size(24.dp), palette.tint)
        Text(label, Modifier.weight(1f), style = Strong.copy(fontSize = 18.sp))
        count?.let { Text("$it", color = palette.mutedForeground, style = Small) }
        Icon(Lucide.ChevronRight, null, Modifier.size(20.dp), palette.mutedForeground)
    }
}

@Composable
private fun <T> FilteredHeader(
    title: String,
    meta: String,
    filter: TextFieldState,
    sort: T,
    sorts: List<T>,
    label: (T) -> String,
    onSort: (T) -> Unit,
) = PageHeader(title, meta = meta) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        SearchField(filter, "Filter", Modifier.weight(1f))
        Picker(sort, sorts, label, onPick = onSort)
    }
}

private fun LazyGridScope.noMatches(filter: String) =
    wide { EmptyState(Lucide.SearchX, "No matches", "Nothing matches “$filter”.") }

@Composable
fun AlbumsScreen() {
    val library = LocalLibrary.current
    val field = rememberTextFieldState()
    val filter = field.text.trim().toString()
    var sort by rememberSaveable { mutableStateOf(AlbumSort.TITLE) }
    val sorted = remember(library, sort) { library.albumsBy(sort) }
    val albums = remember(sorted, filter) {
        val needle = foldText(filter)
        sorted.filter { needle in foldText("${it.title} ${library.artistName(it.artistId)}") }
    }
    Page("Albums") {
        wide("header") {
            FilteredHeader(
                "Albums", formatCount(albums.size, "album"), field,
                sort, AlbumSort.entries, AlbumSort::label,
            ) { sort = it }
        }
        if (albums.isEmpty() && filter.isNotEmpty()) noMatches(filter)
        items(albums, Album::id) { album ->
            SwipeToQueue({ library.tracksOfAlbum(album.id) }, Modifier.animateItem()) { AlbumCard(album) }
        }
    }
}

@Composable
fun ArtistsScreen() {
    val library = LocalLibrary.current
    val field = rememberTextFieldState()
    val filter = field.text.trim().toString()
    var sort by rememberSaveable { mutableStateOf(ArtistSort.NAME) }
    val sorted = remember(library, sort) { library.artistsBy(sort) }
    val artists = remember(sorted, filter) {
        val needle = foldText(filter)
        sorted.filter { needle in foldText(it.name) }
    }
    Page("Artists", ArtistColumns) {
        wide("header") {
            FilteredHeader(
                "Artists", formatCount(artists.size, "artist"), field,
                sort, ArtistSort.entries, ArtistSort::label,
            ) { sort = it }
        }
        if (artists.isEmpty() && filter.isNotEmpty()) noMatches(filter)
        items(artists, Artist::id) { artist ->
            SwipeToQueue({ library.tracksOfArtist(artist.id) }, Modifier.animateItem()) { ArtistCard(artist) }
        }
    }
}

@Composable
fun TracksScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    var sort by rememberSaveable { mutableStateOf(TrackSort.TITLE) }
    val tracks = remember(library, sort) { library.tracksBy(sort) }
    Page("Tracks") {
        wide {
            PageHeader("Tracks", meta = formatCount(tracks.size, "track")) {
                Pill("Shuffle all", { ui.app.playback.play(tracks, "All tracks", shuffle = true) }, icon = Lucide.Shuffle)
                Picker(sort, TrackSort.entries, TrackSort::label) { sort = it }
            }
        }
        trackRows(tracks, "All tracks")
    }
}

@Composable
fun PlaylistsScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    Page("Playlists") {
        wide {
            PageHeader("Playlists", meta = formatCount(library.playlists.size, "playlist")) {
                Pill("New playlist", { ui.newPlaylist() }, icon = Lucide.Plus)
            }
        }
        if (library.playlists.isEmpty()) {
            wide { EmptyState(Lucide.ListMusic, "No playlists yet", "Create a playlist and start adding tracks.") }
        }
        items(library.playlists, Playlist::id) { playlist ->
            SwipeToQueue({ library.tracksOfPlaylist(playlist.id) }, Modifier.animateItem()) { PlaylistCard(playlist) }
        }
    }
}

private enum class LikedTab(val label: String) { TRACKS("Tracks"), ALBUMS("Albums"), ARTISTS("Artists") }

@Composable
fun LikedScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    var tab by rememberSaveable { mutableStateOf(LikedTab.TRACKS) }
    val tracks = remember(library) { library.likedTracks() }
    val albums = remember(library) { library.likedAlbums() }
    val artists = remember(library) { library.likedArtists() }
    Page("Liked", if (tab == LikedTab.ARTISTS) ArtistColumns else GridCells.Adaptive(160.dp)) {
        wide {
            PageHeader("Liked") {
                LikedTab.entries.forEach {
                    Pill(it.label, { tab = it }, style = if (tab == it) ButtonStyle.PRIMARY else ButtonStyle.OUTLINE)
                }
            }
        }
        when (tab) {
            LikedTab.TRACKS -> if (tracks.isEmpty()) {
                wide { EmptyState(Lucide.Heart, "No liked tracks", "Tracks you like appear here.") }
            } else {
                wide {
                    Row(
                        Modifier.padding(bottom = 12.dp),
                        Arrangement.spacedBy(8.dp),
                        Alignment.CenterVertically,
                    ) {
                        Pill("Play", { ui.app.playback.play(tracks, "Liked") }, icon = Lucide.Play, large = true)
                        Pill(
                            "Shuffle",
                            { ui.app.playback.play(tracks, "Liked", shuffle = true) },
                            icon = Lucide.Shuffle,
                            style = ButtonStyle.OUTLINE,
                            large = true,
                        )
                        DownloadButton(Pin(PinKind.LIKED, ""), tracks)
                    }
                }
                trackRows(tracks, "Liked")
            }
            LikedTab.ALBUMS -> if (albums.isEmpty()) {
                wide { EmptyState(Lucide.Disc3, "No liked albums", "Albums you like appear here.") }
            } else {
                items(albums, Album::id) { album ->
            SwipeToQueue({ library.tracksOfAlbum(album.id) }, Modifier.animateItem()) { AlbumCard(album) }
        }
            }
            LikedTab.ARTISTS -> if (artists.isEmpty()) {
                wide { EmptyState(Lucide.UserRound, "No liked artists", "Artists you like appear here.") }
            } else {
                items(artists, Artist::id) { artist ->
            SwipeToQueue({ library.tracksOfArtist(artist.id) }, Modifier.animateItem()) { ArtistCard(artist) }
        }
            }
        }
    }
}

@Composable
fun HistoryScreen() {
    val library = LocalLibrary.current
    val history by LocalUi.current.app.history.flow.collectAsStateWithLifecycle()
    val tracks = remember(library, history) { history.mapNotNull(library.tracks::get) }
    Page("History") {
        wide { PageHeader("History") }
        if (tracks.isEmpty()) {
            wide { EmptyState(Lucide.History, "No listening history yet", "Tracks you play appear here.") }
        }
        trackRows(tracks, "History")
    }
}
