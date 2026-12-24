@file:OptIn(ExperimentalSerializationApi::class)

package com.mukke.app.data

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator

@Serializable
enum class Repeat {
    @SerialName("off") OFF,
    @SerialName("all") ALL,
    @SerialName("one") ONE,
}

@Serializable
data class EternalJump(val from: Int, val to: Int)

@Serializable
data class Eternal(val enabled: Boolean = false, val jump: EternalJump? = null)

@Serializable
data class SessionItem(val id: String, val trackId: String)

@Serializable
data class SessionQueue(val items: List<SessionItem>, val index: Int, val contextLabel: String? = null)

@Serializable
data class PlaybackSession(
    val version: Long,
    val activeDeviceId: String? = null,
    val queue: SessionQueue,
    val positionMs: Long,
    val positionAt: Long,
    val playing: Boolean,
    val shuffle: Boolean,
    val repeat: Repeat,
    val eternal: Eternal,
    val volume: Double,
)

@Serializable
data class OnlineDevice(val id: String, val name: String, val client: String, val canPlay: Boolean, val active: Boolean)

@Serializable
@JsonClassDiscriminator("c")
sealed interface TransportCommand {
    @Serializable @SerialName("play") data object Play : TransportCommand
    @Serializable @SerialName("pause") data object Pause : TransportCommand
    @Serializable @SerialName("next") data object Next : TransportCommand
    @Serializable @SerialName("previous") data object Previous : TransportCommand
    @Serializable @SerialName("seek") data class Seek(val positionMs: Long) : TransportCommand
    @Serializable @SerialName("setVolume") data class SetVolume(val volume: Double) : TransportCommand
}

@Serializable
enum class EnqueueMode {
    @SerialName("next") NEXT,
    @SerialName("last") LAST,
}

@Serializable
@JsonClassDiscriminator("op")
sealed interface QueueOp {
    @Serializable @SerialName("playQueue")
    data class PlayQueue(val trackIds: List<String>, val index: Int, val contextLabel: String?) : QueueOp

    @Serializable @SerialName("enqueue")
    data class Enqueue(val trackIds: List<String>, val mode: EnqueueMode) : QueueOp

    @Serializable @SerialName("removeFromQueue")
    data class Remove(val itemIds: List<String>) : QueueOp

    @Serializable @SerialName("moveQueueItem")
    data class Move(val itemId: String, val toIndex: Int) : QueueOp

    @Serializable @SerialName("jump")
    data class Jump(val index: Int) : QueueOp

    @Serializable @SerialName("clear")
    data object Clear : QueueOp
}

@Serializable
@JsonClassDiscriminator("t")
sealed interface ClientMessage {
    @Serializable @SerialName("hello")
    data class Hello(val deviceId: String, val client: String = "android", val canPlay: Boolean = true) : ClientMessage

    @Serializable @SerialName("state")
    data class State(
        val positionMs: Long,
        val playing: Boolean,
        val volume: Double,
        val trackId: String?,
        val eternal: Eternal,
    ) : ClientMessage

    @Serializable @SerialName("command")
    data class Command(val cmd: TransportCommand) : ClientMessage

    @Serializable @SerialName("queue")
    data class Queue(val baseVersion: Long, val op: QueueOp) : ClientMessage

    @Serializable @SerialName("transfer")
    data class Transfer(val toDeviceId: String, val play: Boolean) : ClientMessage

    @Serializable @SerialName("setMode")
    data class SetMode(
        val shuffle: Boolean? = null,
        val repeat: Repeat? = null,
        val eternal: Eternal? = null,
    ) : ClientMessage

    @Serializable @SerialName("blocked")
    data object Blocked : ClientMessage
}

@Serializable
@JsonClassDiscriminator("t")
sealed interface ServerMessage {
    @Serializable @SerialName("welcome")
    data class Welcome(
        val serverTime: Long,
        val session: PlaybackSession? = null,
        val devices: List<OnlineDevice>,
    ) : ServerMessage

    @Serializable @SerialName("session")
    data class Session(val session: PlaybackSession) : ServerMessage

    @Serializable @SerialName("devices")
    data class Devices(val devices: List<OnlineDevice>) : ServerMessage

    @Serializable @SerialName("command")
    data class Command(val cmd: TransportCommand) : ServerMessage

    @Serializable @SerialName("activate")
    data class Activate(val positionMs: Long, val play: Boolean) : ServerMessage

    @Serializable @SerialName("deactivate")
    data object Deactivate : ServerMessage

    @Serializable @SerialName("blocked")
    data class Blocked(val deviceId: String) : ServerMessage

    @Serializable @SerialName("conflict")
    data class Conflict(val session: PlaybackSession) : ServerMessage

    @Serializable @SerialName("changed")
    data object Changed : ServerMessage

    @Serializable @SerialName("job")
    data class Job(val job: IngestJob) : ServerMessage

    @Serializable @SerialName("jobRemoved")
    data class JobRemoved(val id: String) : ServerMessage

    @Serializable @SerialName("scan")
    data class Scan(val status: ScanStatus) : ServerMessage

    @Serializable @SerialName("logout")
    data object Logout : ServerMessage
}

@Serializable
data class EternalTrack(val analysis: EternalAnalysis, val graph: EternalGraph)

@Serializable
data class EternalAnalysis(val tempo: Float, val beats: List<EternalBeat>)

@Serializable
data class EternalBeat(val start: Double, val duration: Double)

@Serializable
data class EternalGraph(val branches: List<List<EternalBranch>>)

@Serializable
data class EternalBranch(val destination: Int)
