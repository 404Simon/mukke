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
import com.mukke.app.data.Api
import com.mukke.app.data.ApiException
import com.mukke.app.data.Downloads
import com.mukke.app.data.LibraryRepository
import com.mukke.app.data.MediaFiles
import com.mukke.app.data.MukkeDatabase
import com.mukke.app.data.Session
import com.mukke.app.data.Settings
import com.mukke.app.data.Stored
import com.mukke.app.player.Playback
import com.mukke.app.player.SavedPosition
import com.mukke.app.player.SavedQueue
import com.mukke.app.ui.Artwork
import com.mukke.app.ui.Tones
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.nullable
import kotlinx.serialization.builtins.serializer

val Context.app get() = applicationContext as MukkeApp

class MukkeApp : Application(), SingletonImageLoader.Factory {
    private val preferences by lazy { getSharedPreferences("mukke", MODE_PRIVATE) }
    val scope: CoroutineScope = MainScope()
    val messages = MutableSharedFlow<String>(extraBufferCapacity = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    val account by lazy { Stored(preferences, "account", Account.serializer().nullable, null) }
    val settings by lazy { Stored(preferences, "settings", Settings.serializer(), Settings()) }
    val history by lazy { Stored(preferences, "history", ListSerializer(String.serializer()), emptyList()) }
    val api by lazy { Api(account) }
    val files by lazy { MediaFiles(filesDir.resolve("media"), api) }
    val repository by lazy { LibraryRepository(api, database, account, history, scope) }
    val downloads by lazy {
        Downloads(this, database, files, repository.library, account, settings, api.online, scope)
    }
    val playback by lazy {
        Playback(
            this, api, files, downloads, repository, settings,
            Stored(preferences, "queue", SavedQueue.serializer(), SavedQueue()),
            Stored(preferences, "position", SavedPosition.serializer(), SavedPosition()),
            scope,
        ) { messages.tryEmit(it) }
    }
    val session by lazy { Session(api, account, ::wipe) }
    val tones by lazy { Tones(this) }

    private val database by lazy { Room.databaseBuilder(this, MukkeDatabase::class.java, "mukke.db").build() }

    override fun onCreate() {
        super.onCreate()
        downloads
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

    private suspend fun wipe() {
        playback.clear()
        downloads.clear()
        repository.clear()
        SingletonImageLoader.get(this).run {
            memoryCache?.clear()
            diskCache?.clear()
        }
    }
}
