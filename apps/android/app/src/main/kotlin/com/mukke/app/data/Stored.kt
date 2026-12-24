package com.mukke.app.data

import android.content.SharedPreferences
import android.os.Build
import androidx.core.content.edit
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable

class Stored<T>(
    private val preferences: SharedPreferences,
    private val key: String,
    private val serializer: KSerializer<T>,
    default: T,
) {
    private val state = MutableStateFlow(
        preferences.getString(key, null)?.let { AppJson.decodeFromString(serializer, it) } ?: default,
    )
    val flow: StateFlow<T> = state
    val value get() = state.value

    @Synchronized
    fun update(transform: (T) -> T) {
        state.value = transform(state.value)
        preferences.edit { putString(key, AppJson.encodeToString(serializer, state.value)) }
    }
}

enum class Theme(val label: String) { SYSTEM("System"), LIGHT("Light"), DARK("Dark") }

enum class ReplayGainMode(val label: String) { AUTO("Auto"), TRACK("Track"), ALBUM("Album"), OFF("Off") }

@Serializable
data class Settings(
    val theme: Theme = Theme.SYSTEM,
    val replayGain: ReplayGainMode = ReplayGainMode.AUTO,
    val downloadOnWifiOnly: Boolean = true,
    val crossfadeSeconds: Int = 0,
    val autoplay: Boolean = true,
    val eternalThreshold: Int? = null,
    val deviceName: String = "${Build.MANUFACTURER} ${Build.MODEL}".replaceFirstChar(Char::uppercase),
)
