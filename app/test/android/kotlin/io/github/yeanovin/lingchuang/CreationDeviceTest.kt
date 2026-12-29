package io.github.yeanovin.lingchuang

import android.graphics.Bitmap
import androidx.test.platform.app.InstrumentationRegistry
import io.github.yeanovin.lingchuang.bridge.*
import org.junit.Assert.*
import org.junit.Test
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.util.UUID
import java.util.concurrent.atomic.AtomicReference

class CreationDeviceTest {
    private fun isolated(test: (AppClient, File) -> Unit) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = context.cacheDir.resolve("creation-qa-${UUID.randomUUID()}").apply { mkdirs() }
        try { AppClient.open(directory.resolve("app.db").absolutePath).use { test(it, directory) } }
        finally { directory.deleteRecursively() }
    }

    @Test fun writingContextReferencesAndCoversSurviveAndroidReopen() = isolated { core, directory ->
        val project = core.createProject("设备创作验收")
        val book = core.books(project.id).first()
        val chapter = core.bookChapters(book.id, "").first()
        val raw = "前𠮷e\u0301👨‍👩‍👧‍👦后\u0000原文"
        var document = core.saveDocument(chapter.id, chapter.revision, chapter.title, raw)
        val volume = core.createWritingItem(book.id, "volume", "分卷", "")
        document = core.assignVolume(chapter.id, document.revision, volume.id)
        assertEquals(volume.id, core.writingPage(book.id, "chapter", false, "").single().volumeId)
        val note = core.createWritingItem(book.id, "note", "便签", "")
        core.saveDocument(note.id, note.revision, note.title, raw)
        core.trashWriting("note", note.id, true)
        assertEquals(note.id, core.writingPage(book.id, "note", true, "").single().id)
        core.trashWriting("note", note.id, false)
        val image = directory.resolve("cover.jpg")
        val bitmap = Bitmap.createBitmap(32, 48, Bitmap.Config.ARGB_8888)
        try { image.outputStream().use { assertTrue(bitmap.compress(Bitmap.CompressFormat.JPEG, 90, it)) } }
        finally { bitmap.recycle() }
        core.setBookCover(book.id, image.absolutePath)
        val details = core.bookDetails(book.id)
        core.saveBookDetails(book.id, details.revision, "设备书籍", "简介𠮷", "说明")
        val world = core.createWorld("设备资料快照")
        val person = core.createEntity(world.id, "person", "人物").let { core.saveEntity(it.copy(canonStatus = "approved", body = raw)) }
        core.bindBook(book.id, world.id)
        val reference = core.addTextReference(chapter.id, document.revision, person.id, 1, 3)
        core.saveEntity(person.copy(title = "改名人物"))
        assertEquals("改名人物", core.textReferences(chapter.id).single().title)
        core.removeTextReference(reference.id)
        val bundle = core.buildContext(world.id, listOf(person.id), 4096u, false, false)
        val chat = core.createConversation()
        assertNull(core.conversationContext(chat.id))
        core.attachContext(chat.id, bundle.id)
        assertEquals(bundle.id, core.conversationContext(chat.id)?.id)
        assertTrue(core.contextBundle(bundle.id).sources.single().text.contains(raw))
        val backup = directory.resolve("backup.db")
        core.backup(backup.absolutePath); core.restore(backup.absolutePath)
        AppClient.open(directory.resolve("app.db").absolutePath).use { reopened ->
            assertEquals(raw, reopened.document(chapter.id).body)
            assertTrue(reopened.bookDetails(book.id).hasCover)
            assertEquals(raw, reopened.document(note.id).body)
            assertEquals(bundle.id, reopened.conversationContext(chat.id)?.id)
        }
    }

    @Test fun allFourProtocolsRunOnAndroidWithLocalSseAndJson() = isolated { core, directory ->
        val failure = AtomicReference<Throwable?>()
        val server = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).apply { soTimeout = 20000 }
        val protocols = listOf("openai_chat", "openai_responses", "anthropic", "google")
        val worker = Thread {
            try {
                for (protocol in protocols) for (stream in listOf(true, false)) server.accept().use { socket ->
                    socket.soTimeout = 10000
                    val input = socket.getInputStream(); val header = StringBuilder()
                    while (!header.endsWith("\r\n\r\n")) { val next = input.read(); check(next >= 0); header.append(next.toChar()) }
                    val count = header.lines().first { it.startsWith("content-length:", true) }.substringAfter(':').trim().toInt()
                    val request = ByteArray(count); var read = 0
                    while (read < count) { val n = input.read(request, read, count - read); check(n > 0); read += n }
                    val body = request.toString(Charsets.UTF_8)
                    check(!body.contains("DEVICE_WORLD_PRIVATE"))
                    check(!header.lineSequence().first().contains("fixture-device-key"))
                    val json = when (protocol) {
                        "openai_responses" -> {
                            check(header.startsWith("POST /v1/responses ")); check(body.contains("\"store\":false"))
                            """{"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"建议𠮷"}]}],"usage":{"input_tokens":9,"output_tokens":3}}"""
                        }
                        "anthropic" -> {
                            check(header.contains("x-api-key: fixture-device-key", true))
                            """{"content":[{"type":"text","text":"建议𠮷"}],"stop_reason":"end_turn","usage":{"input_tokens":9,"output_tokens":3}}"""
                        }
                        "google" -> {
                            check(header.contains("x-goog-api-key: fixture-device-key", true))
                            """{"candidates":[{"index":0,"content":{"parts":[{"text":"建议𠮷"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":9,"candidatesTokenCount":3}}"""
                        }
                        else -> """{"choices":[{"message":{"content":"建议𠮷"},"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":3}}"""
                    }
                    val response = if (!stream) json else when (protocol) {
                        "openai_responses" -> "data: {\"type\":\"response.output_text.delta\",\"delta\":\"建议𠮷\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"usage\":{\"input_tokens\":9,\"output_tokens\":3}}}\n\n"
                        "anthropic" -> "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":9}}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"建议𠮷\"}}\n\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":3}}\n\ndata: {\"type\":\"message_stop\"}\n\n"
                        "google" -> "data: $json\n\n"
                        else -> "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"建议𠮷\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":3}}\n\ndata: [DONE]\n\n"
                    }
                    val bytes = response.toByteArray(Charsets.UTF_8)
                    socket.getOutputStream().apply { write("HTTP/1.1 200 OK\r\nContent-Type: ${if (stream) "text/event-stream" else "application/json"}\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(bytes); flush() }
                }
            } catch (error: Throwable) { failure.set(error) }
        }.apply { isDaemon = true; start() }
        try {
            val privateWorld = core.createWorld("未附资料")
            core.createEntity(privateWorld.id, "note", "DEVICE_WORLD_PRIVATE")
            val project = core.createProject("设备写作建议")
            val chapter = core.bookChapters(core.books(project.id).first().id, "").first()
            var original = core.saveDocument(chapter.id, chapter.revision, chapter.title, "前𠮷后")
            for (protocol in protocols) for (stream in listOf(true, false)) {
                core.saveProviderSettings(ProviderSettings("http://127.0.0.1:${server.localPort}/v1", "device-fixture", "openai", protocol, "{}", stream))
                val job = core.prepareWritingJob(chapter.id, original.revision, "rewrite", 1, 3, "")
                val generation = core.startWritingJob(job.id, "fixture-device-key")
                val end = android.os.SystemClock.elapsedRealtime() + 15000
                while (core.generation(generation).status in listOf("queued", "streaming")) { check(android.os.SystemClock.elapsedRealtime() < end); Thread.sleep(20) }
                assertEquals(core.generation(generation).error, "complete", core.generation(generation).status)
                assertEquals("前建议𠮷后", core.applyWritingJob(job.id).body)
                original = core.undoWritingJob(job.id)
                assertEquals("前𠮷后", original.body)
                assertEquals(9uL, core.attempt(generation).inputTokens)
                assertEquals(3uL, core.attempt(generation).outputTokens)
            }
            worker.join(2000); failure.get()?.let { throw AssertionError("Local protocol fixture failed", it) }
            val backup = directory.resolve("protocol.db"); core.backup(backup.absolutePath)
            assertFalse(backup.readBytes().toString(Charsets.ISO_8859_1).contains("fixture-device-key"))
        } finally { server.close(); worker.join(2000) }
    }
}
