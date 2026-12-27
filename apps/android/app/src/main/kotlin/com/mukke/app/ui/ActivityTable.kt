package com.mukke.app.ui

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Headphones
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Plus
import com.mukke.app.data.ActivityPeriod
import com.mukke.app.data.SongTotal

private enum class Activity(val label: String, val icon: ImageVector, val total: (ActivityPeriod) -> SongTotal) {
    LIKED("Liked", Lucide.Heart, ActivityPeriod::liked),
    LISTENED("Listened", Lucide.Headphones, ActivityPeriod::listened),
    ADDED("Added", Lucide.Plus, ActivityPeriod::added),
}

@Composable
fun ActivityTable(activity: List<ActivityPeriod>, modifier: Modifier = Modifier) = Column(modifier) {
    if (activity.isEmpty()) return@Column
    val palette = LocalPalette.current
    ActivityRow("", 32) {
        Row(
            Modifier.weight(1f),
            Arrangement.spacedBy(6.dp, Alignment.End),
            Alignment.CenterVertically,
        ) {
            Icon(it.icon, null, Modifier.size(14.dp), palette.tint)
            Text(it.label, color = palette.mutedForeground, style = Small, maxLines = 1)
        }
    }
    activity.forEach { period ->
        HorizontalDivider(color = palette.foreground.copy(alpha = 0.08f))
        ActivityRow(formatPeriod(period.days), 52) {
            val (songs, bytes) = it.total(period)
            val size = Formatter.formatShortFileSize(LocalContext.current, bytes)
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.End) {
                Text(
                    "%,d".format(songs),
                    color = if (songs == 0) palette.mutedForeground else palette.foreground,
                    style = poster(24.sp),
                )
                Text("($size)", color = palette.mutedForeground, style = Small.copy(fontSize = 12.sp), maxLines = 1)
            }
        }
    }
}

@Composable
private fun ActivityRow(name: String, height: Int, cell: @Composable RowScope.(Activity) -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = height.dp).semantics(mergeDescendants = true) {},
    verticalAlignment = Alignment.CenterVertically,
) {
    Text(name, Modifier.weight(0.8f), style = Small)
    Activity.entries.forEach { cell(it) }
}
