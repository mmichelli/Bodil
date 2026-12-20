// Utseendet fra tilstanden: fargene (`farger`, eller maskinens), tekststørrelsen og luften.
import AppKit
import SwiftUI

struct Look {
    var grunn = Color(nsColor: .windowBackgroundColor)
    var side = Color(nsColor: .textBackgroundColor)
    var hevet = Color(nsColor: .controlBackgroundColor)
    var blekk = Color(nsColor: .labelColor)
    var dempet = Color(nsColor: .secondaryLabelColor)
    var aksent = Color.accentColor
    var paaAksent = Color.white
    var strek = Color(nsColor: .separatorColor)
    var mork = false
    /// Tekststørrelsen i punkter. look.json sier 17 for Ekorns egen, som GTK-appen tegner i
    /// piksler mot systemets 16: på Mac er det lest i punkter litt mindre.
    var tekst: CGFloat = 15
    var linje: CGFloat = 1.5
    var skala: CGFloat = 1.2
    var kolonne: CGFloat = 640
    var skrift = ""
    var luft: CGFloat = 1
    var taster = true

    init() {}

    init(_ s: J, mork: Bool) {
        self.mork = mork
        let u = s["utseende"]
        tekst = CGFloat(u["text"].n ?? 17) * 0.88
        linje = CGFloat(u["line"].n ?? 1.5)
        skala = CGFloat(u["scale"].n ?? 1.2)
        kolonne = CGFloat(u["column"].n ?? 640) * 1.08
        skrift = u["font"].t
        taster = u["keys"].finnes ? u["keys"].b : true
        luft = ["compact": 0.7, "airy": 1.35][u["density"].t] ?? 1
        let p = s["farger"][mork ? "mork" : "lys"]
        if p.finnes {
            grunn = Color(hex: p["grunn"].t) ?? grunn
            side = Color(hex: p["side"].t) ?? side
            hevet = Color(hex: p["hevet"].t) ?? hevet
            blekk = Color(hex: p["blekk"].t) ?? blekk
            dempet = blekk.opacity(0.66)
            aksent = Color(hex: p["aksent"].t) ?? aksent
            paaAksent = Color(hex: p["paa_aksent"].t) ?? paaAksent
            strek = blekk.opacity(mork ? 0.16 : 0.11)
        } else if let a = Color(hex: u["accent"].t) {
            aksent = a
        }
    }

    func f(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Font {
        skrift.isEmpty ? .system(size: size, weight: weight) : .custom(skrift, size: size).weight(weight)
    }

    var brod: Font { f(tekst) }
    var liten: Font { f(tekst * 0.84) }
    var h3: Font { f(tekst * skala, .semibold) }
    var h2: Font { f(tekst * skala * skala, .bold) }
    var h1: Font { f(tekst * skala * skala * skala, .bold) }
    /// Mellomrommet mellom linjene i en tekst.
    var mellom: CGFloat { max(0, (linje - 1.15) * tekst) }
    func px(_ n: CGFloat) -> CGFloat { (n * luft).rounded() }

    var suksess: Color { mork ? Color(red: 0.50, green: 0.83, blue: 0.62) : Color(red: 0.12, green: 0.50, blue: 0.29) }
    var advarsel: Color { mork ? Color(red: 0.95, green: 0.72, blue: 0.35) : Color(red: 0.62, green: 0.40, blue: 0.0) }
    var feil: Color { mork ? Color(red: 1.0, green: 0.55, blue: 0.52) : Color(red: 0.75, green: 0.20, blue: 0.16) }

    /// Fargen til en klasse fra tilstanden: success, warning, error, accent eller dim.
    func farge(_ klasse: String) -> Color {
        switch klasse {
        case "success": return suksess
        case "warning": return advarsel
        case "error": return feil
        case "accent": return aksent
        default: return dempet
        }
    }
}

private struct LookKey: EnvironmentKey { static let defaultValue = Look() }

extension EnvironmentValues {
    var look: Look {
        get { self[LookKey.self] }
        set { self[LookKey.self] = newValue }
    }
}

extension Color {
    init?(hex: String) {
        let h = hex.hasPrefix("#") ? String(hex.dropFirst()) : hex
        guard h.count == 6, let v = UInt32(h, radix: 16) else { return nil }
        self.init(red: Double((v >> 16) & 0xFF) / 255, green: Double((v >> 8) & 0xFF) / 255, blue: Double(v & 0xFF) / 255)
    }
}
