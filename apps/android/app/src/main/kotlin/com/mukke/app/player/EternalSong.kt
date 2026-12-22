package com.mukke.app.player

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.SeekMap
import androidx.media3.extractor.TrackOutput
import com.mukke.app.data.EternalTrack
import java.io.IOException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.random.Random

private const val BYTES_PER_SAMPLE = 2
private const val SAMPLE_FRAMES = 1024
private const val MAX_WALK_HISTORY = 512

class Beat(val index: Int, val jumpedFrom: Int?, val startMs: Long, val sourceMs: Long, val durationMs: Long)

class WalkHistory {
    private val beats = ArrayDeque<Beat>()

    @Synchronized
    fun clear() = beats.clear()

    @Synchronized
    fun add(beat: Beat) {
        beats += beat
        if (beats.size > MAX_WALK_HISTORY) beats.removeFirst()
    }

    @Synchronized
    fun at(positionMs: Long): Beat? {
        val next = beats.binarySearchBy(positionMs) { it.startMs }
        return beats.getOrNull(if (next >= 0) next else (-next - 2).coerceAtLeast(0))
    }

    fun sourcePosition(positionMs: Long): Long? =
        at(positionMs)?.let { it.sourceMs + (positionMs - it.startMs).coerceIn(0, it.durationMs) }
}

class EternalSong(val trackId: String, path: String, prepared: String, val map: EternalTrack) : AutoCloseable {
    private var handle = EternalCore.openSong(path, prepared)
    private val sampleRate: Int
    private val channels: Int
    private val longestBeat: Int
    val history = WalkHistory()

    init {
        val (rate, channelCount, frames) = EternalCore.describeSong(handle)
        sampleRate = rate
        channels = channelCount
        longestBeat = frames
    }

    fun stream(fromMs: Long) = DataSource.Factory { WalkSource(fromMs) }

    val extractors = ExtractorsFactory { arrayOf(PcmExtractor(sampleRate, channels)) }

    @Synchronized
    override fun close() {
        if (handle != 0L) EternalCore.closeSong(handle)
        handle = 0
    }

    @Synchronized
    private fun startWalk(fromMs: Long): Long {
        if (handle == 0L) throw IOException("The song is closed")
        return EternalCore.startWalk(handle, fromMs / 1000.0, Random.nextLong())
    }

    private inner class WalkSource(private val fromMs: Long) : BaseDataSource(false) {
        private val buffer = ByteBuffer.allocateDirect(longestBeat * channels * BYTES_PER_SAMPLE)
            .order(ByteOrder.nativeOrder()).apply { limit(0) }
        private var walk = 0L
        private var uri: Uri? = null
        private var frames = 0L

        override fun open(dataSpec: DataSpec): Long {
            transferInitializing(dataSpec)
            uri = dataSpec.uri
            history.clear()
            walk = startWalk(fromMs)
            transferStarted(dataSpec)
            return C.LENGTH_UNSET.toLong()
        }

        override fun read(target: ByteArray, offset: Int, length: Int): Int {
            while (!buffer.hasRemaining()) renderBeat()
            val count = minOf(length, buffer.remaining())
            buffer.get(target, offset, count)
            bytesTransferred(count)
            return count
        }

        override fun getUri() = uri

        override fun close() {
            if (walk == 0L) return
            EternalCore.stopWalk(walk)
            walk = 0
            uri = null
            transferEnded()
        }

        private fun renderBeat() {
            val (beat, jumpedFrom, firstFrame, count) = EternalCore.playBeat(walk, buffer.clear() as ByteBuffer)
            buffer.limit(count * channels * BYTES_PER_SAMPLE)
            history.add(
                Beat(beat, jumpedFrom.takeIf { it >= 0 }, toMs(frames), toMs(firstFrame.toLong()), toMs(count.toLong())),
            )
            frames += count
        }

        private fun toMs(frames: Long) = frames * 1000 / sampleRate
    }
}

private class PcmExtractor(private val sampleRate: Int, private val channels: Int) : Extractor {
    private lateinit var track: TrackOutput
    private val sampleBytes = SAMPLE_FRAMES * channels * BYTES_PER_SAMPLE
    private var pending = sampleBytes
    private var frames = 0L

    override fun sniff(input: ExtractorInput) = true

    override fun init(output: ExtractorOutput) {
        track = output.track(0, C.TRACK_TYPE_AUDIO)
        track.format(
            Format.Builder().setSampleMimeType(MimeTypes.AUDIO_RAW).setPcmEncoding(C.ENCODING_PCM_16BIT)
                .setSampleRate(sampleRate).setChannelCount(channels).build(),
        )
        output.endTracks()
        output.seekMap(SeekMap.Unseekable(C.TIME_UNSET))
    }

    override fun read(input: ExtractorInput, seekPosition: PositionHolder): Int {
        pending -= track.sampleData(input, pending, false)
        if (pending == 0) {
            track.sampleMetadata(frames * C.MICROS_PER_SECOND / sampleRate, C.BUFFER_FLAG_KEY_FRAME, sampleBytes, 0, null)
            frames += SAMPLE_FRAMES
            pending = sampleBytes
        }
        return Extractor.RESULT_CONTINUE
    }

    override fun seek(position: Long, timeUs: Long) {
        pending = sampleBytes
        frames = 0
    }

    override fun release() = Unit
}
