package com.mukke.app.player

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import androidx.core.net.toUri
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.Util
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.ShuffleOrder.UnshuffledShuffleOrder
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.mukke.app.data.Api
import com.mukke.app.data.Downloads
import com.mukke.app.data.Library
import com.mukke.app.data.LibraryRepository
import com.mukke.app.data.MediaFiles
import com.mukke.app.data.Settings
import com.mukke.app.data.Stored
import com.mukke.app.data.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

private const val SCHEME = "mukke"
private const val NOTIFICATION_ARTWORK_SIZE = 512
private const val NOT_AVAILABLE = "Not downloaded, and the server can't be reached"
private const val SKIPS_BEFORE_GIVING_UP = 3

private val POSITION_EVENTS = intArrayOf(
    Player.EVENT_TIMELINE_CHANGED,
    Player.EVENT_MEDIA_ITEM_TRANSITION,
    Player.EVENT_POSITION_DISCONTINUITY,
    Player.EVENT_IS_PLAYING_CHANGED,
    Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED,
    Player.EVENT_REPEAT_MODE_CHANGED,
)

@Serializable
data class QueueItem(val trackId: String, val order: Int) {
    val key get() = "$trackId/$order"
}

@Serializable
data class SavedQueue(val items: List<QueueItem> = emptyList(), val label: String? = null)

@Serializable
data class SavedPosition(
    val index: Int = 0,
    val positionMs: Long = 0,
    val shuffle: Boolean = false,
    val repeat: Int = Player.REPEAT_MODE_OFF,
)

data class PlaybackState(
    val queue: List<QueueItem> = emptyList(),
    val index: Int = 0,
    val playing: Boolean = false,
    val buffering: Boolean = false,
    val label: String? = null,
    val shuffle: Boolean = false,
    val repeat: Int = Player.REPEAT_MODE_OFF,
) {
    val current get() = queue.getOrNull(index)
}

class Playback(
    private val context: Context,
    private val api: Api,
    private val files: MediaFiles,
    private val downloads: Downloads,
    private val repository: LibraryRepository,
    private val settings: Stored<Settings>,
    private val savedQueue: Stored<SavedQueue>,
    private val savedPosition: Stored<SavedPosition>,
    private val scope: CoroutineScope,
    private val showMessage: (String) -> Unit,
) : Player.Listener {
    val dataSources: DataSource.Factory = ResolvingDataSource.Factory(
        DefaultDataSource.Factory(context, OkHttpDataSource.Factory(api.http)),
    ) { it.withUri(resolve(it.uri)) }

    val player: ExoPlayer = ExoPlayer.Builder(context)
        .setMediaSourceFactory(
            DefaultMediaSourceFactory(
                dataSources,
                DefaultExtractorsFactory().setConstantBitrateSeekingEnabled(true),
            ),
        )
        .setAudioAttributes(
            AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),
            true,
        )
        .setHandleAudioBecomingNoisy(true)
        .setWakeMode(C.WAKE_MODE_NETWORK)
        .build()

    private val mutableState = MutableStateFlow(PlaybackState())
    private val timer = PlayTimer(System::currentTimeMillis)
    private var service: ListenableFuture<MediaController>? = null
    private var failures = 0
    private var countedKey: String? = null

    val state: StateFlow<PlaybackState> = mutableState

    private val library: Library? get() = repository.library.value

    init {
        player.setShuffleOrder(UnshuffledShuffleOrder(0))
        player.addListener(this)
        scope.launch {
            restore(repository.library.filterNotNull().first())
            combine(settings.flow, repository.library) { _, _ -> }.collect { applyReplayGain() }
        }
    }

    fun canPlay(track: Track) = api.online.value || downloads.audio(track) != null

    fun play(tracks: List<Track>, label: String) = start(tracks, label, shuffle = false) { it.firstOrNull() }

    fun playFrom(tracks: List<Track>, index: Int, label: String) =
        start(tracks, label, shuffle = false) { playable -> playable.find { it.index == index } }

    fun shuffle(tracks: List<Track>, label: String) = start(tracks, label, shuffle = true) { it.randomOrNull() }

    fun playNext(tracks: List<Track>) = enqueue(tracks, player.currentMediaItemIndex + 1, "Playing next")

    fun addToQueue(tracks: List<Track>) = enqueue(tracks, player.mediaItemCount, "Added to queue")

    fun toggle() = if (state.value.playing) player.pause() else resume()

    fun jump(index: Int) {
        player.seekToDefaultPosition(index)
        resume()
    }

    fun next() {
        player.seekToNext()
        player.prepare()
    }

    fun previous() {
        player.seekToPrevious()
        player.prepare()
    }

    fun toggleShuffle() {
        player.shuffleModeEnabled = !player.shuffleModeEnabled
    }

    fun cycleRepeat() {
        player.repeatMode = when (player.repeatMode) {
            Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL
            Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE
            else -> Player.REPEAT_MODE_OFF
        }
    }

    fun clear() {
        player.stop()
        player.clearMediaItems()
    }

    override fun onEvents(player: Player, events: Player.Events) {
        val queue = if (events.contains(Player.EVENT_TIMELINE_CHANGED)) queueItems() else state.value.queue
        mutableState.value = PlaybackState(
            queue = queue,
            index = player.currentMediaItemIndex,
            playing = player.playWhenReady && player.playbackState in listOf(Player.STATE_READY, Player.STATE_BUFFERING),
            buffering = player.playWhenReady && player.playbackState == Player.STATE_BUFFERING,
            label = player.playlistMetadata.title?.toString(),
            shuffle = player.shuffleModeEnabled,
            repeat = player.repeatMode,
        )
        if (events.contains(Player.EVENT_TIMELINE_CHANGED)) savedQueue.update { SavedQueue(queue, state.value.label) }
        if (events.containsAny(*POSITION_EVENTS)) savePosition()
    }

    override fun onTimelineChanged(timeline: Timeline, reason: Int) {
        if (reason == Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED) applyReplayGain()
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
        timer.setPlaying(isPlaying)
        if (!isPlaying) return
        failures = 0
        if (countedKey == null) record(player.currentMediaItem, completed = false)
    }

    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
        applyReplayGain()
        if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED && mediaItem != null && isCounting(mediaItem)) return
        val completed = reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO || reason == Player.MEDIA_ITEM_TRANSITION_REASON_REPEAT
        record(mediaItem, completed)
    }

    override fun onPlaybackStateChanged(playbackState: Int) {
        if (playbackState == Player.STATE_ENDED) record(null, completed = true)
    }

    override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) {
        val index = player.currentMediaItemIndex
        val current = player.currentMediaItem ?: return
        val items = List(player.mediaItemCount, player::getMediaItemAt)
        val (before, after) = if (shuffleModeEnabled) {
            emptyList<MediaItem>() to (items - current).shuffled()
        } else {
            val ordered = items.sortedBy { it.queueItem.order }
            val split = ordered.indexOf(current)
            ordered.take(split) to ordered.drop(split + 1)
        }
        player.replaceMediaItems(index + 1, player.mediaItemCount, after)
        player.replaceMediaItems(0, index, before)
    }

    override fun onPlayerError(error: PlaybackException) {
        failures += 1
        val next = nextPlayable()
        if (failures > SKIPS_BEFORE_GIVING_UP || next == null) {
            failures = 0
            showMessage(if (api.online.value) "This track can't be played" else "The server can't be reached")
            return
        }
        player.seekToDefaultPosition(next)
        player.prepare()
    }

    private fun start(
        tracks: List<Track>,
        label: String,
        shuffle: Boolean,
        pick: (List<IndexedValue<Track>>) -> IndexedValue<Track>?,
    ) {
        val playable = tracks.withIndex().filter { canPlay(it.value) }
        val first = pick(playable) ?: return showMessage(NOT_AVAILABLE)
        player.shuffleModeEnabled = false
        player.playlistMetadata = MediaMetadata.Builder().setTitle(label).build()
        player.setMediaItems(playable.map { mediaItem(it.value, it.index) }, playable.indexOf(first), 0)
        player.shuffleModeEnabled = shuffle
        resume()
    }

    private fun nextPlayable() = (player.currentMediaItemIndex + 1 until player.mediaItemCount).firstOrNull { index ->
        library?.tracks?.get(player.getMediaItemAt(index).queueItem.trackId)?.let(::canPlay) == true
    }

    private fun isCounting(item: MediaItem) = item.mediaId == countedKey

    private fun record(next: MediaItem?, completed: Boolean) {
        countedKey = next?.mediaId
        val play = timer.switchTo(next?.let { library?.tracks?.get(it.queueItem.trackId) }, completed) ?: return
        scope.launch { repository.recordPlay(play) }
    }

    private fun resume() {
        if (service == null) {
            val token = SessionToken(context, ComponentName(context, PlaybackService::class.java))
            service = MediaController.Builder(context, token).buildAsync()
        }
        Util.handlePlayButtonAction(player)
    }

    private fun enqueue(tracks: List<Track>, index: Int, message: String) {
        val playable = tracks.filter(::canPlay)
        val nextOrder = (state.value.queue.maxOfOrNull(QueueItem::order) ?: -1) + 1
        player.addMediaItems(
            index.coerceAtMost(player.mediaItemCount),
            playable.mapIndexed { offset, track -> mediaItem(track, nextOrder + offset) },
        )
        showMessage(if (playable.isEmpty()) NOT_AVAILABLE else message)
    }

    private fun applyReplayGain() {
        val tracks = library?.tracks ?: return
        val queue = queueItems()
        val current = tracks[player.currentMediaItem?.queueItem?.trackId] ?: return
        val albumQueue = queue.size > 1 && queue.all { tracks[it.trackId]?.albumId == current.albumId }
        player.volume = current.replayGain.volume(settings.value.replayGain, albumQueue)
    }

    private fun restore(library: Library) {
        val (queue, label) = savedQueue.value
        val position = savedPosition.value
        val items = queue.mapNotNull { item -> library.tracks[item.trackId]?.let { mediaItem(it, item.order) } }
        if (items.size != queue.size || items.isEmpty() || player.mediaItemCount > 0) return
        player.shuffleModeEnabled = position.shuffle
        player.repeatMode = position.repeat
        player.playlistMetadata = MediaMetadata.Builder().setTitle(label).build()
        player.setMediaItems(items, position.index, position.positionMs)
    }

    private fun savePosition() = savedPosition.update {
        SavedPosition(
            player.currentMediaItemIndex,
            player.currentPosition,
            player.shuffleModeEnabled,
            player.repeatMode,
        )
    }

    private fun queueItems() = List(player.mediaItemCount) { player.getMediaItemAt(it).queueItem }

    private val MediaItem.queueItem get() = QueueItem(mediaId.substringBefore('/'), mediaId.substringAfter('/').toInt())

    private fun mediaItem(track: Track, order: Int): MediaItem {
        val metadata = MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(library?.artistNames(track))
            .setAlbumTitle(library?.albums?.get(track.albumId)?.title)
            .setArtworkUri(track.artworkId?.let { "$SCHEME://artwork/$it".toUri() })
            .setDurationMs(track.durationMs)
            .build()
        return MediaItem.Builder()
            .setMediaId(QueueItem(track.id, order).key)
            .setUri("$SCHEME://track/${track.id}")
            .setMediaMetadata(metadata)
            .build()
    }

    private fun resolve(uri: Uri): Uri {
        if (uri.scheme != SCHEME) return uri
        val id = requireNotNull(uri.lastPathSegment)
        if (uri.host == "artwork") {
            return files.artwork(id).takeIf { it.exists() }?.toUri()
                ?: api.url("media/artwork/$id", "size" to NOTIFICATION_ARTWORK_SIZE).toString().toUri()
        }
        val track = library?.tracks?.get(id)
        return track?.let(downloads::audio)?.toUri()
            ?: api.url("media/tracks/$id/original", "h" to track?.contentHash.orEmpty()).toString().toUri()
    }
}
