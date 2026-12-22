package com.mukke.app.player

import android.content.Context
import android.os.Looper
import android.os.SystemClock
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.MediaSource
import kotlin.coroutines.resume
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine

private const val FADE_STEP_MS = 16L
private val ATTRIBUTES =
    AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build()

class Cue(val items: List<MediaItem>, val index: Int, val positionMs: Long, val gain: Float, val fadeMs: Long)

class Deck(
    private val context: Context,
    private val sources: MediaSource.Factory,
    private val scope: CoroutineScope,
    private val listener: Player.Listener,
) {
    private class Voice(val player: ExoPlayer) {
        var gain = 1f
            set(value) {
                field = value
                player.volume = value * fade
            }
        var fade = 1f
            set(value) {
                field = value
                player.volume = gain * value
            }

        fun clear() {
            player.pause()
            player.stop()
            player.clearMediaItems()
            player.pauseAtEndOfMediaItems = false
            fade = 1f
        }
    }

    private var active = newVoice().apply {
        player.setAudioAttributes(ATTRIBUTES, true)
        player.addListener(listener)
    }
    private var standby: Voice? = null
    private var fading: Job? = null
    private val current = MutableStateFlow(active.player)

    val players: StateFlow<ExoPlayer> = current
    val player get() = active.player
    var gain
        get() = active.gain
        set(value) {
            active.gain = value
        }

    suspend fun awaitPosition(positionMs: Long) {
        val player = player
        if (player.currentPosition >= positionMs) return
        suspendCancellableCoroutine { continuation ->
            val message = player.createMessage { _, _ -> if (continuation.isActive) continuation.resume(Unit) }
                .setPosition(player.currentMediaItemIndex, positionMs)
                .setLooper(Looper.getMainLooper())
                .send()
            continuation.invokeOnCancellation { message.cancel() }
        }
    }

    suspend fun swapAt(positionMs: Long, cue: Cue, onSwap: () -> Unit): Boolean {
        settle()
        val next = standby ?: newVoice().also { standby = it }
        var swapped = false
        try {
            next.gain = cue.gain
            next.fade = 0f
            next.player.repeatMode = player.repeatMode
            next.player.playlistMetadata = player.playlistMetadata
            next.player.setMediaItems(cue.items, cue.index, cue.positionMs)
            next.player.prepare()
            if (!awaitReady(next.player)) return false
            awaitPosition(positionMs)
            swapped = true
            swap(next, cue.fadeMs, onSwap)
            return true
        } finally {
            if (!swapped) next.clear()
        }
    }

    private suspend fun awaitReady(player: Player): Boolean = suspendCancellableCoroutine { continuation ->
        val observer = object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_BUFFERING) return
                player.removeListener(this)
                continuation.resume(playbackState == Player.STATE_READY)
            }
        }
        player.addListener(observer)
        continuation.invokeOnCancellation { player.removeListener(observer) }
    }

    fun settle() {
        fading?.cancel() ?: return
        fading = null
        active.fade = 1f
        standby?.clear()
    }

    private fun swap(next: Voice, fadeMs: Long, onSwap: () -> Unit) {
        val previous = active
        val playing = previous.player.playWhenReady
        previous.player.removeListener(listener)
        previous.player.pauseAtEndOfMediaItems = true
        previous.player.setAudioAttributes(ATTRIBUTES, false)
        next.player.setAudioAttributes(ATTRIBUTES, true)
        next.player.playWhenReady = playing
        active = next
        standby = previous
        onSwap()
        next.player.addListener(listener)
        current.value = next.player
        fading = scope.launch {
            val start = SystemClock.elapsedRealtime()
            do {
                val progress = ((SystemClock.elapsedRealtime() - start).toFloat() / fadeMs).coerceAtMost(1f)
                next.fade = fadeIn(progress)
                previous.fade = fadeOut(progress)
                delay(FADE_STEP_MS)
            } while (progress < 1f)
            settle()
        }
    }

    private fun newVoice() = Voice(
        ExoPlayer.Builder(context)
            .setMediaSourceFactory(sources)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build(),
    )
}

fun fadeIn(progress: Float) = sin(progress * PI / 2).toFloat()

fun fadeOut(progress: Float) = cos(progress * PI / 2).toFloat()
