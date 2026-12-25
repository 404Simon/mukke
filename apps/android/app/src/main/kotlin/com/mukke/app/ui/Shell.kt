package com.mukke.app.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.util.lerp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.composables.icons.lucide.CircleArrowDown
import com.composables.icons.lucide.CirclePlus
import com.composables.icons.lucide.CloudOff
import com.composables.icons.lucide.Compass
import com.composables.icons.lucide.Disc3
import com.composables.icons.lucide.Heart
import com.composables.icons.lucide.History
import com.composables.icons.lucide.House
import com.composables.icons.lucide.LibraryBig
import com.composables.icons.lucide.ListMusic
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.MicVocal
import com.composables.icons.lucide.Music2
import com.composables.icons.lucide.Search
import com.composables.icons.lucide.X
import com.mukke.app.MukkeApp
import com.mukke.app.data.Account
import com.mukke.app.data.DownloadState
import com.mukke.app.data.Library
import com.mukke.app.data.Track
import com.mukke.app.ui.screens.AddMusicScreen
import com.mukke.app.ui.screens.AdminScreen
import com.mukke.app.ui.screens.AlbumScreen
import com.mukke.app.ui.screens.AlbumsScreen
import com.mukke.app.ui.screens.ArtistScreen
import com.mukke.app.ui.screens.ArtistsScreen
import com.mukke.app.ui.screens.DiscoverScreen
import com.mukke.app.ui.screens.DownloadsScreen
import com.mukke.app.ui.screens.HistoryScreen
import com.mukke.app.ui.screens.HomeScreen
import com.mukke.app.ui.screens.LibraryScreen
import com.mukke.app.ui.screens.LikedScreen
import com.mukke.app.ui.screens.PlaylistScreen
import com.mukke.app.ui.screens.PlaylistsScreen
import com.mukke.app.ui.screens.SearchScreen
import com.mukke.app.ui.screens.SettingsScreen
import com.mukke.app.ui.screens.SimilarScreen
import com.mukke.app.ui.screens.TracksScreen
import kotlinx.coroutines.launch

private val WideWidth = 600.dp
private val FrameShape = RoundedCornerShape(12.dp)

@Composable
fun Shell(app: MukkeApp, account: Account) {
    val library by app.repository.library.collectAsStateWithLifecycle()
    val synced by app.repository.synced.collectAsStateWithLifecycle()
    val current = library ?: return
    if (synced == false && current.isEmpty) FirstSync(app) else LibraryShell(app, account, current)
}

@Composable
private fun FirstSync(app: MukkeApp) {
    val error by app.repository.syncError.collectAsStateWithLifecycle()
    Column(
        Modifier.fillMaxSize().background(LocalPalette.current.background).systemBarsPadding(),
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        if (error == null) {
            Spinner()
            Text("Loading your library", Modifier.padding(top = 16.dp), LocalPalette.current.mutedForeground)
        } else {
            EmptyState(Lucide.CloudOff, "Couldn't load your library", error.orEmpty())
            Pill("Try again", { app.attempt { app.repository.sync() } })
        }
    }
}

@Composable
private fun LibraryShell(app: MukkeApp, account: Account, library: Library) {
    val nav = rememberNavController()
    val scope = rememberCoroutineScope()
    val ui = remember { Ui(app, nav, scope) }
    val downloads by app.downloads.state.collectAsStateWithLifecycle()
    val playback by app.playback.state.collectAsStateWithLifecycle()
    val online by app.api.online.collectAsStateWithLifecycle()
    val similarity by app.similar.available.collectAsStateWithLifecycle()
    val connect by app.playback.connect.devices.collectAsStateWithLifecycle()
    val snackbars = remember { SnackbarHostState() }
    LaunchedEffect(Unit) {
        app.messages.collect { message ->
            snackbars.currentSnackbarData?.dismiss()
            launch { snackbars.showSnackbar(message) }
        }
    }
    CompositionLocalProvider(
        LocalUi provides ui,
        LocalLibrary provides library,
        LocalDownloads provides (downloads ?: remember(library) { DownloadState(library, emptySet(), emptyList()) }),
        LocalPlayback provides playback,
        LocalConnect provides connect,
        LocalOnline provides online,
        LocalSimilarity provides (similarity && online),
        LocalGuest provides account.isGuest,
    ) {
        val track = playback.current?.let { library.tracks[it.trackId] }
        var shown by remember { mutableStateOf(track) }
        if (track != null) shown = track
        LaunchedEffect(track == null) { if (track == null) ui.playerOpen = false }
        val covered = ui.playerOpen && track != null
        val sheetVisible by remember { derivedStateOf { ui.sheet.hidden < 1f } }
        BoxWithConstraints(Modifier.fillMaxSize().background(LocalPalette.current.sidebar)) {
            val wide = maxWidth >= WideWidth
            val panel = ui.panel.takeIf { wide && track != null }
            Column(
                Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                    .then(if (covered) Modifier.clearAndSetSemantics {} else Modifier),
            ) {
                Row(
                    Modifier.weight(1f)
                        .then(if (wide) Modifier.statusBarsPadding().padding(top = 8.dp, end = 8.dp) else Modifier),
                    Arrangement.spacedBy(8.dp),
                ) {
                    if (wide) NavRail(ui)
                    Box(Modifier.weight(1f).then(if (wide) Modifier.clip(FrameShape) else Modifier)) {
                        CompositionLocalProvider(LocalWide provides (wide && panel == null)) { Pages(nav, if (wide) RAIL else TABS) }
                        SnackbarHost(snackbars, Modifier.align(Alignment.BottomCenter))
                    }
                    if (panel != null && track != null) SidePanel(panel, track)
                }
                AnimatedVisibility(!online) { OfflineNotice() }
                AnimatedVisibility(track != null) { shown?.let { MiniPlayer(it, wide) } }
                if (wide) Spacer(Modifier.navigationBarsPadding().height(8.dp)) else TabBar(ui)
            }
            shown?.takeIf { sheetVisible }?.let { track ->
                PlayerSheetHost(ui.sheet) { NowPlaying(track) { ui.playerOpen = false } }
            }
        }
        MenuHost()
        DevicesHost()
        PromptHost()
    }
}

@Composable
private fun Pages(nav: NavHostController, tabs: List<Tab>) = SharedTransitionLayout(
    Modifier.fillMaxSize().clipToBounds().background(LocalPalette.current.background),
) {
    fun NavBackStackEntry.isTab() = tabs.any { destination.hasRoute(it.route::class) }
    CompositionLocalProvider(LocalSharedScope provides this) {
        NavHost(
            nav,
            HomeRoute,
            enterTransition = { pageEnter(targetState.isTab(), back = false) },
            exitTransition = { pageExit(targetState.isTab(), back = false) },
            popEnterTransition = { pageEnter(initialState.isTab(), back = true) },
            popExitTransition = { pageExit(initialState.isTab(), back = true) },
            predictivePopEnterTransition = { pageEnter(initialState.isTab(), back = true) },
            predictivePopExitTransition = { pageExit(initialState.isTab(), back = true) },
        ) {
            page<HomeRoute> { HomeScreen() }
            page<SearchRoute> { SearchScreen() }
            page<LibraryRoute> { LibraryScreen() }
            page<DownloadsRoute> { DownloadsScreen() }
            page<AlbumsRoute> { AlbumsScreen() }
            page<ArtistsRoute> { ArtistsScreen() }
            page<TracksRoute> { TracksScreen() }
            page<PlaylistsRoute> { PlaylistsScreen() }
            page<LikedRoute> { LikedScreen() }
            page<DiscoverRoute> { DiscoverScreen() }
            page<SimilarRoute> { SimilarScreen(it.id) }
            page<HistoryRoute> { HistoryScreen() }
            page<AddMusicRoute> { AddMusicScreen() }
            page<SettingsRoute> { SettingsScreen() }
            page<AdminRoute> { AdminScreen() }
            page<AlbumRoute> { AlbumScreen(it.id, it.hero) }
            page<ArtistRoute> { ArtistScreen(it.id, it.hero) }
            page<PlaylistRoute> { PlaylistScreen(it.id, it.hero) }
        }
    }
}

private inline fun <reified T : Any> NavGraphBuilder.page(crossinline screen: @Composable (T) -> Unit) =
    composable<T> { entry ->
        CompositionLocalProvider(LocalPageScope provides this) { screen(remember(entry) { entry.toRoute<T>() }) }
    }

@Composable
private fun OfflineNotice() {
    val color = LocalPalette.current.mutedForeground
    Row(
        Modifier.fillMaxWidth().padding(top = 8.dp),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        Icon(Lucide.CloudOff, null, Modifier.size(14.dp), color)
        Text("Offline. Downloaded music still plays.", color = color, style = SmallStrong)
    }
}

@Composable
private fun SidePanel(panel: Panel, track: Track) {
    val ui = LocalUi.current
    Column(Modifier.width(320.dp).fillMaxHeight().clip(FrameShape).background(LocalPalette.current.background)) {
        Row(Modifier.padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
            PanelTabs(panel, Modifier.weight(1f))
            IconAction(Lucide.X, "Close side panel", { ui.panel = null })
        }
        PanelContent(panel, track, Modifier.weight(1f).fillMaxWidth())
    }
}

private class Tab(val label: String, val icon: ImageVector, val route: Any, val personal: Boolean = false)

private val HOME = Tab("Home", Lucide.House, HomeRoute)
private val SEARCH = Tab("Search", Lucide.Search, SearchRoute)
private val LIBRARY = Tab("Library", Lucide.LibraryBig, LibraryRoute)
private val DOWNLOADS = Tab("Downloads", Lucide.CircleArrowDown, DownloadsRoute)

private val TABS = listOf(HOME, SEARCH, LIBRARY, DOWNLOADS)
private val RAIL = listOf(
    HOME,
    SEARCH,
    DOWNLOADS,
    Tab("Add", Lucide.CirclePlus, AddMusicRoute, personal = true),
    Tab("Discover", Lucide.Compass, DiscoverRoute, personal = true),
    Tab("Albums", Lucide.Disc3, AlbumsRoute),
    Tab("Artists", Lucide.MicVocal, ArtistsRoute),
    Tab("Tracks", Lucide.Music2, TracksRoute),
    Tab("Playlists", Lucide.ListMusic, PlaylistsRoute, personal = true),
    Tab("Liked", Lucide.Heart, LikedRoute, personal = true),
    Tab("History", Lucide.History, HistoryRoute, personal = true),
)

@Composable
private fun currentTab(ui: Ui, tabs: List<Tab>): Tab {
    val entry by ui.nav.currentBackStackEntryAsState()
    var last by rememberSaveable { mutableIntStateOf(0) }
    val index = tabs.indexOfFirst { entry?.destination?.hasRoute(it.route::class) == true }
    if (index >= 0) last = index
    return tabs[last]
}

private fun Ui.switchTo(tab: Tab) = nav.navigate(tab.route) {
    popUpTo(nav.graph.findStartDestination().id)
    launchSingleTop = true
}

@Composable
private fun TabBar(ui: Ui) {
    val selected = currentTab(ui, TABS)
    Row(Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 8.dp)) {
        TABS.forEach { TabItem(it, it == selected, Modifier.weight(1f)) { ui.switchTo(it) } }
    }
}

@Composable
private fun NavRail(ui: Ui) {
    val selected = currentTab(ui, RAIL)
    val guest = LocalGuest.current
    val similarity = LocalSimilarity.current
    Column(
        Modifier.width(80.dp).fillMaxHeight().verticalScroll(rememberScrollState()),
        Arrangement.spacedBy(8.dp),
    ) {
        RAIL.filterNot { guest && it.personal || !similarity && it.route == DiscoverRoute }.forEach {
            TabItem(it, it == selected, Modifier.fillMaxWidth()) { ui.switchTo(it) }
        }
    }
}

@Composable
private fun TabItem(tab: Tab, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val highlight by animateFloatAsState(if (selected) 1f else 0f, gentle(), label = "tab")
    Column(
        modifier.selectable(selected, remember { MutableInteractionSource() }, null, role = Role.Tab, onClick = onClick)
            .padding(top = 8.dp, bottom = 4.dp),
        Arrangement.spacedBy(2.dp),
        Alignment.CenterHorizontally,
    ) {
        Box(Modifier.width(56.dp).height(28.dp), Alignment.Center) {
            Box(
                Modifier.fillMaxSize().graphicsLayer {
                    alpha = highlight
                    scaleX = lerp(0.5f, 1f, highlight)
                }.background(palette.primary, CircleShape),
            )
            Icon(tab.icon, null, Modifier.size(20.dp), lerp(palette.mutedForeground, palette.primaryForeground, highlight))
        }
        Text(
            tab.label,
            color = lerp(palette.mutedForeground, palette.foreground, highlight),
            style = SmallStrong.copy(fontSize = 11.sp),
        )
    }
}
