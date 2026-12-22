package com.mukke.app.data

import androidx.room.Dao
import androidx.room.Database
import androidx.room.Delete
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.RoomDatabase
import androidx.room.Transaction
import androidx.room.TypeConverter
import androidx.room.TypeConverters
import androidx.room.Upsert
import kotlinx.coroutines.flow.Flow

class Converters {
    @TypeConverter
    fun joinIds(ids: List<String>): String = ids.joinToString(",")

    @TypeConverter
    fun splitIds(ids: String): List<String> = if (ids.isEmpty()) emptyList() else ids.split(",")
}

@Database(
    entities = [
        Artist::class, Album::class, Track::class, Playlist::class, PlaylistItem::class, Like::class,
        Pin::class, Download::class, SyncCursor::class, Play::class,
    ],
    version = 1,
    exportSchema = false,
)
@TypeConverters(Converters::class)
abstract class MukkeDatabase : RoomDatabase() {
    abstract fun library(): LibraryDao
    abstract fun downloads(): DownloadDao
    abstract fun plays(): PlayDao
}

val LIBRARY_TABLES = arrayOf("artists", "albums", "tracks", "playlists", "playlist_items", "likes")

@Dao
abstract class LibraryDao {
    @Query("SELECT * FROM artists")
    protected abstract suspend fun artists(): List<Artist>

    @Query("SELECT * FROM albums")
    protected abstract suspend fun albums(): List<Album>

    @Query("SELECT * FROM tracks")
    protected abstract suspend fun tracks(): List<Track>

    @Query("SELECT * FROM playlists")
    protected abstract suspend fun playlists(): List<Playlist>

    @Query("SELECT * FROM playlist_items")
    protected abstract suspend fun playlistItems(): List<PlaylistItem>

    @Query("SELECT * FROM likes")
    protected abstract suspend fun likes(): List<Like>

    @Upsert
    protected abstract suspend fun put(artist: Artist)

    @Upsert
    protected abstract suspend fun put(album: Album)

    @Upsert
    protected abstract suspend fun put(track: Track)

    @Upsert
    protected abstract suspend fun put(playlist: Playlist)

    @Upsert
    protected abstract suspend fun put(item: PlaylistItem)

    @Upsert
    abstract suspend fun put(like: Like)

    @Query("DELETE FROM artists WHERE id = :id")
    protected abstract suspend fun deleteArtist(id: String)

    @Query("DELETE FROM albums WHERE id = :id")
    protected abstract suspend fun deleteAlbum(id: String)

    @Query("DELETE FROM tracks WHERE id = :id")
    protected abstract suspend fun deleteTrack(id: String)

    @Query("DELETE FROM playlists WHERE id = :id")
    protected abstract suspend fun deletePlaylist(id: String)

    @Query("DELETE FROM playlist_items WHERE id = :id")
    protected abstract suspend fun deletePlaylistItem(id: String)

    @Query("DELETE FROM likes WHERE kind = :kind AND itemId = :itemId")
    abstract suspend fun deleteLike(kind: LikeKind, itemId: String)

    @Query("DELETE FROM artists")
    protected abstract suspend fun clearArtists()

    @Query("DELETE FROM albums")
    protected abstract suspend fun clearAlbums()

    @Query("DELETE FROM tracks")
    protected abstract suspend fun clearTracks()

    @Query("DELETE FROM playlists")
    protected abstract suspend fun clearPlaylists()

    @Query("DELETE FROM playlist_items")
    protected abstract suspend fun clearPlaylistItems()

    @Query("DELETE FROM likes")
    protected abstract suspend fun clearLikes()

    @Query("DELETE FROM sync_cursor")
    protected abstract suspend fun clearCursor()

    @Query("SELECT COUNT(*) > 0 FROM sync_cursor")
    abstract fun synced(): Flow<Boolean>

    @Query("SELECT since FROM sync_cursor")
    abstract suspend fun since(): Long?

    @Upsert
    protected abstract suspend fun put(cursor: SyncCursor)

    @Transaction
    open suspend fun load() =
        Library(artists(), albums(), tracks(), playlists(), playlistItems(), likes())

    @Transaction
    open suspend fun clear() {
        clearArtists()
        clearAlbums()
        clearTracks()
        clearPlaylists()
        clearPlaylistItems()
        clearLikes()
        clearCursor()
    }

    @Transaction
    open suspend fun apply(changes: List<Change>, since: Long, reset: Boolean) {
        if (reset) clear()
        changes.forEach { if (it.op == "delete") delete(it) else upsert(it) }
        put(SyncCursor(since))
    }

    private suspend fun upsert(change: Change) {
        val data = change.data ?: return
        when (change.entity) {
            "artist" -> put(AppJson.decodeFromJsonElement(Artist.serializer(), data))
            "album" -> put(AppJson.decodeFromJsonElement(Album.serializer(), data))
            "track" -> put(AppJson.decodeFromJsonElement(Track.serializer(), data))
            "playlist" -> put(AppJson.decodeFromJsonElement(Playlist.serializer(), data))
            "playlistItem" -> put(AppJson.decodeFromJsonElement(PlaylistItem.serializer(), data))
            "like" -> put(AppJson.decodeFromJsonElement(Like.serializer(), data))
        }
    }

    private suspend fun delete(change: Change) {
        when (change.entity) {
            "artist" -> deleteArtist(change.id)
            "album" -> deleteAlbum(change.id)
            "track" -> deleteTrack(change.id)
            "playlist" -> deletePlaylist(change.id)
            "playlistItem" -> deletePlaylistItem(change.id)
            "like" -> deleteLike(
                LikeKind.valueOf(change.id.substringBefore(':').uppercase()),
                change.id.substringAfter(':'),
            )
        }
    }
}

@Dao
interface DownloadDao {
    @Query("SELECT * FROM pins ORDER BY rowid")
    fun pins(): Flow<List<Pin>>

    @Query("SELECT * FROM downloads")
    fun downloads(): Flow<List<Download>>

    @Insert(onConflict = OnConflictStrategy.IGNORE)
    suspend fun pin(pin: Pin)

    @Delete
    suspend fun unpin(pin: Pin)

    @Query("DELETE FROM pins")
    suspend fun unpinAll()

    @Upsert
    suspend fun put(download: Download)

    @Delete
    suspend fun delete(downloads: List<Download>)
}

@Dao
interface PlayDao {
    @Query("SELECT * FROM plays ORDER BY startedAt")
    suspend fun all(): List<Play>

    @Upsert
    suspend fun put(play: Play)

    @Delete
    suspend fun delete(play: Play)
}
