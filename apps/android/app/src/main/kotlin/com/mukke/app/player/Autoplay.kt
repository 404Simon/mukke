package com.mukke.app.player

import com.mukke.app.data.ApiException
import com.mukke.app.data.Repeat
import com.mukke.app.data.Settings
import com.mukke.app.data.Similar
import com.mukke.app.data.Track
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

private const val SEEDS = 5
private const val BATCH = 15

class Autoplay(
    private val playback: Playback,
    private val similar: Similar,
    private val tracks: (List<String>) -> List<Track>,
    settings: Flow<Settings>,
    scope: CoroutineScope,
) {
    init {
        scope.launch {
            combine(playback.local.state, settings, similar.available) { state, settings, available ->
                state.lastTrack.takeIf { available && settings.autoplay }
            }.distinctUntilChanged().collectLatest { if (it != null) extend() }
        }
    }

    private suspend fun extend() {
        val queued = playback.local.state.value.queue.map(QueueItem::trackId)
        try {
            val found = similar.radio(tracks(queued.takeLast(SEEDS)), queued, BATCH)
            if (found.isNotEmpty()) playback.extend(found)
        } catch (_: IOException) {
        } catch (_: ApiException) {
        }
    }
}

val PlaybackState.lastTrack
    get() = current?.trackId.takeIf { playing && index == queue.lastIndex && repeat == Repeat.OFF && !eternal.enabled }
