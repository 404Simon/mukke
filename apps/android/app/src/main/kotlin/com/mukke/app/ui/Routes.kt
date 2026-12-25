package com.mukke.app.ui

import kotlinx.serialization.Serializable

@Serializable
data object HomeRoute

@Serializable
data object SearchRoute

@Serializable
data object LibraryRoute

@Serializable
data object DownloadsRoute

@Serializable
data object AlbumsRoute

@Serializable
data object ArtistsRoute

@Serializable
data object TracksRoute

@Serializable
data object PlaylistsRoute

@Serializable
data object LikedRoute

@Serializable
data object DiscoverRoute

@Serializable
data object HistoryRoute

@Serializable
data object AddMusicRoute

@Serializable
data object SettingsRoute

@Serializable
data object AdminRoute

@Serializable
data class AlbumRoute(val id: String, val hero: String? = null)

@Serializable
data class ArtistRoute(val id: String, val hero: String? = null)

@Serializable
data class PlaylistRoute(val id: String, val hero: String? = null)

@Serializable
data class SimilarRoute(val id: String)
