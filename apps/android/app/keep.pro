# The core's C side finds these by name.
-keep class streams.core.NativeCore { *; }

# Strip debug/verbose log calls in release builds.
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
}
