package com.mukke.app.player

import com.mukke.app.data.AppJson
import com.mukke.app.data.EternalJump
import com.mukke.app.data.EternalTrack
import com.mukke.app.data.MediaFiles
import com.mukke.app.data.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.withContext

class EternalLoop(val track: Track, files: MediaFiles, scope: CoroutineScope) : AutoCloseable {
    private val prepared = scope.async { files.eternal(track) }
    private val opening = scope.async {
        files.withAudio(track) { file ->
            song = EternalSong(track.id, file.path, prepared.await())
        }
    }

    var map: EternalTrack? = null
        private set

    @Volatile
    var song: EternalSong? = null
        private set

    init {
        opening.invokeOnCompletion { error -> if (error != null) song?.close() }
    }

    suspend fun findJumps() {
        val json = prepared.await()
        map = withContext(Dispatchers.Default) { AppJson.decodeFromString<EternalTrack>(json) }
    }

    suspend fun open(): EternalSong {
        opening.await()
        return requireNotNull(song)
    }

    override fun close() {
        prepared.cancel()
        opening.cancel()
        if (opening.isCompleted) song?.close()
    }
}

fun EternalTrack.beatAt(positionMs: Long): Beat? {
    val next = analysis.beats.binarySearchBy(positionMs / 1000.0) { it.start }
    val index = if (next >= 0) next else (-next - 2).coerceAtLeast(0)
    val beat = analysis.beats.getOrNull(index) ?: return null
    val startMs = (beat.start * 1000).toLong()
    return Beat(index, null, startMs, startMs, (beat.duration * 1000).toLong())
}

fun Beat.after(jump: EternalJump?) = if (index == jump?.to) copy(jumpedFrom = jump.from) else this
