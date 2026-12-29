import SwiftUI

struct PairingView: View {
    var isSheet = false

    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var address = ""
    @State private var code = ""
    @State private var scanned: Computer?
    @State private var problem: String?
    @State private var isPairing = false
    @State private var isScanning = false
    @FocusState private var field: Field?

    private enum Field { case address, code }

    private static let codeLength = 8
    private static let width = 440.0

    private var computer: Computer? {
        let typed = Computer(typed: address)
        return typed?.origin == scanned?.origin ? scanned : typed
    }

    private var canPair: Bool { computer != nil && code.count == Self.codeLength && !isPairing }

    var body: some View {
        ScrollView {
            VStack(spacing: 24) {
                KradMark().fill(Color(uiColor: RGB(0xff58aa).uiColor)).frame(width: 72, height: 72)
                    .modifier(Bobbing()).padding(.top, isSheet ? 36 : 72)
                VStack(spacing: 8) {
                    Text("Connect to your computer").font(.ui(TextSize.heading, .semibold)).foregroundStyle(Color.strong)
                    Text("In Krad on your computer, open Settings, then Krad Connect, and pair a phone.")
                        .font(.ui(TextSize.row)).foregroundStyle(Color.subtle).multilineTextAlignment(.center)
                }
                if ScannerView.isAvailable {
                    Button { isScanning = true } label: {
                        Label("Scan the code", image: "grid-view").frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.filled)
                }
                form
                if !isSheet { Button("Try the demo") { app.startDemo() }.buttonStyle(.quiet) }
            }
            .frame(maxWidth: Self.width)
            .frame(maxWidth: .infinity)
            .padding(24)
        }
        .scrollDismissesKeyboard(.interactively)
        .animation(.settle, value: problem)
        .onAppear { take(app.pendingLink) }
        .onChange(of: app.pendingLink) { take(app.pendingLink) }
        .sheet(isPresented: $isScanning) {
            ScannerView { text in
                isScanning = false
                guard let link = PairingLink(text) else {
                    problem = "That is not a Krad pairing code."
                    return
                }
                take(link)
                pair()
            }
            .ignoresSafeArea()
        }
        .sensoryFeedback(.error, trigger: problem) { $1 != nil }
    }

    private var form: some View {
        VStack(spacing: 12) {
            TextField("Address, like machine.ts.net:7421", text: $address)
                .textContentType(.URL).keyboardType(.URL).focused($field, equals: .address)
                .submitLabel(.next).onSubmit { field = .code }
                .modifier(InputBox())
            TextField("Pairing code", text: $code)
                .textInputAutocapitalization(.characters).focused($field, equals: .code)
                .submitLabel(.go).onSubmit(pair)
                .font(.mono(TextSize.body, medium: true))
                .modifier(InputBox())
                .onChange(of: code) {
                    let clean = String(code.uppercased().filter { $0.isLetter || $0.isNumber }.prefix(Self.codeLength))
                    if clean != code { code = clean }
                }
            if let problem {
                Text(problem).font(.ui(TextSize.small)).foregroundStyle(Color.failure).transition(.fold)
            }
            Button(action: pair) {
                HStack(spacing: 8) {
                    if isPairing { Spinner(color: .surface) }
                    Text(isPairing ? "Connecting…" : "Connect")
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(.filled)
            .disabled(!canPair)
        }
        .autocorrectionDisabled()
    }

    private func take(_ link: PairingLink?) {
        guard let link else { return }
        scanned = link.computer
        address = link.computer.origin
        code = link.code.uppercased()
    }

    private func pair() {
        guard canPair, let computer else { return }
        isPairing = true
        problem = nil
        Task {
            defer { isPairing = false }
            do {
                try await app.pair(computer, code: code)
                if isSheet { dismiss() }
            } catch {
                problem = error.localizedDescription
            }
        }
    }
}

private struct InputBox: ViewModifier {
    func body(content: Content) -> some View {
        content
            .font(.ui())
            .padding(.horizontal, 16)
            .frame(minHeight: 50)
            .background(Color.raised, in: .rect(cornerRadius: 14))
            .overlay { RoundedRectangle(cornerRadius: 14).strokeBorder(Color.wash) }
            .textInputAutocapitalization(.never)
    }
}
