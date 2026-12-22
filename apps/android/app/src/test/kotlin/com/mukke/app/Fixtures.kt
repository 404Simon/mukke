package com.mukke.app

import com.mukke.app.data.Album
import com.mukke.app.data.Artist
import com.mukke.app.data.Library
import com.mukke.app.data.Like
import com.mukke.app.data.Playlist
import com.mukke.app.data.PlaylistItem
import com.mukke.app.data.ReplayGain
import com.mukke.app.data.Track

fun artist(id: String, name: String = id) = Artist(id, name, name)

fun album(id: String, artistId: String = "artist", title: String = id) =
    Album(id, title, title, artistId, createdAt = 0)

fun track(
    id: String,
    albumId: String = "album",
    title: String = id,
    number: Int? = null,
    disc: Int = 1,
    hash: String = "hash-$id",
    durationMs: Long = 100_000,
) = Track(
    id, albumId, listOf("artist"), title, title, disc, number, durationMs, hash,
    hasLyrics = false, replayGain = ReplayGain(), addedAt = 0, updatedAt = 0,
)

fun library(
    artists: List<Artist> = listOf(artist("artist")),
    albums: List<Album> = listOf(album("album")),
    tracks: List<Track> = emptyList(),
    playlists: List<Playlist> = emptyList(),
    items: List<PlaylistItem> = emptyList(),
    likes: List<Like> = emptyList(),
) = Library(artists, albums, tracks, playlists, items, likes)
