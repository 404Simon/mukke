package com.mukke.app.data

import androidx.room.Embedded
import androidx.room.Entity
import androidx.room.PrimaryKey
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
@Entity(tableName = "artists")
data class Artist(
    @PrimaryKey val id: String,
    val name: String,
    val sortName: String,
    val artworkId: String? = null,
)

@Serializable
@Entity(tableName = "albums")
data class Album(
    @PrimaryKey val id: String,
    val title: String,
    val sortTitle: String,
    val artistId: String,
    val year: Int? = null,
    val releaseType: String? = null,
    val artworkId: String? = null,
    val createdAt: Long,
)

@Serializable
data class ReplayGain(
    val trackGain: Double? = null,
    val trackPeak: Double? = null,
    val albumGain: Double? = null,
    val albumPeak: Double? = null,
)

@Serializable
@Entity(tableName = "tracks")
data class Track(
    @PrimaryKey val id: String,
    val albumId: String,
    val artistIds: List<String>,
    val title: String,
    val sortTitle: String,
    val discNo: Int,
    val trackNo: Int? = null,
    val durationMs: Long,
    val contentHash: String,
    val artworkId: String? = null,
    val hasLyrics: Boolean,
    @Embedded val replayGain: ReplayGain,
    val addedAt: Long,
    val updatedAt: Long,
)

@Serializable
@Entity(tableName = "playlists")
data class Playlist(
    @PrimaryKey val id: String,
    val name: String,
    val description: String,
)

@Serializable
@Entity(tableName = "playlist_items")
data class PlaylistItem(
    @PrimaryKey val id: String,
    val playlistId: String,
    val trackId: String,
    val position: String,
    val addedAt: Long,
)

@Serializable
enum class LikeKind {
    @SerialName("track")
    TRACK,

    @SerialName("album")
    ALBUM,

    @SerialName("artist")
    ARTIST;

    val path = name.lowercase()
}

@Serializable
@Entity(tableName = "likes", primaryKeys = ["kind", "itemId"])
data class Like(val kind: LikeKind, val itemId: String, val createdAt: Long)

enum class PinKind { TRACK, ALBUM, PLAYLIST, LIKED }

@Entity(tableName = "pins", primaryKeys = ["kind", "id"])
data class Pin(val kind: PinKind, val id: String)

@Entity(tableName = "downloads")
data class Download(@PrimaryKey val trackId: String, val contentHash: String, val bytes: Long)

@Entity(tableName = "sync_cursor")
data class SyncCursor(val since: Long, @PrimaryKey val id: Int = 0)

@Serializable
@Entity(tableName = "plays")
data class Play(
    @PrimaryKey val startedAt: Long,
    val trackId: String,
    val playedMs: Long,
    val completed: Boolean,
)

@Serializable
data class User(val id: String, val username: String, val role: String) {
    val isAdmin get() = role == "admin"
}

@Serializable
data class MeResponse(val user: User)

@Serializable
data class Device(
    val id: String,
    val name: String,
    val client: String,
    val lastSeenAt: Long,
    val current: Boolean,
)

@Serializable
data class PasswordChange(val currentPassword: String, val newPassword: String)

@Serializable
data class Account(val server: String, val user: User, val token: String?) {
    val isGuest get() = user.role == "guest"
}

@Serializable
data class LoginRequest(
    val username: String,
    val password: String,
    val deviceName: String,
    val client: String = "android",
)

@Serializable
data class GuestLoginRequest(val pin: String, val deviceName: String, val client: String = "android")

@Serializable
data class LoginResponse(val user: User, val token: String)

@Serializable
data class VersionInfo(val version: String, val eternalCoreVersion: String)

@Serializable
data class Change(val entity: String, val op: String, val id: String, val data: JsonElement? = null)

@Serializable
data class SyncResponse(
    val changes: List<Change>,
    val hasMore: Boolean,
    val nextSince: Long,
    val reset: Boolean,
)

@Serializable
data class HistoryPage(val items: List<HistoryItem>, val nextCursor: String? = null)

@Serializable
data class HistoryItem(
    val id: String,
    val trackId: String,
    val startedAt: Long,
    val playedMs: Long,
    val completed: Boolean,
)

@Serializable
data class TopStat(val id: String, val plays: Int, val playedMs: Long)

@Serializable
data class SongTotal(val songs: Int, val bytes: Long)

@Serializable
data class ActivityPeriod(val days: Int, val liked: SongTotal, val listened: SongTotal, val added: SongTotal)

@Serializable
data class LyricLine(val text: String, val timeMs: Long? = null)

@Serializable
data class Lyrics(val lines: List<LyricLine>, val synced: Boolean)

@Serializable
data class PlaylistBody(val name: String, val description: String)

@Serializable
data class AddItemsBody(val trackIds: List<String>)

@Serializable
data class RemoveItemsBody(val itemIds: List<String>)

@Serializable
data class MoveItemsBody(val itemIds: List<String>, val afterItemId: String?)
