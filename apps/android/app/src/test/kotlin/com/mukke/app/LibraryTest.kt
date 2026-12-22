package com.mukke.app

import com.mukke.app.data.Album
import com.mukke.app.data.Like
import com.mukke.app.data.LikeKind
import com.mukke.app.data.PlaylistItem
import com.mukke.app.data.SearchHit
import com.mukke.app.data.Track
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryTest {
    @Test
    fun `album tracks follow disc and track number`() {
        val library = library(
            tracks = listOf(track("c", number = 1, disc = 2), track("b", number = 2), track("a", number = 1), track("d")),
        )
        assertEquals(listOf("a", "b", "d", "c"), library.tracksOfAlbum("album").map(Track::id))
    }

    @Test
    fun `playlists follow item positions and skip missing tracks`() {
        val library = library(
            tracks = listOf(track("a"), track("b")),
            items = listOf(
                PlaylistItem("2", "list", "a", "W", 0),
                PlaylistItem("1", "list", "b", "V", 0),
                PlaylistItem("3", "list", "gone", "A", 0),
            ),
        )
        assertEquals(listOf("b", "a"), library.tracksOfPlaylist("list").map(Track::id))
    }

    @Test
    fun `the latest like comes first`() {
        val library = library(
            tracks = listOf(track("a"), track("b")),
            likes = listOf(Like(LikeKind.TRACK, "a", 1), Like(LikeKind.TRACK, "b", 2)),
        )
        assertEquals(listOf("b", "a"), library.likedTracks().map(Track::id))
        assertTrue(library.isLiked(LikeKind.TRACK, "a"))
    }

    @Test
    fun `search folds accents and needs every word`() {
        val library = library(
            artists = listOf(artist("artist", "Björk")),
            albums = listOf(album("album", title = "Homogenic")),
            tracks = listOf(track("a", title = "Jóga"), track("b", title = "Bachelorette")),
        )
        assertEquals(listOf("a"), library.search("bjork jog").map { (it as SearchHit.OfTrack).track.id })
        assertTrue(library.search("bjork nothing").isEmpty())
        assertTrue(library.search("  ").isEmpty())
    }

    @Test
    fun `search ranks title matches above artist matches`() {
        val library = library(
            artists = listOf(artist("artist", "Night")),
            albums = listOf(album("album", title = "Other"), album("night", artistId = "nobody", title = "Night")),
            tracks = listOf(track("a", title = "Dawn")),
        )
        val hits = library.search("night")
        assertEquals("a", (hits.last() as SearchHit.OfTrack).track.id)
        assertEquals(
            listOf("night"),
            hits.dropLast(2).filterIsInstance<SearchHit.OfAlbum>().map(SearchHit.OfAlbum::album).map(Album::id),
        )
    }
}
