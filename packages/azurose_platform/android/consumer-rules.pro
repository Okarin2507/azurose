-keepattributes Signature,InnerClasses,EnclosingMethod,RuntimeVisibleAnnotations

# JNA + UniFFI native bridge (`azurose-bridge` Kotlin bindings loaded via JNA).
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class * extends com.sun.jna.Structure { *; }
-keep class * extends com.sun.jna.Structure$ByValue { *; }
-keep class * extends com.sun.jna.Structure$ByReference { *; }
-keep class uniffi.azurose_bridge.** { *; }

# Keep Flutter plugin entry point instantiated reflectively by GeneratedPluginRegistrant.
-keep class dev.okarin.azurose.platform.AzurosePlatformPlugin { *; }

-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**
