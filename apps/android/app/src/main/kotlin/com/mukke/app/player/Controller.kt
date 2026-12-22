package com.mukke.app.player

import com.mukke.app.data.Eternal
import com.mukke.app.data.Repeat
import com.mukke.app.data.Track
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.Serializable

@Serializable
data class QueueItem(val trackId: String, val order: Int) {
    val key get() = "$trackId/$order"
}

enum class EternalStatus { OFF, LOADING, READY, UNAVAILABLE }

data class PlaybackState(
    val queue: List<QueueItem> = emptyList(),
    val index: Int = 0,
    val playing: Boolean = false,
    val buffering: Boolean = false,
    val label: String? = null,
    val shuffle: Boolean = false,
    val repeat: Repeat = Repeat.OFF,
    val eternal: Eternal = Eternal(),
    val eternalStatus: EternalStatus = EternalStatus.OFF,
) {
    val current get() = queue.getOrNull(index)
}

interface Controller {
    val state: StateFlow<PlaybackState>
    val positionMs: Long

    fun play(tracks: List<Track>, label: String, start: Int? = null, shuffle: Boolean = false)
    fun enqueue(tracks: List<Track>, next: Boolean)
    fun remove(index: Int)
    fun move(from: Int, to: Int)
    fun jump(index: Int)
    fun clear()
    fun toggle()
    fun next()
    fun previous()
    fun seekTo(positionMs: Long)
    fun setShuffle(on: Boolean)
    fun setRepeat(mode: Repeat)
    fun setEternal(on: Boolean)
}

interface Engine : Controller {
    fun load(session: PlaybackState, positionMs: Long, play: Boolean)
    fun arrange(order: List<String>, index: Int, shuffle: Boolean)
    fun pause()
    fun resume()
}
