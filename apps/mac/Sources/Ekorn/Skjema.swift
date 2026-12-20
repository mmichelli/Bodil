// Selskapet i et skjema: søket i Enhetsregisteret, feltene, eierpostene og balansen.
// Fødselsnummeret (`hemmelig`) vises ikke mens det skrives, og logges aldri.
import AppKit
import SwiftUI

struct Skjema: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    @Environment(\.dismiss) var dismiss
    let d: J
    @State private var felt: [String: String] = [:]
    @State private var poster: [[String: String]] = []
    @State private var feil: [String: String] = [:]
    @State private var melding: String?
    @State private var balanse: J = .null
    @State private var sok = ""
    @State private var sokStatus: String?
    @State private var treff: [J] = []
    @State private var linje: J = .null
    @State private var sjekk: DispatchWorkItem?

    var body: some View {
        VStack(spacing: 0) {
            Text(d["tittel"].t).font(look.h2).foregroundStyle(look.blekk)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.vertical, 16)
            Divider()
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    finn
                    ForEach(d["grupper"].liste) { g in gruppe(g.j) }
                    eierposter
                }
                .padding(24)
            }
            Divider()
            VStack(alignment: .leading, spacing: 8) {
                if let m = melding { Varsel(tekst: m, klasse: "error") }
                let b = balanse.finnes ? balanse : d["balanse"]
                if let t = b["tekst"].ikkeTom {
                    Label { Text(t).font(look.liten).foregroundStyle(look.blekk) } icon: {
                        Image(systemName: b["gaar_opp"].b ? "checkmark.circle.fill" : "exclamationmark.circle.fill")
                            .foregroundStyle(b["gaar_opp"].b ? look.suksess : look.advarsel)
                    }
                }
                HStack(spacing: 10) {
                    Button(d["bare_malen"].t) {
                        dismiss()
                        core.send("lag_selskap")
                    }
                    .buttonStyle(.link)
                    Spacer()
                    Button(d["avbryt"].t) { dismiss() }.keyboardShortcut(.cancelAction)
                    Button(d["lagre"].t) { lagre() }.keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
                }
            }
            .padding(.horizontal, 24).padding(.vertical, 14)
        }
        .frame(width: 680, height: min(720, (NSScreen.main?.visibleFrame.height ?? 800) - 60))
        .background(look.grunn)
    }

    private var finn: some View {
        Kort {
            Text(d["finn_tittel"].t).font(look.h3).foregroundStyle(look.blekk)
            Tekst(d["finn_beskrivelse"].t, dempet: true, liten: true)
            HStack {
                TextField(d["sokefelt"].t, text: $sok).textFieldStyle(.roundedBorder).controlSize(.large).onSubmit { soek() }
                Button(d["sok"].t) { soek() }.controlSize(.large).disabled(sok.trimmingCharacters(in: .whitespaces).isEmpty || core.jobbGaar)
            }
            if let s = sokStatus { Text(s).font(look.liten).foregroundStyle(look.dempet) }
            ForEach(Array(treff.enumerated()), id: \.offset) { _, t in
                HStack(alignment: .firstTextBaseline) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(t["navn"].t).font(look.f(look.tekst * 0.95, .semibold)).foregroundStyle(look.blekk)
                        Text([t["org_nummer"].t, t["under"].t].filter { !$0.isEmpty }.joined(separator: " · ")).font(look.liten).foregroundStyle(look.dempet)
                    }
                    Spacer()
                    Button(d["velg"].t) { hent(t) }.disabled(core.jobbGaar)
                }
                .padding(.vertical, 4)
            }
            if let l = linje["linje"].ikkeTom { Tekst(l, liten: true, farge: linje["merk"].b ? look.advarsel : look.suksess) }
        }
    }

    private func gruppe(_ g: J) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(g["tittel"].t).font(look.h3).foregroundStyle(look.blekk)
            if let b = g["beskrivelse"].ikkeTom { Tekst(b, dempet: true, liten: true) }
            ForEach(g["felt"].liste) { f in
                let id = f.j["id"].t
                Felt(ledetekst: f.j["ledetekst"].t,
                     verdi: Binding(get: { felt[id] ?? "" }, set: { felt[id] = $0; endret() }),
                     hemmelig: f.j["slag"].t == "hemmelig",
                     feil: feil[id])
            }
        }
    }

    private var eierposter: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(d["poster_tittel"].t).font(look.h3).foregroundStyle(look.blekk)
            if let b = d["poster_beskrivelse"].ikkeTom { Tekst(b, dempet: true, liten: true) }
            ForEach(poster.indices, id: \.self) { i in
                Kort {
                    HStack {
                        Text(d["post_titler"][i].t).font(look.f(look.tekst, .semibold)).foregroundStyle(look.blekk)
                        Spacer()
                        Button { poster.remove(at: i); endret() } label: { Image(systemName: "trash") }.buttonStyle(.borderless)
                    }
                    ForEach(d["postfelt"].liste) { f in
                        let id = f.j["id"].t
                        Felt(ledetekst: f.j["ledetekst"].t,
                             verdi: Binding(get: { i < poster.count ? poster[i][id] ?? "" : "" }, set: { if i < poster.count { poster[i][id] = $0; endret() } }),
                             feil: feil["eierpost.\(id)"])
                    }
                }
            }
            Button { poster.append([:]) } label: { Label(d["ny_post"].t, systemImage: "plus") }
                .disabled(poster.count >= d["post_titler"].a.count)
        }
    }

    /// Sjekker skjemaet mens det skrives, litt etter siste tast.
    private func endret() {
        sjekk?.cancel()
        let jobb = DispatchWorkItem {
            core.send("skjema_sjekk", ["felt": felt, "poster": poster], stille: true) { r in
                let res = r["result"]
                var f: [String: String] = [:]
                for x in res["feil"].a { f[x["id"].t] = x["tekst"].t }
                feil = f
                melding = res["melding"].s
                balanse = res["balanse"]
            }
        }
        sjekk = jobb
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4, execute: jobb)
    }

    private func soek() {
        treff = []
        linje = .null
        core.jobbSvar["skjema_sok"] = { r in
            sokStatus = r["ok"].b ? r["result"]["status"].s : r["error"].s
            treff = r["result"]["treff"].a
        }
        core.send("skjema_sok", ["tekst": sok], stille: true) { r in
            if r["ok"].b { sokStatus = r["result"]["status"].s } else { sokStatus = r["error"].s; core.jobbSvar["skjema_sok"] = nil }
        }
    }

    private func hent(_ t: J) {
        core.jobbSvar["skjema_hent"] = { r in
            guard r["ok"].b else { sokStatus = r["error"].s; return }
            let res = r["result"]
            if case .obj(let o) = res["felt"] { for (k, v) in o { felt[k] = v.t } }
            linje = res
            sokStatus = nil
            treff = []
            if res["balanse"].finnes { balanse = res["balanse"] }
            endret()
        }
        core.send("skjema_hent", ["org_nummer": t["org_nummer"].t, "navn": t["navn"].t, "felt": felt, "poster": poster], stille: true) { r in
            if r["ok"].b { sokStatus = r["result"]["status"].s } else { sokStatus = r["error"].s; core.jobbSvar["skjema_hent"] = nil }
        }
    }

    private func lagre() {
        core.send("skjema_lagre", ["felt": felt, "poster": poster], stille: true) { r in
            if r["ok"].b { dismiss() } else { melding = r["error"].s }
        }
    }
}
