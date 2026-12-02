//! Estrutura visual do Mosaico.

use nucleo::Trecho;

#[derive(Debug, Clone)]
pub struct ProgramaMosaico {
    pub paineis: Vec<Painel>,
    pub aparencias: Vec<Aparencia>,
}

#[derive(Debug, Clone)]
pub struct Painel {
    pub nome: String,
    pub propriedades: Vec<Propriedade>,
    pub pecas: Vec<Peca>,
    pub vinculos: Vec<Vinculo>,
    pub trecho: Trecho,
}

#[derive(Debug, Clone)]
pub struct Peca {
    pub nome: String,
    pub propriedades: Vec<Propriedade>,
    pub pecas: Vec<Peca>,
    pub trecho: Trecho,
}

#[derive(Debug, Clone)]
pub struct Aparencia {
    pub nome: String,
    pub propriedades: Vec<Propriedade>,
    pub estados: Vec<(String, Vec<Propriedade>)>,
    pub trecho: Trecho,
}

#[derive(Debug, Clone)]
pub struct Propriedade {
    pub nome: String,
    pub valor: ValorVisual,
    pub trecho: Trecho,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValorVisual {
    Texto(String),
    Numero(f64),
    Cor(u8, u8, u8, u8),
    Tupla(Vec<f64>),
    Ident(String),
    Logico(bool),
    Vazio,
}

impl ValorVisual {
    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Self::Texto(s) | Self::Ident(s) => Some(s),
            _ => None,
        }
    }
    pub fn como_numero(&self) -> Option<f64> {
        match self {
            Self::Numero(v) => Some(*v),
            _ => None,
        }
    }
    pub fn como_cor(&self) -> Option<(u8, u8, u8, u8)> {
        match self {
            Self::Cor(r, g, b, a) => Some((*r, *g, *b, *a)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prioridade {
    Obrigatorio,
    Preferivel,
    Flexivel,
}

impl Prioridade {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Obrigatorio => "obrigatório",
            Self::Preferivel => "preferível",
            Self::Flexivel => "flexível",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Vinculo {
    pub prioridade: Prioridade,
    pub esquerda: Lado,
    pub operador: OperadorEspacial,
    pub direita: ExpressaoLinear,
    pub trecho: Trecho,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperadorEspacial {
    Igual,
    MaiorIgual,
    MenorIgual,
}

#[derive(Debug, Clone)]
pub struct Lado {
    pub peca: String,
    pub ancora: String,
}

#[derive(Debug, Clone, Default)]
pub struct ExpressaoLinear {
    pub termos: Vec<(Lado, f64)>,
    pub constante: f64,
}
