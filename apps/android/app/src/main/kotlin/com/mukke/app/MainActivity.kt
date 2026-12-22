package com.mukke.app

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.mukke.app.ui.MukkeTheme
import com.mukke.app.ui.Shell
import com.mukke.app.ui.isDark
import com.mukke.app.ui.screens.LoginScreen
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

private val SYNC_INTERVAL = 60.seconds
private val RETRY_INTERVAL = 15.seconds

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        keepInSync()
        setContent {
            val settings by app.settings.flow.collectAsStateWithLifecycle()
            val account by app.account.flow.collectAsStateWithLifecycle()
            val dark = isDark(settings.theme)
            val session = account?.takeIf { it.token != null }
            LaunchedEffect(dark, session == null) {
                enableEdgeToEdge(systemBar(dark && session != null), systemBar(dark))
            }
            MukkeTheme(dark) {
                if (session == null) LoginScreen(app) else Shell(app, session)
            }
        }
    }

    private fun systemBar(dark: Boolean) = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark }

    private fun keepInSync() {
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    app.visible.value = true
                    try {
                        awaitCancellation()
                    } finally {
                        app.visible.value = false
                    }
                }
                app.account.flow.map { it?.token }.combine(app.api.online, ::Pair).distinctUntilChanged()
                    .collectLatest { (_, online) ->
                        while (true) {
                            app.repository.sync()
                            delay(if (online) SYNC_INTERVAL else RETRY_INTERVAL)
                        }
                    }
            }
        }
    }
}
