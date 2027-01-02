package io.github.yeanovin.lingchuang.toolchain

import com.sun.jna.Native
import io.github.yeanovin.lingchuang.bridge.toolchainEcho
import io.github.yeanovin.lingchuang.bridge.AppClient
import java.nio.file.Files

fun main() {
    check(System.getProperty("java.vendor") == "Eclipse Adoptium") { "Unexpected Java vendor" }
    check(System.getProperty("java.runtime.version") == "21.0.13.1+2-LTS") { "Unexpected Java runtime version" }
    check(Native.VERSION == "5.19.1") { "Unexpected JNA version: ${Native.VERSION}" }
    val samples = listOf(
        "",
        "中文𠮷e\u0301👨‍👩‍👧‍👦",
        "first line\nsecond line",
        "before\u0000after",
    )
    samples.forEachIndexed { index, sample ->
        check(toolchainEcho(sample) == sample) { "Rust/Kotlin round trip failed for sample $index" }
    }
    println("UniFFI/JNA host round trips passed: ${samples.size} cases; JNA ${Native.VERSION}")
    println("Pinned OpenJDK: ${System.getProperty("java.runtime.version")}; ${System.getProperty("java.vendor")}")
    val directory = Files.createTempDirectory("lingchuang-host-acceptance").toFile()
    try {
        AppClient.open(directory.resolve("app.db").absolutePath).use { core ->
            val project = core.createProject("宿主跨语言验收")
            val chapter = core.documents("chapter", project.id).first()
            val raw = "中文𠮷e\u0301\u0000附件与备份"
            core.saveDocument(chapter.id, chapter.revision, chapter.title, raw)
            check(core.search("附件", "chapter", project.id).size == 1)
            val input = directory.resolve("input.txt").apply { writeText("附件𠮷\u0000e\u0301") }
            val asset = core.importAsset(chapter.id, "资料.txt", "text/plain", input.absolutePath)
            val backup = directory.resolve("backup.db")
            core.backup(backup.absolutePath); core.removeAsset(asset.id); core.restore(backup.absolutePath)
            check(core.document(chapter.id).body == raw)
            check(core.assets(chapter.id).single().id == asset.id)
            val output = directory.resolve("output.txt"); core.exportAsset(asset.id, output.absolutePath)
            check(output.readBytes().contentEquals(input.readBytes()))
            println("Host Kotlin→UniFFI→Rust SQLite/assets/backup acceptance passed.")
            check(AppClient::class.java.name == "io.github.yeanovin.lingchuang.bridge.AppClient")
            val world = core.createWorld("宿主共享世界")
            val book = core.books(project.id).first(); val second = core.createBook(project.id, "第二本书")
            core.bindBook(book.id, world.id); core.bindBook(second.id, world.id); core.deleteBook(second.id)
            check(core.worlds().any { it.id == world.id }); check(core.bookChapters(book.id, "").any { it.id == chapter.id })
            val organization = core.createEntity(world.id, "organization", "同名").let { core.saveEntity(it.copy(canonStatus = "approved")) }
            val person = core.createEntity(world.id, "person", "同名").let { core.saveEntity(it.copy(canonStatus = "approved", factKind = "rumor", aliases = listOf("别名𠮷", "cafe\u0301"), fieldsJson = "{\"age\":27,\"affiliation\":\"${organization.id}\"}")) }
            check(core.worldSearch(world.id, "café", "exact", false, "").single().id == person.id)
            val relationType = core.relationTypes(world.id).first()
            core.createRelation(person.id, organization.id, relationType.id, "", "宿主验收")
            val renamed = core.saveEntity(person.copy(title = "改名后"))
            check(core.relations(organization.id, relationType.id, false, "").single().fromId == person.id)
            check(core.backlinks(organization.id, false, "").single().id == person.id)
            val event = core.createEntity(world.id, "event", "世界事件").let { core.saveEntity(it.copy(canonStatus = "approved")) }
            core.saveWorldEvent(core.worldEvent(event.id).copy(precision = "approximate", dateLabel = "约在星历三百年", chronology = 300, participants = listOf(person.id)), event.revision)
            check(core.timeline(world.id, false, "").single().participants == listOf(person.id))
            val hidden = core.createEntity(world.id, "note", "作者秘密"); core.saveEntity(hidden.copy(authorSecret = true))
            check(core.worldSearch(world.id, "秘密", "full", false, "").isEmpty())
            check(core.worldSearch(world.id, "秘密", "full", true, "").size == 1)
            check(core.rebuildSearch() >= 5); check(core.assets(chapter.id).single().id == asset.id)
            val graphBackup = directory.resolve("world-backup.db"); core.backup(graphBackup.absolutePath); core.restore(graphBackup.absolutePath)
            check(core.entity(renamed.id).title == "改名后"); check(core.timeline(world.id, false, "").size == 1)
            println("Host typed world/book/entity/relation/event/privacy/rebuild/backup acceptance passed.")
            thirdBatchAcceptance(core, directory)
            fourthBatchAcceptance(core, directory)
            readingContracts(core)
        }
    } finally { directory.deleteRecursively() }
}
