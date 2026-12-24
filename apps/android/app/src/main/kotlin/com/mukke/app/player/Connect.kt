package com.mukke.app.player

import com.mukke.app.data.ClientMessage
import com.mukke.app.data.EnqueueMode
import com.mukke.app.data.Eternal
import com.mukke.app.data.EternalJump
import com.mukke.app.data.OnlineDevice
import com.mukke.app.data.PlaybackSession
import com.mukke.app.data.QueueOp
import com.mukke.app.data.Repeat
import com.mukke.app.data.ServerMessage
import com.mukke.app.data.Track
import com.mukke.app.data.TransportCommand
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

private const val PENDING_MODE_MS = 5_000L

interface Volume {
    var level: Double
}

data class ConnectState(
    val devices: List<OnlineDevice> = emptyList(),
    val selfId: String,
    val activeId: String? = null,
    val volume: Double = 1.0,
) {
    val remote get() = devices.find { it.id == activeId && it.id != selfId }
}

class Connect(
    private val selfId: String,
    private val engine: Engine,
    private val volume: Volume,
    private val now: () -> Long,
    private val send: (ClientMessage) -> Unit,
) : Controller {
    private val connection = MutableStateFlow(ConnectState(selfId = selfId))
    private val remoteState = MutableStateFlow(PlaybackState())
    private var session: PlaybackSession? = null
    private var clockOffset = 0L
    private var claiming = false
    private var wasActive = false
    private var changedOffline = false
    private var lastOp: QueueOp? = null
    private var pendingModes = ClientMessage.SetMode()
    private var pendingUntil = 0L

    val devices: StateFlow<ConnectState> = connection
    override val state: StateFlow<PlaybackState> = remoteState

    private val isActive get() = session?.activeDeviceId == selfId
    val isRemote get() = connection.value.remote != null
    val inSync get() = session?.trackIds == engine.state.value.trackIds

    override val positionMs: Long
        get() {
            val session = session ?: return 0
            val elapsed = if (session.playing) now() + clockOffset - session.positionAt else 0
            return session.positionMs + elapsed.coerceAtLeast(0)
        }

    fun receive(message: ServerMessage) {
        when (message) {
            is ServerMessage.Welcome -> welcome(message)
            is ServerMessage.Session -> follow(message.session)
            is ServerMessage.Conflict -> resolve(message.session)
            is ServerMessage.Devices -> connection.value = connection.value.copy(devices = message.devices)
            is ServerMessage.Command -> if (isActive) obey(message.cmd)
            is ServerMessage.Activate -> activate(message)
            ServerMessage.Deactivate -> engine.pause()
            else -> return
        }
    }

    fun disconnected() {
        wasActive = isActive || wasActive && session == null
        session = null
        claiming = false
        lastOp = null
        publish(emptyList())
    }

    fun onEngineChanged() {
        if (session == null) return
        if (isActive) sendState() else if (engine.state.value.playing) claim()
    }

    fun sendState(jump: EternalJump? = null) {
        if (!isActive) return
        val state = engine.state.value
        send(
            ClientMessage.State(
                engine.positionMs.coerceAtLeast(1),
                state.playing,
                volume.level,
                state.current?.trackId,
                state.eternal.copy(jump = jump),
            ),
        )
    }

    fun transfer(device: OnlineDevice) {
        val playing = if (isRemote) state.value.playing else engine.state.value.playing
        send(ClientMessage.Transfer(device.id, playing))
    }

    fun setVolume(level: Double) = command(TransportCommand.SetVolume(level))

    fun pushQueue() {
        val current = session
        if (current == null) {
            changedOffline = true
            return
        }
        changedOffline = false
        val state = engine.state.value
        if (state.queue.isEmpty()) return queue(QueueOp.Clear)
        if (state.shuffle != current.shuffle) setMode(ClientMessage.SetMode(shuffle = state.shuffle))
        if (state.repeat != current.repeat) setMode(ClientMessage.SetMode(repeat = state.repeat))
        val ordered = state.queue.sortedBy(QueueItem::order)
        queue(QueueOp.PlayQueue(ordered.map(QueueItem::trackId), ordered.indexOf(state.current), state.label))
    }

    override fun play(tracks: List<Track>, label: String, start: Int?, shuffle: Boolean) {
        setShuffle(shuffle)
        val index = start ?: if (shuffle) tracks.indices.random() else 0
        queue(QueueOp.PlayQueue(tracks.map(Track::id), index, label))
        command(TransportCommand.Play)
    }

    override fun enqueue(tracks: List<Track>, next: Boolean) =
        queue(QueueOp.Enqueue(tracks.map(Track::id), if (next) EnqueueMode.NEXT else EnqueueMode.LAST))

    override fun remove(index: Int) = withItem(index) { QueueOp.Remove(listOf(it)) }

    override fun move(from: Int, to: Int) = withItem(from) { QueueOp.Move(it, to) }

    override fun jump(index: Int) {
        queue(QueueOp.Jump(index))
        if (isRemote) command(TransportCommand.Play)
    }

    override fun clear() = queue(QueueOp.Clear)

    override fun toggle() = command(if (state.value.playing) TransportCommand.Pause else TransportCommand.Play)

    override fun next() = command(TransportCommand.Next)

    override fun previous() = command(TransportCommand.Previous)

    override fun seekTo(positionMs: Long) = command(TransportCommand.Seek(positionMs))

    override fun setShuffle(on: Boolean) {
        if (session?.shuffle != on) setMode(ClientMessage.SetMode(shuffle = on))
    }

    override fun setRepeat(mode: Repeat) = setMode(ClientMessage.SetMode(repeat = mode))

    override fun setEternal(on: Boolean) = setMode(ClientMessage.SetMode(eternal = Eternal(on)))

    private fun welcome(message: ServerMessage.Welcome) {
        clockOffset = message.serverTime - now()
        session = message.session
        publish(message.devices)
        val session = message.session ?: return
        val movedAway = wasActive && isRemote && session.playing
        wasActive = false
        when {
            movedAway -> engine.pause()
            isActive && inSync -> sendState()
            engine.state.value.playing -> claim()
            isRemote || changedOffline || session.queue.items.isEmpty() -> return
            else -> engine.load(session.toState(), positionMs, play = false)
        }
    }

    private fun follow(update: PlaybackSession) {
        if (update.version < (session?.version ?: 0)) return
        val wasActive = isActive
        val current = withPendingModes(update)
        session = current
        publish()
        if (isActive) reconcile(current) else if (wasActive) engine.pause()
    }

    private fun resolve(update: PlaybackSession) {
        session = update
        val op = lastOp
        lastOp = null
        if (op != null) queue(op) else follow(update)
    }

    private fun reconcile(session: PlaybackSession) {
        val state = engine.state.value
        if (session.repeat != state.repeat) engine.setRepeat(session.repeat)
        if (session.eternal.enabled != state.eternal.enabled) engine.setEternal(session.eternal.enabled)
        val target = session.trackIds
        val playing = state.current?.trackId
        val movedByOthers = session.positionMs == 0L && target.getOrNull(session.queue.index) != playing
        if (movedByOthers) return engine.load(session.toState(), 0, session.playing || state.playing)
        if (target == state.trackIds && session.shuffle == state.shuffle) return
        val index = session.queue.index.takeIf { target.getOrNull(it) == playing } ?: target.indexOf(playing)
        if (index < 0) engine.load(session.toState(), positionMs, session.playing)
        else engine.arrange(target, index, session.shuffle)
    }

    private fun activate(message: ServerMessage.Activate) {
        val claimed = claiming
        claiming = false
        val current = session?.copy(activeDeviceId = selfId) ?: return
        session = current
        publish()
        if (!claimed) engine.load(current.toState(), message.positionMs, message.play)
        if (claimed || inSync) sendState() else send(ClientMessage.Blocked)
    }

    private fun claim() {
        if (claiming) return
        val takeover = isRemote
        if (!inSync) pushQueue()
        claiming = true
        send(if (takeover) ClientMessage.Transfer(selfId, play = true) else ClientMessage.Command(TransportCommand.Play))
    }

    private fun obey(command: TransportCommand) {
        when (command) {
            TransportCommand.Play -> engine.resume()
            TransportCommand.Pause -> engine.pause()
            TransportCommand.Next -> engine.next()
            TransportCommand.Previous -> engine.previous()
            is TransportCommand.Seek -> engine.seekTo(command.positionMs)
            is TransportCommand.SetVolume -> volume.level = command.volume
        }
        sendState()
    }

    private fun command(command: TransportCommand) {
        send(ClientMessage.Command(command))
    }

    private fun queue(op: QueueOp) {
        val current = session ?: return
        send(ClientMessage.Queue(current.version, op))
        lastOp = op
        if (!isRemote && !isActive) claiming = true
        session = current.copy(version = current.version + 1)
    }

    private fun withItem(index: Int, op: (String) -> QueueOp) {
        session?.queue?.items?.getOrNull(index)?.let { queue(op(it.id)) }
    }

    private fun setMode(change: ClientMessage.SetMode) {
        val current = session ?: return
        pendingModes = ClientMessage.SetMode(
            change.shuffle ?: pendingModes.shuffle,
            change.repeat ?: pendingModes.repeat,
            change.eternal ?: pendingModes.eternal,
        )
        pendingUntil = now() + PENDING_MODE_MS
        send(change)
        session = withPendingModes(current).copy(version = current.version + 1)
        publish()
    }

    private fun withPendingModes(update: PlaybackSession): PlaybackSession {
        val pending = if (now() > pendingUntil) ClientMessage.SetMode() else pendingModes
        pendingModes = ClientMessage.SetMode(
            pending.shuffle.takeIf { it != update.shuffle },
            pending.repeat.takeIf { it != update.repeat },
            pending.eternal.takeIf { it?.enabled != update.eternal.enabled },
        )
        return update.copy(
            shuffle = pending.shuffle ?: update.shuffle,
            repeat = pending.repeat ?: update.repeat,
            eternal = pending.eternal ?: update.eternal,
        )
    }

    private fun publish(devices: List<OnlineDevice> = connection.value.devices) {
        connection.value = ConnectState(devices, selfId, session?.activeDeviceId, session?.volume ?: 1.0)
        remoteState.value = session?.toState() ?: PlaybackState()
    }
}

private val PlaybackSession.trackIds get() = queue.items.map { it.trackId }
private val PlaybackState.trackIds get() = queue.map(QueueItem::trackId)

private fun PlaybackSession.toState() = PlaybackState(
    queue = queue.items.mapIndexed { order, item -> QueueItem(item.trackId, order, item.id) },
    index = queue.index,
    playing = playing,
    label = queue.contextLabel,
    shuffle = shuffle,
    repeat = repeat,
    eternal = eternal,
)
