package io.github.yeanovin.lingchuang.toolchain

import com.sun.net.httpserver.HttpServer
import io.github.yeanovin.lingchuang.bridge.*
import java.io.File
import java.net.InetSocketAddress
import java.awt.image.BufferedImage
import javax.imageio.ImageIO

private fun waitFor(core: AppClient, generation: String): GenerationSnapshot {
    val deadline = System.nanoTime() + 15_000_000_000L
    while (System.nanoTime() < deadline) {
        val value = core.generation(generation)
        if (value.status !in listOf("queued", "streaming")) return value
        Thread.sleep(20)
    }
    core.stopGeneration(generation)
    error("Local fixture generation did not terminate")
}

fun thirdBatchAcceptance(core: AppClient, directory: File) {
    val project = core.createProject("第三批宿主作品")
    val book = core.books(project.id).first()
    val chapter = core.bookChapters(book.id, "").first()
    val raw = "前𠮷e\u0301👨‍👩‍👧‍👦后\u0000原文"
    var document = core.saveDocument(chapter.id, chapter.revision, chapter.title, raw)
    val volume = core.createWritingItem(book.id, "volume", "第一卷", "")
    document = core.assignVolume(chapter.id, document.revision, volume.id)
    check(core.writingPage(book.id, "chapter", false, "").single().volumeId == volume.id)
    val note = core.createWritingItem(book.id, "note", "便签", "")
    core.saveDocument(note.id, note.revision, note.title, raw)
    core.trashWriting("note", note.id, true)
    check(core.writingPage(book.id, "note", true, "").single().id == note.id)
    core.trashWriting("note", note.id, false)
    check(core.document(note.id).body == raw)
    val detail = core.bookDetails(book.id)
    core.saveBookDetails(book.id, detail.revision, "宿主书名", "简介𠮷", "说明")
    val image = directory.resolve("cover.jpg")
    ImageIO.write(BufferedImage(32, 48, BufferedImage.TYPE_INT_RGB), "jpg", image)
    core.setBookCover(book.id, image.absolutePath)
    val exported = directory.resolve("cover-export.jpg"); core.exportBookCover(book.id, exported.absolutePath)
    check(image.readBytes().contentEquals(exported.readBytes()))
    core.deleteBook(book.id); check(core.writingTrash(project.id).any { it.id == book.id })
    core.trashWriting("book", book.id, false); check(core.document(chapter.id).body == raw)
    val world = core.createWorld("第三批宿主世界")
    val person = core.createEntity(world.id, "person", "引用人物").let { core.saveEntity(it.copy(body = "公开资料𠮷", canonStatus = "approved")) }
    core.bindBook(book.id, world.id)
    val reference = core.addTextReference(chapter.id, document.revision, person.id, 1, 3)
    core.saveEntity(person.copy(title = "引用改名"))
    check(core.textReferences(chapter.id).single().title == "引用改名")
    core.removeTextReference(reference.id)
    val currentPerson = core.entity(person.id)
    val bundle = core.buildContext(world.id, listOf(person.id), 4096u, false, false)
    check(bundle.sources.single().revision == currentPerson.revision)
    check(bundle.sources.single().text.contains("公开资料𠮷"))
    check(core.providerProfiles().filter { it.id != "legacy" }.map { it.id }.toSet() == setOf("openai", "claude", "gemini", "deepseek", "qwen"))
    val original = core.provider()
    val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    var protocol = "openai_chat"
    var streaming = true
    var worldProposal = ""
    var expectedContext = false
    val captured = mutableListOf<String>()
    server.createContext("/") { exchange ->
        val request = exchange.requestBody.bufferedReader(Charsets.UTF_8).use { it.readText() }
        captured += request
        check(!exchange.requestURI.toString().contains("host-fixture-key"))
        if (expectedContext) check(request.contains("公开资料")) else check(!request.contains("公开资料"))
        val response = if (worldProposal.isNotEmpty()) {
            val escaped = worldProposal.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n")
            "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"$escaped\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n"
        } else when (protocol) {
            "openai_responses" -> {
                check(exchange.requestURI.path.endsWith("/responses")); check(request.contains("\"store\":false"))
                if (streaming) "data: {\"type\":\"response.output_text.delta\",\"delta\":\"建议𠮷\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"usage\":{\"input_tokens\":9,\"output_tokens\":3}}}\n\n"
                else """{"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"建议𠮷"}]}],"usage":{"input_tokens":9,"output_tokens":3}}"""
            }
            "anthropic" -> {
                check(exchange.requestHeaders.getFirst("x-api-key") == "host-fixture-key")
                check(exchange.requestHeaders.getFirst("anthropic-version") == "2023-06-01")
                if (streaming) "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":9}}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"建议𠮷\"}}\n\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":3}}\n\ndata: {\"type\":\"message_stop\"}\n\n"
                else """{"content":[{"type":"text","text":"建议𠮷"}],"stop_reason":"end_turn","usage":{"input_tokens":9,"output_tokens":3}}"""
            }
            "google" -> {
                check(exchange.requestHeaders.getFirst("x-goog-api-key") == "host-fixture-key")
                check(exchange.requestURI.path.endsWith(if (streaming) ":streamGenerateContent" else ":generateContent"))
                val json = """{"candidates":[{"index":0,"content":{"parts":[{"text":"建议𠮷"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":9,"candidatesTokenCount":3}}"""
                if (streaming) "data: $json\n\n" else json
            }
            else -> if (streaming) "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"建议𠮷\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":3}}\n\ndata: [DONE]\n\n"
                else """{"choices":[{"message":{"content":"建议𠮷"},"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":3}}"""
        }
        val bytes = response.toByteArray(Charsets.UTF_8)
        exchange.responseHeaders.set("Content-Type", if (streaming) "text/event-stream" else "application/json")
        exchange.sendResponseHeaders(200, bytes.size.toLong()); exchange.responseBody.use { it.write(bytes) }
    }
    server.start()
    try {
        val base = "http://127.0.0.1:${server.address.port}/v1"
        for (p in listOf("openai_chat", "openai_responses", "anthropic", "google")) {
            protocol = p
            for (stream in listOf(true, false)) {
                streaming = stream
                core.saveProviderSettings(ProviderSettings(base, "manual-host-model", "openai", p, "{}", stream))
                val chat = core.createConversation()
                check(core.conversationContext(chat.id) == null)
                val generation = core.startChat(chat.id, "独立询问", "host-fixture-key")
                val result = waitFor(core, generation)
                check(result.status == "complete") { "${p}/${stream}: ${result.status}: ${result.error}" }
                check(result.text == "建议𠮷")
                val attempt = core.attempt(generation)
                check(attempt.protocol == p && attempt.stream == stream && attempt.inputTokens == 9uL && attempt.outputTokens == 3uL)
            }
        }
        protocol = "openai_chat"; streaming = true
        core.saveProviderSettings(ProviderSettings(base, "manual-host-model", "openai", protocol, "{}", true))
        val chat = core.createConversation()
        val first = core.startChat(chat.id, "原问题", "host-fixture-key"); check(waitFor(core, first).status == "complete")
        val user = core.messagePage(chat.id, 0).items.first().id
        val branch = core.editChat(chat.id, user, "修改问题", "host-fixture-key"); check(waitFor(core, branch).status == "complete")
        check(core.conversationBranches(chat.id, 0).size == 2)
        check(core.messagePage(chat.id, 0).items.first().body == "修改问题")
        // Live generations are a bounded cache; historical branches use SQLite receipts.
        core.selectConversationBranch(chat.id, core.attempt(first).messageId)
        check(core.messagePage(chat.id, 0).items.first().body == "原问题")
        expectedContext = true
        document = core.document(chapter.id)
        val job = core.prepareWritingJob(chapter.id, document.revision, "rewrite", 1, 3, bundle.id)
        check(job.prompt.contains("𠮷")); check(core.document(chapter.id).body == raw)
        val generated = core.startWritingJob(job.id, "host-fixture-key"); check(waitFor(core, generated).status == "complete")
        val suggestion = core.writingResult(job.id); check(suggestion.originalSelection == "𠮷")
        val applied = core.applyWritingJob(job.id); check(applied.body == raw.replace("𠮷", "建议𠮷"))
        val undone = core.undoWritingJob(job.id); check(undone.body == raw)
        worldProposal = """{"schema_version":1,"world_id":"${world.id}","operations":[{"op":"create_entity","key":"new:person","kind":"person","title":"草案人物","body":"新草案"},{"op":"link","from":"${person.id}","to":"new:person","type_id":"${world.id}:related"}]}"""
        val worldJob = core.prepareWritingJob(chapter.id, undone.revision, "world_proposal", 0, 1, bundle.id)
        check(waitFor(core, core.startWritingJob(worldJob.id, "host-fixture-key")).status == "complete")
        val preview = core.previewWorldProposal(worldJob.id, ""); check(preview.changes.size == 2)
        val receipt = core.applyWorldProposal(worldJob.id, ""); check(receipt.changes.size == 2)
        check(core.proposalForJob(worldJob.id)?.generationId == receipt.generationId)
        check(core.undoWorldProposal(receipt.id).reverted)
        val backup = directory.resolve("third-batch-backup.db"); core.backup(backup.absolutePath); core.restore(backup.absolutePath)
        check(core.document(chapter.id).body == raw)
        check(core.bookDetails(book.id).hasCover)
        check(core.writingResult(job.id).job.state == "reverted")
        check(captured.size == 12)
        println("Host third-batch writing/context/proposal/branch and four-protocol streaming+JSON acceptance passed.")
    } finally { server.stop(0); core.saveProviderSettings(original) }
}
