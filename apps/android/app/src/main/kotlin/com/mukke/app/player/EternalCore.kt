package com.mukke.app.player

import java.nio.ByteBuffer

object EternalCore {
    init {
        System.loadLibrary("eternal_jni")
    }

    @JvmStatic
    external fun openSong(path: String, prepared: String): Long

    @JvmStatic
    external fun describeSong(song: Long): IntArray

    @JvmStatic
    external fun closeSong(song: Long)

    @JvmStatic
    external fun startWalk(song: Long, seconds: Double, seed: Long): Long

    @JvmStatic
    external fun playBeat(walk: Long, output: ByteBuffer): IntArray

    @JvmStatic
    external fun stopWalk(walk: Long)
}
