// SPDX-License-Identifier: AGPL-3.0-only
package io.github.yeanovin.lingchuang.prototype

import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage

// Use the same shell-launch path as the repository's physical-device UI tests.
// Avoid the ActivityScenario launch wait that stalled on the tested vendor
// device; keep lifecycle waits bounded. No application data is cleared here.
internal class PrototypeTestHost {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    fun launch(scale: Float = 0f) {
        val component = "${instrumentation.targetContext.packageName}/.PrototypeActivity"
        instrumentation.uiAutomation.executeShellCommand("am start -W -f 0x10008000 -n $component --ef prototype_font_scale $scale").use { descriptor ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use { check("Error:" !in it.readText()) }
        }
        awaitActivity()
    }
    private fun resumed(): PrototypeActivity? {
        var activity: PrototypeActivity? = null
        instrumentation.runOnMainSync {
            activity = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<PrototypeActivity>().singleOrNull()
        }
        return activity
    }
    fun onActivity(action: (PrototypeActivity) -> Unit) {
        instrumentation.runOnMainSync {
            action(ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<PrototypeActivity>().single())
        }
    }
    private fun awaitActivity(previous: PrototypeActivity? = null) {
        val deadline = System.nanoTime() + 15_000_000_000L
        while (System.nanoTime() < deadline) {
            if (resumed()?.let { it !== previous } == true) return
            Thread.sleep(20)
        }
        error("Prototype Activity did not resume within 15 seconds")
    }
    fun recreate() {
        val previous = checkNotNull(resumed())
        onActivity { it.recreate() }
        awaitActivity(previous)
    }
    fun close() { resumed()?.let { activity -> instrumentation.runOnMainSync { activity.finishAndRemoveTask() } } }
}
