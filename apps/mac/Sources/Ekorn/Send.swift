// «Send inn»: hva som er sendt, Maskinporten, og knappene som åpner bekreftelsen.
import SwiftUI

struct Send: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    let side: J
    let aar: Int

    var body: some View {
        Side {
            Overskrift(tittel: side["tittel"].t, under: side["undertittel"].s)
            Kort {
                ForEach(side["oversikt"].liste) { o in
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        Image(systemName: "doc.text").foregroundStyle(look.dempet)
                        VStack(alignment: .leading, spacing: 1) {
                            Tekst(o.j["status"].t)
                            Tekst(o.j["til"].t, dempet: true, liten: true)
                        }
                    }
                }
            }
            if side["miljo"].finnes {
                Varsel(tekst: side["miljo"]["tekst"].t, klasse: side["miljo"]["advarsel"].b ? "warning" : "accent")
            }
            if let a = side["annet_sted"].ikkeTom { Varsel(tekst: a, klasse: "error") }
            if side["logg"].finnes { logg(side["logg"]) }
            if side["signer"].finnes { Signer(s: side["signer"]) }
            if side["oppsett_foerst"].b { Maskinporten(m: side["maskinporten"]) }
            Del(side["hva_tittel"].t)
            ForEach(side["rader"].liste) { SendRad(r: $0.j, aar: aar) }
            if !side["oppsett_foerst"].b { Maskinporten(m: side["maskinporten"]) }
        }
    }

    private func logg(_ l: J) -> some View {
        Kort {
            HStack {
                Text(l["tittel"].t).font(look.h3).foregroundStyle(look.blekk)
                Spacer()
                Knapp(navn: l["kopier"]["knapp"].t, hjelp: l["kopier"]["hjelp"].s, ikon: "doc.on.doc") { core.kopier(l["tekst"].t) }
            }
            if let s = l["sender"].ikkeTom {
                HStack(spacing: 8) { ProgressView().controlSize(.small); Text(s).font(look.liten).foregroundStyle(look.dempet) }
            }
            VStack(alignment: .leading, spacing: 3) {
                ForEach(l["linjer"].liste) { x in
                    Text(x.j["tekst"].t)
                        .font(.system(size: look.tekst * 0.8, design: .monospaced))
                        .foregroundStyle(x.j["feil"].b ? look.feil : look.blekk)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                }
            }
        }
    }
}

/// «Signer i Altinn»: knappen åpner innboksen i nettleseren.
struct Signer: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    let s: J
    @State private var aapnetIkke = false

    var body: some View {
        Boks(farge: look.aksent) {
            if let t = s["tittel"].ikkeTom { Text(t).font(look.f(look.tekst, .semibold)).foregroundStyle(look.blekk) }
            Tekst(s["tekst"].t)
            Knapp(navn: s["knapp"].t, framhevet: true, ikon: "signature") { aapnetIkke = !core.aapne(url: s["url"].t) }
            if aapnetIkke { Tekst(s["aapnet_ikke"].t, liten: true, farge: look.feil) }
        }
    }
}

struct SendRad: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    let r: J
    let aar: Int

    var body: some View {
        Kort {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Image(systemName: r["paa_ordentlig"].b ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(r["paa_ordentlig"].b ? look.suksess : look.dempet)
                Text(r["tittel"].t).font(look.h3).foregroundStyle(look.blekk)
                Spacer()
                if r["status"].t == "sender" { ProgressView().controlSize(.small) }
                Merke(tekst: r["merke"]["tekst"].t, klasse: r["merke"]["klasse"].t)
            }
            Tekst(r["til"].t, dempet: true)
            if let k = r["kvittering"].ikkeTom { Label { Tekst(k, liten: true) } icon: { Image(systemName: "receipt").foregroundStyle(look.dempet) } }
            if let ft = r["filer_tittel"].ikkeTom {
                VStack(alignment: .leading, spacing: 2) {
                    Text(ft).font(look.liten).foregroundStyle(look.dempet)
                    ForEach(r["filer"].liste) { f in
                        Text(f.j.t).font(.system(size: look.tekst * 0.76, design: .monospaced)).foregroundStyle(look.blekk)
                    }
                }
            }
            if r["merknad"].finnes { Varsel(tekst: r["merknad"]["tekst"].t, klasse: r["merknad"]["klasse"].t) }
            if r["usikker"].finnes {
                let u = r["usikker"]
                Boks(farge: look.advarsel) {
                    Tekst(u["tekst"].t)
                    Flyt {
                        Knapp(navn: u["aapne_innboks"].t, ikon: "safari") { _ = core.aapne(url: u["innboks"].t) }
                        Knapp(navn: u["ligger_der"].t, aktiv: u["aktiv"].b) { avklar(true) }
                        Knapp(navn: u["ligger_ikke_der"].t, aktiv: u["aktiv"].b) { avklar(false) }
                    }
                }
            }
            if r["knapp"].finnes {
                let k = r["knapp"]
                Knapp(navn: k["tekst"].t, framhevet: k["framhevet"].b, aktiv: k["aktiv"].b, ikon: "paperplane") {
                    core.dialog("send", ["aar": aar, "dokument": r["hva"].t])
                }
            }
            if let x = r["rettes_i_altinn"].ikkeTom { Tekst(x, dempet: true, liten: true) }
            if r["signer"].finnes { Signer(s: r["signer"]) }
        }
    }

    private func avklar(_ der: Bool) {
        core.send("send_avklar", ["aar": aar, "hva": r["hva"].t, "ligger_der": der])
    }
}

/// Maskinporten: nøkkelen, klienten og miljøet det sendes til.
struct Maskinporten: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    let m: J
    @State private var klient = ""
    @State private var kid = ""
    @State private var endre = false

    var body: some View {
        Kort {
            HStack(alignment: .firstTextBaseline) {
                Text(m["tittel"].t).font(look.h3).foregroundStyle(look.blekk)
                Spacer()
                Merke(tekst: m["status"]["tekst"].t, klasse: m["status"]["klasse"].t)
            }
            if m["klar"].b { klar } else { ikkeKlar }
            Melding(m["svar"])
        }
    }

    @ViewBuilder
    private var klar: some View {
        if let o = m["oppsatt"].ikkeTom { Tekst(o) }
        let v = m["miljovalg"]
        Picker(v["ledetekst"].t, selection: Binding(get: { v["valgt"].t }, set: { core.send("send_miljo", ["miljo": $0]) })) {
            ForEach(v["valg"].liste) { x in Text(x.j["navn"].t).tag(x.j["miljo"].t) }
        }
        .pickerStyle(.segmented)
        .disabled(!v["aktiv"].b)
        .frame(maxWidth: 420)
        Knapp(navn: m["proev"]["knapp"].t, hjelp: m["proev"]["hjelp"].s, aktiv: m["proev"]["aktiv"].b, ikon: "person.badge.key") { core.send("send_proev") }
        DisclosureGroup(m["endre_klient"].t, isExpanded: $endre) { felt.padding(.top, 8) }
            .font(look.brod)
        if let f = m["filer"].ikkeTom { Tekst(f, dempet: true, liten: true) }
    }

    @ViewBuilder
    private var ikkeKlar: some View {
        let s = m["steg"]
        if let h = m["hva"].ikkeTom { Tekst(h) }
        VStack(alignment: .leading, spacing: look.px(12)) {
            Tekst(s["noekkel"].t)
            if s["lag_noekkel"].finnes {
                Knapp(navn: s["lag_noekkel"]["knapp"].t, framhevet: true, aktiv: s["lag_noekkel"]["aktiv"].b, ikon: "key") { core.send("send_lag_noekkel") }
            }
            if let f = s["noekkel_finnes"].ikkeTom {
                Label { Tekst(f, liten: true) } icon: { Image(systemName: "checkmark.circle.fill").foregroundStyle(look.suksess) }
            }
            Tekst(s["klient"].t)
            Tekst(s["last_opp"].t, dempet: true, liten: true)
            Tekst(s["id"].t)
            felt
            if let g = s["grunn"].ikkeTom { Varsel(tekst: g, klasse: "warning") }
            Tekst(s["proev"].t)
            Knapp(navn: m["proev"]["knapp"].t, hjelp: m["proev"]["hjelp"].s, aktiv: m["proev"]["aktiv"].b, ikon: "person.badge.key") { core.send("send_proev") }
            Tekst(s["les_mer"].t, dempet: true, liten: true)
        }
    }

    private var felt: some View {
        let f = m["felt"]
        return VStack(alignment: .leading, spacing: 10) {
            Felt(ledetekst: f["klient_id"].t, verdi: $klient)
            Felt(ledetekst: f["kid"].t, verdi: $kid)
            Knapp(navn: f["lagre"].t, framhevet: f["framhevet"].b, aktiv: f["aktiv"].b && !klient.isEmpty && !kid.isEmpty) {
                core.send("send_lagre_klient", ["klient_id": klient, "kid": kid]) { r in
                    if r["ok"].b { klient = ""; kid = ""; endre = false }
                }
            }
        }
        .frame(maxWidth: 420, alignment: .leading)
    }
}
