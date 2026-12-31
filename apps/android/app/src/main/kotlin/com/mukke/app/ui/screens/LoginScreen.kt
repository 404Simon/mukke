package com.mukke.app.ui.screens

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.X
import com.mukke.app.MukkeApp
import com.mukke.app.data.headerProblem
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.Field
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.PasswordField
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Problem
import com.mukke.app.ui.Submission
import com.mukke.app.ui.poster
import okhttp3.HttpUrl.Companion.toHttpUrl

private const val PIN_LENGTH = 12

private enum class Step { SERVER, ACCOUNT, GUEST }

private class HeaderFields(name: String = "", value: String = "") {
    val name = TextFieldState(name)
    val value = TextFieldState(value)
}

private fun List<HeaderFields>.toMap() =
    associate { it.name.text.trim().toString() to it.value.text.trim().toString() }.filter { it.key != "" || it.value != "" }

@Composable
fun LoginScreen(app: MukkeApp) {
    val scope = rememberCoroutineScope()
    val submission = remember { Submission(scope, "No mukke server answers at this address") }
    val known = remember { app.account.value }
    val address = rememberTextFieldState(known?.server?.trimEnd('/').orEmpty())
    val headers = remember {
        mutableStateListOf<HeaderFields>().apply {
            app.gateway.value?.headers?.forEach { (name, value) -> add(HeaderFields(name, value)) }
        }
    }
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
                Step.SERVER -> ServerStep(address, headers, submission) {
                    submission.error = headerProblem(headers.toMap())
                    if (submission.error == null) submission.run {
                        server = app.session.connect(address.text.toString(), headers.toMap()).toString()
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
private fun ServerStep(
    address: TextFieldState,
    headers: MutableList<HeaderFields>,
    submission: Submission,
    submit: () -> Unit,
) {
    Heading("Your server", "Enter the address of your mukke server.")
    Field(
        address,
        "192.168.1.20",
        label = "Server address",
        keyboard = KeyboardType.Uri,
        action = ImeAction.Go,
        onAction = submit,
    )
    headers.forEach { header ->
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(header.name, "Header", Modifier.weight(1f), label = "Header name")
            Field(header.value, "Value", Modifier.weight(1f), label = "Header value")
            IconAction(Lucide.X, "Remove header", { headers.remove(header) })
        }
    }
    Problem(submission.error)
    Pill(
        "Connect",
        submit,
        Modifier.fillMaxWidth(),
        large = true,
        enabled = address.text.isNotBlank(),
        busy = submission.busy,
    )
    Pill("Add HTTP header", { headers.add(HeaderFields()) }, Modifier.fillMaxWidth(), style = ButtonStyle.GHOST)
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
    val ready = username.text.isNotBlank() && password.text.isNotEmpty()
    val login = { if (ready) submit(username.text.trim().toString(), password.text.toString()) }
    Heading("Sign in", server.trimEnd('/'))
    Field(username, "Username", Modifier.semantics { contentType = ContentType.Username })
    PasswordField(password, "Password", Modifier.semantics { contentType = ContentType.Password }, ImeAction.Go, login)
    Problem(submission.error)
    Pill("Sign in", login, Modifier.fillMaxWidth(), large = true, enabled = ready, busy = submission.busy)
    Pill("Continue as guest", guest, Modifier.fillMaxWidth(), style = ButtonStyle.OUTLINE, large = true)
    Pill("Change server", changeServer, Modifier.fillMaxWidth(), style = ButtonStyle.GHOST)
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
