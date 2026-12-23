package com.mukke.app.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.composables.icons.lucide.Compass
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Plus
import com.composables.icons.lucide.RefreshCw
import com.composables.icons.lucide.X
import com.mukke.app.data.ApiException
import com.mukke.app.data.Suggestion
import com.mukke.app.data.Suggestions
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.FilledIcons
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalLibrary
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Preview
import com.mukke.app.ui.SwipeAction
import com.mukke.app.ui.Swipeable
import com.mukke.app.ui.bleed
import com.mukke.app.ui.pressable
import com.mukke.app.ui.rememberPreview
import com.mukke.app.ui.swap
import com.mukke.app.ui.wide
import java.io.IOException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

private val POLL_INTERVAL = 5.seconds

@Composable
fun DiscoverScreen() {
    val app = LocalUi.current.app
    val preview = rememberPreview()
    var suggestions by remember { mutableStateOf<Suggestions?>(null) }
    val working = suggestions?.working == true
    LaunchedEffect(working) {
        do {
            try {
                suggestions = app.discover.suggestions()
            } catch (_: IOException) {
            } catch (_: ApiException) {
            }
            delay(POLL_INTERVAL)
        } while (working || suggestions == null)
    }
    val answer = { suggestion: Suggestion, action: suspend (Suggestion) -> Unit ->
        preview.stop(suggestion)
        suggestions = suggestions?.let { it.copy(items = it.items - suggestion) }
        app.attempt { action(suggestion) }
    }
    val add = { suggestion: Suggestion ->
        answer(suggestion) {
            app.discover.add(it)
            app.messages.tryEmit("Adding ${it.title} to your library")
        }
    }
    val dismiss = { suggestion: Suggestion -> answer(suggestion, app.discover::dismiss) }
    Page("Discover") {
        wide {
            PageHeader("Discover", meta = "New songs that sound like the ones you love.") {
                Pill(
                    if (working) "Listening" else "Find more",
                    {
                        app.attempt {
                            app.discover.refresh()
                            suggestions = app.discover.suggestions()
                        }
                    },
                    icon = Lucide.RefreshCw,
                    style = ButtonStyle.OUTLINE,
                    enabled = suggestions != null,
                    busy = working,
                )
            }
        }
        val items = suggestions?.items ?: return@Page
        if (items.isEmpty()) {
            wide {
                if (working) EmptyState(Lucide.Compass, "Listening to new music", "This takes a few minutes. You can leave this page.")
                else EmptyState(Lucide.Compass, "Nothing close enough", "Like or play more songs so mukke learns what fits.")
            }
        }
        items(items, Suggestion::id, { GridItemSpan(maxLineSpan) }) {
            SuggestionRow(it, preview, Modifier.animateItem(), add = { add(it) }, dismiss = { dismiss(it) })
        }
    }
}

@Composable
private fun SuggestionRow(
    suggestion: Suggestion,
    preview: Preview,
    modifier: Modifier,
    add: () -> Unit,
    dismiss: () -> Unit,
) = Swipeable(
    right = SwipeAction(Lucide.Plus, "Add to library", dismisses = true, run = add),
    left = SwipeAction(Lucide.X, "Not interested", dismisses = true, run = dismiss),
    modifier.bleed(8.dp),
) {
    val because = LocalLibrary.current.tracks[suggestion.because]?.title
    Row(
        Modifier.fillMaxWidth().padding(8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Artwork(suggestion, preview.playing == suggestion.id) { preview.toggle(suggestion) }
        Column(Modifier.weight(1f)) {
            Line(suggestion.title)
            Line(suggestion.artists.joinToString())
            because?.let { Line("Because you like $it", muted = true) }
        }
        IconAction(Lucide.Plus, "Add ${suggestion.title} to the library", add, style = ButtonStyle.PRIMARY)
        IconAction(Lucide.X, "Not interested in ${suggestion.title}", dismiss, color = LocalPalette.current.mutedForeground)
    }
}

@Composable
private fun Artwork(suggestion: Suggestion, playing: Boolean, toggle: () -> Unit) = Box(
    Modifier.pressable(RoundedCornerShape(8.dp), onClick = toggle).size(64.dp)
        .background(LocalPalette.current.foreground.copy(alpha = 0.08f)),
    Alignment.Center,
) {
    AsyncImage(suggestion.thumbnailUrl, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.4f)))
    AnimatedContent(playing, transitionSpec = { swap() }, label = "preview") {
        Icon(
            if (it) FilledIcons.Pause else FilledIcons.Play,
            if (it) "Stop ${suggestion.title}" else "Preview ${suggestion.title}",
            Modifier.size(24.dp),
            Color.White,
        )
    }
}
