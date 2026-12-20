// Sidefeltet: fristene, de låste årene og mappa.
import SwiftUI

struct Sidefelt: View {
    @EnvironmentObject var core: Core
    @Environment(\.look) var look
    @State private var forfalteAapne = false

    var body: some View {
        let s = core.state["sidefelt"]
        List {
            if s["forfalte"].finnes {
                let f = s["forfalte"]
                Section {
                    DisclosureGroup(isExpanded: $forfalteAapne) {
                        ForEach(f["frister"].liste) { Frist(f: $0.j, forfalt: true) }
                        Text(f["hva_naa"].t).font(look.liten).foregroundStyle(look.dempet)
                            .fixedSize(horizontal: false, vertical: true).padding(.vertical, 4)
                    } label: {
                        Label(f["tittel"].t, systemImage: "exclamationmark.circle.fill")
                            .font(look.f(look.tekst * 0.86, .semibold)).foregroundStyle(look.feil)
                    }
                }
            }
            Section {
                ForEach(s["frister"].liste) { Frist(f: $0.j, forfalt: false) }
                Button { core.kalender() } label: { Label(s["kalender"].t, systemImage: "calendar.badge.plus") }
                    .buttonStyle(.link).help(s["kalender_hjelp"].t).padding(.top, 2)
            } header: {
                Text(s["frister_tittel"].t)
            }
            Section {
                Button { core.send("kontroller_laaste") } label: { Label(s["kontroller_laaste"].t, systemImage: "lock.shield") }
                    .buttonStyle(.link)
                if let t = s["laasmelding"]["tekst"].ikkeTom {
                    Text(t).font(look.liten).foregroundStyle(s["laasmelding"]["feil"].b ? look.feil : look.suksess)
                        .fixedSize(horizontal: false, vertical: true)
                }
            } header: {
                Text(s["laaste_tittel"].t)
            }
        }
        .listStyle(.sidebar)
        .scrollContentBackground(.hidden)
        .background(look.grunn)
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 6) {
                Divider()
                if let m = s["mappe"].ikkeTom {
                    Text(m).font(look.f(look.tekst * 0.74)).foregroundStyle(look.dempet).lineLimit(2).truncationMode(.middle)
                }
                Button { core.gjoer("bytt_selskap") } label: { Label(s["bytt_selskap"].t, systemImage: "building.2") }
                    .buttonStyle(.link).help(s["bytt_selskap_hjelp"].t)
            }
            .padding(.horizontal, 14).padding(.bottom, 12)
            .background(look.grunn)
        }
    }
}

/// Én frist: dagene igjen, navnet og datoen.
struct Frist: View {
    @Environment(\.look) var look
    let f: J
    let forfalt: Bool

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            VStack(spacing: 0) {
                Text(f["dager"].t)
                    .font(.system(size: look.tekst * 1.12, weight: .bold, design: .rounded).monospacedDigit())
                    .foregroundStyle(forfalt ? look.feil : f["snart"].b ? look.advarsel : look.blekk)
                if let e = f["enhet"].ikkeTom { Text(e).font(look.f(look.tekst * 0.66)).foregroundStyle(look.dempet) }
            }
            .frame(width: 42)
            VStack(alignment: .leading, spacing: 2) {
                Text(f["navn"].t).font(look.f(look.tekst * 0.86, .semibold)).foregroundStyle(look.blekk)
                    .fixedSize(horizontal: false, vertical: true)
                Text(f["under"].t).font(look.f(look.tekst * 0.74)).foregroundStyle(look.dempet)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.vertical, 3)
        .help(f["hjelp"].t)
    }
}
