//! Linguagem visual Mosaico.

pub mod ast;
pub mod compilado;
pub mod desenho;
pub mod espaco;
pub mod fonte;
pub mod lexico;
pub mod parser;
pub mod render;

pub use ast::*;
pub use compilado::{codificar, descodificar, RecursoVisual};
pub use desenho::{Pixmap, Rgba};
pub use espaco::{MotorEspacial, No, ResultadoEspacial};
pub use parser::Parser;
pub use render::{renderizar, Renderizacao};
