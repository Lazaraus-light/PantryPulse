import SwiftUI

@main
struct PantryPulseAppleHealthBridgeApp: App {
    @StateObject private var viewModel = BridgeViewModel()

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(viewModel)
        }
    }
}

