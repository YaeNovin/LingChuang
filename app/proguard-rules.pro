-keep class com.sun.jna.** { *; }
-keep class io.github.yeanovin.lingchuang.bridge.** { *; }
-dontwarn java.lang.ref.Cleaner
# JNA also ships desktop AWT entry points, which Android does not provide or use.
-dontwarn java.awt.Component
-dontwarn java.awt.GraphicsEnvironment
-dontwarn java.awt.HeadlessException
-dontwarn java.awt.Window
