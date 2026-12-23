package com.mukke.app.ui

import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.navigation.NavHostController
import com.mukke.app.MukkeApp
import com.mukke.app.data.DownloadState
import com.mukke.app.data.Library
import com.mukke.app.data.LikeKind
import com.mukke.app.data.Pin
import com.mukke.app.data.PlaylistEntry
import com.mukke.app.data.Track
import com.mukke.app.player.ConnectState
import com.mukke.app.player.PlaybackState
import kotlinx.coroutines.CoroutineScope

private const val RADIO_LENGTH = 40

data class TrackMenu(
    val title: String,
    val subtitle: String,
    val artworkId: String?,
    val tracks: List<Track>,
    val like: Pair<LikeKind, String>? = null,
    val pin: Pin? = null,
    val entry: PlaylistEntry? = null,
    val play: () -> Unit,
)

sealed interface Prompt {
    data class Name(val title: String, val initial: String = "", val submit: (String) -> Unit) : Prompt
    data class Confirm(val title: String, val message: String, val action: String, val confirm: () -> Unit) : Prompt
}

class Ui(val app: MukkeApp, val nav: NavHostController, scope: CoroutineScope) {
    val sheet = PlayerSheet(scope)
    var playerOpen
        get() = sheet.open
        set(value) = sheet.settle(value)
    var menu by mutableStateOf<TrackMenu?>(null)
    var prompt by mutableStateOf<Prompt?>(null)
    var choosingDevice by mutableStateOf(false)
    var panel by mutableStateOf<Panel?>(null)

    fun toggle(next: Panel) {
        panel = next.takeIf { it != panel }
    }

    fun open(route: Any) {
        menu = null
        playerOpen = false
        nav.navigate(route) { launchSingleTop = true }
    }

    fun setLiked(kind: LikeKind, id: String, liked: Boolean) =
        app.attempt { app.repository.setLiked(kind, id, liked) }

    fun startRadio(seeds: List<Track>, title: String) = app.attempt {
        val found = app.similar.radio(seeds, emptyList(), RADIO_LENGTH)
        if (found.isEmpty()) app.messages.tryEmit("Nothing in your library is close enough")
        else app.playback.play(if (seeds.size == 1) seeds + found else found, "$title radio")
    }

    fun newPlaylist(tracks: List<Track> = emptyList()) {
        prompt = Prompt.Name("New playlist") { name ->
            app.attempt {
                val playlist = app.repository.createPlaylist(name)
                if (tracks.isEmpty()) open(PlaylistRoute(playlist.id)) else addToPlaylist(playlist.id, name, tracks)
            }
        }
    }

    fun addToPlaylist(id: String, name: String, tracks: List<Track>) = app.attempt {
        app.repository.addToPlaylist(id, tracks)
        app.messages.tryEmit("Added ${formatCount(tracks.size, "track")} to $name")
    }
}

val LocalUi = staticCompositionLocalOf<Ui> { error("No Ui") }
val LocalLibrary = compositionLocalOf<Library> { error("No Library") }
val LocalDownloads = compositionLocalOf<DownloadState> { error("No DownloadState") }
val LocalPlayback = compositionLocalOf { PlaybackState() }
val LocalConnect = compositionLocalOf { ConnectState(selfId = "") }
val LocalOnline = compositionLocalOf { true }
val LocalWide = compositionLocalOf { false }
val LocalSimilarity = compositionLocalOf { false }
val LocalGuest = staticCompositionLocalOf { false }
