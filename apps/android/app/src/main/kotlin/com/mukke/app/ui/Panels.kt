package com.mukke.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.MicVocal
import com.mukke.app.data.Track

enum class Panel(val label: String, val icon: ImageVector) {
    LYRICS("Lyrics", Lucide.MicVocal),
    QUEUE("Queue", Lucide.ListMusic),
}

@Composable
fun PanelToggle(panel: Panel) {
    val ui = LocalUi.current
    ToggleAction(panel.icon, panel.label, ui.panel == panel) { ui.toggle(panel) }
}

@Composable
fun PanelTabs(selected: Panel, modifier: Modifier = Modifier) {
    val ui = LocalUi.current
    Row(modifier, Arrangement.spacedBy(4.dp)) {
        Panel.entries.forEach { panel ->
            val style = if (panel == selected) ButtonStyle.PRIMARY else ButtonStyle.GHOST
            Pill(panel.label, { ui.panel = panel }, icon = panel.icon, style = style)
        }
    }
}

@Composable
fun PanelContent(panel: Panel, track: Track, modifier: Modifier = Modifier) = Box(modifier, Alignment.Center) {
    when (panel) {
        Panel.LYRICS -> LyricsView(track)
        Panel.QUEUE -> Queue()
    }
}
