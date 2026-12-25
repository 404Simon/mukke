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
data class Suggestions(val items: List<Suggestion>, val working: Boolean, val refreshedAt: Long? = null)

class Discover(private val api: Api) {
    suspend fun suggestions(seedId: String?): Suggestions {
        val found = fetch(seedId)
        if (seedId == null || found.working || found.refreshedAt != null) return found
        refresh(seedId)
        return fetch(seedId)
    }

    suspend fun refresh(seedId: String?) = api.send("POST", api.url("${path(seedId)}/refresh"))

    private suspend fun fetch(seedId: String?): Suggestions = api.get(api.url(path(seedId)))

    private fun path(seedId: String?) = if (seedId == null) "suggestions" else "tracks/$seedId/suggestions"

    suspend fun add(suggestion: Suggestion) = api.send("POST", api.url("suggestions/${suggestion.id}/add"))

    suspend fun dismiss(suggestion: Suggestion) = api.send("DELETE", api.url("suggestions/${suggestion.id}"))

    fun preview(suggestion: Suggestion) = api.url("suggestions/${suggestion.id}/preview")
}
