package com.mukke.app.data

import java.io.File
import java.io.IOException
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl
import okhttp3.Request
import okio.buffer
import okio.sink

private const val DOWNLOADED_ARTWORK_SIZE = 1024

class MediaFiles(private val directory: File, private val api: Api, private val settings: Stored<Settings>) {
    init {
        directory.mkdirs()
    }

    val freeBytes get() = directory.usableSpace

    fun audio(track: Track) = file("audio-${track.id}-${track.contentHash}")
    fun artwork(id: String) = file("artwork-$id")
    fun audioUrl(track: Track) = api.url("media/tracks/${track.id}/original", "h" to track.contentHash)

    suspend fun waveform(track: Track): ByteArray = read(fetchWaveform(track))

    suspend fun lyrics(track: Track): Lyrics = AppJson.decodeFromString(read(fetchLyrics(track)).decodeToString())

    suspend fun eternal(track: Track) = read(fetchEternal(track)).decodeToString()

    suspend fun eternalMap(track: Track): EternalTrack =
        eternal(track).let { withContext(Dispatchers.Default) { AppJson.decodeFromString(it) } }

    suspend fun <T> withAudio(track: Track, use: suspend (File) -> T): T = withContext(Dispatchers.IO) {
        val stored = audio(track)
        if (stored.exists()) return@withContext use(stored)
        val temporary = file("playing-${UUID.randomUUID()}")
        try {
            use(fetch(temporary, audioUrl(track)))
        } finally {
            temporary.delete()
        }
    }

    suspend fun download(track: Track, artworkIds: List<String>) {
        artworkIds.forEach { fetch(artwork(it), api.url("media/artwork/$it", "size" to DOWNLOADED_ARTWORK_SIZE)) }
        fetchWaveform(track)
        if (track.hasLyrics) fetchLyrics(track)
        try {
            fetchEternal(track)
        } catch (_: ApiException) {
        }
        fetch(audio(track), audioUrl(track))
    }

    suspend fun retain(tracks: List<Track>, artworkIds: Collection<String>) = withContext(Dispatchers.IO) {
        val names = buildSet {
            tracks.forEach { listOf(audio(it), waveformFile(it), lyricsFile(it), eternalFile(it)).mapTo(this, File::getName) }
            artworkIds.mapTo(this) { artwork(it).name }
        }
        directory.listFiles().orEmpty()
            .filterNot { it.name.substringBefore('.') in names }
            .forEach(File::delete)
    }

    private fun file(name: String) = File(directory, name)
    private fun waveformFile(track: Track) = file("waveform-${track.contentHash}")
    private fun eternalFile(track: Track) =
        file(listOfNotNull("eternal", settings.value.eternalThreshold, track.contentHash).joinToString("-"))
    private fun lyricsFile(track: Track) = file("lyrics-${track.id}-${track.updatedAt}")

    private suspend fun fetchWaveform(track: Track) =
        fetch(waveformFile(track), api.url("media/tracks/${track.id}/waveform", "h" to track.contentHash))

    private suspend fun fetchEternal(track: Track) =
        fetch(eternalFile(track), api.url("media/tracks/${track.id}/eternal", *threshold()))

    private fun threshold() =
        listOfNotNull(settings.value.eternalThreshold?.let { "threshold" to it / 100f }).toTypedArray()

    private suspend fun fetchLyrics(track: Track) = fetch(lyricsFile(track), api.url("tracks/${track.id}/lyrics"))

    private suspend fun read(file: File) = withContext(Dispatchers.IO) { file.readBytes() }

    private suspend fun fetch(target: File, url: HttpUrl): File {
        if (withContext(Dispatchers.IO) { target.exists() }) return target
        val partial = File.createTempFile("${target.name}.", null, directory)
        try {
            api.execute(Request.Builder().url(url).build()) { response ->
                partial.sink().buffer().use { it.writeAll(response.body.source()) }
                if (!partial.renameTo(target)) throw IOException("Could not save ${target.name}")
            }
        } finally {
            partial.delete()
        }
        return target
    }
}
