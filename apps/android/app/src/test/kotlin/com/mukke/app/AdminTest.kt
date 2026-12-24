package com.mukke.app

import android.content.SharedPreferences
import com.mukke.app.data.Account
import com.mukke.app.data.Admin
import com.mukke.app.data.AdminState
import com.mukke.app.data.Api
import com.mukke.app.data.ApiException
import com.mukke.app.data.AppJson
import com.mukke.app.data.GuestPin
import com.mukke.app.data.PinStatus
import com.mukke.app.data.ServerMessage
import com.mukke.app.data.StorageUsage
import com.mukke.app.data.Stored
import com.mukke.app.data.User
import com.mukke.app.data.UserStorage
import java.lang.reflect.Proxy
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.builtins.nullable
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

private const val NOW = 1_700_000_000_000

private val ANSWERS = mapOf(
    "users" to """[{"id":"1","username":"dev","role":"admin"}]""",
    "guest-pins" to "[]",
    "scan" to """{"running":false,"filesSeen":2,"filesChanged":1,"errors":[]}""",
    "storage" to """{"bytes":900,"users":[]}""",
)

class AdminTest {
    private val dev = User("1", "dev", "admin")
    private val alice = User("2", "alice", "user")

    private fun pin(expiresAt: Long? = null, revokedAt: Long? = null) =
        GuestPin("pin", "Kitchen", NOW, expiresAt, revokedAt, activeDevices = 0)

    @Test
    fun `pins are active until they expire or are revoked`() {
        assertEquals(PinStatus.ACTIVE, pin().status(NOW))
        assertEquals(PinStatus.ACTIVE, pin(expiresAt = NOW + 1).status(NOW))
        assertEquals(PinStatus.EXPIRED, pin(expiresAt = NOW).status(NOW))
        assertEquals(PinStatus.REVOKED, pin(expiresAt = NOW, revokedAt = NOW).status(NOW))
    }

    @Test
    fun `only the last admin is protected`() {
        val state = AdminState(users = listOf(dev, alice))
        assertTrue(state.isLastAdmin(dev))
        assertFalse(state.isLastAdmin(alice))
        assertFalse(state.with(alice.copy(role = "admin")).isLastAdmin(dev))
    }

    @Test
    fun `changed users stay sorted and unique`() {
        val state = AdminState(users = listOf(dev)).with(User("3", "Zoe", "user")).with(alice).with(dev.copy(role = "user"))
        assertEquals(listOf("alice", "dev", "Zoe"), state.users?.map(User::username))
        assertEquals("user", state.users?.get(1)?.role)
        assertEquals(listOf("alice", "Zoe"), state.without(dev).users?.map(User::username))
    }

    @Test
    fun `a user missing from the usage uses no storage`() {
        val usage = StorageUsage(900, listOf(UserStorage("1", 700)))
        assertEquals(700, usage.usedBy(dev))
        assertEquals(0, usage.usedBy(alice))
    }

    @Test
    fun `scan updates use the server's wire format`() {
        val message = AppJson.decodeFromString<ServerMessage>(
            """{"t":"scan","status":{"running":true,"startedAt":5,"finishedAt":null,"filesSeen":2,"filesChanged":1,"errors":[]}}""",
        )
        assertTrue((message as ServerMessage.Scan).status.running)
    }

    private suspend fun loadWithout(missing: String): AdminState = MockWebServer().use { server ->
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val resource = request.url.pathSegments.last()
                return if (resource == missing) MockResponse(404, body = """{"error":{"message":"Not found"}}""")
                else MockResponse(body = ANSWERS.getValue(resource))
            }
        }
        server.start()
        val preferences = Proxy.newProxyInstance(
            javaClass.classLoader, arrayOf(SharedPreferences::class.java),
        ) { _, _, _ -> null } as SharedPreferences
        val account = Account(server.url("/").toString(), dev, "token")
        val admin = Admin(Api(Stored(preferences, "account", Account.serializer().nullable, account)))
        try {
            admin.load()
            fail("The missing $missing went unnoticed")
        } catch (error: ApiException) {
            assertEquals("Not found", error.message)
        }
        admin.state.value
    }

    @Test
    fun `a failed request is reported and leaves the other sections loaded`() = runTest {
        ANSWERS.keys.forEach { missing ->
            val state = loadWithout(missing)
            val loaded = mapOf(
                "users" to state.users, "guest-pins" to state.pins, "scan" to state.scan, "storage" to state.storage,
            ).filterValues { it != null }.keys
            assertEquals(ANSWERS.keys - missing, loaded)
        }
    }
}
