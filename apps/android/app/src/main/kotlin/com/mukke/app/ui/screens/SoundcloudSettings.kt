package com.mukke.app.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.ExternalLink
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.RefreshCw
import com.mukke.app.data.ApiException
import com.mukke.app.data.SoundcloudFailure
import com.mukke.app.data.SoundcloudSync
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.Field
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Prompt
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.formatCount
import java.io.IOException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private val POLL_INTERVAL = 5.seconds

@Composable
fun SoundcloudSettings() {
    val ui = LocalUi.current
    val ingest = ui.app.ingest
    var sync by remember { mutableStateOf<SoundcloudSync?>(null) }
    val importing = (sync?.waiting ?: 0) > 0
    LaunchedEffect(importing) {
        do {
            try {
                sync = ingest.soundcloud()
            } catch (_: IOException) {
            } catch (_: ApiException) {
            }
            delay(POLL_INTERVAL)
        } while (importing)
    }
    val current = sync ?: return
    val change = { action: suspend () -> Unit ->
        ui.app.attempt {
            action()
            sync = ingest.soundcloud()
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionTitle("SoundCloud")
        if (current.profile == null) {
            ConnectSoundcloud { sync = it }
            return@Column
        }
        Line(current.profile)
        Text(current.error ?: summary(current), color = LocalPalette.current.mutedForeground, style = Small)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Pill("Sync now", { change(ingest::syncSoundcloud) }, icon = Lucide.RefreshCw, style = ButtonStyle.OUTLINE)
            Pill("Disconnect", {
                ui.prompt = Prompt.Confirm(
                    "Disconnect SoundCloud?",
                    "Songs you already have stay in your library.",
                    "Disconnect",
                ) { change(ingest::disconnectSoundcloud) }
            }, style = ButtonStyle.GHOST)
        }
        if (current.failed.isNotEmpty()) {
            Text("${formatCount(current.failed.size, "song")} couldn't be imported", Modifier.padding(top = 8.dp))
            current.failed.forEach { Failure(it) }
        }
    }
}

private fun summary(sync: SoundcloudSync): String {
    val imported = "${formatCount(sync.imported, "liked song")} imported"
    return if (sync.waiting > 0) "$imported, ${sync.waiting} to go" else "$imported. New likes arrive within the hour."
}

@Composable
private fun ConnectSoundcloud(onConnected: (SoundcloudSync) -> Unit) {
    val app = LocalUi.current.app
    val scope = rememberCoroutineScope()
    val field = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val connect = {
        val profile = field.text.toString()
        if (profile.isNotBlank() && !busy) {
            busy = true
            error = null
            scope.launch {
                try {
                    onConnected(app.ingest.connectSoundcloud(profile))
                } catch (_: IOException) {
                    error = "The server can't be reached"
                } catch (failure: ApiException) {
                    error = failure.message
                } finally {
                    busy = false
                }
            }
        }
    }
    Text(
        "Copies the songs you like on SoundCloud to your library and keeps them in sync.",
        color = LocalPalette.current.mutedForeground,
        style = Small,
    )
    Field(
        field,
        "soundcloud.com/your-name",
        label = "Your SoundCloud profile link",
        keyboard = KeyboardType.Uri,
        action = ImeAction.Done,
        onAction = { connect() },
    )
    error?.let { Text(it, color = LocalPalette.current.danger, style = Small) }
    Pill("Import likes", { connect() }, busy = busy)
}

@Composable
private fun Failure(song: SoundcloudFailure) {
    val links = LocalUriHandler.current
    Row(Modifier.fillMaxWidth()) {
        Column(Modifier.weight(1f)) {
            Line(song.title)
            Line(song.error, muted = true)
        }
        IconAction(Lucide.ExternalLink, "Open ${song.title} on SoundCloud", { links.openUri(song.url) })
    }
}
