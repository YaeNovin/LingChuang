package io.github.yeanovin.lingchuang

import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayInputStream
import java.nio.file.Files

class BoundedFilesTest {
    @Test fun copyPreservesBinaryAndRemovesIncompleteStage() {
        val directory = Files.createTempDirectory("bounded-files").toFile()
        try {
            val file = directory.resolve("asset.tmp")
            val bytes = byteArrayOf(0, -1, 7, 0, 64)
            ByteArrayInputStream(bytes).use { BoundedFiles.copy(it, file, 5) }
            assertArrayEquals(bytes, file.readBytes())
            try { ByteArrayInputStream(bytes).use { BoundedFiles.copy(it, file, 4) }; fail("oversized input accepted") } catch (_: IllegalArgumentException) { }
            assertFalse(file.exists())
        } finally { directory.deleteRecursively() }
    }
}
