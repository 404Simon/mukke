package com.mukke.app.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Ellipsis
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Pencil
import com.composables.icons.lucide.Radio
import com.composables.icons.lucide.Shuffle
import com.composables.icons.lucide.Trash2
import com.mukke.app.data.LikeKind
import com.mukke.app.data.Pin
import com.mukke.app.data.PinKind
import com.mukke.app.data.Playlist
import com.mukke.app.data.Track
import com.mukke.app.ui.AlbumShelf
import com.mukke.app.ui.ArtistRoute
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.CollectionHeader
import com.mukke.app.ui.Cover
import com.mukke.app.ui.DownloadButton
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.Field
import com.mukke.app.ui.FilledIcons
import com.mukke.app.ui.FormDialog
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.LikeButton
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalSimilarity
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.MosaicCover
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Prompt
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Strong
import com.mukke.app.ui.Toned
import com.mukke.app.ui.TrackMenu
import com.mukke.app.ui.artworkTone
import com.mukke.app.ui.artworks
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.hero
import com.mukke.app.ui.joinFacts
import com.mukke.app.ui.playlistRows
import com.mukke.app.ui.summary
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide

private const val RADIO_SEEDS = 50
private val SHORT_RELEASES = setOf("single", "ep")

@Composable
private fun PlayActions(tracks: List<Track>, label: String) {
    val playback = LocalUi.current.app.playback
    val enabled = tracks.isNotEmpty()
    Pill("Play", { playback.play(tracks, label) }, icon = FilledIcons.Play, large = true, enabled = enabled)
    IconAction(
        Lucide.Shuffle,
        "Shuffle",
        { playback.play(tracks, label, shuffle = true) },
        size = 52.dp,
        style = ButtonStyle.OUTLINE,
        enabled = enabled,
    )
}

@Composable
internal fun Missing(title: String) = Page(title) {
    wide { PageHeader(title) }
    wide { EmptyState(Lucide.Disc3, "$title not found", "It may have been removed from the library.") }
}

@Composable
fun AlbumScreen(id: String, hero: String?) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val album = library.albums[id] ?: return Missing("Album")
    val tracks = library.tracksOfAlbum(id)
    val artist = library.artistName(album.artistId)
    val pin = Pin(PinKind.ALBUM, id)
    Toned(artworkTone(album.artworkId, album.title).tone, inked = true) {
        val palette = LocalPalette.current
        Page(album.title) {
            wide {
                CollectionHeader(
                    album.title,
                    meta = {
                        Text(
                            artist,
                            Modifier.clickable { ui.open(ArtistRoute(album.artistId)) },
                            style = Strong,
                        )
                        Text(joinFacts(album.year, summary(tracks)), color = palette.foreground.copy(alpha = 0.8f))
                    },
                    cover = { Cover(album.artworkId, album.title, it.hero(hero)) },
                ) {
                    PlayActions(tracks, album.title)
                    LikeButton(LikeKind.ALBUM, id)
                    DownloadButton(pin, tracks)
                    IconAction(Lucide.Ellipsis, "Album actions", {
                        ui.menu = TrackMenu(
                            album.title, artist, album.artworkId, tracks, LikeKind.ALBUM to id, pin,
                        ) { ui.app.playback.play(tracks, album.title) }
                    })
                }
            }
            trackRows(tracks, album.title, numbered = true)
        }
    }
}

@Composable
fun ArtistScreen(id: String, hero: String?) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val artist = library.artists[id] ?: return Missing("Artist")
    val tracks = library.tracksOfArtist(id)
    val albums = library.albumsOfArtist(id)
    val (singles, full) = remember(albums) { albums.partition { it.releaseType in SHORT_RELEASES } }
    val appearsOn = remember(library, id) { library.appearsOn(id) }
    val artworkId = library.artistArtwork(artist)
    Toned(artworkTone(artworkId, artist.name).tone, inked = true) {
        val palette = LocalPalette.current
        Page(artist.name) {
            wide {
                CollectionHeader(
                    artist.name,
                    meta = {
                        val albumCount = albums.size.takeIf { it > 0 }?.let { formatCount(it, "album") }
                        Text(
                            joinFacts(albumCount, formatCount(tracks.size, "track")),
                            color = palette.foreground.copy(alpha = 0.8f),
                        )
                    },
                    cover = { Cover(artworkId, artist.name, it.hero(hero), CircleShape) },
                ) {
                    PlayActions(tracks, artist.name)
                    LikeButton(LikeKind.ARTIST, id)
                    if (LocalSimilarity.current && tracks.isNotEmpty()) {
                        IconAction(Lucide.Radio, "Start radio", { ui.startRadio(tracks.takeLast(RADIO_SEEDS), artist.name) })
                    }
                }
            }
            if (full.isNotEmpty()) wide { AlbumShelf("Albums", full) }
            if (singles.isNotEmpty()) wide { AlbumShelf("Singles and EPs", singles) }
            if (appearsOn.isNotEmpty()) wide { AlbumShelf("Appears on", appearsOn) }
            if (tracks.isNotEmpty()) wide { SectionTitle("Tracks") }
            trackRows(tracks, artist.name)
        }
    }
}

@Composable
private fun EditPlaylist(playlist: Playlist, close: () -> Unit) {
    val app = LocalUi.current.app
    val name = rememberTextFieldState(playlist.name)
    val description = rememberTextFieldState(playlist.description)
    val title = name.text.trim().toString()
    FormDialog(
        "Edit playlist",
        "Changes appear on every device.",
        "Save",
        title.isNotEmpty(),
        close,
        submit = {
            app.repository.editPlaylist(playlist.id, title, description.text.trim().toString())
            close()
        },
    ) { done ->
        Field(name, "Name", capitalization = KeyboardCapitalization.Sentences)
        Field(
            description,
            "Description",
            capitalization = KeyboardCapitalization.Sentences,
            action = ImeAction.Done,
            onAction = done,
        )
    }
}

@Composable
fun PlaylistScreen(id: String, hero: String?) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val playlist = library.playlist(id) ?: return Missing("Playlist")
    val entries = library.entriesOf(id)
    val tracks = library.tracksOfPlaylist(id)
    val artworkIds = remember(library, id) { artworks(tracks) }
    var editing by remember { mutableStateOf(false) }
    if (editing) EditPlaylist(playlist) { editing = false }
    Toned(artworkTone(artworkIds.firstOrNull(), playlist.name).tone, inked = true) {
        val palette = LocalPalette.current
        Page(playlist.name) {
            wide {
                CollectionHeader(
                    playlist.name,
                    meta = {
                        if (playlist.description.isNotBlank()) Text(playlist.description)
                        Text(summary(tracks), color = palette.foreground.copy(alpha = 0.8f))
                    },
                    cover = { MosaicCover(artworkIds, playlist.name, it.hero(hero)) },
                ) {
                    PlayActions(tracks, playlist.name)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (tracks.isNotEmpty()) DownloadButton(Pin(PinKind.PLAYLIST, id), tracks)
                        IconAction(Lucide.Pencil, "Edit playlist", { editing = true })
                        IconAction(Lucide.Trash2, "Delete playlist", {
                            ui.prompt = Prompt.Confirm(
                                "Delete playlist?",
                                "“${playlist.name}” will be gone on every device.",
                                "Delete",
                            ) {
                                ui.nav.popBackStack()
                                ui.app.attempt { ui.app.repository.deletePlaylist(id) }
                            }
                        })
                    }
                }
            }
            if (entries.isEmpty()) {
                wide { EmptyState(Lucide.ListMusic, "This playlist is empty", "Add tracks from their menu.") }
            }
            playlistRows(entries, playlist.name)
        }
    }
}
