# The core's C side finds these by name.
-keep class streams.core.NativeCore { *; }

# Strip debug/verbose log calls in release builds.
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
}

# The wire classes are read through the names of their fields, which the lite runtime looks up by
# reflection. Renamed, the first message read throws, and the app closes as it opens: "Field ymd_ for
# r50 not found", on the release build, 2027-01-01.
-keepclassmembers class * extends com.google.protobuf.GeneratedMessageLite {
    <fields>;
}
