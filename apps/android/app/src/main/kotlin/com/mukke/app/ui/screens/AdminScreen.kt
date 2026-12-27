package com.mukke.app.ui.screens

import android.text.format.Formatter
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.composables.icons.lucide.Copy
import com.composables.icons.lucide.KeyRound
import com.composables.icons.lucide.LibraryBig
import com.composables.icons.lucide.Lucide
import com.composables.icons.lucide.Play
import com.composables.icons.lucide.Plus
import com.composables.icons.lucide.RotateCcw
import com.composables.icons.lucide.ScanLine
import com.composables.icons.lucide.ShieldCheck
import com.composables.icons.lucide.Trash2
import com.composables.icons.lucide.Users
import com.mukke.app.data.AdminState
import com.mukke.app.data.CreatedGuestPin
import com.mukke.app.data.GuestPin
import com.mukke.app.data.PinStatus
import com.mukke.app.data.ScanStatus
import com.mukke.app.data.User
import com.mukke.app.ui.ActivityTable
import com.mukke.app.ui.ButtonStyle
import com.mukke.app.ui.EmptyState
import com.mukke.app.ui.Field
import com.mukke.app.ui.FormDialog
import com.mukke.app.ui.IconAction
import com.mukke.app.ui.Line
import com.mukke.app.ui.LocalOnline
import com.mukke.app.ui.LocalPalette
import com.mukke.app.ui.LocalUi
import com.mukke.app.ui.Page
import com.mukke.app.ui.PageHeader
import com.mukke.app.ui.PasswordField
import com.mukke.app.ui.Picker
import com.mukke.app.ui.Pill
import com.mukke.app.ui.Prompt
import com.mukke.app.ui.SectionTitle
import com.mukke.app.ui.Small
import com.mukke.app.ui.Spinner
import com.mukke.app.ui.copySecret
import com.mukke.app.ui.formatCount
import com.mukke.app.ui.formatDateTime
import com.mukke.app.ui.joinFacts
import com.mukke.app.ui.poster
import com.mukke.app.ui.wide
import io.nayuki.qrcodegen.QrCode
import kotlin.time.Duration.Companion.days

private const val QR_BORDER = 2
private const val PASSWORD_HINT = "At least 10 characters."

private enum class AdminTab(val label: String, val icon: ImageVector) {
    USERS("Users", Lucide.Users),
    PINS("Guest PINs", Lucide.KeyRound),
    SCAN("Library scan", Lucide.LibraryBig),
}

private enum class Role(val label: String) {
    USER("User"), ADMIN("Admin");

    val value = name.lowercase()
}

private enum class Expiry(val label: String, val days: Int?) {
    DAY("1 day", 1), WEEK("7 days", 7), MONTH("30 days", 30), NEVER("Never", null);

    fun from(now: Long) = days?.let { now + it.days.inWholeMilliseconds }
}

private sealed interface Form {
    data object NewUser : Form
    data class ResetPassword(val user: User) : Form
    data object NewPin : Form
    data class PinCreated(val pin: CreatedGuestPin) : Form
}

@Composable
fun AdminScreen() {
    val ui = LocalUi.current
    val admin = ui.app.admin
    val online = LocalOnline.current
    val state by admin.state.collectAsStateWithLifecycle()
    val account by ui.app.account.flow.collectAsStateWithLifecycle()
    var tab by rememberSaveable { mutableStateOf(AdminTab.USERS) }
    var form by remember { mutableStateOf<Form?>(null) }
    val allowed = account?.user?.isAdmin == true
    LaunchedEffect(online, allowed) { if (online && allowed) ui.app.attempt(admin::load) }

    Page("Admin", refresh = { ui.app.attempt(admin::load) }) {
        wide("header") {
            PageHeader("Admin") {
                if (allowed) {
                    AdminTab.entries.forEach {
                        val style = if (tab == it) ButtonStyle.PRIMARY else ButtonStyle.OUTLINE
                        Pill(it.label, { tab = it }, icon = it.icon, style = style)
                    }
                }
            }
        }
        if (!allowed) {
            wide { EmptyState(Lucide.ShieldCheck, "Admins only", "This page is only available to administrators.") }
            return@Page
        }
        when (tab) {
            AdminTab.USERS -> users(state, account?.user) { form = it }
            AdminTab.PINS -> pins(state.pins) { form = it }
            AdminTab.SCAN -> scan(state.scan)
        }
    }
    val close = { form = null }
    when (val current = form) {
        null -> return
        Form.NewUser -> NewUser(close)
        is Form.ResetPassword -> ResetPassword(current.user, close)
        Form.NewPin -> NewPin(close) { form = Form.PinCreated(it) }
        is Form.PinCreated -> PinCreated(current.pin, close)
    }
}

private fun LazyGridScope.loading() =
    wide { Box(Modifier.fillMaxWidth().padding(48.dp), Alignment.Center) { Spinner() } }

private fun LazyGridScope.users(state: AdminState, own: User?, open: (Form) -> Unit) {
    val users = state.users ?: return loading()
    wide("users") {
        val context = LocalContext.current
        val size = state.storage?.let { "${Formatter.formatShortFileSize(context, it.bytes)} in the library" }
        SectionHead("Users", joinFacts(formatCount(users.size, "account"), size)) {
            Pill("New user", { open(Form.NewUser) }, icon = Lucide.Plus)
        }
    }
    items(users, User::id, { GridItemSpan(maxLineSpan) }) { user ->
        UserRow(user, state, user.id == own?.id) { open(Form.ResetPassword(user)) }
    }
}

@Composable
private fun SectionHead(title: String, description: String, action: @Composable () -> Unit) = Column {
    SectionTitle(title, action)
    Text(description, Modifier.padding(bottom = 8.dp), LocalPalette.current.mutedForeground, style = Small)
}

@Composable
private fun AdminRow(title: String, vararg details: String?, actions: @Composable () -> Unit) = Row(
    Modifier.fillMaxWidth().heightIn(min = 72.dp),
    Arrangement.spacedBy(4.dp),
    Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Line(title)
        details.filterNotNull().forEach { Text(it, color = LocalPalette.current.mutedForeground, style = Small) }
    }
    actions()
}

@Composable
private fun UserRow(user: User, state: AdminState, own: Boolean, resetPassword: () -> Unit) = Column {
    val ui = LocalUi.current
    val admin = ui.app.admin
    val context = LocalContext.current
    val role = Role.entries.first { it.value == user.role }
    val last = state.isLastAdmin(user)
    val storage = state.storage?.of(user)
    val used = storage?.let { "${Formatter.formatShortFileSize(context, it.bytes)} used" }
    AdminRow(
        user.username,
        joinFacts("You".takeIf { own }, role.label.takeIf { last }, used),
        "Last admin. Promote another admin first.".takeIf { last },
    ) {
        if (!last) {
            Picker(role, Role.entries, Role::label) { next ->
                if (next != role) ui.app.attempt { admin.changeRole(user, next.value) }
            }
        }
        IconAction(Lucide.KeyRound, "Reset password for ${user.username}", resetPassword)
        if (!last) {
            IconAction(Lucide.Trash2, "Delete ${user.username}", {
                ui.prompt = Prompt.Confirm(
                    "Delete user?",
                    "The playlists, likes and history of ${user.username} will be removed.",
                    "Delete",
                ) { ui.app.attempt { admin.delete(user) } }
            })
        }
    }
    storage?.let { ActivityTable(it.activity) }
}

private fun LazyGridScope.pins(pins: List<GuestPin>?, open: (Form) -> Unit) {
    if (pins == null) return loading()
    wide("pins") {
        SectionHead("Guest PINs", "Temporary access for guests. Revoking a PIN logs out all of its devices.") {
            Pill("New PIN", { open(Form.NewPin) }, icon = Lucide.Plus)
        }
    }
    if (pins.isEmpty()) {
        wide {
            EmptyState(Lucide.KeyRound, "No guest PINs yet", "Create a PIN to let a guest listen without an account.")
        }
    }
    items(pins, GuestPin::id, { GridItemSpan(maxLineSpan) }) { PinRow(it) }
}

@Composable
private fun PinRow(pin: GuestPin) {
    val ui = LocalUi.current
    val status = pin.status(System.currentTimeMillis())
    AdminRow(
        pin.label,
        joinFacts(status.label, formatCount(pin.activeDevices, "active device")),
        "Created ${formatDateTime(pin.createdAt)}",
        pin.expiresAt?.let { "Expires ${formatDateTime(it)}" } ?: "Never expires",
    ) {
        if (status == PinStatus.REVOKED) return@AdminRow
        Pill("Revoke", {
            ui.prompt = Prompt.Confirm(
                "Revoke guest PIN?",
                "Every guest device using ${pin.label} is logged out.",
                "Revoke",
            ) { ui.app.attempt { ui.app.admin.revoke(pin) } }
        }, style = ButtonStyle.OUTLINE)
    }
}

private fun LazyGridScope.scan(scan: ScanStatus?) {
    if (scan == null) return loading()
    wide("scan") {
        SectionHead("Library scan", "Scan the music folder for new or changed files.") {
            if (scan.running) Spinner()
        }
    }
    wide("actions") { ScanActions() }
    val finished = if (scan.running) "In progress" else scan.finishedAt?.let(::formatDateTime)
    val facts = listOf(
        "Files seen" to "${scan.filesSeen}",
        "Files changed" to "${scan.filesChanged}",
        "Started" to scan.startedAt?.let(::formatDateTime),
        "Finished" to finished,
    )
    items(facts, { it.first }) { (label, value) -> Fact(label, value ?: "—") }
    if (scan.errors.isEmpty()) {
        wide { EmptyState(Lucide.ScanLine, "No scan errors", "Problems found while scanning files appear here.") }
        return
    }
    wide("errors") { SectionTitle(formatCount(scan.errors.size, "scan error")) }
    items(scan.errors, span = { GridItemSpan(maxLineSpan) }) { error ->
        Column(Modifier.padding(vertical = 6.dp)) {
            Text(error.path.ifEmpty { "(scan)" }, style = Small)
            Text(error.message, color = LocalPalette.current.danger, style = Small)
        }
    }
}

@Composable
private fun ScanActions() {
    val app = LocalUi.current.app
    Row(Modifier.padding(bottom = 12.dp), Arrangement.spacedBy(8.dp)) {
        Pill("Rescan", { app.attempt { app.admin.scan(full = false) } }, icon = Lucide.Play, style = ButtonStyle.OUTLINE)
        Pill("Full rescan", { app.attempt { app.admin.scan(full = true) } }, icon = Lucide.RotateCcw)
    }
}

@Composable
private fun Fact(label: String, value: String) {
    val palette = LocalPalette.current
    Column(
        Modifier.padding(bottom = 14.dp).background(palette.foreground.copy(alpha = 0.06f), RoundedCornerShape(12.dp))
            .fillMaxWidth().padding(16.dp),
        Arrangement.spacedBy(6.dp),
    ) {
        Text(label, color = palette.mutedForeground, style = Small)
        Text(value, style = poster(24.sp))
    }
}

@Composable
private fun NewUser(close: () -> Unit) {
    val ui = LocalUi.current
    val username = rememberTextFieldState()
    val password = remember { TextFieldState() }
    var role by remember { mutableStateOf(Role.USER) }
    val name = username.text.trim().toString()
    FormDialog(
        "New user",
        "Create an account that can sign in to mukke.",
        "Create user",
        name.isNotEmpty() && password.text.isNotEmpty(),
        close,
        submit = {
            ui.app.admin.createUser(name, password.text.toString(), role.value)
            close()
        },
    ) { done ->
        Field(username, "Username")
        PasswordField(password, "Password", action = ImeAction.Done, onAction = done)
        Text(PASSWORD_HINT, color = LocalPalette.current.mutedForeground, style = Small)
        Picker(role, Role.entries, Role::label) { role = it }
    }
}

@Composable
private fun ResetPassword(user: User, close: () -> Unit) {
    val ui = LocalUi.current
    val password = remember { TextFieldState() }
    FormDialog(
        "Reset password",
        "Set a new password for ${user.username}. $PASSWORD_HINT",
        "Reset",
        password.text.isNotEmpty(),
        close,
        submit = {
            ui.app.admin.resetPassword(user, password.text.toString())
            ui.app.messages.tryEmit("Password reset for ${user.username}")
            close()
        },
    ) { done -> PasswordField(password, "New password", action = ImeAction.Done, onAction = done) }
}

@Composable
private fun NewPin(close: () -> Unit, created: (CreatedGuestPin) -> Unit) {
    val ui = LocalUi.current
    val field = rememberTextFieldState()
    var expiry by remember { mutableStateOf(Expiry.WEEK) }
    val label = field.text.trim().toString()
    FormDialog(
        "New guest PIN",
        "Guests can browse and play without changing anything.",
        "Create PIN",
        label.isNotEmpty(),
        close,
        submit = { created(ui.app.admin.createPin(label, expiry.from(System.currentTimeMillis()))) },
    ) { done ->
        Field(
            field,
            "Kitchen tablet",
            label = "Label",
            capitalization = KeyboardCapitalization.Sentences,
            action = ImeAction.Done,
            onAction = done,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Expires after")
            Picker(expiry, Expiry.entries, Expiry::label) { expiry = it }
        }
    }
}

@Composable
private fun PinCreated(created: CreatedGuestPin, close: () -> Unit) {
    val ui = LocalUi.current
    val account by ui.app.account.flow.collectAsStateWithLifecycle()
    val url = "${account?.server}guest?pin=${created.pin}"
    val context = LocalContext.current
    AlertDialog(
        close,
        title = { Text("Guest PIN created", style = poster(32.sp)) },
        text = {
            Column(
                Modifier.fillMaxWidth(),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterHorizontally,
            ) {
                Text("Copy the PIN or share the QR code now. It will not be shown again.", style = Small)
                Line(created.label, muted = true)
                Text(created.pin, style = poster(48.sp).copy(letterSpacing = 6.sp))
                QrCodeImage(url)
                Text(url, style = Small, textAlign = TextAlign.Center)
            }
        },
        confirmButton = { Pill("Done", close) },
        dismissButton = {
            Pill("Copy PIN", { copySecret(context, created.pin) }, icon = Lucide.Copy, style = ButtonStyle.OUTLINE)
        },
    )
}

@Composable
private fun QrCodeImage(content: String) {
    val code = remember(content) { QrCode.encodeText(content, QrCode.Ecc.MEDIUM) }
    Canvas(
        Modifier.size(200.dp).background(Color.White, RoundedCornerShape(6.dp))
            .semantics { contentDescription = "Guest login QR code" },
    ) {
        val module = (size.width / (code.size + 2 * QR_BORDER)).toInt().toFloat()
        val margin = (size.width - module * code.size) / 2
        for (y in 0 until code.size) {
            for (x in 0 until code.size) {
                if (code.getModule(x, y)) {
                    drawRect(Color.Black, Offset(margin + x * module, margin + y * module), Size(module, module))
                }
            }
        }
    }
}
