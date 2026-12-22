package com.mukke.app.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Check
import com.composables.icons.lucide.Laptop
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Monitor
import com.composables.icons.lucide.MonitorSpeaker
import com.composables.icons.lucide.Smartphone
import com.composables.icons.lucide.Volume2
import com.mukke.app.data.OnlineDevice

@Composable
fun DevicesButton() {
    val ui = LocalUi.current
    val connect = LocalConnect.current
    if (connect.devices.isEmpty()) return
    ToggleAction(Lucide.MonitorSpeaker, "Devices", connect.remote != null) { ui.choosingDevice = true }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DevicesHost() {
    val ui = LocalUi.current
    val connect = LocalConnect.current
    if (!ui.choosingDevice) return
    ModalBottomSheet({ ui.choosingDevice = false }) {
        Column(Modifier.navigationBarsPadding().padding(bottom = 8.dp)) {
            Text("Devices", Modifier.padding(24.dp, 0.dp, 24.dp, 8.dp), style = poster(32.sp))
            connect.devices.forEach { device ->
                DeviceRow(device, active = device.id == connect.activeId, self = device.id == connect.selfId) {
                    ui.choosingDevice = false
                    ui.app.playback.connect.transfer(device)
                }
            }
            if (connect.remote != null) RemoteVolume(connect.volume)
        }
    }
}

@Composable
private fun DeviceRow(device: OnlineDevice, active: Boolean, self: Boolean, transfer: () -> Unit) {
    val palette = LocalPalette.current
    val icon = when (device.client) {
        "android" -> Lucide.Smartphone
        "desktop" -> Lucide.Laptop
        else -> Lucide.Monitor
    }
    Row(
        Modifier.fillMaxWidth().clickable(enabled = device.canPlay && !active, onClick = transfer)
            .height(56.dp).padding(horizontal = 24.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Icon(icon, null, Modifier.size(20.dp), if (active) palette.tint else palette.mutedForeground)
        Column(Modifier.weight(1f)) {
            Line(device.name)
            if (self) Text("This device", color = palette.mutedForeground, style = Small)
        }
        if (active) Icon(Lucide.Check, "Playing here", Modifier.size(20.dp), palette.tint)
    }
}

@Composable
private fun RemoteVolume(volume: Double) {
    val connect = LocalUi.current.app.playback.connect
    Row(
        Modifier.padding(horizontal = 24.dp, vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Icon(Lucide.Volume2, null, Modifier.size(20.dp), LocalPalette.current.mutedForeground)
        LevelSlider(volume.toFloat(), "Volume") { connect.setVolume(it.toDouble()) }
    }
}
