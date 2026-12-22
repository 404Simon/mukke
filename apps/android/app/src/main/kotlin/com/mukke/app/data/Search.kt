package com.mukke.app.data

import java.text.Normalizer

const val ARTIST_WEIGHT = 0.65
const val ALBUM_WEIGHT = 0.45
const val SEARCH_LIMIT = 80
private const val EXACT_BONUS = 1.6

private val MARKS = Regex("""\p{M}+""")
private val SEPARATORS = Regex("""[^\p{L}\p{N}]+""")

fun foldText(text: String): String =
    Normalizer.normalize(text, Normalizer.Form.NFKD).replace(MARKS, "").lowercase().replace("ß", "ss")

fun tokenize(text: String): List<String> = foldText(text).split(SEPARATORS).filter(String::isNotEmpty)

sealed interface SearchHit {
    data class OfArtist(val artist: Artist) : SearchHit
    data class OfAlbum(val album: Album) : SearchHit
    data class OfTrack(val track: Track) : SearchHit
}

class SearchEntry(val hit: SearchHit, vararg texts: Pair<String, Double>) {
    private val weights = buildMap {
        for ((text, weight) in texts) {
            for (token in tokenize(text)) put(token, maxOf(weight, this[token] ?: 0.0))
        }
    }

    fun score(query: List<String>): Double? = query.sumOf { token ->
        weights.maxOfOrNull { (candidate, weight) ->
            when {
                candidate == token -> weight * EXACT_BONUS
                candidate.startsWith(token) -> weight
                else -> 0.0
            }
        }?.takeIf { it > 0 } ?: return null
    }
}
