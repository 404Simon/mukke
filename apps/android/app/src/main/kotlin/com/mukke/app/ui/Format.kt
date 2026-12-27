package com.mukke.app.ui

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

fun formatDuration(ms: Long): String {
    val seconds = ms.coerceAtLeast(0) / 1000
    val (hours, minutes) = seconds / 3600 to seconds % 3600 / 60
    return if (hours > 0) "%d:%02d:%02d".format(Locale.ROOT, hours, minutes, seconds % 60)
    else "%d:%02d".format(Locale.ROOT, minutes, seconds % 60)
}

fun formatLongDuration(ms: Long): String {
    val total = (ms + 30_000) / 60_000
    val (hours, minutes) = total / 60 to total % 60
    return when {
        hours > 0 && minutes > 0 -> "$hours h $minutes min"
        hours > 0 -> "$hours h"
        total > 0 -> "$total min"
        else -> formatDuration(ms)
    }
}

fun formatCount(count: Int, singular: String) = "$count $singular${if (count == 1) "" else "s"}"

fun joinFacts(vararg facts: Any?) = facts.filterNotNull().joinToString(" · ")

private fun localTime(ms: Long) = Instant.ofEpochMilli(ms).atZone(ZoneId.systemDefault())

fun formatDateTime(ms: Long): String =
    localTime(ms).format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT))

fun formatTime(ms: Long): String = localTime(ms).format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT))

fun formatDay(ms: Long, today: LocalDate = LocalDate.now()): String = when (val day = localTime(ms).toLocalDate()) {
    today -> "Today"
    today.minusDays(1) -> "Yesterday"
    else -> day.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG))
}

fun formatPeriod(days: Int) = when (days) {
    1 -> "24 hours"
    365 -> "Year"
    else -> "$days days"
}
