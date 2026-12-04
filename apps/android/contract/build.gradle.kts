// The wire types, generated from the schema at build time (decision 82, D2). Plain Java: the
// generated classes are Java lite, which the Kotlin host and the Java screens both read, and which
// adds no Kotlin library to the app (the owner's 2026-11-12 decision moves Android to Java).
//
// Nothing generated is committed. The protobuf Gradle plugin fetches protoc of the pinned version
// from Maven and writes the classes into the build directory from
// platform/contract-proto/proto/contract/v1, so the schema is the one source and no copy can drift.
// The constraints file is on the import path only: its options are read by the validator
// generator, and a lite build has no descriptors to carry them.
plugins {
    `java-library`
    id("com.google.protobuf")
}

// protoc and the lite runtime move together: the generated code calls into the runtime, and one
// version apart is not supported.
val protobufVersion = "4.29.3"
val schema: File = rootDir.resolve("../../platform/contract-proto/proto")

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

sourceSets {
    main {
        proto {
            srcDir(schema)
            include("contract/v1/**")
        }
    }
}

protobuf {
    protoc { artifact = "com.google.protobuf:protoc:$protobufVersion" }
    generateProtoTasks {
        all().configureEach {
            builtins {
                named("java") { option("lite") }
            }
        }
    }
}

dependencies {
    api("com.google.protobuf:protobuf-javalite:$protobufVersion")
}
