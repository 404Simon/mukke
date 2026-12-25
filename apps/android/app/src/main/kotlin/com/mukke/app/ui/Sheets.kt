package com.mukke.app.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.ArrowDown
import com.composables.icons.lucide.ArrowLeft
import com.composables.icons.lucide.ArrowUp
import com.composables.icons.lucide.AudioLines
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.CircleX
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.ListEnd
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.ListPlus
import com.composables.icons.lucide.ListStart
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.Plus
import com.composables.icons.lucide.Radio
import com.composables.icons.lucide.Trash2
import com.composables.icons.lucide.UserRound
import com.mukke.app.data.PinKind
import com.mukke.app.data.PlaylistEntry

@Composable
fun MenuHost() {
    val ui = LocalUi.current
    BottomSheet(ui.menu, { ui.menu = null }) { menu ->
        var choosingPlaylist by remember(menu) { mutableStateOf(false) }
        AnimatedContent(choosingPlaylist, transitionSpec = { swap() }, label = "menu") { choosing ->
            Column(Modifier.verticalScroll(rememberScrollState()).navigationBarsPadding().padding(bottom = 8.dp)) {
                if (choosing) PlaylistChoice(menu) { choosingPlaylist = false }
                else TrackActions(menu) { choosingPlaylist = true }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun <T : Any> BottomSheet(value: T?, dismiss: () -> Unit, content: @Composable (T) -> Unit) {
    var shown by remember { mutableStateOf(value) }
    if (value != null) shown = value
    val current = shown ?: return
    val state = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))
    LaunchedEffect(value == null) {
        if (value != null) return@LaunchedEffect
        state.hide()
        shown = null
    }
    ModalBottomSheet(dismiss, sheetState = state) { content(current) }
}

@Composable
private fun TrackActions(menu: TrackMenu, choosePlaylist: () -> Unit) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val guest = LocalGuest.current
    val togglePin = rememberPinToggle()
    val playback = ui.app.playback
    Row(
        Modifier.padding(horizontal = 24.dp).padding(bottom = 12.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Cover(menu.artworkId, menu.title, Modifier.size(50.dp))
        Column {
            Line(menu.title)
            Line(menu.subtitle, muted = true)
        }
    }
    HorizontalDivider()
    Action(Lucide.Play, "Play", onClick = menu.play)
    Action(Lucide.ListStart, "Play next") { playback.enqueue(menu.tracks, next = true) }
    Action(Lucide.ListEnd, "Add to queue") { playback.enqueue(menu.tracks, next = false) }
    val track = menu.tracks.singleOrNull().takeIf { menu.pin?.kind == PinKind.TRACK }
    if (LocalSimilarity.current) {
        Action(Lucide.Radio, "Start radio") { ui.startRadio(menu.tracks, menu.title) }
        track?.let { Action(Lucide.AudioLines, "Find similar songs") { ui.open(SimilarRoute(it.id)) } }
    }
    if (!guest) {
        Action(Lucide.ListPlus, "Add to playlist", closes = false, onClick = choosePlaylist)
        menu.like?.let { (kind, id) ->
            val liked = library.isLiked(kind, id)
            Action(Lucide.Heart, if (liked) "Unlike" else "Like") { ui.setLiked(kind, id, !liked) }
        }
    }
    menu.pin?.let { pin ->
        when {
            pin in LocalDownloads.current.pins -> Action(Lucide.CircleX, "Remove download") { togglePin(pin) }
            !menu.tracks.all(LocalDownloads.current::isReady) ->
                Action(Lucide.CircleArrowDown, "Download") { togglePin(pin) }
        }
    }
    menu.entry?.let { PlaylistActions(it) }
    if (track == null) return
    HorizontalDivider()
    Action(Lucide.Disc3, "Go to album") { ui.open(AlbumRoute(track.albumId)) }
    track.artistIds.mapNotNull(library.artists::get).forEach { artist ->
        Action(Lucide.UserRound, "Go to ${artist.name}") { ui.open(ArtistRoute(artist.id)) }
    }
}

@Composable
private fun PlaylistActions(entry: PlaylistEntry) {
    val app = LocalUi.current.app
    val items = LocalLibrary.current.entriesOf(entry.item.playlistId).map(PlaylistEntry::item)
    val index = items.indexOf(entry.item)
    if (index > 0) {
        Action(Lucide.ArrowUp, "Move up") {
            app.attempt { app.repository.movePlaylistItem(entry.item, items.getOrNull(index - 2)) }
        }
    }
    if (index < items.lastIndex) {
        Action(Lucide.ArrowDown, "Move down") {
            app.attempt { app.repository.movePlaylistItem(entry.item, items[index + 1]) }
        }
    }
    Action(Lucide.Trash2, "Remove from playlist") { app.attempt { app.repository.removeFromPlaylist(entry.item) } }
}

@Composable
private fun PlaylistChoice(menu: TrackMenu, back: () -> Unit) {
    val ui = LocalUi.current
    Action(Lucide.ArrowLeft, "Add to playlist", closes = false, onClick = back)
    HorizontalDivider()
    Action(Lucide.Plus, "New playlist") { ui.newPlaylist(menu.tracks) }
    LocalLibrary.current.playlists.forEach { playlist ->
        Action(Lucide.ListMusic, playlist.name) { ui.addToPlaylist(playlist.id, playlist.name, menu.tracks) }
    }
}

@Composable
private fun Action(icon: ImageVector, label: String, closes: Boolean = true, onClick: () -> Unit) {
    val ui = LocalUi.current
    Row(
        Modifier.fillMaxWidth().clickable {
            if (closes) ui.menu = null
            onClick()
        }.height(50.dp).padding(horizontal = 24.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Icon(icon, null, Modifier.size(20.dp))
        Text(label, maxLines = 1)
    }
}

@Composable
fun PromptHost() {
    val ui = LocalUi.current
    val close = { ui.prompt = null }
    when (val prompt = ui.prompt) {
        null -> return
        is Prompt.Confirm -> AlertDialog(
            close,
            title = { Text(prompt.title, style = poster(32.sp)) },
            text = { Text(prompt.message) },
            confirmButton = {
                Pill(prompt.action, {
                    close()
                    prompt.confirm()
                })
            },
            dismissButton = { Pill("Cancel", close, style = ButtonStyle.GHOST) },
        )
        is Prompt.Name -> {
            val field = remember(prompt) { TextFieldState(prompt.initial) }
            val name = field.text.trim().toString()
            val submit = {
                if (name.isNotEmpty()) {
                    close()
                    prompt.submit(name)
                }
            }
            AlertDialog(
                close,
                title = { Text(prompt.title, style = poster(32.sp)) },
                text = {
                    Field(
                        field,
                        "Name",
                        capitalization = KeyboardCapitalization.Sentences,
                        action = ImeAction.Done,
                        onAction = submit,
                    )
                },
                confirmButton = { Pill("Save", submit, enabled = name.isNotEmpty()) },
                dismissButton = { Pill("Cancel", close, style = ButtonStyle.GHOST) },
            )
        }
    }
}
