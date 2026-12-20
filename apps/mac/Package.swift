// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Ekorn",
    platforms: [.macOS(.v14)],
    targets: [.executableTarget(name: "Ekorn", path: "Sources/Ekorn")]
)
