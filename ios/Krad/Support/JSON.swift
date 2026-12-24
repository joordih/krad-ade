import Foundation

nonisolated enum JSON: Sendable, Equatable {
    case null
    case bool(Bool)
    case integer(Int)
    case number(Double)
    case string(String)
    case array([JSON])
    case object([String: JSON])
}

nonisolated extension JSON {
    init(data: Data) throws {
        self.init(raw: try JSONSerialization.jsonObject(with: data, options: .fragmentsAllowed))
    }

    private init(raw: Any) {
        switch raw {
        case let text as String:
            self = .string(text)
        case let number as NSNumber:
            self = Self.scalar(number)
        case let items as [Any]:
            self = .array(items.map(JSON.init(raw:)))
        case let fields as [String: Any]:
            self = .object(fields.mapValues(JSON.init(raw:)))
        default:
            self = .null
        }
    }

    private static func scalar(_ number: NSNumber) -> JSON {
        if CFGetTypeID(number) == CFBooleanGetTypeID() { return .bool(number.boolValue) }
        if CFNumberIsFloatType(number) { return .number(number.doubleValue) }
        return .integer(number.intValue)
    }

    var raw: Any {
        switch self {
        case .null: NSNull()
        case .bool(let value): value
        case .integer(let value): value
        case .number(let value): value
        case .string(let value): value
        case .array(let items): items.map(\.raw)
        case .object(let fields): fields.mapValues(\.raw)
        }
    }

    func encoded() throws -> Data {
        try JSONSerialization.data(withJSONObject: raw, options: [.fragmentsAllowed, .sortedKeys])
    }
}

nonisolated extension JSON {
    subscript(key: String) -> JSON {
        get {
            guard case .object(let fields) = self else { return .null }
            return fields[key] ?? .null
        }
        set {
            guard case .object(var fields) = self else {
                self = .object([key: newValue])
                return
            }
            fields[key] = newValue
            self = .object(fields)
        }
    }

    var text: String? {
        guard case .string(let value) = self else { return nil }
        return value
    }

    var int: Int? {
        switch self {
        case .integer(let value): value
        case .number(let value): Int(exactly: value.rounded())
        default: nil
        }
    }

    var double: Double? {
        switch self {
        case .integer(let value): Double(value)
        case .number(let value): value
        default: nil
        }
    }

    var bool: Bool? {
        guard case .bool(let value) = self else { return nil }
        return value
    }

    var isTrue: Bool { bool ?? false }

    var isNull: Bool { self == .null }

    var items: [JSON] {
        guard case .array(let items) = self else { return [] }
        return items
    }

    var fields: [String: JSON] {
        guard case .object(let fields) = self else { return [:] }
        return fields
    }

    var texts: [String] { items.compactMap(\.text) }

    var variant: (name: String, value: JSON)? {
        switch self {
        case .string(let name): (name, .null)
        case .object(let fields): fields.first.map { ($0.key, $0.value) }
        default: nil
        }
    }

    var systemTime: Date? {
        guard let seconds = self["secs_since_epoch"].double else { return nil }
        let nanoseconds = self["nanos_since_epoch"].double ?? 0
        return Date(timeIntervalSince1970: seconds + nanoseconds / Self.nanosecondsPerSecond)
    }

    private static let nanosecondsPerSecond = 1_000_000_000.0
}

nonisolated extension JSON: ExpressibleByStringLiteral, ExpressibleByIntegerLiteral, ExpressibleByBooleanLiteral,
    ExpressibleByDictionaryLiteral, ExpressibleByArrayLiteral, ExpressibleByNilLiteral
{
    init(stringLiteral value: String) { self = .string(value) }
    init(integerLiteral value: Int) { self = .integer(value) }
    init(booleanLiteral value: Bool) { self = .bool(value) }
    init(nilLiteral: ()) { self = .null }
    init(arrayLiteral elements: JSON...) { self = .array(elements) }
    init(dictionaryLiteral elements: (String, JSON)...) {
        self = .object(Dictionary(elements, uniquingKeysWith: { $1 }))
    }

    init(_ text: String?) { self = text.map(JSON.string) ?? .null }
    init(_ value: Int?) { self = value.map(JSON.integer) ?? .null }
}
