// The one place that plugs the adapters into the ports, for iPhone and iPad.
import Adapters
import CoreHost
import SurfacesPhone
import SwiftUI
import UIKit

/// Tells the system which ways up the app may stand: upright to browse on a phone, any way to watch.
final class Standing: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        Turning.allowed
    }

    /// The system finished a download while the app was away, and woke it to say so.
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String, completionHandler: @escaping () -> Void) {
        BackgroundDownloads.woke(identifier, completionHandler)
    }
}

@main
struct MainApp: App {
    @UIApplicationDelegateAdaptor(Standing.self) private var standing
    @State private var host: Host
    @Environment(\.scenePhase) private var phase

    init() {
        let server = Bundle.main.object(forInfoDictionaryKey: "SERVER") as? String ?? ""
        let host = Host(
            network: UrlNetwork(),
            secrets: KeychainSecrets(),
            store: FileStore(),
            player: AvPlayer(),
            reel: AvReel(),
            pictures: UrlPictures(),
            downloads: BackgroundDownloads(),
            deviceClass: ThisDevice.deviceClass,
            form: ThisDevice.form,
            version: ThisDevice.version,
            os: ThisDevice.os,
            server: server
        )
        _host = State(initialValue: host)
    }

    var body: some Scene {
        WindowGroup {
            Phone(shell: host)
        }
        .onChange(of: phase) { _, now in
            switch now {
            case .active: host.shown(true)
            case .background: host.shown(false)
            default: break
            }
        }
    }
}
