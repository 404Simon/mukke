package com.mukke.app.data

import android.app.Notification
import android.content.Context
import android.content.pm.ServiceInfo
import android.os.Build
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import com.mukke.app.R
import com.mukke.app.app

private const val CHANNEL = "downloads"
private const val NOTIFICATION_ID = 2

class DownloadWorker(context: Context, parameters: WorkerParameters) : CoroutineWorker(context, parameters) {
    override suspend fun doWork(): Result {
        NotificationManagerCompat.from(applicationContext).createNotificationChannel(
            NotificationChannelCompat.Builder(CHANNEL, NotificationManagerCompat.IMPORTANCE_LOW)
                .setName("Downloads").build(),
        )
        return when (applicationContext.app.downloads.run(::showProgress)) {
            DownloadOutcome.DONE -> Result.success()
            DownloadOutcome.UNREACHABLE -> Result.retry()
            DownloadOutcome.INCOMPLETE -> Result.failure()
        }
    }

    private suspend fun showProgress(state: DownloadState) {
        val notification = notification(state)
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0
        try {
            setForeground(ForegroundInfo(NOTIFICATION_ID, notification, type))
        } catch (_: IllegalStateException) {
            return
        }
    }

    private fun notification(state: DownloadState): Notification {
        val total = state.wanted.size
        val done = total - state.pending.size
        return NotificationCompat.Builder(applicationContext, CHANNEL)
            .setSmallIcon(R.drawable.ic_logo)
            .setContentTitle("Downloading music")
            .setContentText("$done of $total tracks")
            .setProgress(total, done, false)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .build()
    }
}
