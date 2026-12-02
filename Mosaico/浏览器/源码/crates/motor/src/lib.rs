//! Motor relacional e de restrições do Vínculo.
//!
//! O motor é independente do compilador: recebe uma descrição tipada de
//! incógnitas, restrições e objetivos, propaga domínios finitos, faz busca com
//! retrocesso e devolve um relatório verificável. Nenhum resultado é
//! pré-computado. As soluções podem ser conferidas por um verificador
//! independente por enumeração exaustiva (módulo `verificacao`).

pub mod dominio;
pub mod fatos;
pub mod restricao;
pub mod solver;
pub mod valor;
pub mod verificacao;

pub use dominio::{Dominio, Termo};
pub use fatos::{EspacoDeFatos, FatosError, Regra};
pub use restricao::{Operador, Restricao};
pub use solver::{
    EstadoResolucao, Limites, Objetivo, Problema, Relatorio, Sentido, Solucao, Solver,
};
pub use valor::Valor;
