package com.mukke.app.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.VectorPath
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Pause
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.SkipBack
import com.composables.icons.lucide.SkipForward

object FilledIcons {
    val Heart = Lucide.Heart.filled()
    val Pause = Lucide.Pause.filled()
    val Play = Lucide.Play.filled()
    val SkipBack = Lucide.SkipBack.filled()
    val SkipForward = Lucide.SkipForward.filled()
}

private fun ImageVector.filled(): ImageVector {
    val ink = SolidColor(Color.Black)
    return ImageVector.Builder(name, defaultWidth, defaultHeight, viewportWidth, viewportHeight).apply {
        this@filled.root.filterIsInstance<VectorPath>().forEach { path ->
            addPath(
                path.pathData,
                fill = ink,
                stroke = ink,
                strokeLineWidth = path.strokeLineWidth,
                strokeLineCap = path.strokeLineCap,
                strokeLineJoin = path.strokeLineJoin,
            )
        }
    }.build()
}
