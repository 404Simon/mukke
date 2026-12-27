package com.mukke.app.data

import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.supervisorScope
import kotlinx.serialization.Serializable

private const val ADMIN = "admin"

@Serializable
data class UserStorage(val userId: String, val bytes: Long, val activity: List<ActivityPeriod> = emptyList())

@Serializable
data class StorageUsage(val bytes: Long, val users: List<UserStorage>) {
    fun of(user: User) = users.find { it.userId == user.id }
}

enum class PinStatus(val label: String) { ACTIVE("Active"), EXPIRED("Expired"), REVOKED("Revoked") }

@Serializable
data class GuestPin(
    val id: String,
    val label: String,
    val createdAt: Long,
    val expiresAt: Long? = null,
    val revokedAt: Long? = null,
    val activeDevices: Int,
) {
    fun status(now: Long) = when {
        revokedAt != null -> PinStatus.REVOKED
        expiresAt != null && expiresAt <= now -> PinStatus.EXPIRED
        else -> PinStatus.ACTIVE
    }
}

@Serializable
data class CreatedGuestPin(val label: String, val pin: String)

@Serializable
data class ScanError(val path: String, val message: String)

@Serializable
data class ScanStatus(
    val running: Boolean,
    val startedAt: Long? = null,
    val finishedAt: Long? = null,
    val filesSeen: Int,
    val filesChanged: Int,
    val errors: List<ScanError>,
)

@Serializable
private data class CreateUser(val username: String, val password: String, val role: String)

@Serializable
private data class ChangeRole(val role: String)

@Serializable
private data class ResetPassword(val password: String)

@Serializable
private data class CreateGuestPin(val label: String, val expiresAt: Long?)

@Serializable
private data class ScanRequest(val full: Boolean)

data class AdminState(
    val users: List<User>? = null,
    val storage: StorageUsage? = null,
    val pins: List<GuestPin>? = null,
    val scan: ScanStatus? = null,
) {
    fun isLastAdmin(user: User) = user.isAdmin && users.orEmpty().count(User::isAdmin) == 1

    fun with(user: User) = copy(
        users = (users.orEmpty().filterNot { it.id == user.id } + user).sortedBy { it.username.lowercase() },
    )

    fun without(user: User) = copy(users = users?.filterNot { it.id == user.id })
}

class Admin(private val api: Api) {
    private val current = MutableStateFlow(AdminState())
    val state: StateFlow<AdminState> = current

    fun receive(message: ServerMessage) {
        if (message is ServerMessage.Scan) current.update { it.copy(scan = message.status) }
    }

    suspend fun load() = supervisorScope {
        listOf(async { loadUsers() }, async { loadPins() }, async { loadScan() }, async { loadStorage() })
    }.forEach { it.await() }

    suspend fun createUser(username: String, password: String, role: String) =
        store(api.exchange("POST", url("users"), CreateUser(username, password, role)))

    suspend fun changeRole(user: User, role: String) =
        store(api.exchange("PATCH", url("users/${user.id}"), ChangeRole(role)))

    suspend fun resetPassword(user: User, password: String) =
        api.send("PATCH", url("users/${user.id}"), ResetPassword(password))

    suspend fun delete(user: User) {
        api.send("DELETE", url("users/${user.id}"))
        current.update { it.without(user) }
    }

    suspend fun createPin(label: String, expiresAt: Long?): CreatedGuestPin {
        val created = api.exchange<CreateGuestPin, CreatedGuestPin>(
            "POST", url("guest-pins"), CreateGuestPin(label, expiresAt),
        )
        loadPins()
        return created
    }

    suspend fun revoke(pin: GuestPin) {
        api.send("DELETE", url("guest-pins/${pin.id}"))
        loadPins()
    }

    suspend fun scan(full: Boolean) {
        val status = api.exchange<ScanRequest, ScanStatus>("POST", url("scan"), ScanRequest(full))
        current.update { it.copy(scan = status) }
    }

    fun clear() {
        current.value = AdminState()
    }

    private suspend fun loadUsers() {
        val users = api.get<List<User>>(url("users")).sortedBy { it.username.lowercase() }
        current.update { it.copy(users = users) }
    }

    private suspend fun loadPins() {
        val pins = api.get<List<GuestPin>>(url("guest-pins"))
        current.update { it.copy(pins = pins) }
    }

    private suspend fun loadScan() {
        val scan = api.get<ScanStatus>(url("scan"))
        current.update { it.copy(scan = scan) }
    }

    private suspend fun loadStorage() {
        val storage = api.get<StorageUsage>(url("storage"))
        current.update { it.copy(storage = storage) }
    }

    private fun store(user: User) = current.update { it.with(user) }

    private fun url(path: String) = api.url("$ADMIN/$path")
}
