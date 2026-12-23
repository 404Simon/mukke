package com.mukke.app.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import com.composables.icons.lucide.ChevronDown
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Search
import com.composables.icons.lucide.X

const val SMALL_ARTWORK = 256
private const val LARGE_ARTWORK = 1024
private val LargeCover = 150.dp

enum class ButtonStyle { PRIMARY, OUTLINE, GHOST }

@Composable
fun Pill(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    style: ButtonStyle = ButtonStyle.PRIMARY,
    large: Boolean = false,
    enabled: Boolean = true,
    busy: Boolean = false,
    trailing: ImageVector? = null,
) {
    val palette = LocalPalette.current
    val color = if (style == ButtonStyle.PRIMARY) palette.primaryForeground else palette.foreground
    val content = if (enabled) color else color.copy(alpha = 0.64f)
    val fill by animateColorAsState(style.fill(palette), gentle(), label = "pill")
    Row(
        modifier.pressable(CircleShape, enabled && !busy, onClick = onClick)
            .height(if (large) 52.dp else 42.dp).background(fill)
            .padding(horizontal = if (large) 24.dp else 16.dp),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        if (busy) Spinner(content, 20.dp) else icon?.let { Icon(it, null, Modifier.size(20.dp), content) }
        Text(label, color = content, style = if (large) Strong else SmallStrong, maxLines = 1)
        trailing?.let { Icon(it, null, Modifier.size(16.dp), content) }
    }
}

private fun ButtonStyle.fill(palette: Palette) = when (this) {
    ButtonStyle.PRIMARY -> palette.primary
    ButtonStyle.OUTLINE -> palette.foreground.copy(alpha = 0.1f)
    ButtonStyle.GHOST -> Color.Transparent
}

@Composable
fun IconAction(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 44.dp,
    iconSize: Dp = 20.dp,
    style: ButtonStyle = ButtonStyle.GHOST,
    color: Color = if (style == ButtonStyle.PRIMARY) LocalPalette.current.primaryForeground else LocalContentColor.current,
    enabled: Boolean = true,
) {
    val fill by animateColorAsState(style.fill(LocalPalette.current), gentle(), label = "button")
    Box(
        modifier.pressable(CircleShape, enabled, onClick = onClick).size(size).background(fill),
        Alignment.Center,
    ) {
        AnimatedContent(icon, transitionSpec = { swap() }, label = label) { Icon(it, label, Modifier.size(iconSize), color) }
    }
}

@Composable
fun ToggleAction(icon: ImageVector, label: String, active: Boolean, onClick: () -> Unit) {
    val color = LocalPalette.current.foreground
    IconAction(
        icon,
        label,
        onClick,
        style = if (active) ButtonStyle.OUTLINE else ButtonStyle.GHOST,
        color = if (active) color else color.copy(alpha = 0.75f),
    )
}

@Composable
fun Spinner(color: Color = LocalContentColor.current, size: Dp = 24.dp) =
    CircularProgressIndicator(Modifier.size(size), color, strokeWidth = 2.dp)

@Composable
fun Cover(
    artworkId: String?,
    name: String,
    modifier: Modifier = Modifier,
    shape: Shape = RoundedCornerShape(6.dp),
) {
    var failed by remember(artworkId) { mutableStateOf(false) }
    if (artworkId == null || failed) {
        Toned(remember(name) { Tone.of(name) }) { Initial(name, modifier.clip(shape)) }
        return
    }
    BoxWithConstraints(modifier.clip(shape).background(LocalPalette.current.foreground.copy(alpha = 0.08f))) {
        AsyncImage(
            artworkRequest(artworkId, if (maxWidth > LargeCover) LARGE_ARTWORK else SMALL_ARTWORK),
            contentDescription = null,
            Modifier.fillMaxSize(),
            contentScale = ContentScale.Crop,
            onError = { failed = true },
        )
    }
}

@Composable
private fun artworkRequest(id: String, size: Int): ImageRequest {
    val context = LocalContext.current
    return remember(id, size) {
        ImageRequest.Builder(context)
            .data(Artwork(id, size))
            .memoryCacheKey("$id/$size")
            .placeholderMemoryCacheKey("$id/$SMALL_ARTWORK")
            .build()
    }
}

@Composable
private fun Initial(name: String, modifier: Modifier) {
    BoxWithConstraints(modifier.background(LocalPalette.current.poster), Alignment.Center) {
        val size = with(LocalDensity.current) { (maxHeight * 0.88f).toSp() }
        Text(
            name.trim().take(1).uppercase(),
            Modifier.padding(top = maxHeight * 0.05f),
            LocalPalette.current.foreground.copy(alpha = 0.8f),
            style = poster(size),
        )
    }
}

@Composable
fun MosaicCover(artworkIds: List<String>, name: String, modifier: Modifier = Modifier) {
    if (artworkIds.size < 4) return Cover(artworkIds.firstOrNull(), name, modifier)
    Column(modifier.clip(RoundedCornerShape(6.dp))) {
        artworkIds.take(4).chunked(2).forEach { pair ->
            Row(Modifier.weight(1f)) {
                pair.forEach { Cover(it, name, Modifier.weight(1f).fillMaxSize(), RoundedCornerShape(0.dp)) }
            }
        }
    }
}

@Composable
fun PlayingBars(playing: Boolean, color: Color) {
    val transition = rememberInfiniteTransition(label = "bars")
    val levels = listOf(900, 640, 760).map { duration ->
        transition.animateFloat(
            0.3f,
            1f,
            infiniteRepeatable(tween(duration), RepeatMode.Reverse),
            label = "bar",
        )
    }
    Canvas(Modifier.size(16.dp, 14.dp)) {
        val width = (size.width - 4.dp.toPx()) / 3
        levels.forEachIndexed { index, level ->
            val height = size.height * if (playing) level.value else 0.3f
            drawRect(color, Offset(index * (width + 2.dp.toPx()), size.height - height), Size(width, height))
        }
    }
}

@Composable
fun Field(
    state: TextFieldState,
    placeholder: String,
    modifier: Modifier = Modifier,
    label: String = placeholder,
    leading: ImageVector? = null,
    keyboard: KeyboardType = KeyboardType.Text,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.None,
    action: ImeAction = ImeAction.Next,
    onAction: (() -> Unit)? = null,
    filter: InputTransformation? = null,
    obfuscation: TextObfuscationMode? = null,
    trailing: @Composable () -> Unit = {},
) {
    val palette = LocalPalette.current
    val interactions = remember { MutableInteractionSource() }
    val focused by interactions.collectIsFocusedAsState()
    val field = modifier.fillMaxWidth().semantics { contentDescription = label }
    val style = Body.copy(color = palette.foreground)
    val options = KeyboardOptions(capitalization, autoCorrectEnabled = false, keyboard, action)
    val handler = onAction?.let { KeyboardActionHandler { _ -> it() } }
    val cursor = SolidColor(palette.tint)
    val decorator = TextFieldDecorator { input ->
        Row(
            Modifier.height(48.dp).background(palette.foreground.copy(alpha = 0.08f), CircleShape)
                .border(2.dp, if (focused) palette.tint else Color.Transparent, CircleShape)
                .padding(start = 16.dp, end = 4.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            leading?.let { Icon(it, null, Modifier.size(20.dp), palette.mutedForeground) }
            Box(Modifier.weight(1f)) {
                if (state.text.isEmpty()) Text(placeholder, color = palette.mutedForeground, maxLines = 1)
                input()
            }
            trailing()
        }
    }
    if (obfuscation == null) {
        BasicTextField(
            state, field, inputTransformation = filter, textStyle = style, keyboardOptions = options,
            onKeyboardAction = handler, lineLimits = TextFieldLineLimits.SingleLine,
            interactionSource = interactions, cursorBrush = cursor, decorator = decorator,
        )
    } else {
        BasicSecureTextField(
            state, field, textStyle = style, keyboardOptions = options, onKeyboardAction = handler,
            interactionSource = interactions, cursorBrush = cursor, decorator = decorator,
            textObfuscationMode = obfuscation,
        )
    }
}

@Composable
fun SearchField(state: TextFieldState, placeholder: String, modifier: Modifier = Modifier) =
    Field(state, placeholder, modifier, leading = Lucide.Search, action = ImeAction.Search) {
        if (state.text.isNotEmpty()) IconAction(Lucide.X, "Clear", state::clearText, size = 40.dp)
    }

@Composable
fun <T> Picker(value: T, options: List<T>, label: (T) -> String, modifier: Modifier = Modifier, onPick: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        Pill(label(value), { open = true }, style = ButtonStyle.OUTLINE, trailing = Lucide.ChevronDown)
        DropdownMenu(open, { open = false }, shape = RoundedCornerShape(12.dp)) {
            options.forEach { option ->
                DropdownMenuItem(
                    { Text(label(option), style = if (option == value) Strong else Body) },
                    onClick = {
                        open = false
                        onPick(option)
                    },
                )
            }
        }
    }
}

@Composable
fun EmptyState(icon: ImageVector, title: String, description: String, modifier: Modifier = Modifier) {
    val palette = LocalPalette.current
    Column(
        modifier.fillMaxWidth().padding(PaddingValues(24.dp, 56.dp)),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterHorizontally,
    ) {
        Icon(icon, null, Modifier.size(40.dp), palette.tint)
        Text(title, Modifier.padding(top = 8.dp), style = poster(30.sp), textAlign = TextAlign.Center)
        Text(description, color = palette.mutedForeground, style = Small, textAlign = TextAlign.Center)
    }
}

@Composable
fun Line(text: String, modifier: Modifier = Modifier, muted: Boolean = false, center: Boolean = false) = Text(
    text,
    modifier,
    if (muted) LocalPalette.current.mutedForeground else LocalContentColor.current,
    style = if (muted) Small else Strong,
    textAlign = if (center) TextAlign.Center else null,
    maxLines = 1,
    overflow = TextOverflow.Ellipsis,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LevelSlider(
    value: Float,
    label: String,
    modifier: Modifier = Modifier,
    maximum: Float = 1f,
    steps: Int = 0,
    onChange: (Float) -> Unit,
) {
    val state = remember(value) { SliderState(value, steps, 0f..maximum) }
    Slider(
        state,
        { state.value = it },
        modifier.semantics { contentDescription = label },
        onValueChangeFinished = { onChange(state.value) },
        colors = SliderDefaults.colors(
            inactiveTrackColor = LocalPalette.current.foreground.copy(alpha = 0.15f),
            activeTickColor = Color.Transparent,
            inactiveTickColor = Color.Transparent,
        ),
    )
}
