package com.mukke.app.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.LogOut
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.ShieldCheck
import com.mukke.app.data.ReplayGainMode
import com.mukke.app.data.Theme
import com.mukke.app.ui.AdminRoute
import com.mukke.app.ui.Body
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.LevelSlider
import com.mukke.app.ui.LocalGuest
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalSimilarity
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.Picker
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Prompt
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.wide
import kotlin.math.roundToInt

private const val MAX_CROSSFADE_SECONDS = 12
private val THRESHOLDS = listOf(null) + (10..100 step 10)

@Composable
fun SettingsScreen() {
    val ui = LocalUi.current
    val guest = LocalGuest.current
    val settings by ui.app.settings.flow.collectAsStateWithLifecycle()
    val account by ui.app.account.flow.collectAsStateWithLifecycle()
    Page("Settings") {
        wide { PageHeader("Settings") }
        wide {
            Column {
                SectionTitle("Appearance")
                Setting("Theme", "Follow the system or pick a fixed mode.") {
                    Picker(settings.theme, Theme.entries, Theme::label) { theme ->
                        ui.app.settings.update { it.copy(theme = theme) }
                    }
                }
            }
        }
        wide {
            Column {
                SectionTitle("Playback")
                Setting("ReplayGain", "Track or album gain. Auto uses album gain for album queues.") {
                    Picker(settings.replayGain, ReplayGainMode.entries, ReplayGainMode::label) { mode ->
                        ui.app.settings.update { it.copy(replayGain = mode) }
                    }
                }
                if (LocalSimilarity.current) {
                    Setting("Autoplay", "Keep playing similar songs when the queue ends.") {
                        Toggle(settings.autoplay) { on -> ui.app.settings.update { it.copy(autoplay = on) } }
                    }
                }
                Setting("Eternal threshold", "How different two beats may be to jump. Used for the next track.") {
                    Picker(settings.eternalThreshold, THRESHOLDS, { it?.let { "$it %" } ?: "Auto" }) { threshold ->
                        ui.app.settings.update { it.copy(eternalThreshold = threshold) }
                    }
                }
                val seconds = settings.crossfadeSeconds
                Setting("Crossfade", if (seconds == 0) "Off. Albums play gapless." else "Overlap tracks by $seconds s.") {
                    LevelSlider(
                        seconds.toFloat(),
                        "Crossfade length",
                        Modifier.width(160.dp),
                        MAX_CROSSFADE_SECONDS.toFloat(),
                        MAX_CROSSFADE_SECONDS - 1,
                    ) { value -> ui.app.settings.update { it.copy(crossfadeSeconds = value.roundToInt()) } }
                }
            }
        }
        wide {
            Column {
                SectionTitle("Downloads")
                Setting("Wi-Fi only", "Wait for Wi-Fi before downloading music.") {
                    Toggle(settings.downloadOnWifiOnly) { on ->
                        ui.app.settings.update { it.copy(downloadOnWifiOnly = on) }
                    }
                }
            }
        }
        if (!guest) wide { SoundcloudSettings() }
        wide {
            Column {
                SectionTitle("Account")
                Setting(account?.user?.username.orEmpty(), account?.server.orEmpty()) {
                    Pill("Log out", {
                        ui.prompt = Prompt.Confirm(
                            "Log out?",
                            "Downloads on this device are removed.",
                            "Log out",
                        ) { ui.app.attempt { ui.app.session.logout() } }
                    }, icon = Lucide.LogOut, style = ButtonStyle.OUTLINE)
                }
                if (!guest) PasswordSetting()
                Setting("Device name", "${settings.deviceName}. Used at the next login.") {
                    Pill("Rename", {
                        ui.prompt = Prompt.Name("Device name", settings.deviceName) { name ->
                            ui.app.settings.update { it.copy(deviceName = name) }
                        }
                    }, style = ButtonStyle.OUTLINE)
                }
                if (account?.user?.isAdmin == true) {
                    Setting("Admin", "Users, guest PINs and library scans.") {
                        Pill("Open", { ui.open(AdminRoute) }, icon = Lucide.ShieldCheck, style = ButtonStyle.OUTLINE)
                    }
                }
            }
        }
        if (!guest) wide { DeviceSettings() }
    }
}

@Composable
private fun Toggle(on: Boolean, change: (Boolean) -> Unit) {
    val palette = LocalPalette.current
    Switch(
        on,
        change,
        colors = SwitchDefaults.colors(
            checkedThumbColor = palette.primaryForeground,
            uncheckedTrackColor = palette.foreground.copy(alpha = 0.1f),
        ),
    )
}

@Composable
fun Setting(title: String, description: String, control: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = Body.copy(fontWeight = FontWeight.Medium))
            Text(description, color = LocalPalette.current.mutedForeground, style = Small)
        }
        control()
    }
}
