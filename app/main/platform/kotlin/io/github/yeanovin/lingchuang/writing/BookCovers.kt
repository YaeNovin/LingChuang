package io.github.yeanovin.lingchuang

import android.content.Context
import android.graphics.*
import android.media.ExifInterface
import android.net.Uri
import java.io.File

object BookCovers {
    fun thumbnail(context: Context, uri: Uri, source: File, target: File) {
        context.contentResolver.openInputStream(uri)?.use { BoundedFiles.copy(it, source, 8L * 1024 * 1024) } ?: error("无法读取封面")
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(source.absolutePath, options)
        require(options.outWidth > 0 && options.outHeight > 0 && options.outWidth <= 32768 && options.outHeight <= 32768) { "封面图片尺寸无效" }
        var sample = 1
        while (options.outWidth / sample > 1024 || options.outHeight / sample > 1024) sample *= 2
        val bitmap = BitmapFactory.decodeFile(source.absolutePath, BitmapFactory.Options().apply { inSampleSize = sample }) ?: error("不支持此图片格式")
        var cover: Bitmap? = null
        try {
            val orientation = try { ExifInterface(source.absolutePath).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL) } catch (_: java.io.IOException) { ExifInterface.ORIENTATION_NORMAL }
            val transform = Matrix().apply {
                when (orientation) {
                    ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> setScale(-1f, 1f)
                    ExifInterface.ORIENTATION_ROTATE_180 -> setRotate(180f)
                    ExifInterface.ORIENTATION_FLIP_VERTICAL -> setScale(1f, -1f)
                    ExifInterface.ORIENTATION_TRANSPOSE -> { setRotate(90f); postScale(-1f, 1f) }
                    ExifInterface.ORIENTATION_ROTATE_90 -> setRotate(90f)
                    ExifInterface.ORIENTATION_TRANSVERSE -> { setRotate(270f); postScale(-1f, 1f) }
                    ExifInterface.ORIENTATION_ROTATE_270 -> setRotate(270f)
                }
            }
            val bounds = RectF(0f, 0f, bitmap.width.toFloat(), bitmap.height.toFloat())
            transform.mapRect(bounds)
            val scale = maxOf(384f / bounds.width(), 576f / bounds.height())
            transform.postTranslate(-bounds.left, -bounds.top)
            transform.postScale(scale, scale)
            transform.postTranslate((384 - bounds.width() * scale) / 2, (576 - bounds.height() * scale) / 2)
            val output = Bitmap.createBitmap(384, 576, Bitmap.Config.ARGB_8888)
            cover = output
            Canvas(output).apply { drawColor(Color.WHITE); drawBitmap(bitmap, transform, Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)) }
            target.outputStream().use { check(output.compress(Bitmap.CompressFormat.JPEG, 88, it)) }
            require(target.length() <= 512 * 1024) { "封面缩略图超限" }
        } finally { bitmap.recycle(); cover?.recycle() }
    }
}
