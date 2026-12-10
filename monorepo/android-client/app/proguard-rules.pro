# Keep JNA native proxy classes required by UniFFI 0.28 Kotlin bindings
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-dontwarn com.sun.jna.**

# Keep UniFFI generated bridge bindings & FFI structs
-keep class uniffi.** { *; }

# Keep SceneView / Filament native bindings
-keep class com.google.android.filament.** { *; }
-keep class io.github.sceneview.** { *; }
-dontwarn com.google.android.filament.**
