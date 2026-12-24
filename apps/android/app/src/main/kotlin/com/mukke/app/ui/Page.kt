package com.mukke.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.ArrowLeft
import com.composables.icons.lucide.Lucide
import kotlinx.coroutines.launch

val Gutter = 16.dp
private val BarHeight = 56.dp
private val FadeHeight = 544.dp

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Page(
    title: String,
    columns: GridCells = GridCells.Adaptive(160.dp),
    root: Boolean = false,
    refresh: suspend () -> Unit = LocalUi.current.app.repository::sync,
    content: LazyGridScope.() -> Unit,
) {
    val palette = LocalPalette.current
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    PullToRefreshBox(
        refreshing,
        onRefresh = {
            scope.launch {
                refreshing = true
                refresh()
                refreshing = false
            }
        },
        Modifier.fillMaxSize().background(palette.background),
    ) {
        LazyVerticalGrid(
            columns,
            Modifier.fillMaxSize(),
            grid,
            PaddingValues(start = Gutter, end = Gutter, bottom = 40.dp),
            horizontalArrangement = Arrangement.spacedBy(14.dp),
            content = content,
        )
        TopBar(title, grid, root)
    }
}

@Composable
private fun TopBar(title: String, grid: LazyGridState, root: Boolean) {
    val ui = LocalUi.current
    val palette = LocalPalette.current
    val density = LocalDensity.current
    val opacity by remember(grid) {
        derivedStateOf {
            val scrolled = with(density) { grid.firstVisibleItemScrollOffset.toDp() }
            if (grid.firstVisibleItemIndex > 0) 1f else ((scrolled - 64.dp) / 80.dp).coerceIn(0f, 1f)
        }
    }
    Box {
        Row(
            Modifier.fillMaxWidth().graphicsLayer { alpha = opacity }.background(palette.background)
                .statusBarsPadding().height(BarHeight).padding(start = if (root) Gutter else 64.dp, end = Gutter),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(title, style = poster(26.sp), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (!root) {
            IconAction(
                Lucide.ArrowLeft,
                "Back",
                { ui.nav.popBackStack() },
                Modifier.statusBarsPadding().padding(start = 12.dp, top = 6.dp),
                style = ButtonStyle.OUTLINE,
            )
        }
    }
}

fun LazyGridScope.wide(key: Any? = null, content: @Composable LazyGridItemScope.() -> Unit) =
    item(key, { GridItemSpan(maxLineSpan) }, content = content)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PageHeader(title: String, root: Boolean = false, meta: String? = null, actions: (@Composable () -> Unit)? = null) {
    val ui = LocalUi.current
    Column(
        Modifier.windowInsetsPadding(WindowInsets.statusBars)
            .padding(top = if (root) 8.dp else BarHeight + 8.dp, bottom = 20.dp),
    ) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Text(title, style = poster(48.sp))
            if (root) AccountButton { ui.open(SettingsRoute) }
        }
        meta?.let { Text(it, color = LocalPalette.current.mutedForeground, style = Small) }
        if (actions != null) {
            FlowRow(
                Modifier.fillMaxWidth().padding(top = 16.dp),
                Arrangement.spacedBy(8.dp),
                Arrangement.spacedBy(8.dp),
            ) { actions() }
        }
    }
}

@Composable
fun CollectionHeader(
    title: String,
    meta: @Composable () -> Unit,
    cover: @Composable (Modifier) -> Unit,
    actions: @Composable () -> Unit,
) {
    val palette = LocalPalette.current
    Column(
        Modifier.drawBehind {
            val gutter = Gutter.toPx()
            val height = FadeHeight.toPx()
            drawRect(
                Brush.verticalGradient(listOf(palette.poster, palette.background), endY = height),
                Offset(-gutter, 0f),
                Size(size.width + 2 * gutter, height),
            )
        }.statusBarsPadding().padding(top = BarHeight + 4.dp, bottom = 16.dp),
        Arrangement.spacedBy(16.dp),
    ) {
        if (LocalWide.current) {
            Row(horizontalArrangement = Arrangement.spacedBy(28.dp), verticalAlignment = Alignment.Bottom) {
                cover(Modifier.size(256.dp))
                CollectionDetails(title, meta, actions)
            }
        } else {
            cover(Modifier.size(256.dp))
            CollectionDetails(title, meta, actions)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CollectionDetails(title: String, meta: @Composable () -> Unit, actions: @Composable () -> Unit) =
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, style = poster(titleSize(title)), maxLines = 3, overflow = TextOverflow.Ellipsis)
        meta()
        FlowRow(
            Modifier.padding(top = 10.dp),
            Arrangement.spacedBy(8.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) { actions() }
    }

private fun titleSize(title: String) = when {
    title.length <= 14 -> 72.sp
    title.length <= 28 -> 60.sp
    else -> 48.sp
}

@Composable
fun SectionTitle(title: String, action: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(top = 28.dp, bottom = 8.dp).height(42.dp),
        Arrangement.SpaceBetween,
        Alignment.CenterVertically,
    ) {
        Text(title, style = poster(30.sp))
        action()
    }
}

@Composable
fun Shelf(content: LazyListScope.() -> Unit) = LazyRow(
    Modifier.bleed(Gutter),
    contentPadding = PaddingValues(horizontal = Gutter),
    horizontalArrangement = Arrangement.spacedBy(14.dp),
    content = content,
)

fun Modifier.bleed(amount: Dp) = layout { measurable, constraints ->
    val extra = amount.roundToPx()
    val width = constraints.maxWidth + 2 * extra
    val placeable = measurable.measure(constraints.copy(minWidth = width, maxWidth = width))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-extra, 0) }
}
