package io.github.yeanovin.lingchuang

import android.content.Context
import android.graphics.*
import android.os.Handler
import android.os.Looper
import android.view.*
import java.io.File
import java.util.concurrent.ScheduledThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.ScheduledFuture
import kotlin.math.*

data class MapPin(val id: String, val x: Double, val y: Double, val title: String)
class MapTileView(context: Context) : View(context) {
    var changed: (MapView) -> Unit = {}
    var selected: (MapPin?, MapPoint) -> Unit = { _, _ -> }
    var failure: (String) -> Unit = {}
    private val worker = ScheduledThreadPoolExecutor(1).apply { removeOnCancelPolicy = true }
    private val ui = Handler(Looper.getMainLooper())
    private var pending: ScheduledFuture<*>? = null
    private var decoder: BitmapRegionDecoder? = null // confined to worker
    private var bitmap: Bitmap? = null // confined to UI
    private var tile = Rect()
    private var tileSample = 1
    private var imageWidth = 1; private var imageHeight = 1
    private var generation = 0L
    @Volatile private var closed = false
    private var view = MapView()
    private var pins = emptyList<MapPin>()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val imageMatrix = Matrix()
    private var lastX = 0f; private var lastY = 0f; private var moved = false
    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(detector: ScaleGestureDetector): Boolean {
            view = view.copy(zoom = (view.zoom * detector.scaleFactor).coerceIn(1.0, 32.0)); moved = true; invalidate(); schedule(); return true
        }
    })
    init { contentDescription = "图片地图，可拖动和缩放；标记也可通过下方列表访问"; isClickable = true }
    fun source(file: File, initial: MapView) {
        view = initial
        worker.execute {
            try {
                decoder?.recycle(); val d = MapImages.decoder(file); decoder = d
                val w=d.width;val h=d.height
                ui.post { if (!closed) { imageWidth = w; imageHeight = h; schedule(); invalidate() } }
            } catch (_: Exception) { ui.post { if (!closed) failure("地图解码失败") } }
        }
    }
    fun pins(value: List<MapPin>) { pins = value; invalidate() }
    fun setViewport(value:MapView) { view=value;changed(view);invalidate();schedule() }
    fun rotate() { view = view.copy(rotation = (view.rotation + 90) % 360); changed(view); invalidate(); schedule() }
    fun zoom(factor: Double) { view = view.copy(zoom = (view.zoom * factor).coerceIn(1.0, 32.0)); changed(view); invalidate(); schedule() }
    fun current() = view
    private fun geometry() = MapGeometry(imageWidth, imageHeight, width.coerceAtLeast(1), height.coerceAtLeast(1), view)
    private fun schedule() {
        if (closed || width == 0 || height == 0) return
        val expected = ++generation; val geometry = geometry(); val bounds = geometry.bounds()
        val region = Rect(floor(bounds[0]*imageWidth).toInt(),floor(bounds[1]*imageHeight).toInt(),ceil(bounds[2]*imageWidth).toInt(),ceil(bounds[3]*imageHeight).toInt())
        if (region.width() <= 0 || region.height() <= 0) return
        val sample = MapGeometry.sample(region.width(),region.height(),geometry.scale)
        pending?.cancel(false)
        pending = worker.schedule({
            try {
                if (!closed) {
                    val d = decoder ?: return@schedule
                    val decoded = d.decodeRegion(region, BitmapFactory.Options().apply { inSampleSize = sample; inPreferredConfig = Bitmap.Config.ARGB_8888 }) ?: error("decode failed")
                    ui.post { if (closed || generation != expected) decoded.recycle() else { val old = bitmap; bitmap = decoded; tile = region; tileSample = sample; invalidate(); old?.recycle() } }
                }
            } catch (_: Exception) { ui.post { if (!closed && generation == expected) failure("地图局部解码失败") } }
        },100,TimeUnit.MILLISECONDS)
    }
    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) { schedule() }
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        // AndroidView may draw without a Compose layout clip; constrain all native drawing.
        val checkpoint=canvas.save();canvas.clipRect(0,0,width,height)
        canvas.drawColor(Color.rgb(232,234,237))
        val g = geometry()
        bitmap?.let { image ->
            imageMatrix.apply { reset();postScale(tileSample.toFloat(),tileSample.toFloat()); postTranslate(tile.left.toFloat()-view.x.toFloat()*imageWidth,tile.top.toFloat()-view.y.toFloat()*imageHeight); postScale(g.scale.toFloat(),g.scale.toFloat()); postRotate(view.rotation.toFloat()); postTranslate(width/2f,height/2f) }
            canvas.drawBitmap(image,imageMatrix,paint)
        }
        for (pin in pins) {
            val p = g.screen(pin.x,pin.y); if (p.x !in -30.0..width+30.0 || p.y !in -30.0..height+30.0) continue
            paint.color = Color.rgb(35,89,170);canvas.drawCircle(p.x.toFloat(),p.y.toFloat(),9*resources.displayMetrics.density,paint)
            paint.color=Color.WHITE;canvas.drawCircle(p.x.toFloat(),p.y.toFloat(),3*resources.displayMetrics.density,paint)
        }
        canvas.restoreToCount(checkpoint)
    }
    override fun onTouchEvent(event: MotionEvent): Boolean {
        pinch.onTouchEvent(event)
        when(event.actionMasked) {
            MotionEvent.ACTION_DOWN -> { lastX=event.x;lastY=event.y;moved=false;parent?.requestDisallowInterceptTouchEvent(true) }
            MotionEvent.ACTION_MOVE -> { if(!pinch.isInProgress && event.pointerCount==1) { val dx=event.x-lastX;val dy=event.y-lastY;if(abs(dx)+abs(dy)>2)moved=true;view=geometry().pan(dx.toDouble(),dy.toDouble());invalidate();schedule() };lastX=event.x;lastY=event.y }
            MotionEvent.ACTION_UP -> {
                parent?.requestDisallowInterceptTouchEvent(false); changed(view)
                if(!moved){performClick();val g=geometry();val pin=pins.minByOrNull { val p=g.screen(it.x,it.y);hypot(p.x-event.x,p.y-event.y) }?.takeIf { val p=g.screen(it.x,it.y);hypot(p.x-event.x,p.y-event.y)<24*resources.displayMetrics.density };selected(pin,g.image(event.x.toDouble(),event.y.toDouble()))}
            }
            MotionEvent.ACTION_CANCEL -> parent?.requestDisallowInterceptTouchEvent(false)
        };return true
    }
    override fun performClick(): Boolean = super.performClick()
    override fun onAttachedToWindow() { super.onAttachedToWindow();schedule() }
    override fun onDetachedFromWindow() {
        generation++;pending?.cancel(false);super.onDetachedFromWindow()
    }
    // Compose owns the decoder; temporary window detachment must allow reattachment.
    fun release() {
        if(closed)return
        closed=true;generation++;pending?.cancel(false);bitmap?.recycle();bitmap=null
        worker.execute { decoder?.recycle();decoder=null };worker.shutdown()
    }
}
