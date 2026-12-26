package com.mukke.app.data

import java.io.IOException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.buffer
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.SerializationException
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

private val PING_INTERVAL = 20.seconds
private val MAX_RETRY_DELAY = 15.seconds

class Socket(
    private val api: Api,
    account: Stored<Account?>,
    wanted: Flow<Boolean>,
    private val hello: ClientMessage.Hello,
    scope: CoroutineScope,
) {
    private val client by lazy { api.http.newBuilder().pingInterval(PING_INTERVAL).followRedirects(false).build() }
    private val incoming = MutableSharedFlow<ServerMessage?>(extraBufferCapacity = 64)
    private var socket: WebSocket? = null

    val messages: SharedFlow<ServerMessage?> = incoming

    init {
        scope.launch {
            combine(account.flow.map { it?.token }, wanted) { token, wanted -> token.takeIf { wanted } }
                .distinctUntilChanged()
                .collectLatest { if (it != null) stayConnected() }
        }
    }

    fun send(message: ClientMessage) = socket?.send(AppJson.encodeToString(message)) == true

    private suspend fun stayConnected() {
        var retryDelay = 1.seconds
        while (true) {
            try {
                connection().buffer(Channel.UNLIMITED).catch { if (it !is IOException) throw it }.collect {
                    retryDelay = 1.seconds
                    incoming.emit(it)
                }
            } finally {
                socket = null
                incoming.tryEmit(null)
            }
            delay(retryDelay)
            retryDelay = (retryDelay * 2).coerceAtMost(MAX_RETRY_DELAY)
        }
    }

    private fun connection() = callbackFlow {
        val connecting = client.newWebSocket(
            api.admit(Request.Builder().url(api.url("ws")).build()),
            object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    socket = webSocket
                    webSocket.send(AppJson.encodeToString<ClientMessage>(hello))
                }

                override fun onMessage(webSocket: WebSocket, text: String) {
                    parse(text)?.let(::trySend)
                }

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    webSocket.close(code, null)
                    channel.close()
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    channel.close(if (t is IOException) t else IOException(t))
                }
            },
        )
        awaitClose { connecting.cancel() }
    }

    private fun parse(text: String): ServerMessage? = try {
        AppJson.decodeFromString<ServerMessage>(text)
    } catch (_: SerializationException) {
        null
    }
}
