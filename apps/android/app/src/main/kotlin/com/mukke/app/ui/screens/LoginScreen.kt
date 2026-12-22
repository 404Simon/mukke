package com.mukke.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Eye
import com.composables.icons.lucide.EyeOff
import com.composables.icons.lucide.Lucide
import com.mukke.app.MukkeApp
import com.mukke.app.data.ApiException
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.Field
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Small
import com.mukke.app.ui.poster
import java.io.IOException
import kotlinx.coroutines.launch
import okhttp3.HttpUrl.Companion.toHttpUrl

private const val PIN_LENGTH = 8

private enum class Step { SERVER, ACCOUNT, GUEST }

private class Submission(private val launch: (suspend () -> Unit) -> Unit) {
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)

    fun run(action: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        launch {
            try {
                action()
            } catch (_: IOException) {
                error = "No mukke server answers at this address"
            } catch (failure: ApiException) {
                error = failure.message
            } finally {
                busy = false
            }
        }
    }
}

@Composable
fun LoginScreen(app: MukkeApp) {
    val scope = rememberCoroutineScope()
    val submission = remember { Submission { action -> scope.launch { action() } } }
    val known = remember { app.account.value }
    val address = rememberTextFieldState(known?.server?.trimEnd('/').orEmpty())
    var server by rememberSaveable { mutableStateOf(known?.server) }
    var step by rememberSaveable { mutableStateOf(if (known == null) Step.SERVER else Step.ACCOUNT) }
    val go = { next: Step ->
        submission.error = null
        step = next
    }
    BackHandler(step != Step.SERVER) { go(if (step == Step.GUEST) Step.ACCOUNT else Step.SERVER) }

    Column(
        Modifier.fillMaxSize().background(LocalPalette.current.background).imePadding()
            .verticalScroll(rememberScrollState()),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.fillMaxWidth().background(LocalPalette.current.primary).statusBarsPadding().padding(20.dp, 12.dp)) {
            Text(
                "mukke",
                Modifier.padding(bottom = 40.dp),
                LocalPalette.current.primaryForeground,
                style = poster(120.sp),
            )
        }
        Column(
            Modifier.widthIn(max = 420.dp).padding(20.dp, 32.dp).navigationBarsPadding(),
            Arrangement.spacedBy(12.dp),
        ) {
            when (step) {
                Step.SERVER -> ServerStep(address, submission) {
                    submission.run {
                        server = app.session.connect(address.text.toString()).toString()
                        go(Step.ACCOUNT)
                    }
                }
                Step.ACCOUNT -> AccountStep(
                    server.orEmpty(),
                    known?.user?.username.orEmpty(),
                    submission,
                    { go(Step.GUEST) },
                    { go(Step.SERVER) },
                ) { username, password ->
                    submission.run { app.session.login(server.orEmpty().toHttpUrl(), username, password) }
                }
                Step.GUEST -> GuestStep(submission, { go(Step.ACCOUNT) }) { pin ->
                    submission.run { app.session.loginAsGuest(server.orEmpty().toHttpUrl(), pin) }
                }
            }
        }
    }
}

@Composable
private fun Heading(title: String, description: String) {
    Text(title, style = poster(60.sp))
    Text(description, Modifier.padding(bottom = 12.dp), LocalPalette.current.mutedForeground)
}

@Composable
private fun Problem(message: String?) {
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
private fun ServerStep(address: TextFieldState, submission: Submission, submit: () -> Unit) {
    Heading("Your server", "Enter the address of your mukke server.")
    Field(
        address,
        "192.168.1.20",
        label = "Server address",
        keyboard = KeyboardType.Uri,
        action = ImeAction.Go,
        onAction = submit,
    )
    Problem(submission.error)
    Pill(
        "Connect",
        submit,
        Modifier.fillMaxWidth(),
        large = true,
        enabled = address.text.isNotBlank(),
        busy = submission.busy,
    )
}

@Composable
private fun AccountStep(
    server: String,
    knownUsername: String,
    submission: Submission,
    guest: () -> Unit,
    changeServer: () -> Unit,
    submit: (String, String) -> Unit,
) {
    val username = rememberTextFieldState(knownUsername)
    val password = remember { TextFieldState() }
    var visible by remember { mutableStateOf(false) }
    val ready = username.text.isNotBlank() && password.text.isNotEmpty()
    val login = { if (ready) submit(username.text.trim().toString(), password.text.toString()) }
    Heading("Sign in", server.trimEnd('/'))
    Field(username, "Username", Modifier.semantics { contentType = ContentType.Username })
    Field(
        password,
        "Password",
        Modifier.semantics { contentType = ContentType.Password },
        keyboard = KeyboardType.Password,
        action = ImeAction.Go,
        onAction = login,
        obfuscation = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
    ) {
        IconAction(
            if (visible) Lucide.EyeOff else Lucide.Eye,
            if (visible) "Hide password" else "Show password",
            { visible = !visible },
            size = 40.dp,
        )
    }
    Problem(submission.error)
    Pill("Sign in", login, Modifier.fillMaxWidth(), large = true, enabled = ready, busy = submission.busy)
    Pill("Continue as guest", guest, Modifier.fillMaxWidth(), style = ButtonStyle.OUTLINE, large = true)
    Pill("Use another server", changeServer, Modifier.fillMaxWidth(), style = ButtonStyle.GHOST)
}

@Composable
private fun GuestStep(submission: Submission, back: () -> Unit, submit: (String) -> Unit) {
    val pin = rememberTextFieldState()
    val ready = pin.text.length == PIN_LENGTH
    val login = { if (ready) submit(pin.text.toString()) }
    Heading("Guest access", "Enter the $PIN_LENGTH-digit PIN to listen.")
    Field(
        pin,
        "PIN",
        keyboard = KeyboardType.NumberPassword,
        action = ImeAction.Go,
        onAction = login,
        filter = InputTransformation.maxLengthTrim(PIN_LENGTH),
    )
    Problem(submission.error)
    Pill("Continue", login, Modifier.fillMaxWidth(), large = true, enabled = ready, busy = submission.busy)
    Pill("Use username and password", back, Modifier.fillMaxWidth(), style = ButtonStyle.OUTLINE, large = true)
}
