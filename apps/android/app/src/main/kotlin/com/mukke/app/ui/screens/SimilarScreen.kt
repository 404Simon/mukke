package com.mukke.app.ui.screens

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.AudioLines
import com.composables.icons.lucide.Lucide
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.LocalGuest
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Spinner
import com.mukke.app.ui.rememberSimilar
import com.mukke.app.ui.trackRows
import com.mukke.app.ui.wide

@Composable
fun SimilarScreen(id: String) {
    val library = LocalLibrary.current
    val track = library.tracks[id] ?: return Missing("Song")
    val similar by rememberSimilar(track)
    val suggestions = if (LocalGuest.current) null else rememberSuggestions(id)
    val title = "Like ${track.title}"
    Page(title) {
        wide { PageHeader(title, meta = library.artistNames(track)) }
        wide { SectionTitle("In your library") }
        val found = similar
        when {
            found == null ->
                wide { Box(Modifier.fillMaxWidth().padding(vertical = 56.dp), Alignment.Center) { Spinner() } }
            found.isEmpty() -> wide {
                EmptyState(Lucide.AudioLines, "Nothing close enough", "No song in your library really sounds like this one.")
            }
            else -> trackRows(found, "Similar to ${track.title}")
        }
        if (suggestions != null) {
            wide { SectionTitle("New songs") { FindMore(suggestions) } }
            suggestionRows(suggestions, "No new song really sounds like this one.")
        }
    }
}
