import SwiftUI

struct ContentView: View {
    @EnvironmentObject private var viewModel: BridgeViewModel

    var body: some View {
        NavigationStack {
            Form {
                connectionSection
                pairingSection
                sampleGroupsSection
                syncSection
                statusSection
            }
            .navigationTitle("PantryPulse")
            .sheet(isPresented: $viewModel.showingScanner) {
                QRCodeScannerView(
                    onCode: { code in
                        Task { @MainActor in
                            viewModel.applyPairingText(code)
                        }
                    },
                    onError: { message in
                        Task { @MainActor in
                            viewModel.scannerFailed(message)
                        }
                    }
                )
                .ignoresSafeArea()
            }
        }
    }

    private var connectionSection: some View {
        Section("Connection") {
            LabeledContent("Provider", value: "Apple Health")
            LabeledContent("Backend", value: viewModel.baseURLText)
            LabeledContent("Token", value: viewModel.hasToken ? "Stored in Keychain" : "Missing")
            LabeledContent("Last sync", value: viewModel.lastSyncText)

            if viewModel.isPaired {
                Button(role: .destructive) {
                    viewModel.disconnect()
                } label: {
                    Label("Disconnect this device", systemImage: "trash")
                }
            }
        }
    }

    private var pairingSection: some View {
        Section("Pairing") {
            Text("Create an Apple Health token in PantryPulse Settings > Devices, then scan the QR code or paste the pairing payload.")
                .font(.footnote)
                .foregroundStyle(.secondary)

            TextEditor(text: $viewModel.pairingText)
                .frame(minHeight: 96)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .overlay(
                    RoundedRectangle(cornerRadius: 6)
                        .stroke(Color.secondary.opacity(0.2))
                )

            HStack {
                Button {
                    viewModel.applyPairingText()
                } label: {
                    Label("Apply pairing", systemImage: "checkmark.circle")
                }
                .buttonStyle(.borderedProminent)

                Button {
                    viewModel.showingScanner = true
                } label: {
                    Label("Scan QR", systemImage: "qrcode.viewfinder")
                }
                .buttonStyle(.bordered)
            }
        }
    }

    private var sampleGroupsSection: some View {
        Section("Apple Health Data") {
            ForEach(SampleGroup.allCases) { group in
                Toggle(group.label, isOn: Binding(
                    get: { viewModel.selectedGroups.contains(group) },
                    set: { viewModel.setGroup(group, enabled: $0) }
                ))
            }
        }
    }

    private var syncSection: some View {
        Section("Sync") {
            Stepper(value: $viewModel.syncDays, in: 1...30) {
                Text("Read last \(viewModel.syncDays) days")
            }

            Button {
                Task { await viewModel.requestHealthAccess() }
            } label: {
                Label("Request Health access", systemImage: "heart.text.square")
            }

            Button {
                Task { await viewModel.sync() }
            } label: {
                if viewModel.isSyncing {
                    Label("Syncing", systemImage: "arrow.triangle.2.circlepath")
                } else {
                    Label("Sync now", systemImage: "icloud.and.arrow.up")
                }
            }
            .buttonStyle(.borderedProminent)
            .disabled(!viewModel.isPaired || viewModel.selectedGroups.isEmpty || viewModel.isSyncing)

            if viewModel.isSyncing {
                ProgressView()
            }
        }
    }

    private var statusSection: some View {
        Section("Status") {
            Text(viewModel.statusMessage)
                .foregroundStyle(.secondary)
        }
    }
}

#Preview {
    ContentView()
        .environmentObject(BridgeViewModel())
}
