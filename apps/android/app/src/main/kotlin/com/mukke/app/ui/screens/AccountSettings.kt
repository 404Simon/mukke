package com.mukke.app.ui.screens

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.input.ImeAction
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.FormDialog
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.PasswordField
import com.mukke.app.ui.Pill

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
