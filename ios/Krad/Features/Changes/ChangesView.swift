import SwiftUI

struct ChangesView: View {
    var environment: EnvironmentData
    var group: TerminalGroup

    @Environment(RuntimeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var message = ""
    @State private var discarding: FileChange?
    @State private var isBusy = false

    private var git: GroupGit? { store.gitStatus(host: environment.host, root: group.root) }

    var body: some View {
        NavigationStack {
            List {
                if let git {
                    if !git.staged.isEmpty { section("Staged Changes", git.staged, git, isStaged: true) }
                    if !git.unstaged.isEmpty { section("Changes", git.unstaged, git, isStaged: false) }
                }
            }
            .listStyle(.plain)
            .listSectionSpacing(.compact)
            .scrollContentBackground(.hidden)
            .overlay {
                if git == nil {
                    ContentUnavailableView("No repository", image: "git-branch", description: Text(group.root))
                } else if git?.staged.isEmpty == true, git?.unstaged.isEmpty == true {
                    ContentUnavailableView("No changes", image: "checkmark-circle-02")
                }
            }
            .animation(.reflow, value: git)
            .navigationTitle("Changes")
            .navigationSubtitle(git?.caption ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(for: FileChange.self) { change in
                if let git { ChangeDiffView(environment: environment.name, root: git.root, change: change) }
            }
            .toolbar { toolbar }
            .safeAreaBar(edge: .bottom) { if git != nil, store.permissions.drive { commitBar } }
            .confirmationDialog(
                discarding.map { "Discard the changes in \($0.name)?" } ?? "", isPresented: isDiscarding,
                titleVisibility: .visible
            ) {
                Button("Discard changes", role: .destructive) { if let discarding { act(.discard(discarding)) } }
            }
        }
        .tint(Color.strong)
        .presentationBackground { Backdrop() }
        .task { act(.refresh) }
    }

    private var isDiscarding: Binding<Bool> { Binding { discarding != nil } set: { if !$0 { discarding = nil } } }

    private var canCommit: Bool {
        git?.staged.isEmpty == false && !message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !isBusy
    }

    private var commitBar: some View {
        HStack(alignment: .bottom, spacing: 8) {
            TextField("Commit message", text: $message, axis: .vertical).font(.ui()).lineLimit(1...5)
                .padding(.vertical, 8)
            Button("Commit") { commit(push: false) }
                .buttonStyle(.filled)
                .disabled(!canCommit)
                .contextMenu { Button("Commit and push") { commit(push: true) } }
        }
        .padding(.leading, 18)
        .padding(.trailing, 8)
        .padding(.vertical, 6)
        .glassEffect(.regular, in: .rect(cornerRadius: 26))
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) { Button(role: .close) { dismiss() } }
        ToolbarItem(placement: .primaryAction) {
            Menu {
                Button("Stage all") { act(.stageAll) }
                Button("Unstage all") { act(.unstageAll) }
                Section {
                    Button("Commit and push") { commit(push: true) }.disabled(!canCommit)
                    Button("Push") { act(.push) }
                    Button("Pull") { act(.pull) }
                    Button("Fetch") { act(.fetch) }
                }
                Button("Refresh", icon: "refresh") { act(.refresh) }
            } label: {
                if isBusy { Spinner() } else { Image("more-horizontal") }
            }
            .disabled(git == nil || !store.permissions.drive)
            .accessibilityLabel("Git actions")
        }
    }

    private func section(_ title: String, _ changes: [FileChange], _ git: GroupGit, isStaged: Bool) -> some View {
        Section {
            ForEach(changes) { change in
                HStack(spacing: 12) {
                    Button { act(isStaged ? .unstage([change.path]) : .stage([change.path])) } label: {
                        Icon(isStaged ? "checkmark-circle-02" : "radio-button", size: 20)
                            .foregroundStyle(isStaged ? Color.tint : .muted)
                            .frame(width: 32, height: 44)
                    }
                    .buttonStyle(.press)
                    .disabled(!store.permissions.drive)
                    .accessibilityLabel(isStaged ? "Unstage" : "Stage")
                    NavigationLink(value: change) { row(change, git) }
                }
                .swipeActions {
                    if !isStaged {
                        Button("Discard", icon: "arrow-turn-backward", role: .destructive) { discarding = change }
                    }
                }
            }
        } header: {
            Text("\(title) · \(changes.count)").font(.ui(TextSize.caption, .medium)).foregroundStyle(Color.muted)
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
        .listRowInsets(.vertical, 0)
    }

    private func row(_ change: FileChange, _ git: GroupGit) -> some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(change.name).font(.ui(TextSize.row)).foregroundStyle(Color.strong)
                if !change.folder.isEmpty {
                    Text(change.folder).font(.ui(TextSize.caption)).foregroundStyle(Color.muted).truncationMode(.head)
                }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            LineCounts(lines: git.lines[change.path] ?? LineCount())
            Text(change.mark).font(.mono(TextSize.caption, medium: true)).foregroundStyle(change.color)
        }
    }

    private func commit(push: Bool) {
        let text = message
        run(.commit(message: text, push: push)) { message = "" }
    }

    private func act(_ act: GitAct) { run(act) {} }

    private func run(_ act: GitAct, then done: @escaping () -> Void) {
        isBusy = true
        Task {
            defer { isBusy = false }
            if await store.perform(.git(environment.name, group.id, act)) { done() }
        }
    }
}

private struct ChangeDiffView: View {
    var environment: String
    var root: String
    var change: FileChange

    @Environment(RuntimeStore.self) private var store
    @State private var lines: [DiffLine]?
    @State private var problem: String?

    var body: some View {
        ScrollView {
            if let lines { DiffView(lines: lines, language: (change.path as NSString).pathExtension) }
        }
        .overlay {
            if let problem {
                ContentUnavailableView("Could not read the diff", image: "git-branch", description: Text(problem))
            } else if lines == nil {
                Spinner(size: 20)
            } else if lines?.isEmpty == true {
                ContentUnavailableView("No text changes", image: "file-01")
            }
        }
        .navigationTitle(change.name)
        .navigationSubtitle(change.folder)
        .navigationBarTitleDisplayMode(.inline)
        .task {
            do {
                let answer = try await store.link.ask(.diff(environment, root: root, change))
                lines = DiffLine.parse(answer["text"].text ?? "")
            } catch {
                problem = error.localizedDescription
            }
        }
    }
}
