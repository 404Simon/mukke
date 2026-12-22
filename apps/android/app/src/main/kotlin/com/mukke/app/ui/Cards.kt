package com.mukke.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.mukke.app.data.Album
import com.mukke.app.data.Artist
import com.mukke.app.data.Playlist
import com.mukke.app.data.Track

private val ShelfCardWidth = 152.dp

@Composable
private fun Card(
    title: String,
    subtitle: String,
    onClick: (String) -> Unit,
    modifier: Modifier = Modifier,
    centered: Boolean = false,
    cover: @Composable (Modifier) -> Unit,
) {
    val hero = rememberHero()
    Column(modifier.pressable(RoundedCornerShape(8.dp)) { onClick(hero) }.padding(bottom = 16.dp)) {
        cover(Modifier.fillMaxWidth().aspectRatio(1f).hero(hero))
        Line(title, Modifier.fillMaxWidth().padding(top = 10.dp), center = centered)
        Line(subtitle, Modifier.fillMaxWidth(), muted = true, center = centered)
    }
}

@Composable
fun AlbumCard(album: Album, modifier: Modifier = Modifier) {
    val ui = LocalUi.current
    val subtitle = joinFacts(LocalLibrary.current.artistName(album.artistId), album.year)
    PreloadTone(album.artworkId)
    Card(album.title, subtitle, { hero -> ui.open(AlbumRoute(album.id, hero)) }, modifier) { Cover(album.artworkId, album.title, it) }
}

@Composable
fun ArtistCard(artist: Artist, modifier: Modifier = Modifier) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val subtitle = formatCount(library.tracksOfArtist(artist.id).size, "track")
    Card(artist.name, subtitle, { hero -> ui.open(ArtistRoute(artist.id, hero)) }, modifier, centered = true) {
        Cover(library.artistArtwork(artist), artist.name, it, CircleShape)
    }
}

@Composable
fun PlaylistCard(playlist: Playlist, modifier: Modifier = Modifier) {
    val ui = LocalUi.current
    val tracks = LocalLibrary.current.tracksOfPlaylist(playlist.id)
    Card(playlist.name, summary(tracks), { hero -> ui.open(PlaylistRoute(playlist.id, hero)) }, modifier) {
        MosaicCover(artworks(tracks), playlist.name, it)
    }
}

fun summary(tracks: List<Track>) =
    joinFacts(formatCount(tracks.size, "track"), formatLongDuration(tracks.sumOf(Track::durationMs)))

fun artworks(tracks: List<Track>) = tracks.asSequence().mapNotNull(Track::artworkId).distinct().take(4).toList()

@Composable
fun AlbumShelf(title: String, albums: List<Album>, action: @Composable () -> Unit = {}) {
    Column {
        SectionTitle(title, action)
        Shelf { items(albums, Album::id) { AlbumCard(it, Modifier.width(ShelfCardWidth)) } }
    }
}

@Composable
fun ArtistShelf(title: String, artists: List<Artist>) {
    Column {
        SectionTitle(title)
        Shelf { items(artists, Artist::id) { ArtistCard(it, Modifier.width(ShelfCardWidth)) } }
    }
}

@Composable
fun CollectionRow(
    title: String,
    subtitle: String,
    tracks: () -> List<Track>,
    open: (String) -> Unit,
    cover: @Composable (Modifier) -> Unit,
) {
    val hero = rememberHero()
    SwipeToQueue(tracks, Modifier.bleed(8.dp)) {
        Row(
            Modifier.pressable(RoundedCornerShape(8.dp)) { open(hero) }.fillMaxWidth().height(72.dp)
                .padding(horizontal = 8.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            cover(Modifier.size(56.dp).hero(hero))
            Column(Modifier.weight(1f)) {
                Line(title)
                Line(subtitle, muted = true)
            }
        }
    }
}
