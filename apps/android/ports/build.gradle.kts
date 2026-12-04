// Plain Kotlin. Nothing here may know it runs on Android.
plugins {
    id("org.jetbrains.kotlin.jvm")
}

// Routing addresses and version constants still come from the shared contract generator.
val metadataSource = rootDir.resolve("../../platform/contract/generated/types/Contract.kt")
val generateMetadata by tasks.registering {
    inputs.file(metadataSource)
    val directory = layout.buildDirectory.dir("generated/contract-metadata")
    outputs.dir(directory)
    doLast {
        val source = metadataSource.readText()
        val start = source.indexOf("const val WIRE_VERSION")
        val end = source.indexOf("/** Ignores unknown fields", start)
        check(start >= 0 && end > start) { "Contract metadata section is missing" }
        val output = directory.get().file("contract/Metadata.kt").asFile
        output.parentFile.mkdirs()
        output.writeText("package contract\n\n" + source.substring(start, end).trimEnd() + "\n")
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 }
    sourceSets["main"].kotlin.srcDir(generateMetadata)
}

dependencies {
    api(project(":contract"))
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")
    testImplementation(kotlin("test"))
}

tasks.test { useJUnitPlatform() }
