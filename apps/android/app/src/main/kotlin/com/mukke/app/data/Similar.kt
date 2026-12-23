package com.mukke.app.data

import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

private const val MAX_SEEDS = 50

@Serializable
private data class SimilarityStatus(val analysed: Int)

@Serializable
private data class RadioRequest(val seeds: List<String>, val exclude: List<String>, val limit: Int)

@Serializable
private data class TrackIds(val trackIds: List<String>)

class Similar(
    private val api: Api,
    private val library: StateFlow<Library?>,
    account: Stored<Account?>,
    scope: CoroutineScope,
) {
    private val found = MutableStateFlow(false)
    val available: StateFlow<Boolean> = found

    init {
        scope.launch {
            combine(account.flow.map { it?.token }, api.online, ::Pair).distinctUntilChanged()
                .collectLatest { (token, online) -> if (token != null && online) refresh() }
        }
    }

    suspend fun closest(track: Track): List<Track> =
        api.get<TrackIds>(api.url("tracks/${track.id}/similar")).resolve()

    suspend fun radio(seeds: List<Track>, exclude: List<String>, limit: Int): List<Track> = api.exchange<_, TrackIds>(
        "POST",
        api.url("radio"),
        RadioRequest(seeds.takeLast(MAX_SEEDS).map(Track::id), exclude, limit),
    ).resolve()

    private fun TrackIds.resolve() = library.value?.tracks.orEmpty().let { tracks -> trackIds.mapNotNull(tracks::get) }

    private suspend fun refresh() {
        try {
            found.value = api.get<SimilarityStatus>(api.url("similarity")).analysed > 0
        } catch (_: IOException) {
        } catch (_: ApiException) {
            found.value = false
        }
    }
}
