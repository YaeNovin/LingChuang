package io.github.yeanovin.lingchuang

import android.graphics.BitmapFactory
import android.graphics.Rect
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.util.UUID
import java.util.zip.CRC32
import java.util.zip.DeflaterOutputStream

class AtlasMapDeviceTest {
    @Test fun largePngDecodesOnlyASampledRegion() {
        val context=InstrumentationRegistry.getInstrumentation().targetContext
        val file=context.cacheDir.resolve("atlas-qa-${UUID.randomUUID()}.png")
        try {
            // Streaming rows create a valid large image without allocating full-size pixels.
            val compressed=ByteArrayOutputStream()
            DeflaterOutputStream(compressed).use{out->val row=ByteArray(8193){0x66};row[0]=0;repeat(8192){out.write(row)}}
            DataOutputStream(file.outputStream()).use{out->
                fun chunk(type:String,data:ByteArray){val name=type.toByteArray(Charsets.US_ASCII);out.writeInt(data.size);out.write(name);out.write(data);val crc=CRC32();crc.update(name);crc.update(data);out.writeInt(crc.value.toInt())}
                out.write(byteArrayOf(0x89.toByte(),0x50,0x4e,0x47,13,10,26,10))
                val header=ByteArrayOutputStream();DataOutputStream(header).use{it.writeInt(8192);it.writeInt(8192);it.write(byteArrayOf(8,0,0,0,0))}
                chunk("IHDR",header.toByteArray());chunk("IDAT",compressed.toByteArray());chunk("IEND",byteArrayOf())
            }
            MapImages.validate(file)
            val decoder=MapImages.decoder(file)
            try{
                val image=checkNotNull(decoder.decodeRegion(Rect(1024,1024,5120,5120),BitmapFactory.Options().apply{inSampleSize=4}))
                try{assertEquals(1024,image.width);assertEquals(1024,image.height);assertTrue(image.allocationByteCount<=8*1024*1024)}finally{image.recycle()}
            }finally{decoder.recycle()}
        }finally{file.delete()}
    }
}
