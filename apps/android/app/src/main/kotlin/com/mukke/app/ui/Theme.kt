package com.mukke.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.mukke.app.R
import com.mukke.app.data.Theme
import kotlin.math.cos
import kotlin.math.sin

@OptIn(ExperimentalTextApi::class)
private fun variable(resource: Int, weight: FontWeight) =
    Font(resource, weight, variationSettings = FontVariation.Settings(FontVariation.weight(weight.weight)))

private val Figtree = FontFamily(
    listOf(FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold)
        .map { variable(R.font.figtree, it) },
)
private val Sofia = FontFamily(variable(R.font.sofiasansextracondensed, FontWeight.ExtraBold))

val Body = TextStyle(fontFamily = Figtree, fontSize = 16.sp, lineHeight = 1.4.em)
val Small = Body.copy(fontSize = 14.sp)
val Strong = Body.copy(fontWeight = FontWeight.SemiBold)
val SmallStrong = Small.copy(fontWeight = FontWeight.SemiBold)

fun poster(size: TextUnit) = TextStyle(
    fontFamily = Sofia,
    fontWeight = FontWeight.ExtraBold,
    fontSize = size,
    lineHeight = 0.92.em,
    letterSpacing = (-0.005).em,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

private fun oklch(lightness: Float, chroma: Float, hue: Float): Color {
    val radians = Math.toRadians(hue.toDouble())
    val oklab = Color(
        lightness,
        chroma * cos(radians).toFloat(),
        chroma * sin(radians).toFloat(),
        colorSpace = ColorSpaces.Oklab,
    )
    return oklab.convert(ColorSpaces.Srgb)
}

@Immutable
data class Palette(
    val background: Color,
    val foreground: Color,
    val popover: Color,
    val mutedForeground: Color,
    val border: Color,
    val primary: Color,
    val primaryForeground: Color,
    val tint: Color,
    val sidebar: Color,
    val deck: Color,
    val poster: Color,
    val like: Color,
    val danger: Color,
)

private fun palette(dark: Boolean, inked: Boolean, hue: Float, neutral: Float, vivid: Float): Palette {
    fun gray(lightness: Float, chroma: Float) = oklch(lightness, chroma * neutral, hue)
    val primary = if (inked && !dark) oklch(0.3f, 0.6f * vivid, hue) else oklch(0.88f, vivid, hue)
    val primaryForeground = if (inked && !dark) gray(0.98f, 0.02f) else gray(0.2f, 0.05f)
    return if (dark) {
        Palette(
            background = gray(0.17f, 0.035f),
            foreground = gray(0.97f, 0.012f),
            popover = gray(0.25f, 0.04f),
            mutedForeground = gray(0.75f, 0.045f),
            border = gray(0.33f, 0.05f),
            primary = primary,
            primaryForeground = primaryForeground,
            tint = primary,
            sidebar = gray(0.125f, 0.02f),
            deck = gray(0.28f, 0.08f),
            poster = gray(0.42f, 0.15f),
            like = oklch(0.7f, 0.2f, 15f),
            danger = oklch(0.74f, 0.16f, 25f),
        )
    } else {
        Palette(
            background = gray(0.975f, 0.02f),
            foreground = gray(0.2f, 0.03f),
            popover = gray(0.995f, 0.006f),
            mutedForeground = gray(0.45f, 0.05f),
            border = gray(0.88f, 0.04f),
            primary = primary,
            primaryForeground = primaryForeground,
            tint = oklch(0.45f, 0.7f * vivid, hue),
            sidebar = gray(0.935f, 0.03f),
            deck = gray(0.9f, 0.09f),
            poster = gray(0.86f, 0.14f),
            like = oklch(0.58f, 0.22f, 20f),
            danger = oklch(0.5f, 0.2f, 25f),
        )
    }
}

private val LocalDark = staticCompositionLocalOf { true }
val LocalPalette = compositionLocalOf { palette(dark = true, inked = false, 100f, 0.08f, 0.18f) }

@Composable
fun isDark(theme: Theme) = when (theme) {
    Theme.SYSTEM -> isSystemInDarkTheme()
    Theme.LIGHT -> false
    Theme.DARK -> true
}

@Composable
fun MukkeTheme(dark: Boolean, content: @Composable () -> Unit) {
    val palette = remember(dark) { palette(dark, inked = false, 100f, 0.08f, 0.18f) }
    val scheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = palette.primary,
        onPrimary = palette.primaryForeground,
        background = palette.background,
        onBackground = palette.foreground,
        surface = palette.background,
        onSurface = palette.foreground,
        onSurfaceVariant = palette.mutedForeground,
        surfaceContainerLow = palette.popover,
        surfaceContainer = palette.popover,
        surfaceContainerHigh = palette.popover,
        surfaceContainerHighest = palette.border,
        outline = palette.mutedForeground,
        outlineVariant = palette.border,
        inverseSurface = palette.foreground,
        inverseOnSurface = palette.background,
        error = palette.danger,
    )
    MaterialTheme(scheme) {
        CompositionLocalProvider(LocalDark provides dark, LocalTextStyle provides Body) {
            Palette(palette, content)
        }
    }
}

@Composable
fun Toned(tone: Tone, inked: Boolean = false, content: @Composable () -> Unit) {
    val dark = LocalDark.current
    val palette = remember(tone, dark, inked) { palette(dark, inked, tone.hue, tone.strength, 0.15f * tone.strength) }
    Palette(palette, content)
}

@Composable
private fun Palette(palette: Palette, content: @Composable () -> Unit) = CompositionLocalProvider(
    LocalPalette provides palette,
    LocalContentColor provides palette.foreground,
    content = content,
)
