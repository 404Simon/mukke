package com.mukke.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.AudioLines
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.MicVocal
import com.composables.icons.lucide.Waypoints
import com.mukke.app.data.Track

enum class Panel(val label: String, val icon: ImageVector) {
    LYRICS("Lyrics", Lucide.MicVocal),
    QUEUE("Queue", Lucide.ListMusic),
    SIMILAR("Similar songs", Lucide.AudioLines),
    BEATS("Beat map", Lucide.Waypoints),
}

@Composable
fun PanelToggle(panel: Panel) {
    val ui = LocalUi.current
    if (panel == Panel.SIMILAR && !LocalSimilarity.current) return
    ToggleAction(panel.icon, panel.label, ui.panel == panel) { ui.toggle(panel) }
}

@Composable
fun PanelTabs(selected: Panel, modifier: Modifier = Modifier) {
    val ui = LocalUi.current
    val similarity = LocalSimilarity.current
    Row(modifier, Arrangement.spacedBy(4.dp)) {
        Panel.entries.filter { it != Panel.SIMILAR || similarity }.forEach { panel ->
            if (panel == selected) Pill(panel.label, {}, icon = panel.icon)
            else IconAction(panel.icon, panel.label, { ui.panel = panel })
        }
    }
}

@Composable
fun PanelContent(panel: Panel, track: Track, modifier: Modifier = Modifier) = Box(modifier, Alignment.Center) {
    when (panel) {
        Panel.LYRICS -> LyricsView(track)
        Panel.QUEUE -> Queue()
        Panel.SIMILAR -> SimilarList(track)
        Panel.BEATS -> BeatMap(track)
    }
}
