package com.mukke.app.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.composables.icons.lucide.ListEnd
import com.composables.icons.lucide.ListStart
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.Track
import kotlin.math.abs
import kotlin.math.sign
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

private const val STRETCH = 0.35f
private val ArmDistance = 72.dp
private val SwipeShape = RoundedCornerShape(10.dp)

class Slide(private val scope: CoroutineScope) {
    private var settling: Job? = null
    var offset by mutableFloatStateOf(0f)
        private set

    fun drag(distance: Float) {
        settling?.cancel()
        offset += distance
    }

    fun release(settle: suspend Slide.() -> Unit) {
        settling?.cancel()
        settling = scope.launch { settle() }
    }

    fun jumpTo(target: Float) {
        offset = target
    }

    suspend fun slideTo(target: Float, velocity: Float = 0f) =
        animate(offset, target, velocity, gentle()) { value, _ -> offset = value }
}

@Composable
fun rememberSlide(): Slide {
    val scope = rememberCoroutineScope()
    return remember { Slide(scope) }
}

class SwipeAction(val icon: ImageVector, val label: String, val dismisses: Boolean = false, val run: () -> Unit)

@Composable
fun SwipeToQueue(tracks: () -> List<Track>, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val playback = LocalUi.current.app.playback
    Swipeable(
        right = SwipeAction(Lucide.ListStart, "Play next") { playback.enqueue(tracks(), next = true) },
        left = SwipeAction(Lucide.ListEnd, "Add to queue") { playback.enqueue(tracks(), next = false) },
        modifier,
        content,
    )
}

@Composable
fun Swipeable(right: SwipeAction?, left: SwipeAction?, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val palette = LocalPalette.current
    val haptics = LocalHapticFeedback.current
    val slide = rememberSlide()
    val arm = with(LocalDensity.current) { ArmDistance.toPx() }
    var width by remember { mutableFloatStateOf(0f) }
    val towards by remember { derivedStateOf { sign(slide.offset) } }
    val armed by remember(arm) { derivedStateOf { abs(slide.offset) >= arm } }
    val action = if (towards > 0) right else if (towards < 0) left else null
    LaunchedEffect(armed) {
        if (armed && action != null) haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
    }
    fun shown(): Float {
        val limit = if (slide.offset > 0 && right == null || slide.offset < 0 && left == null) 0f else arm
        val beyond = (abs(slide.offset) - limit).coerceAtLeast(0f)
        return if (action?.dismisses == true) slide.offset
        else sign(slide.offset) * (abs(slide.offset).coerceAtMost(limit) + if (limit == 0f) 0f else beyond * STRETCH)
    }
    Box(
        modifier.onSizeChanged { width = it.width.toFloat() }
            .semantics {
                customActions = listOfNotNull(right, left).map { action ->
                    CustomAccessibilityAction(action.label) {
                        action.run()
                        true
                    }
                }
            }
            .draggable(
                rememberDraggableState(slide::drag),
                Orientation.Horizontal,
                onDragStopped = { velocity ->
                    val fired = action.takeIf { armed }
                    slide.release {
                        if (fired?.dismisses == true) slideTo(sign(offset) * width, velocity)
                        fired?.run?.invoke()
                        if (fired?.dismisses != true) slideTo(0f)
                    }
                },
            ),
    ) {
        if (action != null) {
            val fill by animateColorAsState(
                if (armed) palette.primary else palette.foreground.copy(alpha = 0.1f), gentle(), label = "swipe",
            )
            val scale by animateFloatAsState(if (armed) 1.15f else 0.85f, lively(), label = "swipe icon")
            Box(
                Modifier.matchParentSize().drawWithContent {
                    val shown = shown()
                    clipRect(if (shown > 0) 0f else size.width + shown, 0f, if (shown > 0) shown else size.width) {
                        this@drawWithContent.drawContent()
                    }
                }.clip(SwipeShape).background(fill),
                if (towards > 0) Alignment.CenterStart else Alignment.CenterEnd,
            ) {
                Icon(
                    action.icon,
                    null,
                    Modifier.padding(horizontal = 26.dp).size(22.dp).graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                    },
                    if (armed) palette.primaryForeground else palette.foreground,
                )
            }
        }
        Box(Modifier.graphicsLayer { translationX = shown() }) { content() }
    }
}
