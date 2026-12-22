package com.mukke.app.player

import com.mukke.app.data.Play
import com.mukke.app.data.Track

private const val MIN_LISTEN_MS = 30_000L

class PlayTimer(private val now: () -> Long) {
    private var track: Track? = null
    private var startedAt: Long? = null
    private var listenedMs = 0L
    private var resumedAt: Long? = null

    fun setPlaying(playing: Boolean) {
        resumedAt?.let { listenedMs += now() - it }
        resumedAt = if (playing) now() else null
        startedAt = startedAt ?: resumedAt
    }

    fun switchTo(next: Track?, completed: Boolean): Play? {
        val playing = resumedAt != null
        setPlaying(false)
        val play = track?.let { finished(it, completed) }
        track = next
        startedAt = null
        listenedMs = 0
        if (next != null) setPlaying(playing)
        return play
    }

    private fun finished(track: Track, completed: Boolean): Play? {
        val start = startedAt ?: return null
        if (!completed && listenedMs < minOf(MIN_LISTEN_MS, track.durationMs / 2)) return null
        return Play(start, track.id, listenedMs.coerceAtMost(track.durationMs), completed)
    }
}
