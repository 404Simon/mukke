package com.mukke.app

import com.mukke.app.data.AppJson
import com.mukke.app.data.ClientMessage
import com.mukke.app.data.Eternal
import com.mukke.app.data.EternalJump
import com.mukke.app.data.OnlineDevice
import com.mukke.app.data.PlaybackSession
import com.mukke.app.data.QueueOp
import com.mukke.app.data.Repeat
import com.mukke.app.data.ServerMessage
import com.mukke.app.data.SessionItem
import com.mukke.app.data.SessionQueue
import com.mukke.app.data.Track
import com.mukke.app.data.TransportCommand
import com.mukke.app.player.Beat
import com.mukke.app.player.Connect
import com.mukke.app.player.Engine
import com.mukke.app.player.PlaybackState
import com.mukke.app.player.QueueItem
import com.mukke.app.player.Volume
import com.mukke.app.player.after
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val PHONE = "phone"
private const val DESKTOP = "desktop"

class ConnectTest {
    private val engine = FakeEngine()
    private val volume = object : Volume {
        override var level = 0.5
    }
    private val sent = mutableListOf<ClientMessage>()
    private var now = 1_000L
    private val connect = Connect(PHONE, engine, volume, { now }, sent::add)

    @Test
    fun `messages use the server's wire format`() {
        assertEquals(
            """{"t":"queue","baseVersion":3,"op":{"op":"jump","index":2}}""",
            AppJson.encodeToString<ClientMessage>(ClientMessage.Queue(3, QueueOp.Jump(2))),
        )
        assertEquals(
            """{"t":"command","cmd":{"c":"seek","positionMs":5}}""",
            AppJson.encodeToString<ClientMessage>(ClientMessage.Command(TransportCommand.Seek(5))),
        )
        assertEquals(ServerMessage.Changed, AppJson.decodeFromString<ServerMessage>("""{"t":"changed","seq":9}"""))
    }

    @Test
    fun `an idle phone picks up where the last device stopped`() {
        welcome(session(listOf("a", "b"), index = 1, positionMs = 7_000))
        assertEquals(listOf("a", "b"), engine.trackIds)
        assertEquals(1, engine.state.value.index)
        assertEquals(7_000, engine.positionMs)
        assertFalse(engine.state.value.playing)
    }

    @Test
    fun `a phone that connects while playing takes over the session`() {
        engine.set(listOf("x", "y"), index = 1, playing = true)
        welcome(session(listOf("a"), active = DESKTOP, playing = true))
        assertEquals(QueueOp.PlayQueue(listOf("x", "y"), 1, null), ops().single())
        assertEquals(ClientMessage.Transfer(PHONE, play = true), sent.last())
        connect.receive(ServerMessage.Activate(0, play = true))
        assertEquals(listOf("x", "y"), engine.trackIds)
        assertTrue(engine.state.value.playing)
        assertTrue(sent.last() is ClientMessage.State)
    }

    @Test
    fun `a phone that lost its connection does not steal playback back`() {
        activeWith("a", "b")
        connect.disconnected()
        welcome(session(listOf("a", "b"), version = 9, active = DESKTOP, playing = true))
        assertFalse(engine.state.value.playing)
        assertTrue(connect.isRemote)
        assertEquals(emptyList<ClientMessage>(), sent)
    }

    @Test
    fun `a phone that lost its connection keeps its session`() {
        activeWith("a", "b")
        engine.pause()
        connect.disconnected()
        welcome(session(listOf("a", "b"), version = 9, active = PHONE, playing = true))
        assertEquals(1, engine.loads)
        assertFalse((sent.single() as ClientMessage.State).playing)
    }

    @Test
    fun `a transfer the phone can't play is reported`() {
        welcome(session(listOf("a"), active = DESKTOP, playing = true))
        engine.canLoad = false
        connect.receive(ServerMessage.Activate(0, play = true))
        assertEquals(ClientMessage.Blocked, sent.last())
    }

    @Test
    fun `another active device is controlled remotely`() {
        welcome(session(listOf("a", "b"), active = DESKTOP, playing = true, positionMs = 1_000, positionAt = 900))
        assertTrue(connect.isRemote)
        assertEquals(1_100, connect.positionMs)
        connect.toggle()
        assertEquals(ClientMessage.Command(TransportCommand.Pause), sent.last())
        assertEquals(emptyList<String>(), engine.trackIds)
    }

    @Test
    fun `a transfer to the phone loads the session and plays`() {
        welcome(session(listOf("a", "b"), active = DESKTOP, playing = true))
        connect.receive(ServerMessage.Activate(4_000, play = true))
        assertFalse(connect.isRemote)
        assertEquals(listOf("a", "b"), engine.trackIds)
        assertEquals(4_000, engine.positionMs)
        assertTrue(engine.state.value.playing)
    }

    @Test
    fun `a transfer away pauses the phone`() {
        activeWith("a", "b")
        connect.receive(ServerMessage.Deactivate)
        connect.receive(ServerMessage.Session(session(listOf("a", "b"), version = 9, active = DESKTOP, playing = true)))
        assertFalse(engine.state.value.playing)
        assertTrue(connect.isRemote)
    }

    @Test
    fun `a shuffled order from the server keeps the current track playing`() {
        activeWith("a", "b", "c")
        connect.receive(
            ServerMessage.Session(
                session(listOf("c", "a", "b"), index = 1, version = 9, active = PHONE, positionMs = 50, shuffle = true),
            ),
        )
        assertEquals(listOf("c", "a", "b"), engine.trackIds)
        assertEquals(1, engine.state.value.index)
        assertEquals(1, engine.loads)
    }

    @Test
    fun `an echo of an older position never jumps back`() {
        activeWith("a", "b", "c")
        engine.jump(2)
        connect.receive(
            ServerMessage.Session(session(listOf("a", "b", "c"), index = 1, version = 9, active = PHONE, positionMs = 1)),
        )
        assertEquals(2, engine.state.value.index)
    }

    @Test
    fun `a jump from another device is followed`() {
        activeWith("a", "b", "c")
        connect.receive(
            ServerMessage.Session(session(listOf("a", "b", "c"), index = 2, version = 9, active = PHONE, playing = true)),
        )
        assertEquals(2, engine.state.value.index)
        assertTrue(engine.state.value.playing)
    }

    @Test
    fun `a rejected change is sent again on top of the new session`() {
        activeWith("a", "b")
        connect.remove(1)
        connect.receive(ServerMessage.Conflict(session(listOf("a", "b"), version = 20, active = PHONE)))
        assertEquals(ClientMessage.Queue(20, QueueOp.Remove(listOf("item-b"))), sent.last())
    }

    @Test
    fun `a mode change is not undone by an older echo`() {
        activeWith("a")
        engine.setEternal(true)
        connect.setEternal(true)
        connect.receive(ServerMessage.Session(session(listOf("a"), version = 9, active = PHONE, positionMs = 5)))
        assertTrue(engine.state.value.eternal.enabled)
    }

    @Test
    fun `other devices hear about a jump on the phone`() {
        activeWith("a")
        val jump = EternalJump(40, 8)
        connect.sendState(jump)
        assertEquals(jump, (sent.last() as ClientMessage.State).eternal.jump)
        connect.sendState()
        assertEquals(null, (sent.last() as ClientMessage.State).eternal.jump)
    }

    @Test
    fun `a jump on another device marks the beat it lands on`() {
        val beat = Beat(8, null, 4_000, 4_000, 500)
        assertEquals(40, beat.after(EternalJump(40, 8)).jumpedFrom)
        assertEquals(beat, beat.after(EternalJump(40, 9)))
        assertEquals(beat, beat.after(null))
    }

    @Test
    fun `a queue changed offline survives the next connection`() {
        engine.set(listOf("x"), playing = false)
        connect.pushQueue()
        welcome(session(listOf("a")))
        assertEquals(listOf("x"), engine.trackIds)
    }

    @Test
    fun `remote commands drive the active phone`() {
        activeWith("a", "b")
        connect.receive(ServerMessage.Command(TransportCommand.SetVolume(0.8)))
        connect.receive(ServerMessage.Command(TransportCommand.Pause))
        assertEquals(0.8, volume.level, 0.0)
        assertFalse(engine.state.value.playing)
    }

    private fun activeWith(vararg tracks: String) {
        welcome(session(tracks.toList(), active = DESKTOP, playing = true))
        connect.receive(ServerMessage.Activate(1_000, play = true))
        sent.clear()
    }

    private fun welcome(session: PlaybackSession) {
        val devices = listOf(PHONE, DESKTOP).map { OnlineDevice(it, it, "web", canPlay = true, active = false) }
        connect.receive(ServerMessage.Welcome(now, session, devices))
    }

    private fun ops() = sent.filterIsInstance<ClientMessage.Queue>().map { it.op }

    private fun session(
        tracks: List<String>,
        index: Int = 0,
        version: Long = 1,
        active: String? = null,
        playing: Boolean = false,
        positionMs: Long = 0,
        positionAt: Long = now,
        shuffle: Boolean = false,
    ) = PlaybackSession(
        version,
        active,
        SessionQueue(tracks.map { SessionItem("item-$it", it) }, index),
        positionMs,
        positionAt,
        playing,
        shuffle,
        Repeat.OFF,
        Eternal(),
        1.0,
    )
}

private class FakeEngine : Engine {
    override val state = MutableStateFlow(PlaybackState())
    override var positionMs = 0L
    var loads = 0
    var canLoad = true
    val trackIds get() = state.value.queue.map(QueueItem::trackId)

    fun set(tracks: List<String>, index: Int = 0, playing: Boolean) = update {
        copy(queue = tracks.mapIndexed { order, id -> QueueItem(id, order) }, index = index, playing = playing)
    }

    override fun load(session: PlaybackState, positionMs: Long, play: Boolean) {
        if (!canLoad) return
        loads += 1
        this.positionMs = positionMs
        state.value = session.copy(playing = play)
    }

    override fun arrange(order: List<String>, index: Int, shuffle: Boolean) {
        set(order, index, state.value.playing)
        update { copy(shuffle = shuffle) }
    }

    override fun pause() = update { copy(playing = false) }
    override fun resume() = update { copy(playing = true) }
    override fun jump(index: Int) = update { copy(index = index) }
    override fun setShuffle(on: Boolean) = update { copy(shuffle = on) }
    override fun setRepeat(mode: Repeat) = update { copy(repeat = mode) }
    override fun setEternal(on: Boolean) = update { copy(eternal = Eternal(on)) }
    override fun play(tracks: List<Track>, label: String, start: Int?, shuffle: Boolean) = Unit
    override fun enqueue(tracks: List<Track>, next: Boolean) = Unit
    override fun remove(index: Int) = Unit
    override fun move(from: Int, to: Int) = Unit
    override fun clear() = Unit
    override fun toggle() = Unit
    override fun next() = Unit
    override fun previous() = Unit
    override fun seekTo(positionMs: Long) = Unit

    private fun update(change: PlaybackState.() -> PlaybackState) {
        state.value = state.value.change()
    }
}
