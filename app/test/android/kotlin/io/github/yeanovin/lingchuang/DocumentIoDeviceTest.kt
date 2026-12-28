package io.github.yeanovin.lingchuang

import android.content.ContentValues
import android.provider.MediaStore
import android.net.Uri
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import io.github.yeanovin.lingchuang.bridge.AppClient
import org.junit.Assert.*
import org.junit.Test
import java.util.UUID

class DocumentIoDeviceTest {
    @Test @SdkSuppress(minSdkVersion = 29)
    fun platformContentStreamsPreserveAttachmentAndBackupBytes() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val resolver = context.contentResolver
        val directory = context.cacheDir.resolve("document-qa-${UUID.randomUUID()}").apply { mkdirs() }
        val created = mutableListOf<Uri>()
        fun document(extension: String, mime: String): Uri {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, "lingchuang-qa-${UUID.randomUUID()}.$extension")
                put(MediaStore.Downloads.MIME_TYPE, mime)
                put(MediaStore.Downloads.RELATIVE_PATH, "Download/LingChuang-QA")
            }
            return checkNotNull(resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)).also { created.add(it) }
        }
        try {
            val input = document("txt", "text/plain")
            val payload = "平台附件𠮷\u0000e\u0301".toByteArray(Charsets.UTF_8)
            checkNotNull(resolver.openOutputStream(input)).use { it.write(payload) }
            AppClient.open(directory.resolve("app.db").absolutePath).use { core ->
                val world = core.createWorld("平台流验收")
                val owner = core.createEntity(world.id, "note", "附件主人")
                val stage = directory.resolve("import.tmp")
                checkNotNull(resolver.openInputStream(input)).use { BoundedFiles.copy(it, stage, 8L * 1024 * 1024) }
                val asset = core.importAsset(owner.id, BoundedFiles.name(resolver, input), checkNotNull(resolver.getType(input)), stage.absolutePath)
                val backup = directory.resolve("backup.db"); core.backup(backup.absolutePath)
                val externalBackup = document("db", "application/octet-stream")
                checkNotNull(resolver.openOutputStream(externalBackup)).use { output -> backup.inputStream().use { it.copyTo(output) } }
                val restore = directory.resolve("restore.db")
                checkNotNull(resolver.openInputStream(externalBackup)).use { BoundedFiles.copy(it, restore, 512L * 1024 * 1024) }
                core.removeAsset(asset.id); core.restore(restore.absolutePath)
                val export = directory.resolve("export.tmp"); core.exportAsset(asset.id, export.absolutePath)
                val externalAsset = document("txt", "text/plain")
                checkNotNull(resolver.openOutputStream(externalAsset)).use { output -> export.inputStream().use { it.copyTo(output) } }
                val actual = checkNotNull(resolver.openInputStream(externalAsset)).use { it.readBytes() }
                assertArrayEquals(payload, actual)
                assertEquals(asset.id, core.assets(owner.id).single().id)
            }
        } finally { created.forEach { resolver.delete(it, null, null) }; directory.deleteRecursively() }
    }
}
