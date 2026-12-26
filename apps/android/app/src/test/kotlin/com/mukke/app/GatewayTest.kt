package com.mukke.app

import com.mukke.app.data.Account
import com.mukke.app.data.Api
import com.mukke.app.data.ApiException
import com.mukke.app.data.ClientMessage
import com.mukke.app.data.Gateway
import com.mukke.app.data.Session
import com.mukke.app.data.Settings
import com.mukke.app.data.Socket
import com.mukke.app.data.User
import com.mukke.app.data.headerProblem
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.builtins.nullable
import mockwebserver3.Dispatcher
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import mockwebserver3.RecordedRequest
import okhttp3.Request
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

private const val TOKEN = "P-Access-Token"
private const val VERSION = """{"version":"1.0.0","eternalCoreVersion":"1.0.0"}"""
private val HEADERS = mapOf("P-Access-Token-Id" to "id", TOKEN to "secret")

class GatewayTest {
    private val gateway = stored(Gateway.serializer().nullable, null)
    private val account = stored(Account.serializer().nullable, null)
    private val api = Api(account, gateway)
    private val session = Session(api, account, gateway, stored(Settings.serializer(), Settings(deviceName = "test"))) {}

    private fun serve(answer: (RecordedRequest) -> MockResponse) = MockWebServer().apply {
        dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest) = answer(request)
        }
        start()
    }

    private fun pangolin() = serve {
        when {
            it.headers[TOKEN] != "secret" -> MockResponse(401, body = "Unauthorized\n")
            it.url.pathSegments.last() == "version" -> MockResponse(body = VERSION)
            else -> MockResponse(body = "[]")
        }
    }

    @Test
    fun `the headers are sent with every request`() = pangolin().use { server ->
        runBlocking {
            val reached = session.connect(server.url("/").toString(), HEADERS)
            account.update { Account(reached.toString(), User("1", "dev", "admin"), "token") }
            assertEquals(emptyList<Unit>(), session.devices())
        }
        server.takeRequest()
        val request = server.takeRequest()
        assertEquals("id", request.headers["P-Access-Token-Id"])
        assertEquals("Bearer token", request.headers["Authorization"])
    }

    @Test
    fun `the socket sends the headers`() = pangolin().use { server ->
        gateway.update { Gateway(server.hostName, HEADERS) }
        account.update { Account(server.url("/").toString(), User("1", "dev", "admin"), "token") }
        val scope = CoroutineScope(Dispatchers.Default + Job())
        Socket(api, account, flowOf(true), ClientMessage.Hello("device"), scope)
        assertEquals("secret", server.takeRequest().headers[TOKEN])
        scope.cancel()
    }

    @Test
    fun `a refusal names the headers and keeps the previous ones`() = pangolin().use { server ->
        val previous = Gateway("music.example.org", HEADERS)
        gateway.update { previous }
        val error = assertThrows(ApiException::class.java) {
            runBlocking { session.connect(server.url("/").toString(), mapOf(TOKEN to "wrong")) }
        }
        assertEquals("The proxy in front of the server refused access. Check the HTTP headers.", error.message)
        assertEquals(previous, gateway.value)
    }

    @Test
    fun `a redirect to another host does not get the headers`() = serve { MockResponse(body = VERSION) }.use { other ->
        val elsewhere = other.url("/").newBuilder().host("127.0.0.1").build()
        serve { MockResponse.Builder().code(302).addHeader("Location", elsewhere).build() }.use { server ->
            gateway.update { Gateway("localhost", HEADERS) }
            val start = server.url("/").newBuilder().host("localhost").build()
            runBlocking { api.execute(Request.Builder().url(start).build()) {} }
            assertEquals("secret", server.takeRequest().headers[TOKEN])
            assertNull(other.takeRequest().headers[TOKEN])
        }
    }

    @Test
    fun `invalid and reserved headers are reported`() {
        assertNull(headerProblem(HEADERS))
        listOf("", "two words", "authorization").forEach { assertNotNull(headerProblem(mapOf(it to "value"))) }
    }
}
