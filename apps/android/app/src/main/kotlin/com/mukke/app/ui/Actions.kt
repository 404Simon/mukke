package com.mukke.app.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.ArrowDown
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.CircleCheck
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.LikeKind
import com.mukke.app.data.Pin
import com.mukke.app.data.Track

@Composable
fun rememberPinToggle(): (Pin) -> Unit {
    val app = LocalUi.current.app
    val permission = rememberLauncherForActivityResult(RequestPermission()) {}
    return { pin ->
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) permission.launch(Manifest.permission.POST_NOTIFICATIONS)
        app.attempt { app.downloads.toggle(pin) }
    }
}

@Composable
fun DownloadButton(pin: Pin, tracks: List<Track>) {
    val ui = LocalUi.current
    val downloads = LocalDownloads.current
    val palette = LocalPalette.current
    val toggle = rememberPinToggle()
    val remove = {
        ui.prompt = Prompt.Confirm(
            "Remove download?",
            "These tracks will need the server again to play.",
            "Remove",
        ) { toggle(pin) }
    }
    val progress = downloads.progress(tracks)
    when {
        pin !in downloads.pins -> IconAction(Lucide.CircleArrowDown, "Download", { toggle(pin) }, iconSize = 22.dp)
        progress == 1f -> IconAction(Lucide.CircleCheck, "Remove download", remove, iconSize = 22.dp, color = palette.tint)
        else -> Box(contentAlignment = Alignment.Center) {
            CircularProgressIndicator(
                { progress },
                Modifier.size(26.dp),
                palette.tint,
                strokeWidth = 2.5.dp,
                trackColor = palette.foreground.copy(alpha = 0.2f),
                gapSize = 0.dp,
            )
            IconAction(Lucide.ArrowDown, "Cancel download", { toggle(pin) }, iconSize = 14.dp)
        }
    }
}

@Composable
fun LikeButton(kind: LikeKind, id: String, iconSize: Dp = 22.dp) {
    if (LocalGuest.current) return
    val ui = LocalUi.current
    val liked = LocalLibrary.current.isLiked(kind, id)
    val color by animateColorAsState(
        if (liked) LocalPalette.current.like else LocalPalette.current.foreground,
        gentle(),
        label = "like",
    )
    IconAction(
        if (liked) FilledIcons.Heart else Lucide.Heart,
        if (liked) "Unlike" else "Like",
        { ui.setLiked(kind, id, !liked) },
        iconSize = iconSize,
        color = color,
    )
}

@Composable
fun AccountButton(onClick: () -> Unit) {
    val account by LocalUi.current.app.account.flow.collectAsStateWithLifecycle()
    val palette = LocalPalette.current
    Box(contentAlignment = Alignment.Center) {
        IconAction(FilledIcons.Heart, "Settings", onClick, size = 36.dp, style = ButtonStyle.PRIMARY, color = Color.Transparent)
        Text(account?.user?.username.orEmpty().take(1).uppercase(), color = palette.primaryForeground, style = SmallStrong)
    }
}
