package com.mukke.app.player

import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.Player

class SessionPlayer(player: Player, private val playback: Playback) : ForwardingPlayer(player) {
    override fun getCurrentPosition() = playback.local.positionMs

    override fun getContentPosition() = currentPosition

    override fun getBufferedPosition() = super.getBufferedPosition().coerceIn(currentPosition, duration)

    override fun getDuration() = playback.local.durationMs

    override fun getContentDuration() = duration

    override fun isCurrentMediaItemLive() = false

    override fun isCurrentMediaItemDynamic() = false

    override fun isCurrentMediaItemSeekable() = true

    override fun seekTo(positionMs: Long) = playback.seekTo(positionMs)

    override fun seekToNext() = playback.next()

    override fun seekToNextMediaItem() = playback.next()

    override fun seekToPrevious() = playback.previous()

    override fun seekToPreviousMediaItem() = playback.previous()
}
