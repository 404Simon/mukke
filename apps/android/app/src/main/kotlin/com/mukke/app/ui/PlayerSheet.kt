package com.mukke.app.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val FLING_PER_SECOND = 0.8f
private const val SETTLE_DISTANCE = 0.15f
private const val HIDDEN_PRECISION = 0.0005f
private const val CONTENT_FADE = 2.2f
private const val PEEK_DISTANCE = 0.12f
private const val CROSSFADE_DISTANCE = 0.12f
private val BarRadius = 16.dp
private val SheetRadius = 28.dp

class PlayerSheet(private val scope: CoroutineScope) {
    private var settling: Job? = null

    var open by mutableStateOf(false)
        private set
    var hidden by mutableFloatStateOf(1f)
        private set
    var content: LayoutCoordinates? = null
    var bar by mutableStateOf(Rect.Zero)
    var barCover by mutableStateOf(Rect.Zero)

    fun drag(fraction: Float) {
        settling?.cancel()
        hidden = (hidden + fraction).coerceIn(0f, 1f)
    }

    fun release(velocity: Float) = settle(
        when {
            abs(velocity) > FLING_PER_SECOND -> velocity < 0
            open -> hidden < SETTLE_DISTANCE
            else -> hidden < 1 - SETTLE_DISTANCE
        },
        velocity,
    )

    fun peek(progress: Float) {
        settling?.cancel()
        hidden = progress * PEEK_DISTANCE
    }

    private suspend fun composeFirst() {
        hidden = 1f - HIDDEN_PRECISION
        repeat(2) { withFrameNanos {} }
    }

    fun settle(open: Boolean, velocity: Float = 0f) {
        this.open = open
        settling?.cancel()
        settling = scope.launch {
            if (open && hidden == 1f) composeFirst()
            animate(
                hidden,
                if (open) 0f else 1f,
                velocity,
                spring(stiffness = Spring.StiffnessMediumLow, visibilityThreshold = HIDDEN_PRECISION),
            ) { value, _ -> hidden = value.coerceIn(0f, 1f) }
        }
    }
}

@Composable
fun PlayerSheetHost(sheet: PlayerSheet, content: @Composable () -> Unit) {
    val travel = sheet.bar.top.coerceAtLeast(1f)
    val lists = remember(sheet, travel) { PullDown(sheet, travel) }
    Box(
        Modifier.fillMaxSize()
            .graphicsLayer {
                translationY = sheet.hidden * sheet.bar.top
                alpha = ((1f - sheet.hidden) / CROSSFADE_DISTANCE).coerceAtMost(1f)
                shape = SheetShape(sheet, size)
                clip = true
            }
            .onPlaced { sheet.content = it }
            .nestedScroll(lists)
            .sheetDrag(sheet),
    ) { content() }
}

@Composable
fun Modifier.sheetDrag(sheet: PlayerSheet): Modifier {
    val travel = sheet.bar.top.coerceAtLeast(1f)
    return draggable(
        rememberDraggableState { sheet.drag(it / travel) },
        Orientation.Vertical,
        onDragStopped = { sheet.release(it / travel) },
    )
}

@Composable
fun Modifier.morphsFromBar(sheet: PlayerSheet): Modifier {
    var place by remember { mutableStateOf(Rect.Zero) }
    return onPlaced { cover -> sheet.content?.let { place = it.localBoundingBoxOf(cover, clipBounds = false) } }.graphicsLayer {
        val bar = sheet.barCover
        if (sheet.hidden == 0f || place.isEmpty || bar.isEmpty) return@graphicsLayer
        val target = lerp(place, bar.translate(0f, -sheet.hidden * sheet.bar.top), sheet.hidden)
        transformOrigin = TransformOrigin(0f, 0f)
        translationX = target.left - place.left
        translationY = target.top - place.top
        scaleX = target.width / place.width
        scaleY = target.height / place.height
    }
}

fun Modifier.fadesWithSheet(sheet: PlayerSheet) =
    graphicsLayer { alpha = (1f - sheet.hidden * CONTENT_FADE).coerceAtLeast(0f) }

private class SheetShape(private val sheet: PlayerSheet, private val full: Size) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline {
        val hidden = sheet.hidden
        val pulled = with(density) { SheetRadius.toPx() }.coerceAtMost(hidden * sheet.bar.top)
        val radius = lerp(pulled, with(density) { BarRadius.toPx() }, hidden)
        return Outline.Rounded(
            RoundRect(
                sheet.bar.left * hidden,
                0f,
                lerp(full.width, sheet.bar.right, hidden),
                lerp(full.height, sheet.bar.height, hidden),
                CornerRadius(radius),
            ),
        )
    }
}

private class PullDown(private val sheet: PlayerSheet, private val travel: Float) : NestedScrollConnection {
    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (sheet.hidden == 0f || available.y >= 0) return Offset.Zero
        return pull(available.y)
    }

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        if (source != NestedScrollSource.UserInput || available.y <= 0) return Offset.Zero
        return pull(available.y)
    }

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (sheet.hidden == 0f) return Velocity.Zero
        sheet.release(available.y / travel)
        return available
    }

    private fun pull(distance: Float): Offset {
        val before = sheet.hidden
        sheet.drag(distance / travel)
        return Offset(0f, (sheet.hidden - before) * travel)
    }
}
