package com.mukke.app.data

import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl
import okhttp3.Request
import okio.buffer
import okio.sink

private const val DOWNLOADED_ARTWORK_SIZE = 1024

class MediaFiles(private val directory: File, private val api: Api) {
    init {
        directory.mkdirs()
    }

    val freeBytes get() = directory.usableSpace

    fun audio(track: Track) = file("audio-${track.id}-${track.contentHash}")
    fun artwork(id: String) = file("artwork-$id")

    suspend fun waveform(track: Track): ByteArray = read(fetchWaveform(track))

    suspend fun lyrics(track: Track): Lyrics = AppJson.decodeFromString(read(fetchLyrics(track)).decodeToString())

    suspend fun download(track: Track, artworkIds: List<String>) {
        artworkIds.forEach { fetch(artwork(it), api.url("media/artwork/$it", "size" to DOWNLOADED_ARTWORK_SIZE)) }
        fetchWaveform(track)
        if (track.hasLyrics) fetchLyrics(track)
        fetch(audio(track), api.url("media/tracks/${track.id}/original", "h" to track.contentHash))
    }

    suspend fun retain(tracks: List<Track>, artworkIds: Collection<String>) = withContext(Dispatchers.IO) {
        val names = buildSet {
            tracks.forEach { listOf(audio(it), waveformFile(it), lyricsFile(it)).mapTo(this, File::getName) }
            artworkIds.mapTo(this) { artwork(it).name }
        }
        directory.listFiles().orEmpty()
            .filterNot { it.name.substringBefore('.') in names }
            .forEach(File::delete)
    }

    private fun file(name: String) = File(directory, name)
    private fun waveformFile(track: Track) = file("waveform-${track.contentHash}")
    private fun lyricsFile(track: Track) = file("lyrics-${track.id}-${track.updatedAt}")

    private suspend fun fetchWaveform(track: Track) =
        fetch(waveformFile(track), api.url("media/tracks/${track.id}/waveform", "h" to track.contentHash))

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
