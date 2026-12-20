// Innstillingene (⌘,): hvert felt i look.json, sendt med en gang det endres. Verdiene leses
// fra `utseende` i tilstanden, så de alltid er de som gjelder.
import AppKit
import SwiftUI

struct Innstillinger: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    @State private var d: J = .null
    @State private var feil: String?

    var body: some View {
        Form {
            if let feil { Text(feil).foregroundStyle(look.feil).font(look.liten) }
            ForEach(d["grupper"].liste) { g in
                Section {
                    ForEach(g.j["felt"].liste) { f in rad(f.j) }
                    if g.j["fil"].finnes { fil(g.j["fil"]) }
                } header: {
                    if let t = g.j["tittel"].ikkeTom { Text(t) }
                } footer: {
                    if let b = g.j["beskrivelse"].ikkeTom {
                        Text(b).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .frame(width: 580, height: min(640, (NSScreen.main?.visibleFrame.height ?? 800) - 80))
        .navigationTitle(d["tittel"].ikkeTom ?? core.tx("oppsett.tittel"))
        .onAppear(perform: hent)
        .onChange(of: core.state["sprak"].t) { hent() }
    }

    private func hent() {
        core.send("dialog", ["hva": "innstillinger"]) { r in if r["ok"].b { d = r["result"] } }
    }

    private func endre(_ endring: [String: Any]) {
        core.send("innstillinger", ["endring": endring], stille: true) { r in feil = r["ok"].b ? nil : r["error"].s }
    }

    @ViewBuilder
    private func rad(_ f: J) -> some View {
        let felt = f["felt"].t
        let u = core.state["utseende"]
        let hjelp = f["hjelp"].ikkeTom
        switch f["slag"].t {
        case "valg":
            Picker(selection: Binding(get: { u[felt].t }, set: { endre([felt: $0]) })) {
                ForEach(f["valg"].liste) { v in Text(v.j["navn"].t).tag(v.j["verdi"].t) }
            } label: { etikett(f["navn"].t, hjelp) }
        case "tall":
            let minst = f["minst"].n ?? 0, mest = f["mest"].n ?? 100, steg = f["steg"].n ?? 1
            let verdi = u[felt].n ?? minst
            HStack {
                etikett(f["navn"].t, hjelp)
                Spacer()
                Text(steg < 1 ? String(format: "%.2f", verdi) : String(Int(verdi))).monospacedDigit().foregroundStyle(.secondary)
                Stepper("", value: Binding(get: { verdi }, set: { endre([felt: ($0 * 100).rounded() / 100]) }), in: minst...mest, step: steg).labelsHidden()
            }
        case "tekst":
            TekstRad(navn: f["navn"].t, verdi: u[felt].t) { endre([felt: $0]) }
        case "bryter":
            if let skjul = f["skjul"].ikkeTom {
                let skjult = u["hide"].a.map(\.t)
                Toggle(isOn: Binding(get: { !skjult.contains(skjul) }, set: { paa in
                    endre(["hide": paa ? skjult.filter { $0 != skjul } : skjult + [skjul]])
                })) { etikett(f["navn"].t, hjelp) }
            } else {
                Toggle(isOn: Binding(get: { u[felt].b }, set: { endre([felt: $0]) })) { etikett(f["navn"].t, hjelp) }
            }
        default:
            EmptyView()
        }
    }

    private func etikett(_ navn: String, _ hjelp: String?) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(navn)
            if let hjelp { Text(hjelp).font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true) }
        }
    }

    private func fil(_ f: J) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(f["navn"].t)
                    Text(f["path"].t).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                }
                Spacer()
                Button(f["aapne"].t) {
                    core.send(f["cmd"].ikkeTom ?? "look_fil") { r in if let fil = r["result"]["fil"].s { _ = core.aapne(fil) } }
                }
            }
            Text(f["forklaring"].t).font(.caption).foregroundStyle(.secondary)
            Text(f["terminal"].t).font(.caption).foregroundStyle(.secondary)
        }
    }
}

/// Et tekstfelt som sendes når eieren trykker linjeskift eller forlater feltet.
private struct TekstRad: View {
    let navn: String
    let verdi: String
    let lagre: (String) -> Void
    @State private var tekst: String?
    @FocusState private var fokus: Bool

    var body: some View {
        LabeledContent(navn) {
            TextField("", text: Binding(get: { tekst ?? verdi }, set: { tekst = $0 }))
                .textFieldStyle(.roundedBorder)
                .frame(width: 180)
                .focused($fokus)
        }
            .onSubmit(send)
            .onChange(of: fokus) { if !fokus { send() } }
    }

    private func send() {
        if let t = tekst, t != verdi { lagre(t) }
        tekst = nil
    }
}
