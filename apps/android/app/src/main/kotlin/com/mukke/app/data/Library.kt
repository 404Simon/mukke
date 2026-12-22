package com.mukke.app.data

enum class AlbumSort(val label: String) { TITLE("Title"), ARTIST("Artist"), YEAR("Year"), ADDED("Recently added") }

enum class ArtistSort(val label: String) { NAME("Name"), TRACKS("Track count") }

enum class TrackSort(val label: String) {
    TITLE("Title"), ARTIST("Artist"), ALBUM("Album"), DURATION("Duration"), ADDED("Recently added")
}

data class PlaylistEntry(val item: PlaylistItem, val track: Track)

class Library(
    artists: List<Artist>,
    albums: List<Album>,
    tracks: List<Track>,
    playlists: List<Playlist>,
    playlistItems: List<PlaylistItem>,
    likes: List<Like>,
) {
    val artists = artists.associateBy(Artist::id)
    val albums = albums.associateBy(Album::id)
    val tracks = tracks.associateBy(Track::id)
    val playlists = playlists.sortedBy { foldText(it.name) }

    private val playlistsById = playlists.associateBy(Playlist::id)
    private val albumTracks = tracks.groupBy(Track::albumId).mapValues { (_, list) ->
        list.sortedWith(compareBy({ it.discNo }, { it.trackNo ?: Int.MAX_VALUE }, { it.sortTitle }))
    }
    private val artistTracks = tracks.flatMap { track -> track.artistIds.map { it to track } }
        .groupBy({ it.first }, { it.second })
        .mapValues { (_, list) -> list.sortedBy(Track::sortTitle) }
    private val artistAlbums = albums.groupBy(Album::artistId)
        .mapValues { (_, list) -> list.sortedWith(compareBy({ it.year ?: 0 }, { it.sortTitle })) }
    private val playlistEntries = playlistItems
        .sortedWith(compareBy({ it.position }, { it.addedAt }, { it.id }))
        .mapNotNull { item -> this.tracks[item.trackId]?.let { PlaylistEntry(item, it) } }
        .groupBy { it.item.playlistId }
    private val liked = likes.sortedByDescending(Like::createdAt)
        .groupBy(Like::kind, Like::itemId)
        .mapValues { (_, ids) -> ids.toCollection(LinkedHashSet()) }
    private val searchIndex = buildList {
        artists.forEach { add(SearchEntry(SearchHit.OfArtist(it), it.name to 1.0)) }
        albums.forEach {
            add(SearchEntry(SearchHit.OfAlbum(it), it.title to 1.0, artistName(it.artistId) to ARTIST_WEIGHT))
        }
        tracks.forEach {
            add(
                SearchEntry(
                    SearchHit.OfTrack(it),
                    it.title to 1.0,
                    artistNames(it) to ARTIST_WEIGHT,
                    this@Library.albums[it.albumId]?.title.orEmpty() to ALBUM_WEIGHT,
                ),
            )
        }
    }

    val isEmpty get() = tracks.isEmpty()

    fun playlist(id: String) = playlistsById[id]
    fun tracksOfAlbum(id: String) = albumTracks[id].orEmpty()
    fun tracksOfArtist(id: String) = artistTracks[id].orEmpty()
    fun albumsOfArtist(id: String) = artistAlbums[id].orEmpty()
    fun entriesOf(playlistId: String) = playlistEntries[playlistId].orEmpty()
    fun tracksOfPlaylist(id: String) = entriesOf(id).map(PlaylistEntry::track)
    fun artistName(id: String) = artists[id]?.name ?: "Unknown artist"
    fun artistNames(track: Track) = track.artistIds.joinToString { artistName(it) }
    fun artistArtwork(artist: Artist) =
        artist.artworkId ?: albumsOfArtist(artist.id).firstNotNullOfOrNull(Album::artworkId)

    fun artworksOf(track: Track): List<String> =
        (listOf(track.artworkId, albums[track.albumId]?.artworkId) + track.artistIds.map { artists[it]?.artworkId })
            .filterNotNull().distinct()

    fun appearsOn(artistId: String) = tracksOfArtist(artistId).map(Track::albumId).distinct()
        .mapNotNull(albums::get).filter { it.artistId != artistId }

    fun isLiked(kind: LikeKind, id: String) = id in liked[kind].orEmpty()
    fun likedTracks() = liked[LikeKind.TRACK].orEmpty().mapNotNull(tracks::get)
    fun likedAlbums() = liked[LikeKind.ALBUM].orEmpty().mapNotNull(albums::get)
    fun likedArtists() = liked[LikeKind.ARTIST].orEmpty().mapNotNull(artists::get)

    fun tracksOf(pin: Pin): List<Track> = when (pin.kind) {
        PinKind.TRACK -> listOfNotNull(tracks[pin.id])
        PinKind.ALBUM -> tracksOfAlbum(pin.id)
        PinKind.PLAYLIST -> tracksOfPlaylist(pin.id)
        PinKind.LIKED -> likedTracks()
    }

    fun albumsBy(sort: AlbumSort): List<Album> = when (sort) {
        AlbumSort.TITLE -> albums.values.sortedBy { foldText(it.sortTitle) }
        AlbumSort.ARTIST -> albums.values.sortedWith(
            compareBy({ foldText(artists[it.artistId]?.sortName.orEmpty()) }, { foldText(it.sortTitle) }),
        )
        AlbumSort.YEAR -> albums.values.sortedByDescending { it.year ?: 0 }
        AlbumSort.ADDED -> albums.values.sortedByDescending(Album::createdAt)
    }

    fun artistsBy(sort: ArtistSort): List<Artist> = when (sort) {
        ArtistSort.NAME -> artists.values.sortedBy { foldText(it.sortName) }
        ArtistSort.TRACKS -> artists.values.sortedByDescending { tracksOfArtist(it.id).size }
    }

    fun tracksBy(sort: TrackSort): List<Track> = when (sort) {
        TrackSort.TITLE -> sortedByText { it.sortTitle }
        TrackSort.ARTIST -> sortedByText(::artistNames)
        TrackSort.ALBUM -> sortedByText { albums[it.albumId]?.title.orEmpty() }
        TrackSort.DURATION -> tracks.values.sortedBy(Track::durationMs)
        TrackSort.ADDED -> tracks.values.sortedByDescending(Track::addedAt)
    }

    fun search(query: String): List<SearchHit> {
        val tokens = tokenize(query)
        if (tokens.isEmpty()) return emptyList()
        return searchIndex.mapNotNull { entry -> entry.score(tokens)?.let { entry.hit to it } }
            .sortedByDescending { it.second }
            .take(SEARCH_LIMIT)
            .map { it.first }
    }

    private inline fun sortedByText(crossinline text: (Track) -> String) =
        tracks.values.map { foldText(text(it)) to it }.sortedBy { it.first }.map { it.second }
}
