package com.mukke.app

import com.mukke.app.data.Download
import com.mukke.app.data.DownloadState
import com.mukke.app.data.Pin
import com.mukke.app.data.PinKind
import com.mukke.app.data.PlaylistItem
import com.mukke.app.data.Track
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DownloadStateTest {
    private val library = library(
        tracks = listOf(track("a"), track("b"), track("c", albumId = "other")),
        items = listOf(PlaylistItem("1", "list", "a", "V", 0), PlaylistItem("2", "list", "c", "W", 0)),
    )
    private val album = Pin(PinKind.ALBUM, "album")
    private val playlist = Pin(PinKind.PLAYLIST, "list")

    private fun state(pins: Set<Pin>, vararg downloads: Download) = DownloadState(library, pins, downloads.toList())

    @Test
    fun `overlapping pins want each track once`() {
        val state = state(setOf(album, playlist), Download("a", "hash-a", 10))
        assertEquals(listOf("a", "b", "c"), state.wanted.map(Track::id))
        assertEquals(listOf("b", "c"), state.pending.map(Track::id))
        assertEquals(10, state.bytes)
    }

    @Test
    fun `removing a pin keeps tracks another pin still wants`() {
        val downloads = arrayOf(Download("a", "hash-a", 1), Download("b", "hash-b", 1), Download("c", "hash-c", 1))
        val state = state(setOf(playlist), *downloads)
        assertEquals(listOf("b"), state.obsolete.map(Download::trackId))
        assertTrue(state.pending.isEmpty())
    }

    @Test
    fun `a file replaced on the server is downloaded again`() {
        val state = state(setOf(Pin(PinKind.TRACK, "a")), Download("a", "old", 1))
        assertFalse(state.isReady(track("a")))
        assertEquals(listOf("a"), state.pending.map(Track::id))
        assertEquals(listOf("a"), state.obsolete.map(Download::trackId))
    }

    @Test
    fun `progress counts finished tracks`() {
        val state = state(setOf(album), Download("a", "hash-a", 1))
        assertEquals(0.5f, state.progress(library.tracksOfAlbum("album")))
        assertEquals(0f, state.progress(emptyList()))
    }
}
