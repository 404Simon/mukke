@file:OptIn(ExperimentalSerializationApi::class)

package com.mukke.app.data

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator

@Serializable
enum class IngestKind(val label: String) {
    @SerialName("song") SONG("Songs"),
    @SerialName("album") ALBUM("Albums"),
}

@Serializable
@JsonClassDiscriminator("type")
sealed interface IngestSource {
    @Serializable @SerialName("ytmusic")
    data class YouTubeMusic(val kind: IngestKind, val sourceId: String) : IngestSource

    @Serializable @SerialName("url")
    data class Url(val url: String) : IngestSource

    @Serializable @SerialName("upload")
    data object Upload : IngestSource
}

@Serializable
data class InLibrary(val trackId: String? = null, val albumId: String? = null)

@Serializable
data class IngestResult(
    val kind: IngestKind,
    val sourceId: String,
    val title: String,
    val artists: List<String>,
    val album: String? = null,
    val year: Int? = null,
    val durationMs: Long? = null,
    val trackCount: Int? = null,
    val thumbnailUrl: String? = null,
    val inLibrary: InLibrary? = null,
)

@Serializable
enum class IngestStatus(val label: String) {
    @SerialName("queued") QUEUED("Queued"),
    @SerialName("running") RUNNING("Running"),
    @SerialName("done") DONE("Done"),
    @SerialName("failed") FAILED("Failed"),
    @SerialName("duplicate") DUPLICATE("Duplicate"),
    @SerialName("cancelled") CANCELLED("Cancelled"),
}

@Serializable
enum class IngestStage(val label: String) {
    @SerialName("resolve") RESOLVE("Resolving"),
    @SerialName("download") DOWNLOAD("Downloading"),
    @SerialName("match") MATCH("Matching"),
    @SerialName("tag") TAG("Tagging"),
    @SerialName("lyrics") LYRICS("Fetching lyrics"),
    @SerialName("replaygain") REPLAY_GAIN("ReplayGain"),
    @SerialName("dedup") DEDUP("Checking duplicates"),
    @SerialName("import") IMPORT("Importing"),
}

@Serializable
data class IngestJobItem(
    val id: String,
    val title: String,
    val status: IngestStatus,
    val trackId: String? = null,
    val duplicateOf: String? = null,
    val error: String? = null,
)

@Serializable
data class IngestJob(
    val id: String,
    val source: IngestSource,
    val title: String,
    val status: IngestStatus,
    val stage: IngestStage? = null,
    val progress: Float,
    val error: String? = null,
    val playlistId: String? = null,
    val items: List<IngestJobItem>,
    val createdAt: Long,
    val updatedAt: Long,
) {
    val isActive get() = status == IngestStatus.QUEUED || status == IngestStatus.RUNNING
}

@Serializable
data class CreateIngestJob(val source: IngestSource, val playlistId: String?, val force: Boolean? = null)

@Serializable
data object RetryIngestJob

@Serializable
data class IngestJobsPage(val items: List<IngestJob>, val nextCursor: String? = null)

@Serializable
data class IngestAlbumTrack(
    val sourceId: String,
    val title: String,
    val artists: List<String>,
    val durationMs: Long? = null,
    val trackNumber: Int? = null,
)

@Serializable
data class SoundcloudFailure(val title: String, val url: String, val error: String)

@Serializable
data class SoundcloudSync(
    val profile: String? = null,
    val error: String? = null,
    val imported: Int,
    val waiting: Int,
    val failed: List<SoundcloudFailure>,
)

@Serializable
data class ConnectSoundcloud(val profile: String)
