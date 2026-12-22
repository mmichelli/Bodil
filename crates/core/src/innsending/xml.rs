//! Et lite XML-tre som skrives ut slik Pythons ElementTree gjør (`tostring`): uten
//! XML-deklarasjon og mellomrom, og et tomt element som `<tag />`. Da blir dokumentene
//! like dem Wenche bygger, byte for byte.

pub(crate) struct El {
    tag: String,
    xmlns: Option<String>,
    tekst: Option<String>,
    barn: Vec<El>,
}

impl El {
    pub(crate) fn rot(tag: &str, xmlns: &str) -> El {
        El { tag: tag.to_string(), xmlns: Some(xmlns.to_string()), tekst: None, barn: Vec::new() }
    }

    /// Legger til et tomt barn og gir det tilbake.
    pub(crate) fn barn(&mut self, tag: &str) -> &mut El {
        self.barn.push(El { tag: tag.to_string(), xmlns: None, tekst: None, barn: Vec::new() });
        self.barn.last_mut().expect("nettopp lagt til")
    }

    /// Legger til et barn med tekst.
    pub(crate) fn tekst(&mut self, tag: &str, tekst: impl Into<String>) {
        self.barn(tag).tekst = Some(tekst.into());
    }

    pub(crate) fn skriv(&self) -> String {
        let mut ut = String::new();
        self.skriv_til(&mut ut);
        ut
    }

    fn skriv_til(&self, ut: &mut String) {
        ut.push('<');
        ut.push_str(&self.tag);
        if let Some(ns) = &self.xmlns {
            ut.push_str(" xmlns=\"");
            ut.push_str(&ns.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;"));
            ut.push('"');
        }
        if self.tekst.is_none() && self.barn.is_empty() {
            ut.push_str(" />");
            return;
        }
        ut.push('>');
        if let Some(t) = &self.tekst {
            ut.push_str(&tekst(t));
        }
        for b in &self.barn {
            b.skriv_til(ut);
        }
        ut.push_str("</");
        ut.push_str(&self.tag);
        ut.push('>');
    }
}

/// Tekst klar for XML: &, < og > escapes, og tegn XML 1.0 ikke tillater tas bort: alt
/// under 0x20 unntatt tab, linjeskift og vognretur, og U+FFFE og U+FFFF. Teksten kan komme fra banken.
pub(crate) fn tekst(verdi: &str) -> String {
    verdi.chars().filter(|c| (*c >= ' ' && !matches!(c, '\u{FFFE}' | '\u{FFFF}')) || matches!(c, '\t' | '\n' | '\r')).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tester {
    use super::El;

    #[test]
    fn skriver_som_elementtree() {
        let mut rot = El::rot("a", "urn:x");
        rot.barn("tom");
        assert_eq!(super::tekst("a\u{FFFE}\u{1}b\u{FFFF}\tc\u{FFFD}"), "ab\tc\u{FFFD}");
        rot.tekst("t", "1 < 2 & \"3\"");
        rot.barn("ytre").tekst("indre", "x");
        assert_eq!(rot.skriv(), "<a xmlns=\"urn:x\"><tom /><t>1 &lt; 2 &amp; \"3\"</t><ytre><indre>x</indre></ytre></a>");
    }
}
