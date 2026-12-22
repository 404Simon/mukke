package com.mukke.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.RefreshCw
import com.composables.icons.lucide.Shuffle
import com.mukke.app.data.Album
import com.mukke.app.data.AlbumSort
import com.mukke.app.ui.AlbumRoute
import com.mukke.app.ui.AlbumShelf
import com.mukke.app.ui.Cover
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Pill
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Toned
import com.mukke.app.ui.artworkTone
import com.mukke.app.ui.hero
import com.mukke.app.ui.poster
import com.mukke.app.ui.pressable
import com.mukke.app.ui.rememberHero
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide
import kotlin.random.Random

private const val SHELF_SIZE = 16
private const val TILE_COUNT = 8
private const val RECENT_TRACKS = 9

@Composable
fun HomeScreen() {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val history by ui.app.history.flow.collectAsStateWithLifecycle()
    var seed by rememberSaveable { mutableIntStateOf(Random.nextInt()) }
    val recent = remember(library, history) { history.mapNotNull(library.tracks::get) }
    val tiles = remember(library, recent) {
        recent.map { it.albumId }.distinct().take(TILE_COUNT).mapNotNull(library.albums::get)
    }
    val added = remember(library) { library.albumsBy(AlbumSort.ADDED) }
    val liked = remember(library) { library.likedAlbums() }
    val picks = remember(added, seed) { added.shuffled(Random(seed)).take(SHELF_SIZE) }

    Page("Home", root = true) {
        wide {
            PageHeader("Home", root = true) {
                if (!library.isEmpty) {
                    Pill(
                        "Shuffle everything",
                        { ui.app.playback.play(library.tracks.values.toList(), "All tracks", shuffle = true) },
                        icon = Lucide.Shuffle,
                    )
                }
            }
        }
        if (library.isEmpty) {
            wide {
                EmptyState(
                    Lucide.Disc3,
                    "Your library is empty",
                    "Music added to the server appears here. Pull down to refresh.",
                )
            }
            return@Page
        }
        wide { AlbumTiles(tiles) }
        wide { AlbumShelf("Recently added", added.take(SHELF_SIZE)) }
        if (recent.isNotEmpty()) {
            wide { SectionTitle("Recently played") }
            trackRows(recent.take(RECENT_TRACKS), "Recently played")
        }
        if (liked.isNotEmpty()) wide { AlbumShelf("Liked albums", liked) }
        wide {
            AlbumShelf("Pulled from the shelf", picks) {
                IconAction(Lucide.RefreshCw, "Refresh random albums", { seed += 1 })
            }
        }
    }
}

@Composable
private fun AlbumTiles(albums: List<Album>) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        albums.chunked(2).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pair.forEach { AlbumTile(it, Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun AlbumTile(album: Album, modifier: Modifier) {
    val ui = LocalUi.current
    val hero = rememberHero()
    Toned(artworkTone(album.artworkId, album.title).tone) {
        Row(
            modifier.pressable(RoundedCornerShape(12.dp)) { ui.open(AlbumRoute(album.id, hero)) }
                .height(64.dp).background(LocalPalette.current.poster),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Cover(
                album.artworkId,
                album.title,
                Modifier.fillMaxHeight().aspectRatio(1f).hero(hero),
                RoundedCornerShape(0.dp),
            )
            Text(
                album.title,
                Modifier.padding(end = 12.dp),
                style = poster(20.sp),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
