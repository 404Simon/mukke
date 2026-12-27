package com.mukke.app.data

import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

private const val PAGE_SIZE = 5000
private const val HISTORY_SIZE = 100
private const val TOP_LENGTH = 10

class LibraryRepository(
    private val api: Api,
    private val database: MukkeDatabase,
    private val account: Stored<Account?>,
    private val history: Stored<List<String>>,
    scope: CoroutineScope,
) {
    private val dao = database.library()
    private val syncing = Mutex()
    private val failure = MutableStateFlow<String?>(null)

    val syncError: StateFlow<String?> = failure

    val library: StateFlow<Library?> = database.invalidationTracker.createFlow(*LIBRARY_TABLES)
        .conflate()
        .map { dao.load() }
        .flowOn(Dispatchers.Default)
        .stateIn(scope, SharingStarted.Eagerly, null)

    val synced: StateFlow<Boolean?> = dao.synced().stateIn(scope, SharingStarted.Eagerly, null)

    suspend fun sync() {
        if (account.value?.token == null) return
        syncing.withLock {
            failure.value = try {
                pull()
                pushPlays()
                pullHistory()
                null
            } catch (_: IOException) {
                "The server can't be reached"
            } catch (error: ApiException) {
                error.message
            }
        }
    }

    suspend fun clear() = syncing.withLock {
        dao.clear()
        database.plays().all().forEach { database.plays().delete(it) }
        history.update { emptyList() }
    }

    suspend fun recordPlay(play: Play) {
        history.update { (listOf(play.trackId) + it).distinct().take(HISTORY_SIZE) }
        if (account.value?.isGuest == false) database.plays().put(play)
    }

    suspend fun setLiked(kind: LikeKind, id: String, liked: Boolean) {
        val like = Like(kind, id, System.currentTimeMillis())
        store(like, liked)
        try {
            api.send(if (liked) "PUT" else "DELETE", api.url("likes/${kind.path}/$id"))
        } catch (error: Exception) {
            store(like, !liked)
            throw error
        }
    }

    suspend fun createPlaylist(name: String): Playlist {
        val playlist = api.exchange<PlaylistBody, Playlist>("POST", api.url("playlists"), PlaylistBody(name, ""))
        sync()
        return playlist
    }

    suspend fun editPlaylist(id: String, name: String, description: String) {
        api.send("PATCH", api.url("playlists/$id"), PlaylistBody(name, description))
        sync()
    }

    suspend fun deletePlaylist(id: String) {
        api.send("DELETE", api.url("playlists/$id"))
        sync()
    }

    suspend fun addToPlaylist(id: String, tracks: List<Track>) {
        api.send("POST", api.url("playlists/$id/items"), AddItemsBody(tracks.map(Track::id)))
        sync()
    }

    suspend fun removeFromPlaylist(item: PlaylistItem) {
        api.send("POST", api.url("playlists/${item.playlistId}/items/remove"), RemoveItemsBody(listOf(item.id)))
        sync()
    }

    suspend fun movePlaylistItem(item: PlaylistItem, after: PlaylistItem?) {
        api.send(
            "POST",
            api.url("playlists/${item.playlistId}/items/move"),
            MoveItemsBody(listOf(item.id), after?.id),
        )
        sync()
    }

    suspend fun plays(before: String?): HistoryPage = api.get(
        if (before == null) api.url("history", "limit" to HISTORY_SIZE)
        else api.url("history", "limit" to HISTORY_SIZE, "before" to before),
    )

    suspend fun top(kind: LikeKind, range: String): List<TopStat> =
        api.get(api.url("stats/top", "kind" to kind.path, "range" to range, "limit" to TOP_LENGTH))

    suspend fun activity(): List<ActivityPeriod> = api.get(api.url("stats/activity"))

    private suspend fun store(like: Like, liked: Boolean) =
        if (liked) dao.put(like) else dao.deleteLike(like.kind, like.itemId)

    private suspend fun pull() {
        val previous = dao.since()
        var since = previous ?: 0
        var reset = false
        val changes = mutableListOf<Change>()
        do {
            val page = api.get<SyncResponse>(api.url("sync", "since" to since, "limit" to PAGE_SIZE))
            reset = reset || page.reset
            changes += page.changes
            since = page.nextSince
        } while (page.hasMore || page.reset)
        if (since != previous || reset) dao.apply(changes, since, reset)
    }

    private suspend fun pushPlays() {
        val plays = database.plays()
        for (play in plays.all()) {
            try {
                api.send("POST", api.url("plays"), play)
            } catch (error: ApiException) {
                if (error.status !in 400..499 || error.status == 401) throw error
            }
            plays.delete(play)
        }
    }

    private suspend fun pullHistory() {
        if (account.value?.isGuest != false) return
        val page = api.get<HistoryPage>(api.url("history", "limit" to HISTORY_SIZE))
        history.update { page.items.map(HistoryItem::trackId).distinct() }
    }
}
