package com.mukke.app.player

import com.mukke.app.data.Repeat
import com.mukke.app.data.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn

class Playback(
    val local: LocalPlayer,
    val connect: Connect,
    scope: CoroutineScope,
    private val showMessage: (String) -> Unit,
) : Controller {
    private val current: Controller get() = if (connect.isRemote) connect else local

    override val state: StateFlow<PlaybackState> =
        combine(connect.devices, connect.state, local.state) { devices, remote, local ->
            if (devices.remote == null) local else remote
        }.stateIn(scope, SharingStarted.Eagerly, local.state.value)

    override val positionMs get() = current.positionMs

    override fun play(tracks: List<Track>, label: String, start: Int?, shuffle: Boolean) {
        current.play(tracks, label, start, shuffle)
        if (current === local) connect.pushQueue()
    }

    override fun enqueue(tracks: List<Track>, next: Boolean) {
        showMessage(if (next) "Playing next" else "Added to queue")
        edit { it.enqueue(tracks, next) }
    }

    fun extend(tracks: List<Track>) = edit { it.enqueue(tracks, next = false) }

    override fun remove(index: Int) = edit { it.remove(index) }

    override fun move(from: Int, to: Int) = edit { it.move(from, to) }

    override fun jump(index: Int) = edit { it.jump(index) }

    override fun clear() = edit(Controller::clear)

    override fun toggle() = current.toggle()

    override fun next() = current.next()

    override fun previous() = current.previous()

    override fun seekTo(positionMs: Long) {
        current.seekTo(positionMs)
        connect.sendState()
    }

    override fun setShuffle(on: Boolean) = both { it.setShuffle(on) }

    override fun setRepeat(mode: Repeat) = both { it.setRepeat(mode) }

    override fun setEternal(on: Boolean) = both { it.setEternal(on) }

    private fun both(change: (Controller) -> Unit) {
        if (!connect.isRemote) change(local)
        change(connect)
    }

    private fun edit(change: (Controller) -> Unit) {
        if (connect.isRemote) return change(connect)
        val mirrored = connect.inSync
        if (mirrored) change(connect)
        change(local)
        if (!mirrored) connect.pushQueue()
    }
}
