import SwiftUI

@main
struct KradApp: App {
    @State private var model = AppModel()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(model)
                .preferredColorScheme(Theme.shared.appearance.scheme)
                .tint(.tint)
                .onOpenURL { model.open($0) }
                .onChange(of: phase) { model.follow(phase) }
        }
    }
}
