package com.mukke.app.data

import java.io.IOException
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.HttpUrl
import okhttp3.Request

class Session(
    private val api: Api,
    private val account: Stored<Account?>,
    private val gateway: Stored<Gateway?>,
    private val settings: Stored<Settings>,
    private val wipe: suspend () -> Unit,
) {
    private val deviceName get() = settings.value.deviceName

    suspend fun connect(address: String, headers: Map<String, String>): HttpUrl {
        val server = parseServerAddress(address) ?: throw IOException("That is not a valid address")
        val previous = gateway.value
        gateway.update { Gateway(server.host, headers) }
        try {
            return find(server)
        } catch (error: Exception) {
            gateway.update { previous }
            throw error
        }
    }

    private suspend fun find(server: HttpUrl): HttpUrl =
        api.execute(Request.Builder().url(api.endpoint(server, VERSION_PATH)).build()) { response ->
            val _ = AppJson.decodeFromString<VersionInfo>(response.body.string())
            val reached = response.request.url
            reached.newBuilder().encodedPath(reached.encodedPath.removeSuffix("api/v1/$VERSION_PATH")).build()
        }

    suspend fun login(server: HttpUrl, username: String, password: String) =
        start(server, api.exchange("POST", api.endpoint(server, "auth/login"), LoginRequest(username, password, deviceName)))

    suspend fun loginAsGuest(server: HttpUrl, pin: String) =
        start(server, api.exchange("POST", api.endpoint(server, "auth/guest"), GuestLoginRequest(pin, deviceName)))

    suspend fun refresh() {
        val user = api.get<MeResponse>(api.url("auth/me")).user
        account.update { it?.copy(user = user) }
    }

    suspend fun changePassword(current: String, new: String) =
        api.send("POST", api.url("auth/password"), PasswordChange(current, new))

    suspend fun devices(): List<Device> = api.get(api.url("auth/devices"))

    suspend fun logout(device: Device) = api.send("DELETE", api.url("auth/devices/${device.id}"))

    suspend fun logout() {
        try {
            withTimeoutOrNull(LOGOUT_TIMEOUT_MS) { api.send("POST", api.url("auth/logout")) }
        } catch (_: IOException) {
        } catch (_: ApiException) {
        }
        account.update { null }
        gateway.update { null }
        wipe()
    }

    private suspend fun start(server: HttpUrl, response: LoginResponse) {
        val previous = account.value
        if (previous?.server != server.toString() || previous.user.id != response.user.id) wipe()
        account.update { Account(server.toString(), response.user, response.token) }
    }

    private companion object {
        const val VERSION_PATH = "version"
        const val LOGOUT_TIMEOUT_MS = 3000L
    }
}
