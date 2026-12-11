# Keep JNA native proxy classes required by UniFFI Kotlin bindings
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-dontwarn com.sun.jna.**

# Keep UniFFI generated bridge bindings & FFI structs
-keep class uniffi.** { *; }

# Keep WebView JavascriptInterface bridge methods
-keepclassmembers class com.victoryatsea.MainActivity$NativeBridge {
    @android.webkit.JavascriptInterface <methods>;
}
