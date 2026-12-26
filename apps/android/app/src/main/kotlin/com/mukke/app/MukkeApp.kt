package com.mukke.app

import android.app.Application
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import androidx.core.content.getSystemService
import androidx.room.Room
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.map.Mapper
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import com.mukke.app.data.Account
import com.mukke.app.data.Admin
import com.mukke.app.data.Api
import com.mukke.app.data.ApiException
import com.mukke.app.data.ClientMessage
import com.mukke.app.data.Discover
import com.mukke.app.data.Downloads
import com.mukke.app.data.EternalJump
import com.mukke.app.data.Gateway
import com.mukke.app.data.Ingest
import com.mukke.app.data.LibraryRepository
import com.mukke.app.data.MediaFiles
import com.mukke.app.data.MukkeDatabase
import com.mukke.app.data.ServerMessage
import com.mukke.app.data.Session
import com.mukke.app.data.Settings
import com.mukke.app.data.Similar
import com.mukke.app.data.Socket
import com.mukke.app.data.Stored
import com.mukke.app.player.Autoplay
import com.mukke.app.player.Beat
import com.mukke.app.player.Connect
import com.mukke.app.player.EternalStatus
import com.mukke.app.player.LocalPlayer
import com.mukke.app.player.Playback
import com.mukke.app.player.SavedPosition
import com.mukke.app.player.SavedQueue
import com.mukke.app.player.SystemVolume
import com.mukke.app.ui.Artwork
import com.mukke.app.ui.Tones
import java.io.IOException
import java.util.UUID
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.transformLatest
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.nullable
import kotlinx.serialization.builtins.serializer

private val REPORT_INTERVAL = 10.seconds
private val BEAT_INTERVAL = 100.milliseconds
private val LINGER = 10.minutes

@OptIn(ExperimentalCoroutinesApi::class)
private fun lingering(playing: Flow<Boolean>) = playing.transformLatest {
    if (!it) delay(LINGER)
    emit(it)
}.onStart { emit(false) }

val Context.app get() = applicationContext as MukkeApp

class MukkeApp : Application(), SingletonImageLoader.Factory {
    private val preferences by lazy { getSharedPreferences("mukke", MODE_PRIVATE) }
    val scope: CoroutineScope = MainScope()
    val messages = MutableSharedFlow<String>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    val account by lazy { Stored(preferences, "account", Account.serializer().nullable, null) }
    val gateway by lazy { Stored(preferences, "gateway", Gateway.serializer().nullable, null) }
    val settings by lazy { Stored(preferences, "settings", Settings.serializer(), Settings()) }
    val history by lazy { Stored(preferences, "history", ListSerializer(String.serializer()), emptyList()) }
    val api by lazy { Api(account, gateway) }
    val files by lazy { MediaFiles(filesDir.resolve("media"), api, settings) }
    val repository by lazy { LibraryRepository(api, database, account, history, scope) }
    val downloads by lazy {
        Downloads(this, database, files, repository.library, account, settings, api.online, scope)
    }
    val ingest by lazy { Ingest(api, contentResolver) }
    val admin by lazy { Admin(api) }
    val similar by lazy { Similar(api, repository.library, account, scope) }
    val discover by lazy { Discover(api) }
    val visible = MutableStateFlow(false)
    val playback: Playback by lazy {
        val local = LocalPlayer(
            this, api, files, downloads, repository, settings,
            Stored(preferences, "queue", SavedQueue.serializer(), SavedQueue()),
            Stored(preferences, "position", SavedPosition.serializer(), SavedPosition()),
            scope,
        ) { messages.tryEmit(it) }
        val connect = Connect(deviceId.value, local, SystemVolume(this), System::currentTimeMillis) { socket.send(it) }
        Playback(local, connect, scope) { messages.tryEmit(it) }
    }
    val session by lazy { Session(api, account, gateway, settings, ::wipe) }
    val tones by lazy { Tones(this) }
    private val deviceId by lazy {
        Stored(preferences, "device", String.serializer(), UUID.randomUUID().toString()).also { it.update { id -> id } }
    }
    private val inUse by lazy {
        val playing = lingering(playback.local.state.map { it.playing }.distinctUntilChanged())
        combine(visible, playing) { visible, playing -> visible || playing }.distinctUntilChanged()
    }
    private val socket by lazy {
        Socket(api, account, inUse, ClientMessage.Hello(deviceId.value), scope)
    }

    private val database by lazy { Room.databaseBuilder(this, MukkeDatabase::class.java, "mukke.db").build() }

    override fun onCreate() {
        super.onCreate()
        downloads
        Autoplay(playback, similar, ::tracksOf, settings.flow, scope)
        followServer()
        getSystemService<ConnectivityManager>()?.registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    scope.launch { repository.sync() }
                }

                override fun onLost(network: Network) = api.markOffline()
            },
        )
    }

    override fun newImageLoader(context: Context): ImageLoader = ImageLoader.Builder(context)
        .components {
            add(OkHttpNetworkFetcherFactory(callFactory = { api.http }))
            add(Mapper<Artwork, Any> { artwork, _ ->
                files.artwork(artwork.id).takeIf { it.exists() }
                    ?: api.url("media/artwork/${artwork.id}", "size" to artwork.size).toString()
            })
        }
        .build()

    fun attempt(action: suspend () -> Unit) {
        scope.launch {
            try {
                action()
            } catch (_: IOException) {
                messages.tryEmit("The server can't be reached")
            } catch (error: ApiException) {
                messages.tryEmit(error.message.orEmpty())
            }
        }
    }

    private fun followServer() {
        val connect = playback.connect
        scope.launch {
            socket.messages.collect { message ->
                when (message) {
                    null -> connect.disconnected()
                    ServerMessage.Changed -> repository.sync()
                    is ServerMessage.Blocked -> reportBlocked(message.deviceId)
                    ServerMessage.Logout -> account.update { it?.copy(token = null) }
                    else -> {
                        connect.receive(message)
                        ingest.receive(message)
                        admin.receive(message)
                        if (message is ServerMessage.Welcome) launch { refresh() }
                    }
                }
            }
        }
        scope.launch {
            playback.local.state.distinctUntilChangedBy { listOf(it.playing, it.index, it.current?.trackId, it.eternal) }
                .collect { connect.onEngineChanged() }
        }
        scope.launch {
            playback.local.state.map { it.playing }.distinctUntilChanged().collectLatest { playing ->
                while (playing) {
                    delay(REPORT_INTERVAL)
                    connect.sendState()
                }
            }
        }
        scope.launch {
            playback.local.state.map { it.playing && it.eternalStatus == EternalStatus.READY }.distinctUntilChanged()
                .collectLatest { looping -> if (looping) reportJumps() }
        }
    }

    private suspend fun refresh() {
        try {
            session.refresh()
            if (account.value?.isGuest == false) ingest.load()
        } catch (_: IOException) {
        } catch (_: ApiException) {
        }
    }

    private suspend fun reportJumps() {
        var current: Beat? = null
        while (true) {
            val beat = playback.local.eternalBeat
            if (beat != current) beat?.jumpedFrom?.let { playback.connect.sendState(EternalJump(it, beat.index)) }
            current = beat
            delay(BEAT_INTERVAL)
        }
    }

    private fun tracksOf(ids: List<String>) = repository.library.value?.tracks.orEmpty().let { ids.mapNotNull(it::get) }

    private fun reportBlocked(deviceId: String) {
        val device = playback.connect.devices.value.devices.find { it.id == deviceId }
        val hint = if (device?.client == "web") ". Click once in that browser tab, then try again." else ""
        messages.tryEmit("${device?.name ?: "The device"} couldn't start playing$hint")
    }

    private suspend fun wipe() {
        playback.local.clear()
        ingest.clear()
        admin.clear()
        downloads.clear()
        repository.clear()
        SingletonImageLoader.get(this).run {
            memoryCache?.clear()
            diskCache?.clear()
        }
    }
}
