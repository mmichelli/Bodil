// Bevegelsene: korte, og bare for å vise hva som skjedde. Med «Reduser bevegelse» i
// Systeminnstillinger står alt stille.
import SwiftUI

/// Tegnet foran et steg på årskortet. Blir steget ferdig mens appen er åpen, spretter haken fram.
struct Tegn: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    @Environment(\.accessibilityReduceMotion) var rolig
    let tegn: String
    /// Selskapet, året og steget: det tegnet huskes under.
    let noekkel: String
    @State private var skala: CGFloat = 1

    var body: some View {
        bilde
            .scaleEffect(skala)
            .onAppear { sjekk() }
            .onChange(of: tegn) { sjekk() }
    }

    @ViewBuilder
    private var bilde: some View {
        switch tegn {
        case "gjort": Image(systemName: "checkmark.circle.fill").foregroundStyle(look.suksess)
        case "naa": Image(systemName: "circle.inset.filled").foregroundStyle(look.aksent)
        default: Image(systemName: "circle").foregroundStyle(look.dempet.opacity(0.7))
        }
    }

    private func sjekk() {
        guard core.ble(noekkel, tegn, "gjort"), !rolig else { return }
        skala = 0.3
        DispatchQueue.main.async {
            withAnimation(.spring(response: 0.35, dampingFraction: 0.5)) { skala = 1 }
        }
    }
}

/// En ring av lys rundt kortet, én gang, når året låses.
struct Laasering: ViewModifier {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    @Environment(\.accessibilityReduceMotion) var rolig
    let laast: Bool
    let noekkel: String
    @State private var lys = 0.0

    func body(content: Content) -> some View {
        content
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .stroke(look.suksess, lineWidth: 4)
                    .padding(-3 - (1 - lys) * 8)
                    .opacity(lys * 0.7)
                    .allowsHitTesting(false)
            )
            .onAppear { sjekk() }
            .onChange(of: laast) { sjekk() }
    }

    private func sjekk() {
        guard core.ble(noekkel, laast ? "ja" : "nei", "ja"), !rolig else { return }
        lys = 1
        DispatchQueue.main.async {
            withAnimation(.easeOut(duration: 0.9)) { lys = 0 }
        }
    }
}

/// Kvitteringen for et svar: én stille linje, så spørsmålet under ikke dyttes nedover. Feil
/// står i ramme.
struct Kvittering: View {
    @Environment(\.look) var look
    let j: J
    var body: some View {
        if j["feil"].b {
            Melding(j)
        } else if let t = j["tekst"].ikkeTom {
            Label { Tekst(t, dempet: true, liten: true) } icon: {
                Image(systemName: "checkmark").font(look.liten).foregroundStyle(look.suksess)
            }
        }
    }
}

/// Lar et tekstfelt få markøren fra skjemaet det står i.
struct Fokus: ViewModifier {
    let binding: FocusState<String?>.Binding?
    let id: String
    func body(content: Content) -> some View {
        if let binding { content.focused(binding, equals: id) } else { content }
    }
}
