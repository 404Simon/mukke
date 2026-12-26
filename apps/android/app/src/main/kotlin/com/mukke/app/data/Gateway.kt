package com.mukke.app.data

import kotlinx.serialization.Serializable
import okhttp3.Headers.Companion.toHeaders
import okhttp3.Request

@Serializable
data class Gateway(val host: String, val headers: Map<String, String>) {
    fun admit(request: Request): Request =
        if (request.url.host != host) request
        else request.newBuilder().apply { headers.forEach { (name, value) -> header(name, value) } }.build()
}

fun headerProblem(headers: Map<String, String>): String? = when {
    headers.keys.any { it.equals("Authorization", ignoreCase = true) } -> "mukke already uses the Authorization header"
    else -> try {
        headers.toHeaders()
        null
    } catch (_: IllegalArgumentException) {
        "A header has an invalid name or value"
    }
}
