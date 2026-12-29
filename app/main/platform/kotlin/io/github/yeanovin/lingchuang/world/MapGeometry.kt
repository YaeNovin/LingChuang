package io.github.yeanovin.lingchuang

import kotlin.math.*

data class MapPoint(val x: Double, val y: Double)
data class MapView(val x: Double = 0.5, val y: Double = 0.5, val zoom: Double = 1.0, val rotation: Int = 0)
class MapGeometry(val imageWidth: Int, val imageHeight: Int, val width: Int, val height: Int, val view: MapView) {
    private val rotated = view.rotation % 180 != 0
    val scale: Double = min(width.toDouble() / if (rotated) imageHeight else imageWidth, height.toDouble() / if (rotated) imageWidth else imageHeight) * view.zoom
    private fun rotate(x: Double, y: Double, inverse: Boolean = false): MapPoint {
        val angle = (if (inverse) -view.rotation else view.rotation) * PI / 180
        return MapPoint(x * cos(angle) - y * sin(angle), x * sin(angle) + y * cos(angle))
    }
    fun screen(x: Double, y: Double): MapPoint {
        val p = rotate((x - view.x) * imageWidth * scale, (y - view.y) * imageHeight * scale)
        return MapPoint(p.x + width / 2.0, p.y + height / 2.0)
    }
    fun image(x: Double, y: Double): MapPoint {
        val p = rotate(x - width / 2.0, y - height / 2.0, true)
        return MapPoint(p.x / (imageWidth * scale) + view.x, p.y / (imageHeight * scale) + view.y)
    }
    fun pan(dx: Double, dy: Double): MapView {
        val p = rotate(dx, dy, true)
        return view.copy(x = (view.x - p.x / (imageWidth * scale)).coerceIn(0.0, 1.0), y = (view.y - p.y / (imageHeight * scale)).coerceIn(0.0, 1.0))
    }
    fun bounds(): DoubleArray {
        val p = listOf(image(0.0, 0.0), image(width.toDouble(), 0.0), image(0.0, height.toDouble()), image(width.toDouble(), height.toDouble()))
        return doubleArrayOf(p.minOf { it.x }.coerceIn(0.0, 1.0), p.minOf { it.y }.coerceIn(0.0, 1.0), p.maxOf { it.x }.coerceIn(0.0, 1.0), p.maxOf { it.y }.coerceIn(0.0, 1.0))
    }
    companion object {
        fun sample(width: Int, height: Int, scale: Double): Int {
            var result = 1
            while (width.toLong() * height / result / result > 2_097_152 || max(width, height) / result > 2048 || result * scale < 0.75) result *= 2
            return result
        }
    }
}
