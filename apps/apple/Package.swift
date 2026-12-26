// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "AppleFamily",
    platforms: [
        .macOS(.v14),
        .tvOS(.v17),
        .iOS(.v17),
        // Vision Pro. `.v1` and not a later one on purpose: nothing in this family asks for an API
        // newer than visionOS 1, and a floor raised past what the code needs only narrows who can
        // run it. The README claimed this platform from the day it was written and the package did
        // not declare it until 2026-11-14.
        .visionOS(.v1),
    ],
    products: [
        .library(name: "CoreBridge", targets: ["CoreBridge"]),
        .library(name: "Contract", targets: ["Contract"]),
        .library(name: "Ports", targets: ["Ports"]),
        .library(name: "CoreHost", targets: ["CoreHost"]),
        .library(name: "Adapters", targets: ["Adapters"]),
        .library(name: "SurfacesShared", targets: ["SurfacesShared"]),
        .library(name: "SurfacesTV", targets: ["SurfacesTV"]),
        .library(name: "SurfacesPhone", targets: ["SurfacesPhone"]),
        .library(name: "SurfacesVision", targets: ["SurfacesVision"]),
        .library(name: "SurfacesMac", targets: ["SurfacesMac"]),
        .executable(name: "MacApp", targets: ["MacApp"]),
    ],
    // The wire types are generated from platform/contract-proto/proto at build time by this package's
    // plugin, which also builds the protoc it runs (decision 82, D3). Nothing generated is committed.
    // Pinned exactly: the generated code calls into this runtime, and one version apart is not supported.
    dependencies: [
        .package(url: "https://github.com/apple/swift-protobuf.git", exact: "1.42.1"),
    ],
    targets: [
        .target(
            name: "CoreBridge",
            path: "Sources/CoreBridge",
            publicHeadersPath: "include",
            // Each platform links its own copy of the core (build-core.sh writes target/tvos and target/ios).
            linkerSettings: [
                .unsafeFlags(["-L\(Context.packageDirectory)/target/tvos", "-lbridge_c"], .when(platforms: [.tvOS])),
                .unsafeFlags(["-L\(Context.packageDirectory)/target/ios", "-lbridge_c"], .when(platforms: [.iOS])),
                .unsafeFlags(["-L\(Context.packageDirectory)/target/visionos", "-lbridge_c"], .when(platforms: [.visionOS])),
                .unsafeFlags(["-L\(Context.packageDirectory)/target/macos", "-lbridge_c"], .when(platforms: [.macOS])),
            ]
        ),
        .target(
            name: "Contract",
            dependencies: [.product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/Contract",
            plugins: [.plugin(name: "SwiftProtobufPlugin", package: "swift-protobuf")]
        ),
        .target(
            name: "Ports",
            dependencies: ["Contract", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/Ports"
        ),
        .target(
            name: "CoreHost",
            dependencies: ["CoreBridge", "Contract", "Ports", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/CoreHost"
        ),
        .target(
            name: "Adapters",
            dependencies: ["Contract", "Ports", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/Adapters"
        ),
        .target(
            name: "SurfacesShared",
            dependencies: ["Contract", "Ports", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/SurfacesShared",
            exclude: ["README.md"],
            resources: [.process("Resources")]
        ),
        .target(
            name: "SurfacesPhone",
            dependencies: ["Contract", "Ports", "SurfacesShared", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/SurfacesPhone",
            exclude: ["README.md"]
        ),
        .target(
            name: "SurfacesVision",
            dependencies: ["Contract", "Ports", "SurfacesShared", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/SurfacesVision",
            exclude: ["README.md"]
        ),
        .target(
            name: "SurfacesTV",
            dependencies: ["Contract", "Ports", "SurfacesShared", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/SurfacesTV",
            exclude: ["README.md"],
            resources: [.process("Resources")]
        ),
        .target(
            name: "SurfacesMac",
            dependencies: ["Contract", "Ports", "SurfacesShared", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Sources/SurfacesMac"
        ),
        .executableTarget(
            name: "MacApp",
            dependencies: ["CoreBridge", "Contract", "Ports", "CoreHost", "Adapters", "SurfacesMac", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "MacApp/Sources"
        ),
        // What a screen reader would hear, asked of a view instead of a running app. Test support
        // only: no product carries it, so no app links it.
        .target(
            name: "Heard",
            path: "Tests/Heard"
        ),
        // The ports a view needs before it can draw, as stand-ins a test can look into. Test
        // support only, the same way `Heard` is: no product carries it, so no app links it.
        .target(
            name: "Stand",
            dependencies: ["Contract", "Ports", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Tests/Stand"
        ),
        .testTarget(
            name: "TelevisionTests",
            // `Adapters` is here for one thing: what a television screen's pictures cost in bytes
            // is a question about the real decode, and a test that asked it of a stand-in would be
            // measuring the stand-in.
            dependencies: ["Heard", "Stand", "Adapters", "Contract", "Ports", "SurfacesShared", "SurfacesTV"],
            path: "Tests/TelevisionTests"
        ),
        .testTarget(
            name: "PhoneTests",
            dependencies: ["Heard", "Stand", "Adapters", "Contract", "Ports", "SurfacesShared", "SurfacesPhone"],
            path: "Tests/PhoneTests"
        ),
        // No `Adapters` here, unlike the television's: nothing these tests ask needs a real decode.
        // Where they RUN is not where they are for. There is no visionOS simulator on this machine
        // (`xcrun simctl list runtimes`, 2026-11-14: iOS 26.5 and tvOS 26.5, nothing else), so
        // check_apple.py resolves this target to the iPhone simulator and that is where every count
        // below was taken. What that proves is the arithmetic of the window rule, the words every
        // control carries, and how big each control is laid out -- none of which is a fact about
        // visionOS. What it does NOT prove is anything about gaze, about a hover effect the system
        // draws out of this process, or about a window in space. `SurfacesVision` is written to
        // compile on both for exactly this reason, so that half can be held at all.
        .testTarget(
            name: "VisionTests",
            dependencies: ["Heard", "Stand", "Contract", "Ports", "SurfacesShared", "SurfacesVision"],
            path: "Tests/VisionTests"
        ),
        .testTarget(
            name: "HostTests",
            dependencies: ["CoreBridge", "Contract", "Ports", "CoreHost", "Adapters", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Tests/HostTests"
        ),
        .testTarget(
            name: "MacTests",
            dependencies: ["Stand", "Contract", "Ports", "SurfacesShared", "SurfacesMac", .product(name: "SwiftProtobuf", package: "swift-protobuf")],
            path: "Tests/MacTests"
        ),
    ]
)
