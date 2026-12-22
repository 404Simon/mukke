package com.mukke.app.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val FLING_PER_SECOND = 0.8f
private const val SETTLE_DISTANCE = 0.15f
private const val HIDDEN_PRECISION = 0.0005f
private val CornerRadius = 28.dp

class PlayerSheet(private val scope: CoroutineScope) {
    private var settling: Job? = null

    var open by mutableStateOf(false)
        private set
    var hidden by mutableFloatStateOf(1f)
        private set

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

    fun settle(open: Boolean, velocity: Float = 0f) {
        this.open = open
        settling?.cancel()
        settling = scope.launch {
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
fun PlayerSheetHost(sheet: PlayerSheet, content: @Composable () -> Unit) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val height = constraints.maxHeight.toFloat()
    val lists = remember(sheet, height) { PullDown(sheet, height) }
    val drag = rememberDraggableState { sheet.drag(it / height) }
    Box(
        Modifier.fillMaxSize()
            .graphicsLayer {
                translationY = sheet.hidden * height
                shape = RoundedCornerShape(CornerRadius * (translationY / CornerRadius.toPx()).coerceAtMost(1f))
                clip = true
            }
            .nestedScroll(lists)
            .draggable(drag, Orientation.Vertical, onDragStopped = { sheet.release(it / height) }),
    ) { content() }
}

private class PullDown(private val sheet: PlayerSheet, private val height: Float) : NestedScrollConnection {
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
        sheet.release(available.y / height)
        return available
    }

    private fun pull(distance: Float): Offset {
        val before = sheet.hidden
        sheet.drag(distance / height)
        return Offset(0f, (sheet.hidden - before) * height)
    }
}
