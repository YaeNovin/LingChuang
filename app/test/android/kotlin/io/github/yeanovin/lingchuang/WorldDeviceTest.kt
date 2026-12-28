package io.github.yeanovin.lingchuang

import androidx.test.platform.app.InstrumentationRegistry
import io.github.yeanovin.lingchuang.bridge.AppClient
import org.junit.Assert.*
import org.junit.Test
import java.util.UUID

/** Compiled locally; execution requires a connected Android device. */
class WorldDeviceTest {
    @Test fun assetsRevisionsAndUncertainEventsSurviveConsistentBackup() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = context.cacheDir.resolve("world-assets-${UUID.randomUUID()}").apply { mkdirs() }
        try {
            AppClient.open(directory.resolve("app.db").absolutePath).use { core ->
                val world = core.createWorld("附件世界")
                val person = core.createEntity(world.id, "person", "人物𠮷").let { core.saveEntity(it.copy(canonStatus = "approved", factKind = "rumor", body = "正文e\u0301")) }
                val place = core.createEntity(world.id, "place", "城池").let { core.saveEntity(it.copy(canonStatus = "approved")) }
                val event = core.createEntity(world.id, "event", "迁徙").let { core.saveEntity(it.copy(canonStatus = "approved")) }
                val unknown = core.worldEvent(event.id)
                assertEquals("unknown", unknown.precision); assertNull(unknown.chronology)
                core.saveWorldEvent(unknown.copy(precision = "approximate", dateLabel = "约在星历三百年", chronology = 300, placeId = place.id, participants = listOf(person.id), sourceId = person.id), event.revision)
                val payload = "附件𠮷\u0000e\u0301".toByteArray(Charsets.UTF_8)
                val input = directory.resolve("input.txt").apply { writeBytes(payload) }
                val asset = core.importAsset(person.id, "资料.txt", "text/plain", input.absolutePath)
                val backup = directory.resolve("backup.db"); core.backup(backup.absolutePath)
                core.removeAsset(asset.id); core.saveEntity(person.copy(title = "后来改名"))
                core.restore(backup.absolutePath)
                val output = directory.resolve("output.txt"); core.exportAsset(asset.id, output.absolutePath)
                assertArrayEquals(payload, output.readBytes()); assertEquals("人物𠮷", core.entity(person.id).title)
                assertEquals("rumor", core.entity(person.id).factKind)
                assertEquals(place.id, core.timeline(world.id, false, "").single().placeId)
                try { core.trashEntity(person.id, person.revision, true); fail("referenced entity moved to trash") } catch (_: io.github.yeanovin.lingchuang.bridge.AppException) { }
                core.rebuildSearch(); assertEquals(asset.id, core.assets(person.id).single().id)
                val disposable = core.createEntity(world.id, "note", "回收资料")
                val trash = core.trashEntity(disposable.id, disposable.revision, true)
                assertTrue(core.entityPage(world.id, true, true, "").any { it.id == disposable.id })
                core.trashEntity(disposable.id, trash.revision, false)
                assertTrue(core.entityRevisions(disposable.id, -1).size >= 3)
            }
        } finally { directory.deleteRecursively() }
    }
    @Test fun nativeWorldIdentityPrivacyAndBookBindingSurviveReopen() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = context.cacheDir.resolve("world-qa-${UUID.randomUUID()}").apply { mkdirs() }
        val path = directory.resolve("world.db").absolutePath
        var personId = ""; var worldId = ""
        try {
            AppClient.open(path).use { core ->
                val project = core.createProject("项目𠮷"); val world = core.createWorld("共同世界")
                worldId = world.id
                val first = core.books(project.id).first(); val second = core.createBook(project.id, "第二本")
                core.bindBook(first.id, world.id); core.bindBook(second.id, world.id)
                val person = core.createEntity(world.id, "person", "人物𠮷").let { core.saveEntity(it.copy(canonStatus = "approved", aliases = listOf("别名e\u0301"), fieldsJson = "{\"age\":27,\"alive\":true}")) }
                personId = person.id
                val organization = core.createEntity(world.id, "organization", "组织").let { core.saveEntity(it.copy(canonStatus = "approved")) }
                val type = core.relationTypes(world.id).first()
                core.createRelation(person.id, organization.id, type.id, "", "原生跨语言验收")
                core.saveEntity(person.copy(title = "改名𠮷"))
                assertEquals(person.id, core.relations(organization.id, type.id, false, "").single().fromId)
                val hidden = core.createEntity(world.id, "note", "作者秘密")
                core.saveEntity(hidden.copy(authorSecret = true))
                assertTrue(core.worldSearch(world.id, "秘密", "full", false, "").isEmpty())
                core.deleteBook(first.id); assertTrue(core.worlds().any { it.id == world.id })
                assertEquals(second.id, core.books(project.id).single().id)
                core.rebuildSearch()
            }
            AppClient.open(path).use { core ->
                assertEquals("改名𠮷", core.entity(personId).title)
                assertEquals(personId, core.worldSearch(worldId, "别名é", "exact", false, "").single().id)
                assertTrue(core.entityRevisions(personId, -1).size >= 3)
            }
        } finally { directory.deleteRecursively() }
    }
}
