package com.mukke.app.data

import kotlinx.serialization.Serializable

@Serializable
data class Suggestion(
    val id: String,
    val title: String,
    val artists: List<String>,
    val thumbnailUrl: String? = null,
    val because: String,
)

@Serializable
data class Suggestions(val items: List<Suggestion>, val working: Boolean)

class Discover(private val api: Api) {
    suspend fun suggestions(): Suggestions = api.get(api.url("suggestions"))

    suspend fun refresh() = api.send("POST", api.url("suggestions/refresh"))

    suspend fun add(suggestion: Suggestion) = api.send("POST", api.url("suggestions/${suggestion.id}/add"))

    suspend fun dismiss(suggestion: Suggestion) = api.send("DELETE", api.url("suggestions/${suggestion.id}"))

    fun preview(suggestion: Suggestion) = api.url("suggestions/${suggestion.id}/preview")
}
