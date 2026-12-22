package com.mukke.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.SearchX
import com.mukke.app.data.Album
import com.mukke.app.data.Artist
import com.mukke.app.data.Library
import com.mukke.app.data.SearchHit
import com.mukke.app.data.Track
import com.mukke.app.ui.AlbumRoute
import com.mukke.app.ui.AlbumShelf
import com.mukke.app.ui.ArtistRoute
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.CollectionRow
import com.mukke.app.ui.Cover
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.SearchField
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.SwipeToQueue
import com.mukke.app.ui.Toned
import com.mukke.app.ui.artworkTone
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.joinFacts
import com.mukke.app.ui.poster
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val SUGGESTIONS = 16

@Composable
fun SearchScreen() {
    val library = LocalLibrary.current
    val field = rememberTextFieldState()
    val query = field.text.trim().toString()
    val hits by produceState(emptyList<SearchHit>(), library, query) {
        value = withContext(Dispatchers.Default) { library.search(query) }
    }
    val suggestions = remember(library) { library.albums.values.shuffled().take(SUGGESTIONS) }
    val rest = hits.drop(1)
    val tracks = rest.filterIsInstance<SearchHit.OfTrack>().map(SearchHit.OfTrack::track)
    val albums = rest.filterIsInstance<SearchHit.OfAlbum>().map(SearchHit.OfAlbum::album)
    val artists = rest.filterIsInstance<SearchHit.OfArtist>().map(SearchHit.OfArtist::artist)

    Page("Search", root = true) {
        wide("header") {
            Column(Modifier.padding(bottom = 8.dp)) {
                PageHeader("Search", root = true)
                SearchField(field, "Tracks, albums, artists")
            }
        }
        when {
            query.isEmpty() -> if (suggestions.isNotEmpty()) wide { AlbumShelf("Not sure? Try one of these", suggestions) }
            hits.isEmpty() -> wide {
                EmptyState(Lucide.SearchX, "No results", "Nothing in the library matches “$query”.")
            }
            else -> {
                wide { TopResult(hits.first(), library) }
                if (tracks.isNotEmpty()) {
                    wide { SectionTitle("Tracks") }
                    trackRows(tracks, "Search: $query")
                }
                if (albums.isNotEmpty()) wide { SectionTitle("Albums") }
                items(albums, Album::id, { GridItemSpan(maxLineSpan) }) { AlbumHit(it, library) }
                if (artists.isNotEmpty()) wide { SectionTitle("Artists") }
                items(artists, Artist::id, { GridItemSpan(maxLineSpan) }) { ArtistHit(it, library) }
            }
        }
    }
}

@Composable
private fun AlbumHit(album: Album, library: Library) {
    val ui = LocalUi.current
    CollectionRow(
        album.title,
        joinFacts(library.artistName(album.artistId), album.year),
        { library.tracksOfAlbum(album.id) },
        { ui.open(AlbumRoute(album.id, it)) },
    ) { Cover(album.artworkId, album.title, it) }
}

@Composable
private fun ArtistHit(artist: Artist, library: Library) {
    val ui = LocalUi.current
    CollectionRow(
        artist.name,
        formatCount(library.tracksOfArtist(artist.id).size, "track"),
        { library.tracksOfArtist(artist.id) },
        { ui.open(ArtistRoute(artist.id, it)) },
    ) { Cover(library.artistArtwork(artist), artist.name, it, CircleShape) }
}

private class TopHit(
    val title: String,
    val subtitle: String,
    val artworkId: String?,
    val route: Any,
    val tracks: List<Track>,
)

private fun describe(hit: SearchHit, library: Library) = when (hit) {
    is SearchHit.OfTrack -> TopHit(
        hit.track.title,
        "Track by ${library.artistNames(hit.track)}",
        hit.track.artworkId,
        AlbumRoute(hit.track.albumId),
        listOf(hit.track),
    )
    is SearchHit.OfAlbum -> TopHit(
        hit.album.title,
        "Album by ${library.artistName(hit.album.artistId)}",
        hit.album.artworkId,
        AlbumRoute(hit.album.id),
        library.tracksOfAlbum(hit.album.id),
    )
    is SearchHit.OfArtist -> TopHit(
        hit.artist.name,
        "Artist",
        library.artistArtwork(hit.artist),
        ArtistRoute(hit.artist.id),
        library.tracksOfArtist(hit.artist.id),
    )
}

@Composable
private fun TopResult(hit: SearchHit, library: Library) {
    val ui = LocalUi.current
    val top = remember(hit, library) { describe(hit, library) }
    Toned(artworkTone(top.artworkId, top.title).tone, inked = true) {
        val palette = LocalPalette.current
        SwipeToQueue({ top.tracks }, Modifier.padding(top = 20.dp)) {
            Row(
                Modifier.clip(RoundedCornerShape(16.dp)).background(palette.poster)
                    .clickable { ui.open(top.route) }.padding(12.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                val shape = if (hit is SearchHit.OfArtist) CircleShape else RoundedCornerShape(8.dp)
                Cover(top.artworkId, top.title, Modifier.size(96.dp), shape)
                Column(Modifier.weight(1f)) {
                    Text(top.title, style = poster(36.sp), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Line(top.subtitle, muted = true)
                }
                IconAction(
                    Lucide.Play,
                    "Play ${top.title}",
                    { ui.app.playback.play(top.tracks, top.title) },
                    size = 56.dp,
                    iconSize = 24.dp,
                    style = ButtonStyle.PRIMARY,
                )
            }
        }
    }
}
