// Tilstanden fra ekorn-tjeneste er JSON, og appen leser den slik den kommer: et felt som
// mangler er `null`, ikke en feil. Kontrakten står i docs/tjeneste.md.
import Foundation

enum J: Equatable {
    case null
    case bool(Bool)
    case num(Double)
    case str(String)
    case arr([J])
    case obj([String: J])

    init(_ any: Any?) {
        switch any {
        case let s as String: self = .str(s)
        case let n as NSNumber:
            self = CFGetTypeID(n) == CFBooleanGetTypeID() ? .bool(n.boolValue) : .num(n.doubleValue)
        case let a as [Any]: self = .arr(a.map { J($0) })
        case let o as [String: Any]: self = .obj(o.mapValues { J($0) })
        default: self = .null
        }
    }

    static func parse(_ data: Data) -> J? {
        guard let any = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) else { return nil }
        return J(any)
    }

    subscript(_ k: String) -> J {
        if case .obj(let o) = self { return o[k] ?? .null }
        return .null
    }

    subscript(_ i: Int) -> J {
        if case .arr(let a) = self, a.indices.contains(i) { return a[i] }
        return .null
    }

    /// Teksten, eller `nil` når feltet ikke er en tekst (tall blir tekst).
    var s: String? {
        switch self {
        case .str(let s): return s
        case .num(let n): return n == n.rounded() && abs(n) < 1e15 ? String(Int(n)) : String(n)
        default: return nil
        }
    }

    /// Teksten, eller tom når den mangler.
    var t: String { s ?? "" }
    /// Teksten når den ikke er tom.
    var ikkeTom: String? { s.flatMap { $0.isEmpty ? nil : $0 } }
    var b: Bool { if case .bool(let b) = self { return b }; return false }
    var n: Double? { if case .num(let n) = self { return n }; return nil }
    var i: Int? { n.map { Int($0) } }
    var a: [J] { if case .arr(let a) = self { return a }; return [] }
    var isNull: Bool { self == .null }
    var finnes: Bool { self != .null }

    /// Verdien tilbake til JSON, for det appen sender videre.
    var any: Any {
        switch self {
        case .null: return NSNull()
        case .bool(let b): return b
        case .num(let n): return n
        case .str(let s): return s
        case .arr(let a): return a.map { $0.any }
        case .obj(let o): return o.mapValues { $0.any }
        }
    }
}

/// Et element i en liste fra tilstanden, med plassen som id for `ForEach`.
struct Nr: Identifiable {
    let id: Int
    let j: J
}

extension J {
    var liste: [Nr] { a.enumerated().map { Nr(id: $0.offset, j: $0.element) } }
}

extension String {
    /// Fyller inn `{navn}` i en tekst fra tilstanden.
    func fyll(_ verdier: [String: String]) -> String {
        verdier.reduce(self) { $0.replacingOccurrences(of: "{\($1.key)}", with: $1.value) }
    }
}
