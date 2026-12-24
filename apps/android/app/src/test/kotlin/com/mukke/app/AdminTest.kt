package com.mukke.app

import com.mukke.app.data.AdminState
import com.mukke.app.data.AppJson
import com.mukke.app.data.GuestPin
import com.mukke.app.data.PinStatus
import com.mukke.app.data.ServerMessage
import com.mukke.app.data.StorageUsage
import com.mukke.app.data.User
import com.mukke.app.data.UserStorage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private const val NOW = 1_700_000_000_000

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
}
