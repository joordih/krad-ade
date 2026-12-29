import SwiftUI

nonisolated struct RGB: Equatable, Sendable {
    var red: Double
    var green: Double
    var blue: Double
    var alpha = 1.0

    private static let full = 255.0

    init(_ hex: UInt32) {
        red = Double(hex >> 16 & 0xff) / Self.full
        green = Double(hex >> 8 & 0xff) / Self.full
        blue = Double(hex & 0xff) / Self.full
    }

    init?(css: String) {
        let text = css.trimmingCharacters(in: .whitespaces)
        if text.hasPrefix("#"), let hex = UInt32(text.dropFirst(), radix: 16), text.count == "#rrggbb".count {
            self.init(hex)
            return
        }
        guard text.hasPrefix("rgb") else { return nil }
        let numbers = text.split { !"0123456789.".contains($0) }.compactMap { Double($0) }
        guard numbers.count >= 3 else { return nil }
        self.init(0)
        red = numbers[0] / Self.full
        green = numbers[1] / Self.full
        blue = numbers[2] / Self.full
        alpha = numbers.count > 3 ? numbers[3] : 1
    }

    func mixed(with other: RGB, _ share: Double) -> RGB {
        var mixed = self
        mixed.red += (other.red - red) * share
        mixed.green += (other.green - green) * share
        mixed.blue += (other.blue - blue) * share
        return mixed
    }

    var uiColor: UIColor { UIColor(red: red, green: green, blue: blue, alpha: alpha) }
}

nonisolated struct Palette: Equatable, Sendable {
    var backdropFrom = RGB(0x1c1c1e)
    var backdropTo = RGB(0x1f1f1f)
    var surface = RGB(0x262626)
    var panel = RGB(0x2c2c2e)
    var rowSelected = RGB(0x3a3a3c)
    var strong = RGB(0xf5f5f7)
    var body = RGB(0xc7c7cc)
    var subtle = RGB(0x98989d)
    var muted = RGB(0x8e8e93)
    var disabled = RGB(0x5a5a5e)
    var accent = RGB(0x0a84ff)
    var onAccent = RGB(0xffffff)
    var attention = RGB(0xff9f0a)
    var attentionText = RGB(0xff9f0a)
    var success = RGB(0x30d158)
    var warning = RGB(0xff9f0a)
    var error = RGB(0xff453a)
    var chip = RGB(0x3a3a3c)
    var keyword = RGB(0xfc5fa3)
    var string = RGB(0xfc6a5d)
    var comment = RGB(0x6c7986)
    var number = RGB(0xd0bf69)
    var typeName = RGB(0x5dd8ff)

    static let dark = Palette()

    static let light: Palette = {
        var light = Palette()
        light.backdropFrom = RGB(0xe8e8ed)
        light.backdropTo = RGB(0xededf0)
        light.surface = RGB(0xffffff)
        light.panel = RGB(0xf5f5f7)
        light.rowSelected = RGB(0xffffff)
        light.strong = RGB(0x1d1d1f)
        light.body = RGB(0x424245)
        light.subtle = RGB(0x58585d)
        light.muted = RGB(0x6e6e73)
        light.disabled = RGB(0xaeaeb2)
        light.accent = RGB(0x007aff)
        light.attention = RGB(0xc26a00)
        light.attentionText = RGB(0xa35a00)
        light.success = RGB(0x248a3d)
        light.warning = RGB(0xa35a00)
        light.error = RGB(0xd70015)
        light.chip = RGB(0xe8e8ed)
        light.keyword = RGB(0x9b2393)
        light.string = RGB(0xc41a16)
        light.comment = RGB(0x5d6c79)
        light.number = RGB(0x1c00cf)
        light.typeName = RGB(0x0b4f79)
        return light
    }()
}

nonisolated extension Palette {
    private static let hoverShare = 0.06
    private static let raisedShare = 0.062
    private static let bubbleShare = 0.105
    private static let markShare = 0.23
    private static let washShare = 0.1
    private static let changeShare = 0.12

    var hover: RGB { surface.mixed(with: strong, Self.hoverShare) }
    var raised: RGB { surface.mixed(with: strong, Self.raisedShare) }
    var bubble: RGB { surface.mixed(with: strong, Self.bubbleShare) }
    var mark: RGB { surface.mixed(with: strong, Self.markShare) }
    var addedFill: RGB { surface.mixed(with: success, Self.changeShare) }
    var removedFill: RGB { surface.mixed(with: error, Self.changeShare) }

    var wash: RGB {
        var ink = strong
        ink.alpha = Self.washShare
        return ink
    }
}

nonisolated extension Palette {
    private static let cssFields: [(String, WritableKeyPath<Palette, RGB> & Sendable)] = [
        ("backdrop-from", \.backdropFrom), ("backdrop-to", \.backdropTo), ("bg-surface", \.surface),
        ("bg-panel", \.panel), ("bg-row-selected", \.rowSelected), ("text-strong", \.strong),
        ("text-default", \.body), ("text-subtle", \.subtle), ("text-muted", \.muted),
        ("text-disabled", \.disabled), ("accent", \.accent), ("on-accent", \.onAccent),
        ("attention", \.attention), ("attention-text", \.attentionText), ("success", \.success),
        ("warning", \.warning), ("error", \.error), ("chip-bg", \.chip), ("syntax-keyword", \.keyword),
        ("syntax-string", \.string), ("syntax-comment", \.comment), ("syntax-number", \.number),
        ("syntax-type", \.typeName),
    ]

    private static let darkQuery = "@media (prefers-color-scheme: dark)"
    private static let prefix = "--krad-"

    static func pair(css: String) -> (light: Palette, dark: Palette?)? {
        let halves = css.components(separatedBy: darkQuery)
        guard let base = Palette(css: halves[0]) else { return nil }
        return (base, halves.count > 1 ? Palette(css: halves[1]) : nil)
    }

    private init?(css: String) {
        var values: [String: RGB] = [:]
        for line in css.split(whereSeparator: { ";{}\n".contains($0) }) {
            let pair = line.split(separator: ":", maxSplits: 1)
            guard pair.count == 2 else { continue }
            let name = pair[0].trimmingCharacters(in: .whitespaces)
            guard name.hasPrefix(Self.prefix) else { continue }
            values[String(name.dropFirst(Self.prefix.count))] = RGB(css: String(pair[1]))
        }
        guard values["text-strong"] != nil, values["bg-surface"] != nil else { return nil }
        self.init()
        for (name, field) in Self.cssFields {
            if let value = values[name] { self[keyPath: field] = value }
        }
    }
}
