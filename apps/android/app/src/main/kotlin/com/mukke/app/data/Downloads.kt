package com.mukke.app.data

import android.content.Context
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

private const val WORK_NAME = "downloads"
private const val MIN_FREE_BYTES = 200L * 1024 * 1024

class DownloadState(val library: Library, val pins: Set<Pin>, downloads: List<Download>) {
    val wanted = pins.flatMap(library::tracksOf).distinctBy(Track::id)
    val obsolete: List<Download>
    val bytes: Long
    val pending: List<Track>
    private val ready: Set<String>

    init {
        val hashes = wanted.associate { it.id to it.contentHash }
        val (current, obsolete) = downloads.partition { hashes[it.trackId] == it.contentHash }
        this.obsolete = obsolete
        bytes = current.sumOf(Download::bytes)
        ready = current.mapTo(HashSet(), Download::trackId)
        pending = wanted.filterNot { it.id in ready }
    }

    fun isReady(track: Track) = track.id in ready

    fun progress(tracks: List<Track>) = if (tracks.isEmpty()) 0f else tracks.count(::isReady).toFloat() / tracks.size
}

enum class DownloadOutcome { DONE, UNREACHABLE, INCOMPLETE }

class Downloads(
    context: Context,
    private val database: MukkeDatabase,
    private val files: MediaFiles,
    library: StateFlow<Library?>,
    private val account: Stored<Account?>,
    private val settings: Stored<Settings>,
    private val online: StateFlow<Boolean>,
    private val scope: CoroutineScope,
) {
    private val dao = database.downloads()
    private val work = WorkManager.getInstance(context)
    private val active = MutableStateFlow(false)
    private val issue = MutableStateFlow<String?>(null)

    val problem: StateFlow<String?> = issue

    val state: StateFlow<DownloadState?> =
        combine(library.filterNotNull(), dao.pins(), dao.downloads()) { current, pins, downloads ->
            DownloadState(current, pins.toSet(), downloads)
        }.flowOn(Dispatchers.Default).stateIn(scope, SharingStarted.Eagerly, null)

    init {
        scope.launch { state.filterNotNull().distinctUntilChangedBy(DownloadState::wanted).collect(::prune) }
        scope.launch {
            combine(state, account.flow, online) { current, account, _ ->
                current?.pending.orEmpty().takeIf { account?.token != null }.orEmpty()
            }.collect { if (it.isNotEmpty() && !active.value) schedule() }
        }
        scope.launch {
            settings.flow.map { it.downloadOnWifiOnly }.distinctUntilChanged().drop(1).collect { schedule() }
        }
    }

    suspend fun toggle(pin: Pin) = if (state.value?.pins.orEmpty().contains(pin)) dao.unpin(pin) else dao.pin(pin)

    suspend fun clear() = dao.unpinAll()

    fun audio(track: Track) = files.audio(track).takeIf { state.value?.isReady(track) == true }

    suspend fun run(onProgress: suspend (DownloadState) -> Unit): DownloadOutcome {
        active.value = true
        issue.value = null
        val failed = mutableSetOf<String>()
        try {
            while (true) {
                val current = state.filterNotNull().first()
                val track = current.pending.firstOrNull { it.id !in failed } ?: break
                if (files.freeBytes < MIN_FREE_BYTES) {
                    issue.value = "Not enough free storage"
                    return DownloadOutcome.INCOMPLETE
                }
                onProgress(current)
                try {
                    download(track, current.library)
                } catch (_: ApiException) {
                    failed += track.id
                }
            }
        } catch (_: IOException) {
            return DownloadOutcome.UNREACHABLE
        } finally {
            active.value = false
        }
        if (failed.isEmpty()) return DownloadOutcome.DONE
        issue.value = "${failed.size} of the tracks could not be downloaded"
        return DownloadOutcome.INCOMPLETE
    }

    private suspend fun download(track: Track, library: Library) {
        files.download(track, library.artworksOf(track))
        dao.put(Download(track.id, track.contentHash, files.audio(track).length()))
        state.filterNotNull().first { track !in it.pending }
    }

    private suspend fun prune(state: DownloadState) {
        dao.delete(state.obsolete)
        files.retain(state.wanted, state.wanted.flatMap(state.library::artworksOf))
    }

    private fun schedule() {
        val network = NetworkRequest.Builder()
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .apply { if (settings.value.downloadOnWifiOnly) addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) }
            .build()
        val fallback = if (settings.value.downloadOnWifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED
        val request = OneTimeWorkRequestBuilder<DownloadWorker>()
            .setConstraints(Constraints.Builder().setRequiredNetworkRequest(network, fallback).build())
            .build()
        work.enqueueUniqueWork(WORK_NAME, ExistingWorkPolicy.REPLACE, request)
    }
}
