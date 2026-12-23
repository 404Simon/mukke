package com.mukke.app

import com.mukke.app.data.Eternal
import com.mukke.app.data.EternalAnalysis
import com.mukke.app.data.EternalBeat
import com.mukke.app.data.EternalGraph
import com.mukke.app.data.EternalTrack
import com.mukke.app.data.LyricLine
import com.mukke.app.data.Repeat
import com.mukke.app.data.ReplayGain
import com.mukke.app.data.ReplayGainMode
import com.mukke.app.player.Beat
import com.mukke.app.player.PlayTimer
import com.mukke.app.player.PlaybackState
import com.mukke.app.player.QueueItem
import com.mukke.app.player.WalkHistory
import com.mukke.app.player.beatAt
import com.mukke.app.player.crossfadeMs
import com.mukke.app.player.fadeIn
import com.mukke.app.player.fadeOut
import com.mukke.app.player.lastTrack
import com.mukke.app.player.volume
import com.mukke.app.ui.Tone
import com.mukke.app.ui.activeLine
import com.mukke.app.ui.barLevels
import kotlin.math.pow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PlayerTest {
    private var now = 1_000L
    private val timer = PlayTimer { now }

    @Test
    fun `a play counts only the time spent listening`() {
        timer.switchTo(track("a"), completed = false)
        now += 5_000
        timer.setPlaying(true)
        now += 20_000
        timer.setPlaying(false)
        now += 60_000
        timer.setPlaying(true)
        now += 15_000
        val play = timer.switchTo(track("b"), completed = false)
        assertEquals(35_000L, play?.playedMs)
        assertEquals(6_000L, play?.startedAt)
        assertEquals("a", play?.trackId)
    }

    @Test
    fun `a skipped track is not a play`() {
        timer.switchTo(track("a"), completed = false)
        timer.setPlaying(true)
        now += 10_000
        assertNull(timer.switchTo(track("b"), completed = false))
    }

    @Test
    fun `the next track keeps counting without a new play event`() {
        timer.switchTo(track("a"), completed = false)
        timer.setPlaying(true)
        now += 100_000
        assertEquals(true, timer.switchTo(track("b"), completed = true)?.completed)
        now += 40_000
        assertEquals(40_000L, timer.switchTo(null, completed = false)?.playedMs)
    }

    @Test
    fun `replay gain picks the mode and never clips`() {
        val gain = ReplayGain(trackGain = -6.0, trackPeak = 1.0, albumGain = -12.0, albumPeak = 1.0)
        assertEquals(1f, gain.volume(ReplayGainMode.OFF, albumQueue = false))
        assertEquals(0.501f, gain.volume(ReplayGainMode.AUTO, albumQueue = false), 0.001f)
        assertEquals(0.251f, gain.volume(ReplayGainMode.AUTO, albumQueue = true), 0.001f)
        assertEquals(1f, ReplayGain(trackGain = 6.0).volume(ReplayGainMode.TRACK, albumQueue = false))
        assertEquals(0.501f, ReplayGain().volume(ReplayGainMode.AUTO, albumQueue = false), 0.001f)
    }

    @Test
    fun `the active lyric is the last one started`() {
        val lines = listOf(LyricLine("a", 1_000), LyricLine("b", 2_000), LyricLine("c", 3_000))
        assertEquals(-1, activeLine(lines, 500))
        assertEquals(1, activeLine(lines, 2_999))
    }

    @Test
    fun `waveform bars keep the loudest slice`() {
        assertEquals(listOf(1f, 0.08f), barLevels(byteArrayOf(0, -1, 0, 0), 2))
        assertEquals(listOf(0.08f), barLevels(null, 1))
    }

    @Test
    fun `tones match the web app`() {
        assertEquals(Tone.Neutral, Tone.of(IntArray(4) { 0xFF808080.toInt() }))
        val red = Tone.of(IntArray(4) { 0xFFFF0000.toInt() })
        assertEquals(29f, red.hue, 1f)
        assertEquals(1f, red.strength)
        assertEquals(97f, Tone.of("a").hue)
    }

    @Test
    fun `autoplay waits for the last song`() {
        val queue = listOf(QueueItem("a", 0), QueueItem("b", 1))
        val last = PlaybackState(queue, index = 1, playing = true)
        assertEquals("b", last.lastTrack)
        assertNull(last.copy(index = 0).lastTrack)
        assertNull(last.copy(playing = false).lastTrack)
        assertNull(last.copy(repeat = Repeat.ALL).lastTrack)
        assertNull(last.copy(eternal = Eternal(true)).lastTrack)
        assertNull(PlaybackState(playing = true).lastTrack)
    }

    @Test
    fun `a crossfade never covers more than half a track`() {
        assertEquals(5_000L, crossfadeMs(5_000, 180_000, 200_000))
        assertEquals(1_000L, crossfadeMs(5_000, 180_000, 2_000))
        assertEquals(1_000L, crossfadeMs(5_000, 2_000, 180_000))
    }

    @Test
    fun `a crossfade keeps the loudness constant`() {
        listOf(0f, 0.3f, 0.5f, 1f).forEach { progress ->
            val power = fadeIn(progress).pow(2) + fadeOut(progress).pow(2)
            assertEquals(1f, power, 0.001f)
        }
    }

    @Test
    fun `an endless stream maps back to the song`() {
        val history = WalkHistory()
        assertNull(history.sourcePosition(0))
        history.add(Beat(4, null, startMs = 0, sourceMs = 2_000, durationMs = 500))
        history.add(Beat(1, 5, startMs = 500, sourceMs = 500, durationMs = 500))
        assertEquals(2_250L, history.sourcePosition(250))
        assertEquals(500L, history.sourcePosition(500))
        assertEquals(1_000L, history.sourcePosition(9_000))
        assertEquals(5, history.at(700)?.jumpedFrom)
    }

    @Test
    fun `the beat map follows the song before it loops`() {
        val beats = listOf(EternalBeat(0.5, 0.5), EternalBeat(1.0, 0.5))
        val track = EternalTrack(EternalAnalysis(120f, beats), EternalGraph(listOf(emptyList(), emptyList())))
        assertEquals(0, track.beatAt(0)?.index)
        assertEquals(0, track.beatAt(999)?.index)
        assertEquals(1, track.beatAt(1_000)?.index)
        assertEquals(1, track.beatAt(60_000)?.index)
    }
}
