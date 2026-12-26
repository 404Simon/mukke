package com.mukke.app.data

import java.io.IOException
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.runInterruptible
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response

val AppJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
}

private val CONNECT_TIMEOUT = 5.seconds
private const val GATEWAY_REFUSED = "The proxy in front of the server refused access. Check the HTTP headers."
private const val UNEXPECTED_ANSWER = "This is not a mukke server"

class ApiException(val status: Int, message: String) : Exception(message)

@Serializable
private data class ErrorBody(val error: ErrorDetail)

@Serializable
private data class ErrorDetail(val message: String)

class Api(private val account: Stored<Account?>, private val gateway: Stored<Gateway?>) {
    private val reachable = MutableStateFlow(true)
    val online: StateFlow<Boolean> = reachable

    val http = OkHttpClient.Builder()
        .connectTimeout(CONNECT_TIMEOUT)
        .addInterceptor(::authorize)
        .addNetworkInterceptor { it.proceed(admit(it.request())) }
        .build()

    fun admit(request: Request) = gateway.value?.admit(request) ?: request

    fun markOffline() {
        reachable.value = false
    }

    fun url(path: String, vararg query: Pair<String, Any>): HttpUrl =
        endpoint(requireNotNull(account.value) { "Signed out" }.server.toHttpUrl(), path, *query)

    fun endpoint(server: HttpUrl, path: String, vararg query: Pair<String, Any>): HttpUrl =
        server.newBuilder().addPathSegments("api/v1/$path")
            .apply { query.forEach { (name, value) -> addQueryParameter(name, value.toString()) } }
            .build()

    suspend inline fun <reified R> get(url: HttpUrl): R =
        execute(Request.Builder().url(url).build()) { AppJson.decodeFromString(it.body.string()) }

    suspend inline fun <reified B, reified R> exchange(method: String, url: HttpUrl, body: B): R =
        execute(request(method, url, AppJson.encodeToString(body))) { AppJson.decodeFromString(it.body.string()) }

    suspend inline fun <reified B> send(method: String, url: HttpUrl, body: B) =
        execute(request(method, url, AppJson.encodeToString(body))) {}

    suspend fun send(method: String, url: HttpUrl) = execute(request(method, url, "")) {}

    fun request(method: String, url: HttpUrl, body: String): Request =
        Request.Builder().url(url).method(method, body.toRequestBody("application/json".toMediaType())).build()

    suspend fun <T> execute(request: Request, read: (Response) -> T): T = runInterruptible(Dispatchers.IO) {
        http.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw ApiException(response.code, errorMessage(response))
            if (response.body.contentType()?.subtype == "html") throw IOException(UNEXPECTED_ANSWER)
            try {
                read(response)
            } catch (error: SerializationException) {
                throw IOException(UNEXPECTED_ANSWER, error)
            }
        }
    }

    private fun errorMessage(response: Response): String = try {
        AppJson.decodeFromString<ErrorBody>(response.body.string()).error.message
    } catch (_: SerializationException) {
        if (response.code == 401 || response.code == 403) GATEWAY_REFUSED else "The server answered with ${response.code}"
    }

    private fun authorize(chain: Interceptor.Chain): Response {
        val request = chain.request()
        val known = account.value ?: return chain.proceed(request)
        if (!request.url.toString().startsWith(known.server)) return chain.proceed(request)
        val token = known.token
        val response = try {
            chain.proceed(
                if (token == null) request
                else request.newBuilder().header("Authorization", "Bearer $token").build(),
            )
        } catch (error: IOException) {
            if (!chain.call().isCanceled() && !Thread.currentThread().isInterrupted) markOffline()
            throw error
        }
        reachable.value = true
        if (token != null && response.code == 401) {
            account.update { if (it?.token == token) it.copy(token = null) else it }
        }
        return response
    }
}
