package com.mukke.app.ui

import android.content.Context
import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.core.graphics.scale
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import com.mukke.app.app
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cbrt
import kotlin.math.hypot
import kotlin.math.pow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val HUE_BINS = 16
private const val MIN_LIGHTNESS = 0.12
private const val MIN_CHROMA = 0.025
private const val FULL_CHROMA = 0.11
private const val FULL_COVERAGE = 0.15
private const val SAMPLE_SIZE = 24
private const val SAMPLED_ARTWORK_SIZE = 96
private const val CACHED_TONES = 300

data class Artwork(val id: String, val size: Int)

data class Tone(val hue: Float, val strength: Float) {
    companion object {
        val Neutral = Tone(0f, 0f)

        fun of(text: String): Tone {
            val hash = text.codePoints().toArray().fold(0u) { hash, char -> hash * 31u + char.toUInt() }
            return Tone((hash % 360u).toFloat(), 0.75f)
        }

        fun of(pixels: IntArray): Tone {
            val bins = Array(HUE_BINS) { HueBin() }
            for (pixel in pixels) {
                val (lightness, a, b) = oklab(pixel)
                val chroma = hypot(a, b)
                if (lightness < MIN_LIGHTNESS || chroma < MIN_CHROMA) continue
                val turn = atan2(b, a) / (2 * PI) + 1
                bins[(turn * HUE_BINS).toInt() % HUE_BINS].add(a, b, chroma)
            }
            val best = bins.maxBy(HueBin::chroma)
            if (best.pixels == 0) return Neutral
            val vividness = (best.chroma / best.pixels / FULL_CHROMA).coerceAtMost(1.0)
            val coverage = (best.pixels.toDouble() / pixels.size / FULL_COVERAGE).coerceAtMost(1.0)
            val hue = Math.toDegrees(atan2(best.b, best.a)).mod(360.0)
            return Tone(hue.toFloat(), (vividness * coverage).toFloat())
        }
    }
}

private class HueBin {
    var a = 0.0
    var b = 0.0
    var chroma = 0.0
    var pixels = 0

    fun add(a: Double, b: Double, chroma: Double) {
        this.a += a
        this.b += b
        this.chroma += chroma
        pixels += 1
    }
}

private fun linear(channel: Int): Double {
    val value = (channel and 0xFF) / 255.0
    return if (value <= 0.04045) value / 12.92 else ((value + 0.055) / 1.055).pow(2.4)
}

private fun oklab(pixel: Int): Triple<Double, Double, Double> {
    val r = linear(pixel shr 16)
    val g = linear(pixel shr 8)
    val b = linear(pixel)
    val l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    val m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    val s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return Triple(
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    )
}

class ArtworkTone(val tone: Tone, val thumbnail: ImageBitmap?)

class Tones(private val context: Context) {
    private val cache = LruCache<String, ArtworkTone>(CACHED_TONES)

    fun cached(artworkId: String): ArtworkTone? = cache[artworkId]

    suspend fun load(artworkId: String): ArtworkTone? = cached(artworkId) ?: extract(artworkId)?.also {
        cache.put(artworkId, it)
    }

    private suspend fun extract(artworkId: String): ArtworkTone? {
        val request = ImageRequest.Builder(context)
            .data(Artwork(artworkId, SMALL_ARTWORK))
            .size(SAMPLED_ARTWORK_SIZE)
            .allowHardware(false)
            .build()
        val result = SingletonImageLoader.get(context).execute(request) as? SuccessResult ?: return null
        return withContext(Dispatchers.Default) {
            val sample = result.image.toBitmap().copy(Bitmap.Config.ARGB_8888, false).scale(SAMPLE_SIZE, SAMPLE_SIZE)
            val pixels = IntArray(SAMPLE_SIZE * SAMPLE_SIZE)
            sample.getPixels(pixels, 0, SAMPLE_SIZE, 0, 0, SAMPLE_SIZE, SAMPLE_SIZE)
            ArtworkTone(Tone.of(pixels), sample.asImageBitmap())
        }
    }
}

@Composable
fun PreloadTone(artworkId: String?) {
    val tones = LocalContext.current.app.tones
    LaunchedEffect(artworkId) { artworkId?.let { tones.load(it) } }
}

@Composable
fun artworkTone(artworkId: String?, name: String): ArtworkTone {
    if (artworkId == null) return ArtworkTone(Tone.of(name), null)
    val tones = LocalContext.current.app.tones
    val tone by produceState(tones.cached(artworkId), artworkId) { value = tones.load(artworkId) }
    return tone ?: ArtworkTone(Tone.Neutral, null)
}
