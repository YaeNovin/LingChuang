package io.github.yeanovin.lingchuang

import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import java.io.File

object MapImages {
    @Suppress("DEPRECATION")
    fun decoder(file: File): BitmapRegionDecoder = BitmapRegionDecoder.newInstance(file.absolutePath, false)
    fun validate(file: File) {
        val info = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, info)
        require(info.outWidth in 1..32768 && info.outHeight in 1..32768) { "地图尺寸需在 1–32768 像素内" }
        val decoder = decoder(file)
        try { require(decoder.width == info.outWidth && decoder.height == info.outHeight) { "地图尺寸不一致" } }
        finally { decoder.recycle() }
    }
}
