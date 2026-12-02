//! Núcleo compartilhado do ecossistema Vínculo/Mosaico.
//!
//! Este crate contém apenas infraestrutura linguística comum: localização de
//! código-fonte, diagnósticos em português, normalização de identificadores e
//! aritmética decimal exata. Ele não interpreta nem executa nenhuma das duas
//! linguagens.

pub mod decimal;
pub mod diagnostico;
pub mod fonte;
pub mod texto;

pub use decimal::Decimal;
pub use diagnostico::{Diagnostico, Gravidade, Nota};
pub use fonte::{Fonte, Posicao, Trecho};
pub use texto::{identificador_normalizado, normalizar_nfc_portugues};
