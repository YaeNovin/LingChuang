package io.github.yeanovin.lingchuang

import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import androidx.test.platform.app.InstrumentationRegistry
import io.github.yeanovin.lingchuang.bridge.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TestRule
import java.net.InetAddress
import java.net.ServerSocket
import java.util.UUID

class FoundationDeviceTest {
    private val compose by lazy { createEmptyComposeRule() }
    @get:Rule val deviceRule = TestRule { base, description ->
        if (description.methodName.startsWith("composing")) compose.apply(base, description) else base
    }
    private val activity: MainActivity get() {
        var result: MainActivity? = null
        val read = { result = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).filterIsInstance<MainActivity>().firstOrNull(); Unit }
        if (android.os.Looper.myLooper() == android.os.Looper.getMainLooper()) read() else InstrumentationRegistry.getInstrumentation().runOnMainSync(read)
        return checkNotNull(result) { "MainActivity is not resumed" }
    }
    private fun await(timeout: Long = 20000, predicate: () -> Boolean) {
        val deadline = android.os.SystemClock.elapsedRealtime() + timeout
        while (!predicate()) { check(android.os.SystemClock.elapsedRealtime() < deadline) { "Native condition timed out" }; Thread.sleep(20) }
    }
    private val context get() = InstrumentationRegistry.getInstrumentation().targetContext
    private fun isolated(): AppClient = AppClient.open(context.cacheDir.resolve("qa-${UUID.randomUUID()}.db").absolutePath)

    @Test fun launcherLoadsAdaptiveArtworkAndThemedAlpha() {
        assertEquals("io.github.yeanovin.lingchuang.debug", context.packageName)
        val icon = context.packageManager.getApplicationIcon(context.packageName)
        assertTrue(icon is android.graphics.drawable.AdaptiveIconDrawable)
        val adaptive = icon as android.graphics.drawable.AdaptiveIconDrawable
        fun verifyLayer(layer: android.graphics.drawable.Drawable) {
            val bitmap = android.graphics.Bitmap.createBitmap(432, 432, android.graphics.Bitmap.Config.ARGB_8888)
            layer.setBounds(0, 0, 432, 432)
            layer.draw(android.graphics.Canvas(bitmap))
            assertEquals(0, android.graphics.Color.alpha(bitmap.getPixel(0, 0)))
            val pixels = IntArray(432 * 432); bitmap.getPixels(pixels, 0, 432, 0, 0, 432, 432)
            val coverage = pixels.count { android.graphics.Color.alpha(it) > 16 }
            assertTrue("Empty or solid icon layer", coverage in 1000..100000)
            bitmap.recycle()
        }
        verifyLayer(adaptive.foreground)
        if (android.os.Build.VERSION.SDK_INT >= 33) verifyLayer(checkNotNull(adaptive.monochrome))
    }

    @Test fun actualArm64SqliteSearchAndUnicodeOffsets() {
        val core = isolated()
        val p = core.createProject("索引验证")
        val d = core.documents("chapter", p.id).first()
        val raw = "𠮷 主角走进长安城，遇见欧阳明。 cafe\u0301 👨‍👩‍👧‍👦 禰\uDB40\uDD00"
        core.saveDocument(d.id, d.revision, d.title, raw)
        for (query in listOf("长", "长安", "长安城", "欧阳明", "𠮷", "café", "👨‍👩‍👧‍👦")) assertEquals(query, 1, core.search(query, "chapter", p.id).size)
        assertEquals("short-gram-index", core.search("长安", "chapter", p.id).first().route)
        assertEquals("fts5-trigram", core.search("长安城", "chapter", p.id).first().route)
        assertEquals(raw, core.document(d.id).body)
        val hit = findInText(raw, "café").first()
        assertEquals("cafe\u0301", raw.substring(hit.startUtf16.toInt(), hit.endUtf16.toInt()))
        assertEquals(4uL, utf16ToUtf8("𠮷", 2uL))
        try { utf16ToUtf8("𠮷", 1uL); fail("half surrogate accepted") } catch (_: AppException) { }
        val m = textMetrics("a𠮷e\u0301")
        assertEquals(8uL, m.utf8Bytes); assertEquals(5uL, m.utf16Units); assertEquals(3uL, m.graphemeCount)
    }

    @Test fun composingInputSavesRawTextAndReplacementSurvivesRecreation() {
        // Shell launch avoids the vendor's blocking Instrumentation.startActivitySync path.
        InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("am start -W -n ${context.packageName}/io.github.yeanovin.lingchuang.MainActivity").use { descriptor ->
            val output = android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use { it.readText() }
            check("Error:" !in output) { "Could not launch MainActivity" }
        }
        compose.waitUntil(10000) { compose.onAllNodesWithText("新建作品").fetchSemanticsNodes().isNotEmpty() }
        val title = "输入验证${System.currentTimeMillis()}"
        compose.onNodeWithText("新建作品").performClick()
        compose.onNode(hasSetTextAction()).performTextInput(title)
        compose.onNodeWithText("创建").performClick()
        compose.waitUntil(10000) { compose.onAllNodesWithText("第一章").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("第一章").performClick()
        compose.onNodeWithTag("document_body").performClick()
        val raw = "中文𠮷 e\u0301 👨‍👩‍👧‍👦 长安城"
        compose.runOnIdle {
            fun editorView(view: View): View? {
                if (view.javaClass.name.endsWith("AndroidComposeView")) return view
                if (view is ViewGroup) for (index in 0 until view.childCount) editorView(view.getChildAt(index))?.let { return it }
                return null
            }
            val host = editorView(activity.window.decorView) ?: error("Compose host missing")
            val connection = host.onCreateInputConnection(EditorInfo()) ?: error("InputConnection missing")
            connection.beginBatchEdit(); connection.setComposingText("zhong", 1); connection.endBatchEdit()
        }
        compose.waitForIdle()
        compose.runOnIdle {
            fun connection(view: View): android.view.inputmethod.InputConnection? {
                if (view.javaClass.name.endsWith("AndroidComposeView")) return view.onCreateInputConnection(EditorInfo())
                if (view is ViewGroup) for (i in 0 until view.childCount) connection(view.getChildAt(i))?.let { return it }
                return null
            }
            val input = connection(activity.window.decorView) ?: error("InputConnection missing")
            input.beginBatchEdit(); input.setComposingText(raw, 1); input.finishComposingText(); input.endBatchEdit()
        }
        val app = activity.application as FoundationApplication
        var chapterId = ""
        compose.waitUntil(10000) {
            val project = app.core.projects().firstOrNull { it.title == title }
            val doc = project?.let { app.core.documents("chapter", it.id).firstOrNull() }
            if (doc != null) chapterId = doc.id
            doc?.body == raw
        }
        compose.onNodeWithText("查找替换").performClick()
        compose.onNodeWithTag("find_query").performTextInput("长安")
        compose.onNodeWithTag("find_replacement").performTextInput("洛阳")
        compose.onNodeWithText("替换首处").performClick()
        compose.waitUntil(10000) { app.core.document(chapterId).body == raw.replace("长安", "洛阳") }
        compose.runOnIdle { activity.recreate() }
        assertEquals(raw.replace("长安", "洛阳"), app.core.document(chapterId).body)
    }

    @Test fun nativeStreamingAndKeystoreStayOutsideOrdinaryDatabase() {
        val core = isolated()
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        var captured = ""
        val worker = Thread {
            server.accept().use { socket ->
                val input = socket.getInputStream(); val header = StringBuilder()
                while (!header.endsWith("\r\n\r\n")) { val byte = input.read(); if (byte < 0) error("EOF"); header.append(byte.toChar()) }
                val length = header.lines().first { it.startsWith("content-length:", true) }.substringAfter(':').trim().toInt()
                val payload = ByteArray(length); var read = 0; while (read < length) { val n = input.read(payload, read, length - read); if (n < 0) error("EOF"); read += n }; captured = payload.toString(Charsets.UTF_8)
                val body = "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"真机回复：中文𠮷\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n".toByteArray(Charsets.UTF_8)
                val output = socket.getOutputStream(); output.write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray()); body.forEach { output.write(byteArrayOf(it)); output.flush() }
            }
        }.apply { isDaemon = true; start() }
        try {
            val world = core.createWorld("秘密世界")
            val entry = core.createDocument(world.id, "设定", "不可自动附加")
            core.saveDocument(entry.id, 0, entry.title, "SECRET_WORLD_DATA")
            core.saveProvider("http://127.0.0.1:${server.localPort}/v1", "fixture-model")
            val conversation = core.createConversation()
            val run = core.startChat(conversation.id, "这是普通询问", "fixture-local-key")
            await { core.generation(run).status !in listOf("queued", "streaming") }
            assertEquals("complete", core.generation(run).status)
            assertEquals("真机回复：中文𠮷", core.messages(conversation.id).last().body)
            worker.join(2000)
            assertFalse(captured.contains("SECRET_WORLD_DATA"))
            val secrets = SecretStore(context, "qa")
            secrets.save("fixture-local-key", "https://provider-a.example/v1"); assertEquals("fixture-local-key", secrets.read("https://provider-a.example/v1"))
            assertFalse(secrets.present("https://provider-b.example/v1")); assertEquals("", secrets.read("https://provider-b.example/v1"))
            val stored = context.getSharedPreferences("provider_secret_qa", Context.MODE_PRIVATE).all.values.joinToString()
            assertFalse(stored.contains("fixture-local-key")); secrets.clear()
        } finally { server.close() }
    }

    @Test fun stoppedNativeStreamCommitsPartialTextAndBackupExcludesKey() {
        val core = isolated()
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        val release = java.util.concurrent.CountDownLatch(1)
        val worker = Thread {
            server.accept().use { socket ->
                val input = socket.getInputStream(); val header = StringBuilder()
                while (!header.endsWith("\r\n\r\n")) { val b = input.read(); if (b < 0) return@Thread; header.append(b.toChar()) }
                val size = header.lines().first { it.startsWith("content-length:", true) }.substringAfter(':').trim().toInt()
                var remaining = size
                while (remaining > 0) { if (input.read() < 0) return@Thread; remaining-- }
                val output = socket.getOutputStream()
                output.write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"部分𠮷\"}}]}\n\n".toByteArray(Charsets.UTF_8))
                output.flush(); release.await(20, java.util.concurrent.TimeUnit.SECONDS)
            }
        }.apply { isDaemon = true; start() }
        val backup = context.cacheDir.resolve("qa-backup-${UUID.randomUUID()}.db")
        try {
            core.saveProvider("http://127.0.0.1:${server.localPort}/v1", "fixture")
            val conversation = core.createConversation()
            val run = core.startChat(conversation.id, "停止验证", "fixture-never-in-db-key")
            await { core.generation(run).text == "部分𠮷" }
            try { core.restore(backup.absolutePath); fail("restore accepted during streaming") } catch (_: AppException) { }
            core.stopGeneration(run)
            await { core.generation(run).status !in listOf("queued", "streaming") }
            assertEquals("stopped", core.generation(run).status)
            assertEquals("部分𠮷", core.messages(conversation.id).last().body)
            assertEquals("stopped", core.messages(conversation.id).last().status)
            core.backup(backup.absolutePath)
            assertFalse(backup.readBytes().toString(Charsets.ISO_8859_1).contains("fixture-never-in-db-key"))
            core.restore(backup.absolutePath)
            assertEquals("部分𠮷", core.messages(conversation.id).last().body)
            try { core.generation(run); fail("stale generation survived restore") } catch (_: AppException) { }
        } finally { release.countDown(); server.close(); worker.join(2000); backup.delete() }
    }
}
