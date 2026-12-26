# android

Compose apps for Android phones, tablets, Android TV and cars, with Media3.

Part of an open video platform. Status: runs on real devices, built by hand. Screens behind this family's
ports: the television's `browse` is Java and native Views, the rest is Compose in Kotlin.

`:contract` generates Java lite protobuf messages from the shared schema. The Android host opens a
protobuf core handle and passes bytes through JNI, HTTP, and device storage. Both Kotlin and Java
screens use the generated messages.

With a JDK and the Android SDK installed, run `./check android` from the repository root to compile
every module and run its JVM tests. Run `./gradlew :app:assembleRelease` from this folder to build
the APKs.

No size claims here on purpose: `platform/tools/check_claims.py` refuses them, because a count in prose is a
promise nothing enforces. To count the code, run `git ls-files -- 'apps/android/*.kt' | xargs wc -l`.

Licensed under either of MIT or Apache 2.0, at your option.
