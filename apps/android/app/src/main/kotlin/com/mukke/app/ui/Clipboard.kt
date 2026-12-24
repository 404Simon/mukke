package com.mukke.app.ui

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle
import androidx.core.content.getSystemService

private const val SENSITIVE = "android.content.extra.IS_SENSITIVE"

fun copySecret(context: Context, secret: String) {
    val clip = ClipData(ClipDescription(null, arrayOf(ClipDescription.MIMETYPE_TEXT_PLAIN)), ClipData.Item(secret))
    clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
    context.getSystemService<ClipboardManager>()?.setPrimaryClip(clip)
}
