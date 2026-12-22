package com.mukke.app

import com.mukke.app.data.parseServerAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ServerAddressTest {
    private fun assertServer(expected: String?, input: String) =
        assertEquals(expected, parseServerAddress(input)?.toString())

    @Test
    fun `a bare ip uses http and the default port`() = assertServer("http://192.168.1.20:4747/", " 192.168.1.20 ")

    @Test
    fun `an ip keeps its port`() {
        assertServer("http://192.168.1.20/", "192.168.1.20:80")
        assertServer("http://10.0.2.2:4790/", "10.0.2.2:4790")
    }

    @Test
    fun `ipv6 works with and without a port`() {
        assertServer("http://[fd00::1]:4747/", "[fd00::1]")
        assertServer("http://[fd00::1]:9000/", "[fd00::1]:9000")
    }

    @Test
    fun `local names use http`() {
        assertServer("http://nas:4747/", "nas")
        assertServer("http://music.lan:4747/", "music.lan")
    }

    @Test
    fun `public names use https`() = assertServer("https://music.example.com/", "music.example.com")

    @Test
    fun `an explicit scheme and path win`() {
        assertServer("http://music.example.com/mukke/", "http://music.example.com/mukke")
        assertServer("https://192.168.1.20/", "https://192.168.1.20/?a=b#c")
    }

    @Test
    fun `nonsense is rejected`() {
        assertNull(parseServerAddress(""))
        assertNull(parseServerAddress("not a host"))
        assertNull(parseServerAddress("ftp://192.168.1.20"))
    }
}
