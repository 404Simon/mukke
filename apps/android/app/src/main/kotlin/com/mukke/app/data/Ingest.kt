package com.mukke.app.data

import android.content.ContentResolver
import android.database.Cursor
import android.net.Uri
import android.provider.OpenableColumns
import java.io.IOException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.Request
import okhttp3.RequestBody
import okio.Buffer
import okio.BufferedSink
import okio.ForwardingSink
import okio.buffer
import okio.source

private const val PAGE_SIZE = 100
private val AUDIO = "application/octet-stream".toMediaType()

class Ingest(private val api: Api, private val resolver: ContentResolver) {
    private val current = MutableStateFlow(emptyList<IngestJob>())
    val jobs: StateFlow<List<IngestJob>> = current
    private val older = MutableStateFlow<String?>(null)
    val nextCursor: StateFlow<String?> = older
    private val uploading = MutableStateFlow<Float?>(null)
    val uploadProgress: StateFlow<Float?> = uploading

    fun receive(message: ServerMessage) {
        when (message) {
            is ServerMessage.Job -> store(message.job)
            is ServerMessage.JobRemoved -> forget(message.id)
            else -> return
        }
    }

    suspend fun load() {
        val page = page()
        current.value = page.items
        older.value = page.nextCursor
    }

    suspend fun loadMore() {
        val page = page("cursor" to (older.value ?: return))
        page.items.forEach(::store)
        older.value = page.nextCursor
    }

    private suspend fun page(vararg cursor: Pair<String, Any>): IngestJobsPage =
        api.get(api.url("ingest/jobs", "limit" to PAGE_SIZE, *cursor))

    suspend fun search(query: String, kind: IngestKind): List<IngestResult> =
        api.get(api.url("ingest/search", "q" to query, "kind" to kind.name.lowercase()))

    suspend fun albumTracks(sourceId: String): List<IngestAlbumTrack> = api.get(api.url("ingest/albums/$sourceId"))

    suspend fun add(source: IngestSource, playlistId: String?, force: Boolean = false) =
        store(api.exchange("POST", api.url("ingest/jobs"), CreateIngestJob(source, playlistId, force)))

    suspend fun retry(job: IngestJob) =
        store(api.exchange("POST", api.url("ingest/jobs/${job.id}/retry"), RetryIngestJob))

    suspend fun dismiss(job: IngestJob) {
        api.send("DELETE", api.url("ingest/jobs/${job.id}"))
        forget(job.id)
    }

    suspend fun clearFinished() {
        api.send("DELETE", api.url("ingest/jobs"))
        current.update { jobs -> jobs.filter(IngestJob::isActive) }
    }

    suspend fun upload(files: List<Uri>, playlistId: String?) {
        val form = MultipartBody.Builder().setType(MultipartBody.FORM)
        playlistId?.let { form.addFormDataPart("playlistId", it) }
        files.forEach { form.addFormDataPart("files[]", nameOf(it), FileBody(it)) }
        val body = ProgressBody(form.build(), files.sumOf(::sizeOf)) { uploading.value = it }
        val request = Request.Builder().url(api.url("ingest/uploads")).post(body).build()
        uploading.value = 0f
        try {
            store(api.execute(request) { AppJson.decodeFromString(it.body.string()) })
        } finally {
            uploading.value = null
        }
    }

    suspend fun soundcloud(): SoundcloudSync = api.get(api.url("soundcloud"))

    suspend fun connectSoundcloud(profile: String): SoundcloudSync =
        api.exchange("PUT", api.url("soundcloud"), ConnectSoundcloud(profile))

    suspend fun syncSoundcloud() = api.send("POST", api.url("soundcloud/sync"))

    suspend fun disconnectSoundcloud() = api.send("DELETE", api.url("soundcloud"))

    fun clear() {
        current.value = emptyList()
        older.value = null
    }

    private fun store(job: IngestJob) = current.update { jobs ->
        val known = jobs.find { it.id == job.id }
        if (known != null && known.updatedAt > job.updatedAt) jobs else jobs.filterNot { it.id == job.id } + job
    }

    private fun forget(id: String) = current.update { jobs -> jobs.filterNot { it.id == id } }

    private fun nameOf(file: Uri): String =
        read(file, OpenableColumns.DISPLAY_NAME) { getString(0) } ?: throw IOException("Unreadable file")

    private fun sizeOf(file: Uri): Long = read(file, OpenableColumns.SIZE) { getLong(0) } ?: 0

    private fun <T> read(file: Uri, column: String, value: Cursor.() -> T): T? =
        resolver.query(file, arrayOf(column), null, null, null)?.use { if (it.moveToFirst()) it.value() else null }

    private inner class FileBody(private val file: Uri) : RequestBody() {
        override fun contentType() = AUDIO

        override fun writeTo(sink: BufferedSink) {
            val input = resolver.openInputStream(file) ?: throw IOException("Unreadable file")
            input.source().use(sink::writeAll)
        }
    }
}

private class ProgressBody(
    private val body: RequestBody,
    private val size: Long,
    private val report: (Float) -> Unit,
) : RequestBody() {
    override fun contentType() = body.contentType()

    override fun writeTo(sink: BufferedSink) {
        var sent = 0L
        val counting = object : ForwardingSink(sink) {
            override fun write(source: Buffer, byteCount: Long) {
                super.write(source, byteCount)
                sent += byteCount
                report((sent.toFloat() / size.coerceAtLeast(1)).coerceAtMost(1f))
            }
        }.buffer()
        body.writeTo(counting)
        counting.flush()
    }
}
