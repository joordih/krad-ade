import SwiftUI

struct FilesView: View {
    var environment: EnvironmentData
    var group: TerminalGroup

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            FolderView(environment: environment, root: group.root, directory: group.root)
                .navigationTitle(group.name)
                .navigationDestination(for: FileEntry.self) { entry in
                    if entry.isDirectory {
                        FolderView(environment: environment, root: group.root, directory: entry.path)
                            .navigationTitle(entry.name)
                    } else {
                        FileView(environment: environment.name, path: entry.path)
                    }
                }
                .toolbar { ToolbarItem(placement: .cancellationAction) { Button(role: .close) { dismiss() } } }
        }
        .tint(Color.strong)
        .presentationBackground { Backdrop() }
    }
}

struct FileEntry: Hashable, Identifiable {
    var name: String
    var path: String
    var isDirectory: Bool

    var id: String { path }
}

private struct FolderView: View {
    var environment: EnvironmentData
    var root: String
    var directory: String

    @Environment(RuntimeStore.self) private var store
    @State private var entries: [FileEntry]?
    @State private var problem: String?
    @State private var query = ""

    private var shown: [FileEntry] {
        (entries ?? []).filter { query.isEmpty || $0.name.localizedCaseInsensitiveContains(query) }
    }

    private var changes: [FileChange] {
        guard let git = store.gitStatus(host: environment.host, root: root) else { return [] }
        return git.changes.map {
            var change = $0
            change.path = PathText.join(git.root, $0.path)
            return change
        }
    }

    var body: some View {
        let changes = changes
        List(shown) { entry in
            NavigationLink(value: entry) { row(entry, changes) }
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .overlay {
            if let problem {
                ContentUnavailableView("Could not read this folder", image: "folder-01", description: Text(problem))
            } else if entries == nil {
                Spinner(size: 20)
            } else if shown.isEmpty {
                ContentUnavailableView(query.isEmpty ? "This folder is empty" : "No matches", image: "folder-01")
            }
        }
        .searchable(text: $query, prompt: "Filter files")
        .navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        .refreshable { await load() }
    }

    private func row(_ entry: FileEntry, _ changes: [FileChange]) -> some View {
        let change = changes.first { $0.path == entry.path }
        let holdsChange = entry.isDirectory && changes.contains { $0.path.hasPrefix(entry.path + "/") }
        return HStack(spacing: 12) {
            Icon(entry.isDirectory ? "folder-01" : "file-01", size: 18)
                .foregroundStyle(entry.isDirectory ? Color.tint : .muted)
            Text(entry.name).font(.ui(TextSize.row)).foregroundStyle(change?.color ?? .strong).lineLimit(1)
            Spacer(minLength: 0)
            if let change {
                Text(change.mark).font(.mono(TextSize.caption, medium: true)).foregroundStyle(change.color)
            } else if holdsChange {
                Circle().fill(Color.warning).frame(width: 6, height: 6)
            }
        }
        .frame(minHeight: 32)
    }

    private func load() async {
        do {
            let answer = try await store.link.ask(.listFolder(environment.name, directory))
            entries = answer["entries"].items.compactMap { entry in
                guard let name = entry["name"].text, let path = entry["path"].text else { return nil }
                return FileEntry(name: name, path: path, isDirectory: entry["kind"].text == "directory")
            }
            .sorted {
                $0.isDirectory != $1.isDirectory
                    ? $0.isDirectory : $0.name.localizedStandardCompare($1.name) == .orderedAscending
            }
            problem = nil
        } catch {
            problem = error.localizedDescription
        }
    }
}

extension FileChange {
    var color: Color {
        switch tone {
        case .modified: .warning
        case .added: .success
        case .removed: .failure
        }
    }
}
