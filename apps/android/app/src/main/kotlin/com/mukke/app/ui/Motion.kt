package com.mukke.app.ui

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import java.util.UUID

private const val FADE_OUT_MS = 90
private const val FADE_IN_MS = 180
private const val PARALLAX = 4
private const val PRESSED_SCALE = 0.96f

fun <T> gentle() = spring<T>(dampingRatio = 1f, stiffness = 420f)
fun <T> lively() = spring<T>(dampingRatio = 0.72f, stiffness = 520f)
private val PageSpring = spring(dampingRatio = 1f, stiffness = 420f, visibilityThreshold = IntOffset(1, 1))

private val FadeThroughIn = fadeIn(tween(FADE_IN_MS, FADE_OUT_MS)) + scaleIn(tween(FADE_IN_MS, FADE_OUT_MS), 0.98f)
private val FadeThroughOut = fadeOut(tween(FADE_OUT_MS))

fun pageEnter(tab: Boolean, back: Boolean): EnterTransition = when {
    tab -> FadeThroughIn
    back -> slideInHorizontally(PageSpring) { -it / PARALLAX }
    else -> slideInHorizontally(PageSpring) { it }
}

fun pageExit(tab: Boolean, back: Boolean): ExitTransition = when {
    tab -> FadeThroughOut
    back -> slideOutHorizontally(PageSpring) { it }
    else -> slideOutHorizontally(PageSpring) { -it / PARALLAX }
}

fun <T> AnimatedContentTransitionScope<T>.swap(): ContentTransform =
    (fadeIn(gentle()) + scaleIn(lively(), 0.8f)) togetherWith (fadeOut(gentle()) + scaleOut(gentle(), 0.8f)) using null

val LocalSharedScope = compositionLocalOf<SharedTransitionScope?> { null }
val LocalPageScope = compositionLocalOf<AnimatedVisibilityScope?> { null }

@Composable
fun rememberHero(): String = rememberSaveable { UUID.randomUUID().toString() }

@Composable
fun Modifier.hero(key: String?): Modifier {
    val shared = LocalSharedScope.current
    val page = LocalPageScope.current
    if (key == null || shared == null || page == null) return this
    return with(shared) {
        this@hero.sharedElement(rememberSharedContentState(key), page, boundsTransform = { _, _ -> gentle() })
    }
}

@Composable
fun Modifier.pressable(
    shape: Shape,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
): Modifier {
    val interactions = remember { MutableInteractionSource() }
    val pressed by interactions.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) PRESSED_SCALE else 1f, lively(), label = "press")
    return graphicsLayer {
        scaleX = scale
        scaleY = scale
    }.clip(shape).combinedClickable(
        interactions, ripple(), enabled, role = Role.Button, onLongClick = onLongClick, onClick = onClick,
    )
}
