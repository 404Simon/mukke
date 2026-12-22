package com.mukke.app.player

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import androidx.core.net.toUri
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
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.mukke.app.data.Api
import com.mukke.app.data.ApiException
import com.mukke.app.data.AppJson
import com.mukke.app.data.Downloads
import com.mukke.app.data.Eternal
import com.mukke.app.data.Library
import com.mukke.app.data.LibraryRepository
import com.mukke.app.data.MediaFiles
import com.mukke.app.data.Repeat
import com.mukke.app.data.Settings
import com.mukke.app.data.Stored
import com.mukke.app.data.Track
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

private const val SCHEME = "mukke"
private const val ETERNAL = "eternal"
private const val FROM = "from"
private const val NOTIFICATION_ARTWORK_SIZE = 512
private const val NOT_AVAILABLE = "Not downloaded, and the server can't be reached"
private const val SKIPS_BEFORE_GIVING_UP = 3
private const val PREPARE_LEAD_MS = 10_000L
private const val MIN_CROSSFADE_MS = 500L
private const val ETERNAL_LEAD_MS = 1_500L
private const val ETERNAL_FADE_MS = 60L
private const val RESTART_AFTER_MS = 3_000L

private val POSITION_EVENTS = intArrayOf(
    Player.EVENT_TIMELINE_CHANGED,
    Player.EVENT_MEDIA_ITEM_TRANSITION,
    Player.EVENT_POSITION_DISCONTINUITY,
    Player.EVENT_IS_PLAYING_CHANGED,
    Player.EVENT_REPEAT_MODE_CHANGED,
)

@Serializable
data class SavedQueue(val items: List<QueueItem> = emptyList(), val label: String? = null)

@Serializable
data class SavedPosition(
    val index: Int = 0,
    val positionMs: Long = 0,
    val shuffle: Boolean = false,
    val repeat: Repeat = Repeat.OFF,
)

class LocalPlayer(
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
) : Engine, Player.Listener {
    val dataSources: DataSource.Factory = ResolvingDataSource.Factory(
        DefaultDataSource.Factory(context, OkHttpDataSource.Factory(api.http)),
    ) { it.withUri(resolve(it.uri)) }

    private val deck = Deck(context, Sources(), scope, this)
    private val player get() = deck.player
    private val mutableState = MutableStateFlow(PlaybackState())
    private val timer = PlayTimer(System::currentTimeMillis)
    private var service: ListenableFuture<MediaController>? = null
    private var transition: Job? = null
    private var loop: EternalLoop? = null
    private var eternalStatus = EternalStatus.OFF
    private var shuffled = false
    private var failures = 0
    private var countedKey: String? = null

    val players get() = deck.players
    override val state: StateFlow<PlaybackState> = mutableState

    override val positionMs get() = streamedSong()?.history?.sourcePosition(player.currentPosition) ?: player.currentPosition

    val durationMs get() = currentTrack()?.durationMs ?: C.TIME_UNSET

    val eternalMap get() = loop?.takeIf { it.track.id == currentTrack()?.id }?.map
    val eternalBeat get() = player.currentPosition.let { streamedSong()?.history?.at(it) ?: eternalMap?.beatAt(it) }

    private val library: Library? get() = repository.library.value

    init {
        scope.launch {
            restore(repository.library.filterNotNull().first())
            combine(settings.flow, repository.library) { _, _ -> }.collect { deck.gain = gainOf(player.currentMediaItem) }
        }
        scope.launch {
            settings.flow.map { it.crossfadeSeconds }.distinctUntilChanged().drop(1).collect { planTransition() }
        }
    }

    fun canPlay(track: Track) = api.online.value || downloads.audio(track) != null

    override fun play(tracks: List<Track>, label: String, start: Int?, shuffle: Boolean) {
        val playable = tracks.withIndex().filter { canPlay(it.value) }
        val first = when {
            start != null -> playable.find { it.index == start }
            shuffle -> playable.randomOrNull()
            else -> playable.firstOrNull()
        } ?: return showMessage(NOT_AVAILABLE)
        shuffled = false
        load(playable.map { mediaItem(it.value, it.index) }, playable.indexOf(first), 0, label)
        if (shuffle) setShuffle(true)
        resume()
    }

    override fun load(session: PlaybackState, positionMs: Long, play: Boolean) {
        val tracks = library?.tracks ?: return
        val items = session.queue.map { item -> tracks[item.trackId]?.let { mediaItem(it, item.order) } ?: return }
        if (items.isEmpty()) return clear()
        shuffled = session.shuffle
        player.repeatMode = session.repeat.toPlayer()
        setEternal(session.eternal.enabled)
        load(items, session.index, positionMs, session.label)
        if (play) resume() else player.pause()
    }

    override fun arrange(order: List<String>, index: Int, shuffle: Boolean) {
        val tracks = library?.tracks ?: return
        val items = order.mapIndexed { position, id -> tracks[id]?.let { mediaItem(it, position) } ?: return }
        shuffled = shuffle
        replaceAround(items.take(index), items.drop(index + 1))
        publishQueue()
    }

    override fun enqueue(tracks: List<Track>, next: Boolean) {
        val playable = tracks.filter(::canPlay)
        if (playable.isEmpty()) return showMessage(NOT_AVAILABLE)
        val nextOrder = (state.value.queue.maxOfOrNull(QueueItem::order) ?: -1) + 1
        val index = if (next) player.currentMediaItemIndex + 1 else player.mediaItemCount
        player.addMediaItems(
            index.coerceAtMost(player.mediaItemCount),
            playable.mapIndexed { offset, track -> mediaItem(track, nextOrder + offset) },
        )
        publishQueue()
    }

    override fun remove(index: Int) {
        player.removeMediaItem(index)
        publishQueue()
    }

    override fun move(from: Int, to: Int) {
        player.moveMediaItem(from, to)
        publishQueue()
    }

    override fun jump(index: Int) {
        player.seekToDefaultPosition(index)
        resume()
    }

    override fun clear() {
        player.stop()
        player.clearMediaItems()
        publishQueue()
    }

    override fun toggle() = if (state.value.playing) pause() else resume()

    override fun pause() = player.pause()

    override fun resume() {
        if (service == null) {
            val token = SessionToken(context, ComponentName(context, PlaybackService::class.java))
            service = MediaController.Builder(context, token).buildAsync()
        }
        Util.handlePlayButtonAction(player)
    }

    override fun next() {
        player.seekToNextMediaItem()
        player.prepare()
    }

    override fun previous() {
        if (positionMs > RESTART_AFTER_MS || !player.hasPreviousMediaItem()) return seekTo(0)
        player.seekToPreviousMediaItem()
        player.prepare()
    }

    override fun seekTo(positionMs: Long) {
        val current = streamedSong() ?: return player.seekTo(positionMs)
        player.setMediaItems(itemsWith(eternalItem(current, positionMs)), player.currentMediaItemIndex, 0)
        player.prepare()
    }

    override fun setShuffle(on: Boolean) {
        if (shuffled == on) return
        shuffled = on
        val current = player.currentMediaItem
        val items = List(player.mediaItemCount, player::getMediaItemAt)
        if (current != null && on) {
            replaceAround(emptyList(), (items - current).shuffled())
        } else if (current != null) {
            val ordered = items.sortedBy { it.queueItem.order }
            val split = ordered.indexOf(current)
            replaceAround(ordered.take(split), ordered.drop(split + 1))
        }
        publishQueue()
    }

    override fun setRepeat(mode: Repeat) {
        player.repeatMode = mode.toPlayer()
    }

    override fun setEternal(on: Boolean) {
        if (on == (eternalStatus != EternalStatus.OFF)) return
        report(if (on) EternalStatus.LOADING else EternalStatus.OFF)
        planTransition()
    }

    override fun onEvents(player: Player, events: Player.Events) {
        if (events.contains(Player.EVENT_TIMELINE_CHANGED)) publishQueue() else publish(state.value.queue)
        if (events.containsAny(*POSITION_EVENTS)) savePosition()
    }

    override fun onTimelineChanged(timeline: Timeline, reason: Int) {
        if (reason != Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED) return
        deck.gain = gainOf(player.currentMediaItem)
        planTransition()
    }

    override fun onRepeatModeChanged(repeatMode: Int) = planTransition()

    override fun onPositionDiscontinuity(old: Player.PositionInfo, new: Player.PositionInfo, reason: Int) {
        if (reason != Player.DISCONTINUITY_REASON_SEEK) return
        deck.settle()
        planTransition()
    }

    override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
        if (!playWhenReady) deck.settle()
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
        timer.setPlaying(isPlaying)
        if (!isPlaying) return
        failures = 0
        if (countedKey == null) record(player.currentMediaItem, completed = false)
    }

    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
        deck.gain = gainOf(mediaItem)
        if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED && mediaItem != null && isCounting(mediaItem)) return
        val completed = reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO || reason == Player.MEDIA_ITEM_TRANSITION_REASON_REPEAT
        record(mediaItem, completed)
        forgetStreams()
        planTransition()
    }

    override fun onPlaybackStateChanged(playbackState: Int) {
        if (playbackState == Player.STATE_ENDED) record(null, completed = true)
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

    private fun planTransition() {
        val previous = transition
        transition = scope.launch {
            previous?.cancelAndJoin()
            when {
                eternalStatus == EternalStatus.OFF && streamedSong() != null -> leaveEternal()
                eternalStatus == EternalStatus.OFF -> {
                    closeLoop()
                    crossfade()
                }
                streamedSong() == null -> enterEternal()
            }
        }
    }

    private suspend fun crossfade() {
        val fadeMs = settings.value.crossfadeSeconds * 1000L
        val next = player.nextMediaItemIndex
        val duration = currentTrack()?.durationMs ?: return
        if (fadeMs == 0L || next == C.INDEX_UNSET || next == player.currentMediaItemIndex) return
        val length = crossfadeMs(fadeMs, duration, trackOf(player.getMediaItemAt(next))?.durationMs ?: return)
        val fadeAt = duration - length
        deck.awaitPosition(fadeAt - PREPARE_LEAD_MS)
        val remaining = duration - player.currentPosition
        if (length < MIN_CROSSFADE_MS || remaining < MIN_CROSSFADE_MS) return
        val items = List(player.mediaItemCount, player::getMediaItemAt)
        val cue = Cue(items, next, 0, gainOf(items[next]), length.coerceAtMost(remaining))
        deck.swapAt(fadeAt, cue) {
            record(items[next], completed = true)
            onSwapped()
        }
    }

    private suspend fun enterEternal() {
        val track = currentTrack() ?: return
        val loop = loop?.takeIf { it.track.id == track.id } ?: startLoop(track)
        val song = try {
            if (loop.map == null) loop.findJumps()
            report(EternalStatus.READY)
            loop.open()
        } catch (_: IOException) {
            return giveUpLoop()
        } catch (_: ApiException) {
            return giveUpLoop()
        }
        if (!player.isPlaying) return seekWithin(eternalItem(song, player.currentPosition), 0)
        val entry = player.currentPosition + ETERNAL_LEAD_MS
        swapCurrent(eternalItem(song, entry), 0, entry)
    }

    private fun startLoop(track: Track): EternalLoop {
        closeLoop()
        report(EternalStatus.LOADING)
        return EternalLoop(track, files, scope).also { loop = it }
    }

    private fun giveUpLoop() {
        closeLoop()
        report(EternalStatus.UNAVAILABLE)
    }

    private fun closeLoop() {
        loop?.close()
        loop = null
    }

    private suspend fun leaveEternal() {
        val item = mediaItem(currentTrack() ?: return, player.currentMediaItem?.queueItem?.order ?: return)
        val history = streamedSong()?.history
        if (!player.isPlaying) {
            seekWithin(item, positionMs)
        } else {
            val exit = player.currentPosition + ETERNAL_LEAD_MS
            swapCurrent(item, history?.sourcePosition(exit) ?: positionMs, exit)
        }
        closeLoop()
    }

    private suspend fun swapCurrent(item: MediaItem, positionMs: Long, at: Long) {
        val cue = Cue(itemsWith(item), player.currentMediaItemIndex, positionMs, deck.gain, ETERNAL_FADE_MS)
        if (!deck.swapAt(at, cue, ::onSwapped)) seekWithin(item, positionMs)
    }

    private fun onSwapped() {
        publishQueue()
        savePosition()
        planTransition()
    }

    private fun forgetStreams() {
        for (index in 0 until player.mediaItemCount) {
            val item = player.getMediaItemAt(index)
            if (index == player.currentMediaItemIndex || !item.isStream) continue
            player.replaceMediaItem(index, mediaItem(trackOf(item) ?: continue, item.queueItem.order))
        }
    }

    private fun seekWithin(item: MediaItem, positionMs: Long) {
        player.setMediaItems(itemsWith(item), player.currentMediaItemIndex, positionMs)
        player.prepare()
    }

    private fun report(status: EternalStatus) {
        eternalStatus = status
        publish(state.value.queue)
    }

    private fun load(items: List<MediaItem>, index: Int, positionMs: Long, label: String?) {
        deck.settle()
        player.playlistMetadata = MediaMetadata.Builder().setTitle(label).build()
        player.setMediaItems(items, index, positionMs)
        publishQueue()
    }

    private fun replaceAround(before: List<MediaItem>, after: List<MediaItem>) {
        val index = player.currentMediaItemIndex
        player.replaceMediaItems(index + 1, player.mediaItemCount, after)
        player.replaceMediaItems(0, index, before)
    }

    private fun itemsWith(current: MediaItem) = List(player.mediaItemCount) { index ->
        if (index == player.currentMediaItemIndex) current else player.getMediaItemAt(index)
    }

    private fun publishQueue() {
        publish(List(player.mediaItemCount) { player.getMediaItemAt(it).queueItem })
        savedQueue.update { SavedQueue(state.value.queue, state.value.label) }
    }

    private fun publish(queue: List<QueueItem>) {
        mutableState.value = PlaybackState(
            queue = queue,
            index = player.currentMediaItemIndex,
            playing = player.playWhenReady && player.playbackState in listOf(Player.STATE_READY, Player.STATE_BUFFERING),
            buffering = player.playWhenReady && player.playbackState == Player.STATE_BUFFERING,
            label = player.playlistMetadata.title?.toString(),
            shuffle = shuffled,
            repeat = repeatOf(player.repeatMode),
            eternal = Eternal(eternalStatus != EternalStatus.OFF),
            eternalStatus = eternalStatus,
        )
    }

    private fun nextPlayable() = (player.currentMediaItemIndex + 1 until player.mediaItemCount).firstOrNull { index ->
        trackOf(player.getMediaItemAt(index))?.let(::canPlay) == true
    }

    private fun isCounting(item: MediaItem) = item.mediaId == countedKey

    private fun record(next: MediaItem?, completed: Boolean) {
        countedKey = next?.mediaId
        val play = timer.switchTo(trackOf(next), completed) ?: return
        scope.launch { repository.recordPlay(play) }
    }

    private fun gainOf(item: MediaItem?): Float {
        val tracks = library?.tracks ?: return 1f
        val track = trackOf(item) ?: return 1f
        val queue = List(player.mediaItemCount) { trackOf(player.getMediaItemAt(it)) }
        val albumQueue = queue.size > 1 && tracks.isNotEmpty() && queue.all { it?.albumId == track.albumId }
        return track.replayGain.volume(settings.value.replayGain, albumQueue)
    }

    private fun restore(library: Library) {
        val (queue, label) = savedQueue.value
        val position = savedPosition.value
        val items = queue.mapNotNull { item -> library.tracks[item.trackId]?.let { mediaItem(it, item.order) } }
        if (items.size != queue.size || items.isEmpty() || player.mediaItemCount > 0) return
        shuffled = position.shuffle
        player.repeatMode = position.repeat.toPlayer()
        load(items, position.index, position.positionMs, label)
    }

    private fun savePosition() = savedPosition.update {
        SavedPosition(player.currentMediaItemIndex, positionMs, shuffled, repeatOf(player.repeatMode))
    }

    private fun currentTrack() = trackOf(player.currentMediaItem)

    private fun trackOf(item: MediaItem?) = item?.let { library?.tracks?.get(it.queueItem.trackId) }

    private fun streamedSong() = loop?.song?.takeIf { player.currentMediaItem?.isStream == true }

    private val MediaItem.isStream get() = localConfiguration?.uri?.host == ETERNAL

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

    private fun eternalItem(song: EternalSong, fromMs: Long): MediaItem =
        requireNotNull(player.currentMediaItem).buildUpon()
            .setUri("$SCHEME://$ETERNAL/${song.trackId}?$FROM=$fromMs")
            .build()

    private fun resolve(uri: Uri): Uri {
        if (uri.scheme != SCHEME) return uri
        val id = requireNotNull(uri.lastPathSegment)
        if (uri.host == "artwork") {
            return files.artwork(id).takeIf { it.exists() }?.toUri()
                ?: api.url("media/artwork/$id", "size" to NOTIFICATION_ARTWORK_SIZE).toString().toUri()
        }
        val track = library?.tracks?.get(id) ?: throw IOException("Unknown track")
        return downloads.audio(track)?.toUri() ?: files.audioUrl(track).toString().toUri()
    }

    private inner class Sources(
        private val linear: MediaSource.Factory = DefaultMediaSourceFactory(
            dataSources,
            DefaultExtractorsFactory().setConstantBitrateSeekingEnabled(true),
        ),
    ) : MediaSource.Factory by linear {
        override fun createMediaSource(mediaItem: MediaItem): MediaSource {
            val uri = mediaItem.localConfiguration?.uri
            val eternal = loop?.song?.takeIf { uri?.host == ETERNAL } ?: return linear.createMediaSource(mediaItem)
            val from = uri?.getQueryParameter(FROM)?.toLong() ?: 0
            return ProgressiveMediaSource.Factory(eternal.stream(from), eternal.extractors).createMediaSource(mediaItem)
        }
    }
}

fun crossfadeMs(configuredMs: Long, outgoingMs: Long, incomingMs: Long) =
    minOf(configuredMs, outgoingMs / 2, incomingMs / 2)

private fun Repeat.toPlayer() = when (this) {
    Repeat.OFF -> Player.REPEAT_MODE_OFF
    Repeat.ALL -> Player.REPEAT_MODE_ALL
    Repeat.ONE -> Player.REPEAT_MODE_ONE
}

private fun repeatOf(mode: Int) = when (mode) {
    Player.REPEAT_MODE_ALL -> Repeat.ALL
    Player.REPEAT_MODE_ONE -> Repeat.ONE
    else -> Repeat.OFF
}
