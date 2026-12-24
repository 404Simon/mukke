package com.mukke.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Eye
import com.composables.icons.lucide.EyeOff
import com.composables.icons.lucide.Lucide
import com.mukke.app.data.ApiException
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

class Submission(private val scope: CoroutineScope, private val unreachable: String = "The server can't be reached") {
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)

    fun run(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        scope.launch {
            try {
                action()
            } catch (_: IOException) {
                error = unreachable
            } catch (failure: ApiException) {
                error = failure.message
            } finally {
                busy = false
            }
        }
    }
}

@Composable
fun Problem(message: String?) {
    val palette = LocalPalette.current
    Text(
        message ?: return,
        Modifier.fillMaxWidth().background(palette.danger.copy(alpha = 0.15f), RoundedCornerShape(8.dp))
            .padding(12.dp, 8.dp).semantics { liveRegion = LiveRegionMode.Assertive },
        palette.danger,
        style = Small,
    )
}

@Composable
fun PasswordField(
    state: TextFieldState,
    label: String,
    modifier: Modifier = Modifier,
    action: ImeAction = ImeAction.Next,
    onAction: (() -> Unit)? = null,
) {
    var visible by remember { mutableStateOf(false) }
    Field(
        state,
        label,
        modifier,
        keyboard = KeyboardType.Password,
        action = action,
        onAction = onAction,
        obfuscation = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
    ) {
        IconAction(
            if (visible) Lucide.EyeOff else Lucide.Eye,
            if (visible) "Hide password" else "Show password",
            { visible = !visible },
            size = 40.dp,
        )
    }
}

@Composable
fun FormDialog(
    title: String,
    description: String,
    confirm: String,
    ready: Boolean,
    close: () -> Unit,
    submit: suspend () -> Unit,
    fields: @Composable (onDone: () -> Unit) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val submission = remember { Submission(scope) }
    val send = { if (ready) submission.run(submit) }
    AlertDialog(
        close,
        title = { Text(title, style = poster(32.sp)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(description, style = Small)
                fields(send)
                Problem(submission.error)
            }
        },
        confirmButton = { Pill(confirm, send, enabled = ready, busy = submission.busy) },
        dismissButton = { Pill("Cancel", close, style = ButtonStyle.GHOST) },
    )
}
