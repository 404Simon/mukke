package com.mukke.app

import androidx.compose.runtime.MonotonicFrameClock
import com.mukke.app.ui.PlayerSheet
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.plus
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.currentTime
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class PlayerSheetTest {
    private fun TestScope.openSheet() = PlayerSheet(this + FrameClock(this)).apply {
        settle(open = true)
        advanceUntilIdle()
    }

    @Test
    fun `a short pull returns to the top`() = runTest {
        val sheet = openSheet()
        sheet.drag(0.1f)
        sheet.release(velocity = 0f)
        advanceUntilIdle()
        assertTrue(sheet.open)
        assertEquals(0f, sheet.hidden)
    }

    @Test
    fun `a long pull or a flick closes the player`() = runTest {
        listOf(0.4f to 0f, 0.05f to 2f).forEach { (distance, velocity) ->
            val sheet = openSheet()
            sheet.drag(distance)
            sheet.release(velocity)
            advanceUntilIdle()
            assertFalse(sheet.open)
            assertEquals(1f, sheet.hidden)
        }
    }

    @Test
    fun `grabbing the sheet stops it from settling`() = runTest {
        val sheet = openSheet()
        sheet.drag(0.4f)
        sheet.release(velocity = 0f)
        delay(50.milliseconds)
        sheet.drag(0f)
        val held = sheet.hidden
        advanceUntilIdle()
        assertEquals(held, sheet.hidden)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
private class FrameClock(private val scope: TestScope) : MonotonicFrameClock {
    override suspend fun <R> withFrameNanos(onFrame: (frameTimeNanos: Long) -> R): R {
        delay(16.milliseconds)
        return onFrame(scope.currentTime * 1_000_000)
    }
}
