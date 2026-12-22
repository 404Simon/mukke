package com.mukke.app.player

import android.app.PendingIntent
import android.content.Intent
import androidx.media3.datasource.DataSourceBitmapLoader
import androidx.media3.session.CacheBitmapLoader
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.mukke.app.MainActivity
import com.mukke.app.R
import com.mukke.app.app
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

class PlaybackService : MediaSessionService() {
    private val scope = MainScope()
    private lateinit var session: MediaSession

    override fun onCreate() {
        super.onCreate()
        val playback = app.playback
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val bitmaps = DataSourceBitmapLoader.Builder(this).setDataSourceFactory(playback.local.dataSources).build()
        session = MediaSession.Builder(this, SessionPlayer(playback.local.players.value, playback))
            .setSessionActivity(open)
            .setBitmapLoader(CacheBitmapLoader(bitmaps))
            .build()
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_logo) },
        )
        scope.launch {
            playback.local.players.drop(1).collect { session.player = SessionPlayer(it, playback) }
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        scope.cancel()
        session.release()
        super.onDestroy()
    }
}
