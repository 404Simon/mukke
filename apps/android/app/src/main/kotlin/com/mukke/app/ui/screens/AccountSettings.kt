package com.mukke.app.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.ImeAction
import com.composables.icons.lucide.LogOut
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.Device
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.FormDialog
import com.mukke.app.ui.LocalOnline
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.PasswordField
import com.mukke.app.ui.Pill
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.formatDateTime

@Composable
fun PasswordSetting() {
    var changing by remember { mutableStateOf(false) }
    Setting("Password", "Changing it logs out your other devices.") {
        Pill("Change", { changing = true }, style = ButtonStyle.OUTLINE)
    }
    if (changing) ChangePassword { changing = false }
}

@Composable
private fun ChangePassword(close: () -> Unit) {
    val app = LocalUi.current.app
    val current = remember { TextFieldState() }
    val new = remember { TextFieldState() }
    FormDialog(
        "Change password",
        "Use at least 10 characters.",
        "Change",
        current.text.isNotEmpty() && new.text.isNotEmpty(),
        close,
        submit = {
            app.session.changePassword(current.text.toString(), new.text.toString())
            app.messages.tryEmit("Password changed")
            close()
        },
    ) { done ->
        PasswordField(current, "Current password")
        PasswordField(new, "New password", action = ImeAction.Done, onAction = done)
    }
}

@Composable
fun DeviceSettings() {
    val app = LocalUi.current.app
    val online = LocalOnline.current
    var devices by remember { mutableStateOf(emptyList<Device>()) }
    LaunchedEffect(online) { if (online) app.attempt { devices = app.session.devices() } }
    if (devices.isEmpty()) return
    Column {
        SectionTitle("Devices")
        devices.forEach { device ->
            val seen = if (device.current) "This device" else "Last seen ${formatDateTime(device.lastSeenAt)}"
            Setting(device.name, "${device.client.replaceFirstChar(Char::uppercase)} · $seen") {
                if (device.current) return@Setting
                Pill("Log out", {
                    app.attempt {
                        app.session.logout(device)
                        devices = devices - device
                    }
                }, icon = Lucide.LogOut, style = ButtonStyle.OUTLINE)
            }
        }
    }
}
