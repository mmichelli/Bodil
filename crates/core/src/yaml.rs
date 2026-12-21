//! All YAML Ekorn leser fra disk går gjennom [`last`]. Filene kan komme fra andre (git, en
//! delt mappe, regnskapsføreren), så store filer og ankre/alias avvises før de tolkes: et
//! alias utvides av tolkeren, og noen få linjer kan da bli milliarder av noder.

use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser};
use yaml_rust2::scanner::Marker;
use yaml_rust2::{Yaml, YamlLoader};

use crate::tr;

/// Største YAML-fil Ekorn leser. Ekorns egne filer er noen få kilobyte.
pub const MAKS_BYTE: usize = 1 << 20;

#[derive(Default)]
struct Alias(bool);

impl MarkedEventReceiver for Alias {
    fn on_event(&mut self, ev: Event, _: Marker) {
        self.0 |= match ev {
            Event::Alias(_) => true,
            Event::Scalar(_, _, anker, _) | Event::SequenceStart(anker, _) | Event::MappingStart(anker, _) => anker != 0,
            _ => false,
        };
    }
}

/// Tolker YAML-tekst. Avviser tekst over [`MAKS_BYTE`] og dokumenter med ankre (`&a`) eller
/// alias (`*a`): Ekorn skriver aldri slike, og et alias kan få tolkeren til å bruke opp minnet.
pub fn last(tekst: &str) -> Result<Vec<Yaml>, String> {
    if tekst.len() > MAKS_BYTE {
        return Err(tr!("fila er større enn {mb} MB, og leses ikke", mb = MAKS_BYTE >> 20));
    }
    let mut alias = Alias::default();
    Parser::new_from_str(tekst).load(&mut alias, true).map_err(|e| e.to_string())?;
    if alias.0 {
        return Err(tr!("fila bruker YAML-ankre eller alias (& og *), som Ekorn ikke godtar"));
    }
    YamlLoader::load_from_str(tekst).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tester {
    use super::*;

    #[test]
    fn vanlig_yaml_leses() {
        let d = last("selskap:\n  navn: \"A & B *AS*\"\n  tekst: '&x *y'\nliste: [1, 2]\n").unwrap();
        assert_eq!(d[0]["selskap"]["navn"].as_str(), Some("A & B *AS*"));
        assert_eq!(d[0]["selskap"]["tekst"].as_str(), Some("&x *y"));
    }

    #[test]
    fn ankre_og_alias_avvises() {
        let bombe = "a: &a [x, x, x, x, x, x, x, x, x]\nb: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a]\nc: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b]\nd: [*c, *c, *c, *c, *c, *c, *c, *c, *c]\n";
        assert!(last(bombe).unwrap_err().contains("alias"));
        assert!(last("a: &a 1\n").is_err());
        assert!(last("a: *a\n").is_err());
    }

    #[test]
    fn for_stor_fil_avvises() {
        let stor = format!("a: \"{}\"\n", "x".repeat(MAKS_BYTE));
        assert!(last(&stor).unwrap_err().contains("MB"));
    }
}
