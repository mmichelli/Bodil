//! Det som sendes til myndighetene: årsregnskap til Brønnøysund, og senere
//! skattemelding og aksjonærregisteroppgave til Skatteetaten.
//!
//! Portet fra Wenche (https://github.com/olefredrik/wenche), som er lisensiert
//! under MIT. Lisensen og opphavsretten står i `LISENSER/Wenche-MIT.txt`.
//! Modulene her bygger bare dokumentene. Ingenting sendes herfra.

pub mod aarsregnskap;
pub mod aksjonaerregister;
pub mod config;
pub mod kodelister;
pub mod naering;
pub mod skatt;
pub mod skattemelding;
mod xml;
pub(crate) use xml::tekst as xml_tekst;
