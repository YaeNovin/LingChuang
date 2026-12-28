package io.github.yeanovin.lingchuang

import android.content.ContentResolver
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.InputStream

object BoundedFiles {
    fun copy(input: InputStream, destination: File, limit: Long) {
        try {
            destination.outputStream().use { output ->
                val buffer = ByteArray(64 * 1024)
                var total = 0L
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    total += count
                    require(total <= limit) { "文件超过当前大小限制" }
                    output.write(buffer, 0, count)
                }
            }
        } catch (e: Exception) { destination.delete(); throw e }
    }
    fun name(resolver: ContentResolver, uri: Uri): String =
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }?.replace(Regex("[\\\\/\\p{Cntrl}]"), "_")?.take(160)?.ifBlank { "附件" } ?: "附件"
}
