package com.mukke.app.data

import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

private const val DEFAULT_PORT = 4747
private val EXPLICIT_PORT = Regex("""^(\[[^]]+]|[^:/\[]+):\d+""")
private val IPV4 = Regex("""\d+(\.\d+){3}""")
private val LOCAL_SUFFIXES = listOf(".local", ".lan", ".home", ".internal", ".home.arpa")

fun parseServerAddress(input: String): HttpUrl? {
    val address = input.trim()
    val url = if ("://" in address) address.toHttpUrlOrNull() else guessScheme(address)
    return url?.newBuilder()?.query(null)?.fragment(null)?.username("")?.password("")
        ?.encodedPath(url.encodedPath.trimEnd('/') + "/")
        ?.build()
}

private fun guessScheme(address: String): HttpUrl? {
    val plain = "http://$address".toHttpUrlOrNull() ?: return null
    return when {
        !plain.isLocal() -> "https://$address".toHttpUrlOrNull()
        EXPLICIT_PORT.containsMatchIn(address) -> plain
        else -> plain.newBuilder().port(DEFAULT_PORT).build()
    }
}

private fun HttpUrl.isLocal() =
    ':' in host || IPV4.matches(host) || '.' !in host || LOCAL_SUFFIXES.any(host::endsWith)
