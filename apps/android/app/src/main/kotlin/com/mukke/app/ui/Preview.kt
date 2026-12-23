package com.mukke.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import com.mukke.app.MukkeApp
import com.mukke.app.data.Suggestion

private val ATTRIBUTES =
    AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build()

class Preview(private val app: MukkeApp) : Player.Listener {
    private val player = ExoPlayer.Builder(app)
        .setMediaSourceFactory(DefaultMediaSourceFactory(OkHttpDataSource.Factory(app.api.http)))
        .setAudioAttributes(ATTRIBUTES, true)
        .build()
        .also { it.addListener(this) }

    var playing by mutableStateOf<String?>(null)
        private set

    fun toggle(suggestion: Suggestion) {
        if (playing == suggestion.id) return player.stop()
        if (app.playback.state.value.playing) app.playback.toggle()
        player.setMediaItem(MediaItem.fromUri(app.discover.preview(suggestion).toString()))
        player.prepare()
        player.play()
        playing = suggestion.id
    }

    fun stop(suggestion: Suggestion) {
        if (playing == suggestion.id) player.stop()
    }

    fun release() = player.release()

    override fun onPlaybackStateChanged(playbackState: Int) {
        if (playbackState == Player.STATE_ENDED || playbackState == Player.STATE_IDLE) playing = null
    }

    override fun onPlayerError(error: PlaybackException) {
        app.messages.tryEmit("Couldn't play the preview")
    }
}

@Composable
fun rememberPreview(): Preview {
    val app = LocalUi.current.app
    val preview = remember { Preview(app) }
    DisposableEffect(preview) { onDispose(preview::release) }
    return preview
}
