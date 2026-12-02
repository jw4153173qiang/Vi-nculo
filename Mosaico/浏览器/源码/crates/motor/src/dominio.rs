//! Valores e domínios finitos do motor relacional.

use nucleo::Decimal;
use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Valor {
    Inteiro(i64),
    Decimal(Decimal),
    Texto(String),
    Logico(bool),
    Lista(Vec<Valor>),
    Registro(Vec<(String, Valor)>),
    Nulo,
}

impl Valor {
    pub fn inteiro(v: impl Into<i64>) -> Self {
        Self::Inteiro(v.into())
    }
    pub fn texto(v: impl Into<String>) -> Self {
        Self::Texto(v.into())
    }
    pub fn tipo(&self) -> &'static str {
        match self {
            Self::Inteiro(_) => "Inteiro",
            Self::Decimal(_) => "Decimal",
            Self::Texto(_) => "Texto",
            Self::Logico(_) => "Lógico",
            Self::Lista(_) => "Lista",
            Self::Registro(_) => "Registro",
            Self::Nulo => "Nulo",
        }
    }
}

impl fmt::Display for Valor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inteiro(v) => write!(f, "{v}"),
            Self::Decimal(v) => write!(f, "{v}"),
            Self::Texto(v) => f.write_str(v),
            Self::Logico(true) => f.write_str("verdadeiro"),
            Self::Logico(false) => f.write_str("falso"),
            Self::Lista(vs) => {
                f.write_str("[")?;
                for (i, v) in vs.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("]")
            }
            Self::Registro(campos) => {
                f.write_str("«")?;
                for (i, (k, v)) in campos.iter().enumerate() {
                    if i > 0 {
                        f.write_str("; ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str("»")
            }
            Self::Nulo => f.write_str("nulo"),
        }
    }
}

/// Domínio finito de uma incógnita inteira.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Dominio {
    Intervalo { minimo: i64, maximo: i64 },
    Conjunto(BTreeSet<i64>),
}

impl Dominio {
    pub fn intervalo(minimo: i64, maximo: i64) -> Self {
        if minimo > maximo {
            Self::Conjunto(BTreeSet::new())
        } else {
            Self::Intervalo { minimo, maximo }
        }
    }

    pub fn conjunto(valores: impl IntoIterator<Item = i64>) -> Self {
        Self::Conjunto(valores.into_iter().collect())
    }

    pub fn vazio() -> Self {
        Self::Conjunto(BTreeSet::new())
    }

    pub fn unitario(v: i64) -> Self {
        Self::Intervalo {
            minimo: v,
            maximo: v,
        }
    }

    pub fn esta_vazio(&self) -> bool {
        match self {
            Self::Intervalo { minimo, maximo } => minimo > maximo,
            Self::Conjunto(s) => s.is_empty(),
        }
    }

    pub fn minimo(&self) -> Option<i64> {
        match self {
            Self::Intervalo { minimo, maximo } if minimo <= maximo => Some(*minimo),
            Self::Conjunto(s) => s.iter().next().copied(),
            _ => None,
        }
    }

    pub fn maximo(&self) -> Option<i64> {
        match self {
            Self::Intervalo { minimo, maximo } if minimo <= maximo => Some(*maximo),
            Self::Conjunto(s) => s.iter().next_back().copied(),
            _ => None,
        }
    }

    pub fn tamanho(&self) -> u64 {
        match self {
            Self::Intervalo { minimo, maximo } if minimo <= maximo => {
                (*maximo as i128 - *minimo as i128 + 1) as u64
            }
            Self::Conjunto(s) => s.len() as u64,
            _ => 0,
        }
    }

    pub fn fixo(&self) -> Option<i64> {
        match self {
            Self::Intervalo { minimo, maximo } if minimo == maximo => Some(*minimo),
            Self::Conjunto(s) if s.len() == 1 => s.iter().next().copied(),
            _ => None,
        }
    }

    pub fn contem(&self, v: i64) -> bool {
        match self {
            Self::Intervalo { minimo, maximo } => v >= *minimo && v <= *maximo,
            Self::Conjunto(s) => s.contains(&v),
        }
    }

    /// Interseção com um intervalo fechado. Devolve `true` se mudou.
    pub fn restringir_intervalo(&mut self, minimo: i64, maximo: i64) -> bool {
        if minimo > maximo {
            return self.restringir_conjunto(&BTreeSet::new());
        }
        match self {
            Self::Intervalo {
                minimo: lo,
                maximo: hi,
            } => {
                let novo_lo = (*lo).max(minimo);
                let novo_hi = (*hi).min(maximo);
                if novo_lo == *lo && novo_hi == *hi {
                    false
                } else {
                    *lo = novo_lo;
                    *hi = novo_hi;
                    true
                }
            }
            Self::Conjunto(s) => {
                let antes = s.len();
                s.retain(|v| *v >= minimo && *v <= maximo);
                s.len() != antes
            }
        }
    }

    /// Remove um valor. Devolve `true` se mudou.
    pub fn remover(&mut self, valor: i64) -> bool {
        match self {
            Self::Intervalo { minimo, maximo } => {
                if valor < *minimo || valor > *maximo {
                    return false;
                }
                if *minimo == *maximo {
                    *minimo = 1;
                    *maximo = 0;
                    return true;
                }
                if valor == *minimo {
                    *minimo += 1;
                    return true;
                }
                if valor == *maximo {
                    *maximo -= 1;
                    return true;
                }
                let mut conjunto: BTreeSet<i64> = (*minimo..=*maximo).collect();
                conjunto.remove(&valor);
                *self = Self::Conjunto(conjunto);
                true
            }
            Self::Conjunto(s) => s.remove(&valor),
        }
    }

    pub fn restringir_conjunto(&mut self, valores: &BTreeSet<i64>) -> bool {
        match self {
            Self::Intervalo { minimo, maximo } => {
                if valores.is_empty() {
                    *minimo = 1;
                    *maximo = 0;
                    return true;
                }
                let lo = *minimo;
                let hi = *maximo;
                if *valores == (lo..=hi).collect() {
                    return false;
                }
                *self = Self::Conjunto(
                    valores
                        .iter()
                        .copied()
                        .filter(|v| *v >= lo && *v <= hi)
                        .collect(),
                );
                true
            }
            Self::Conjunto(s) => {
                let novo: BTreeSet<i64> = s.intersection(valores).copied().collect();
                if novo == *s {
                    false
                } else {
                    *s = novo;
                    true
                }
            }
        }
    }

    pub fn intersecao(&self, outra: &Dominio) -> Dominio {
        let mut copia = self.clone();
        copia.restringir_dominio(outra);
        copia
    }

    pub fn restringir_dominio(&mut self, outra: &Dominio) -> bool {
        match outra {
            Dominio::Intervalo { minimo, maximo } => self.restringir_intervalo(*minimo, *maximo),
            Dominio::Conjunto(s) => self.restringir_conjunto(s),
        }
    }

    pub fn valores(&self) -> Vec<i64> {
        match self {
            Self::Intervalo { minimo, maximo } if minimo <= maximo => (*minimo..=*maximo).collect(),
            Self::Conjunto(s) => s.iter().copied().collect(),
            _ => Vec::new(),
        }
    }

    pub fn como_conjunto(&self) -> BTreeSet<i64> {
        match self {
            Self::Intervalo { minimo, maximo } if minimo <= maximo => (*minimo..=*maximo).collect(),
            Self::Conjunto(s) => s.clone(),
            _ => BTreeSet::new(),
        }
    }
}

impl fmt::Display for Dominio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Intervalo { minimo, maximo } => write!(f, "[{minimo}..{maximo}]"),
            Self::Conjunto(s) => {
                f.write_str("{")?;
                for (i, v) in s.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("}")
            }
        }
    }
}

/// Termo usado na unificação de fatos e relações.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Termo {
    Variavel(String),
    Valor(Valor),
    Estrutura(String, Vec<Termo>),
    Curinga,
}

impl Termo {
    pub fn variavel(nome: impl Into<String>) -> Self {
        Self::Variavel(nome.into())
    }

    pub fn subtituicoes(&self) -> Vec<(String, Termo)> {
        match self {
            Self::Variavel(n) => vec![(n.clone(), Self::Valor(Valor::Nulo))],
            Self::Estrutura(_, args) => args.iter().flat_map(|a| a.subtituicoes()).collect(),
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn intervalo_restringe_e_remove() {
        let mut d = Dominio::intervalo(0, 10);
        assert!(d.restringir_intervalo(2, 8));
        assert_eq!(d.minimo(), Some(2));
        assert!(d.remover(5));
        assert!(!d.contem(5));
        assert_eq!(d.tamanho(), 6);
    }

    #[test]
    fn dominio_vazio_detectado() {
        let mut d = Dominio::unitario(1);
        d.remover(1);
        assert!(d.esta_vazio());
        assert_eq!(d.minimo(), None);
    }
}
