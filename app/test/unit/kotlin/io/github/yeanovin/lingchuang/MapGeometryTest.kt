package io.github.yeanovin.lingchuang
import org.junit.Assert.*
import org.junit.Test
class MapGeometryTest {
    @Test fun roundTripRotationsWindowsAndPanningKeepOriginalCoordinates() {
        for(rotation in listOf(0,90,180,270)) for(size in listOf(390 to 300,1200 to 900)) {
            val g=MapGeometry(8192,6144,size.first,size.second,MapView(0.3,0.6,4.0,rotation))
            val p=g.screen(0.4,0.7);val back=g.image(p.x,p.y)
            assertEquals(0.4,back.x,1e-10);assertEquals(0.7,back.y,1e-10)
            val pan=MapGeometry(8192,6144,size.first,size.second,g.pan(20.0,-10.0)).screen(0.4,0.7)
            assertEquals(p.x+20,pan.x,1e-8);assertEquals(p.y-10,pan.y,1e-8)
        }
    }
    @Test fun viewportDecodeStaysWithinPixelBudgetFor8192AndLargerImages() {
        for(n in listOf(8192,32768)) {val s=MapGeometry.sample(n,n,0.05);assertTrue(n.toLong()*n/s/s<=2_097_152);assertTrue(n/s<=2048)}
    }
}
