//! En kopi av krypteringsnøkkelen i maskinens egen nøkkelring (GNOME Keyring, KWallet og
//! andre som snakker Secret Service over D-Bus). Kopien ligger på samme maskin som
//! nøkkelfila, så den redder en slettet fil, ikke en tapt maskin: gjenopprettingsarket og
//! passordbehandleren er for det.
//!
//! Nøkkelen står aldri i en feilmelding, i `Debug` eller i loggen.

use std::collections::HashMap;

use ekorn_core::tr;
use gtk::gio::prelude::*;
use gtk::glib::variant::ObjectPath;
use gtk::glib::Variant;
use gtk::gio;

const TJENESTE: &str = "org.freedesktop.secrets";
const STI: &str = "/org/freedesktop/secrets";
const SAMLING: &str = "/org/freedesktop/secrets/aliases/default";
const TID: i32 = 8000;

/// Slik finner Ekorn igjen nøkkelen: programmet, hva det er, og den offentlige delen.
fn merker(offentlig: &str) -> HashMap<String, String> {
    HashMap::from([("application".to_string(), "ekorn".to_string()), ("slag".to_string(), "krypteringsnokkel".to_string()), ("offentlig".to_string(), offentlig.to_string())])
}

fn borte() -> String {
    tr!("Fant ingen nøkkelring på denne maskinen. Nøkkelfila er ikke endret.")
}

struct Ring {
    buss: gio::DBusConnection,
    okt: ObjectPath,
}

impl Ring {
    fn aapne() -> Result<Ring, String> {
        let buss = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|_| borte())?;
        let svar = buss
            .call_sync(Some(TJENESTE), STI, "org.freedesktop.Secret.Service", "OpenSession", Some(&("plain", "".to_variant()).to_variant()), None, gio::DBusCallFlags::NONE, TID, gio::Cancellable::NONE)
            .map_err(|_| borte())?;
        let okt = svar.child_value(1).get::<ObjectPath>().ok_or_else(borte)?;
        Ok(Ring { buss, okt })
    }

    fn kall(&self, sti: &str, grensesnitt: &str, metode: &str, inn: Variant) -> Result<Variant, String> {
        self.buss
            .call_sync(Some(TJENESTE), sti, grensesnitt, metode, Some(&inn), None, gio::DBusCallFlags::NONE, TID, gio::Cancellable::NONE)
            .map_err(|_| tr!("Nøkkelringen svarte ikke. Nøkkelfila er ikke endret."))
    }

    /// Stiene til det som passer, først det som er låst opp.
    fn sok(&self, offentlig: &str) -> Result<(Vec<ObjectPath>, Vec<ObjectPath>), String> {
        let svar = self.kall(STI, "org.freedesktop.Secret.Service", "SearchItems", (merker(offentlig),).to_variant())?;
        let liste = |i| svar.child_value(i).get::<Vec<ObjectPath>>().unwrap_or_default();
        Ok((liste(0), liste(1)))
    }
}

fn laast() -> String {
    tr!("Nøkkelringen er låst. Lås den opp (den spør etter passordet ditt), og prøv igjen. Nøkkelfila er ikke endret.")
}

/// Viser nøkkelringens egen dialog for å låse opp, når den ber om det.
fn spor(ring: &Ring, sporsmaal: &ObjectPath) {
    if sporsmaal.as_str() != "/" {
        let _ = ring.kall(sporsmaal.as_str(), "org.freedesktop.Secret.Prompt", "Prompt", ("",).to_variant());
    }
}

/// Legger nøkkelen i nøkkelringen. En kopi som ligger der fra før, skrives over med den samme.
pub fn lagre(navn: &str, offentlig: &str, noekkel: &str) -> Result<(), String> {
    let ring = Ring::aapne()?;
    let egenskaper: HashMap<String, Variant> = HashMap::from([
        ("org.freedesktop.Secret.Item.Label".to_string(), tr!("Ekorn: krypteringsnøkkelen for {navn}", navn).to_variant()),
        ("org.freedesktop.Secret.Item.Attributes".to_string(), merker(offentlig).to_variant()),
    ]);
    let hemmelig = Variant::tuple_from_iter([ring.okt.to_variant(), Vec::<u8>::new().to_variant(), noekkel.as_bytes().to_vec().to_variant(), "text/plain".to_variant()]);
    let inn = Variant::tuple_from_iter([egenskaper.to_variant(), hemmelig, true.to_variant()]);
    let svar = ring.kall(SAMLING, "org.freedesktop.Secret.Collection", "CreateItem", inn)?;
    let sporsmaal = svar.child_value(1).get::<ObjectPath>().ok_or_else(borte)?;
    if sporsmaal.as_str() != "/" {
        spor(&ring, &sporsmaal);
        return Err(laast());
    }
    Ok(())
}

/// Nøkkelen fra nøkkelringen, hvis den ligger der.
pub fn hent(offentlig: &str) -> Result<Option<String>, String> {
    let ring = Ring::aapne()?;
    let (aapne, laaste) = ring.sok(offentlig)?;
    let Some(sti) = aapne.first() else {
        if laaste.is_empty() {
            return Ok(None);
        }
        let svar = ring.kall(STI, "org.freedesktop.Secret.Service", "Unlock", (laaste,).to_variant())?;
        if let Some(s) = svar.child_value(1).get::<ObjectPath>() {
            spor(&ring, &s);
        }
        return Err(laast());
    };
    let svar = ring.kall(sti.as_str(), "org.freedesktop.Secret.Item", "GetSecret", (ring.okt.clone(),).to_variant())?;
    let verdi = svar.child_value(0).child_value(2).get::<Vec<u8>>().unwrap_or_default();
    Ok(String::from_utf8(verdi).ok().filter(|s| !s.is_empty()))
}

/// Ligger nøkkelen i nøkkelringen? Usikkert svar (ingen nøkkelring, eller låst) er nei.
pub fn finnes(offentlig: &str) -> bool {
    Ring::aapne().and_then(|r| r.sok(offentlig)).map(|(a, l)| !a.is_empty() || !l.is_empty()).unwrap_or(false)
}

#[cfg(test)]
mod tester {
    /// Mot en ekte nøkkelring. Kjøres bare når EKORN_NOKKELRING er satt (scripts/nokkelring_test.sh).
    #[test]
    fn noekkelen_legges_i_ringen_og_hentes_igjen() {
        if std::env::var_os("EKORN_NOKKELRING").is_none() {
            return;
        }
        let offentlig = "age1testtesttest";
        assert!(!super::finnes(offentlig));
        assert_eq!(super::hent(offentlig).unwrap(), None);
        super::lagre("Test Holding AS", offentlig, "AGE-SECRET-KEY-1PROEVE\n").unwrap();
        assert!(super::finnes(offentlig));
        assert_eq!(super::hent(offentlig).unwrap().as_deref(), Some("AGE-SECRET-KEY-1PROEVE\n"));
        // En gang til: den samme oppføringen, ikke to.
        super::lagre("Test Holding AS", offentlig, "AGE-SECRET-KEY-1PROEVE\n").unwrap();
        assert_eq!(super::hent(offentlig).unwrap().as_deref(), Some("AGE-SECRET-KEY-1PROEVE\n"));
        assert_eq!(super::hent("age1enannen").unwrap(), None);
    }
}
