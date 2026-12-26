package com.mukke.app

import android.content.SharedPreferences
import com.mukke.app.data.Album
import com.mukke.app.data.Artist
import com.mukke.app.data.Library
import com.mukke.app.data.Like
import com.mukke.app.data.Playlist
import com.mukke.app.data.PlaylistItem
import com.mukke.app.data.ReplayGain
import com.mukke.app.data.Stored
import com.mukke.app.data.Track
import java.lang.reflect.Proxy
import kotlinx.serialization.KSerializer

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

private inline fun <reified T> fake(crossinline answer: (method: String) -> Any?): T =
    Proxy.newProxyInstance(T::class.java.classLoader, arrayOf(T::class.java)) { self, method, _ ->
        if (method.returnType == T::class.java) self else answer(method.name)
    } as T

fun <T> stored(serializer: KSerializer<T>, value: T): Stored<T> {
    val editor = fake<SharedPreferences.Editor> { null }
    return Stored(fake { if (it == "edit") editor else null }, "key", serializer, value)
}
