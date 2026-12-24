import Foundation

nonisolated struct RuntimeSnapshot: Sendable {
    var environments: [EnvironmentData]
    var chats: [ChatSummary]
    var attention: Attention
    var usage: [UsageShown]
    var models: [ListedModels]
    var git: [GitRead]
    var hosts: JSON
    var settings: JSON
    var gateway: JSON
}

nonisolated extension RuntimeSnapshot {
    init(json: JSON) {
        self.init(
            environments: json["environments"].items.compactMap(EnvironmentData.init),
            chats: json["chats"].items.compactMap(ChatSummary.init),
            attention: Attention(json: json["attention"]),
            usage: json["usage"]["shown"].items.compactMap(UsageShown.init),
            models: json["models"]["listed"].items.compactMap(ListedModels.init),
            git: json["git"].items.compactMap(GitRead.init),
            hosts: json["hosts"],
            settings: json["settings"],
            gateway: json["gateway"]
        )
    }
}
