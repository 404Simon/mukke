package com.mukke.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.AudioLines
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.ApiException
import com.mukke.app.data.Track
import java.io.IOException

@Composable
fun rememberSimilar(track: Track): State<List<Track>?> {
    val similar = LocalUi.current.app.similar
    return produceState(null, track.id) {
        value = null
        value = try {
            similar.closest(track)
        } catch (_: IOException) {
            emptyList()
        } catch (_: ApiException) {
            emptyList()
        }
    }
}

@Composable
fun SimilarList(track: Track) {
    val ui = LocalUi.current
    val library = LocalLibrary.current
    val similar by rememberSimilar(track)
    val found = similar ?: return Spinner()
    if (found.isEmpty()) {
        return EmptyState(Lucide.AudioLines, "Nothing close enough", "Songs that really sound like this one appear here.")
    }
    LazyColumn(Modifier.fillMaxSize()) {
        itemsIndexed(found, { _, song -> song.id }) { index, song ->
            SwipeToQueue({ listOf(song) }) {
                Row(
                    Modifier.fillMaxWidth()
                        .clickable { ui.app.playback.play(found, "Similar to ${track.title}", start = index) }
                        .height(60.dp),
                    Arrangement.spacedBy(12.dp),
                    Alignment.CenterVertically,
                ) {
                    Cover(song.artworkId, song.title, Modifier.size(44.dp))
                    Column {
                        Line(song.title)
                        Line(library.artistNames(song), muted = true)
                    }
                }
            }
        }
    }
}
