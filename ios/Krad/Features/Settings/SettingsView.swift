import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var app
    @Environment(RuntimeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @AppStorage("arcade") private var showsArcade = true
    @State private var isPairing = false
    @State private var forgetting: Computer?

    var body: some View {
        @Bindable var theme = Theme.shared
        NavigationStack {
            Form {
                Section("Appearance") {
                    Picker("Appearance", selection: $theme.appearance) {
                        ForEach(Appearance.allCases) { Text($0.label).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    Toggle("Use the theme of my computer", isOn: $theme.followsComputer).disabled(app.isDemo)
                    Toggle("Arcade on Home", isOn: $showsArcade)
                }
                Section("Computers") {
                    ForEach(app.computers) { computer in
                        Button { app.use(computer) } label: {
                            LabeledContent {
                                if computer == app.active { Icon("tick-02", size: 17).foregroundStyle(Color.tint) }
                            } label: {
                                Text(computer.name).foregroundStyle(Color.strong)
                                Text(computer.origin).foregroundStyle(Color.muted)
                            }
                        }
                        .swipeActions { Button("Forget", role: .destructive) { forgetting = computer } }
                    }
                    Button("Pair another computer") { isPairing = true }
                    if app.isDemo { Button("Leave the demo") { app.leaveDemo() } }
                }
                Section("This iPhone can") {
                    permission("Read sessions", store.permissions.read)
                    permission("Send messages and edit", store.permissions.drive)
                    permission("Answer permissions", store.permissions.answer)
                }
                Section { LabeledContent("Version", value: AppModel.build) }
            }
            .font(.ui(TextSize.row))
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .topBarTrailing) { Button(role: .close) { dismiss() } } }
            .sheet(isPresented: $isPairing) { PairingView(isSheet: true) }
            .confirmationDialog(
                forgetting.map { "Forget \($0.name)?" } ?? "", isPresented: isForgetting, titleVisibility: .visible
            ) {
                Button("Forget", role: .destructive) { if let forgetting { app.forget(forgetting) } }
            } message: {
                Text("You will need a new code to connect again.")
            }
        }
        .preferredColorScheme(theme.appearance.scheme)
        .presentationDetents([.medium, .large])
    }

    private var isForgetting: Binding<Bool> { Binding { forgetting != nil } set: { if !$0 { forgetting = nil } } }

    private func permission(_ title: String, _ isGranted: Bool) -> some View {
        LabeledContent(title) {
            Icon(isGranted ? "tick-02" : "cancel-01", size: 16).foregroundStyle(isGranted ? Color.success : .muted)
        }
        .accessibilityValue(isGranted ? "Allowed" : "Not allowed")
    }
}
