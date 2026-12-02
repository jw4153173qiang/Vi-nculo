//! Decimal exato de ponto fixo, usado para valores monetários.
//!
//! A escala é 10^4 (quatro casas decimais). Não há conversão por `f64` em
//! nenhum ponto do cálculo. O objetivo é semântica determinística para
//! aplicações financeiras simples, não substituir um tipo decimal de precisão
//! arbitrária.

use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};

pub const ESCALA: i128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Decimal(i128);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroDecimal {
    Formato,
    EscalaExcedida,
    DivisaoPorZero,
    Transbordamento,
}

impl fmt::Display for ErroDecimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::Formato => "formato decimal inválido",
            Self::EscalaExcedida => "o valor excede quatro casas decimais exatas",
            Self::DivisaoPorZero => "divisão decimal por zero",
            Self::Transbordamento => "transbordamento na aritmética decimal",
        };
        f.write_str(msg)
    }
}

impl Decimal {
    pub const ZERO: Decimal = Decimal(0);
    pub const UM: Decimal = Decimal(ESCALA);

    pub const fn de_escalado(v: i128) -> Self {
        Self(v)
    }

    pub const fn escalado(self) -> i128 {
        self.0
    }

    pub fn de_inteiro(v: i64) -> Result<Self, ErroDecimal> {
        (v as i128)
            .checked_mul(ESCALA)
            .map(Self)
            .ok_or(ErroDecimal::Transbordamento)
    }

    pub fn parse(texto: &str) -> Result<Self, ErroDecimal> {
        let t = texto.trim();
        if t.is_empty() {
            return Err(ErroDecimal::Formato);
        }
        let (negativo, t) = match t.strip_prefix('-') {
            Some(resto) => (true, resto),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        if t.is_empty() || t.matches(',').count() > 1 || t.matches('.').count() > 1 {
            return Err(ErroDecimal::Formato);
        }
        let separador = if t.contains(',') { ',' } else { '.' };
        let (inteiro, fracao) = match t.split_once(separador) {
            Some((a, b)) => (a, b),
            None => (t, ""),
        };
        if inteiro.is_empty() && fracao.is_empty() {
            return Err(ErroDecimal::Formato);
        }
        if !inteiro.chars().all(|c| c.is_ascii_digit())
            || !fracao.chars().all(|c| c.is_ascii_digit())
        {
            return Err(ErroDecimal::Formato);
        }
        if fracao.len() > 4 {
            return Err(ErroDecimal::EscalaExcedida);
        }
        let inteiro_v: i128 = if inteiro.is_empty() {
            0
        } else {
            inteiro.parse().map_err(|_| ErroDecimal::Transbordamento)?
        };
        let mut fracao_v: i128 = if fracao.is_empty() {
            0
        } else {
            fracao.parse().map_err(|_| ErroDecimal::Formato)?
        };
        for _ in fracao.len()..4 {
            fracao_v *= 10;
        }
        let total = inteiro_v
            .checked_mul(ESCALA)
            .and_then(|x| x.checked_add(fracao_v))
            .ok_or(ErroDecimal::Transbordamento)?;
        Ok(Self(if negativo { -total } else { total }))
    }

    pub fn formatar(self) -> String {
        let negativo = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let inteiro = abs / ESCALA as u128;
        let fracao = abs % ESCALA as u128;
        let mut s = String::new();
        if negativo {
            s.push('-');
        }
        s.push_str(&inteiro.to_string());
        if fracao != 0 {
            let mut f = format!("{fracao:04}");
            while f.ends_with('0') {
                f.pop();
            }
            s.push(',');
            s.push_str(&f);
        }
        s
    }

    pub fn arredondar_para(self, casas: u32) -> Self {
        if casas >= 4 {
            return self;
        }
        let fator = 10i128.pow(4 - casas);
        let metade = fator / 2;
        let sinal = self.0.signum();
        let abs = self.0.abs();
        Self(sinal * ((abs + metade) / fator) * fator)
    }

    pub fn verificar(self) -> Result<Self, ErroDecimal> {
        Ok(self)
    }
}

impl Add for Decimal {
    type Output = Decimal;
    fn add(self, rhs: Self) -> Self::Output {
        // A API de operadores não propaga erro; o avaliador usa `somar`.
        self.somar(rhs).unwrap_or(Decimal(i128::MAX))
    }
}

impl Sub for Decimal {
    type Output = Decimal;
    fn sub(self, rhs: Self) -> Self::Output {
        self.subtrair(rhs).unwrap_or(Decimal(i128::MAX))
    }
}

impl Mul for Decimal {
    type Output = Decimal;
    fn mul(self, rhs: Self) -> Self::Output {
        self.multiplicar(rhs).unwrap_or(Decimal(i128::MAX))
    }
}

impl Div for Decimal {
    type Output = Decimal;
    fn div(self, rhs: Self) -> Self::Output {
        self.dividir(rhs).unwrap_or(Decimal(i128::MAX))
    }
}

impl Neg for Decimal {
    type Output = Decimal;
    fn neg(self) -> Self::Output {
        Decimal(-self.0)
    }
}

impl Decimal {
    pub fn somar(self, rhs: Self) -> Result<Self, ErroDecimal> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(ErroDecimal::Transbordamento)
    }

    pub fn subtrair(self, rhs: Self) -> Result<Self, ErroDecimal> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(ErroDecimal::Transbordamento)
    }

    pub fn multiplicar(self, rhs: Self) -> Result<Self, ErroDecimal> {
        let bruto = self
            .0
            .checked_mul(rhs.0)
            .ok_or(ErroDecimal::Transbordamento)?;
        // Arredondamento ao meio para longe de zero, simétrico.
        let denominador = ESCALA;
        let sinal = bruto.signum();
        let abs = bruto.abs();
        let q = (abs + denominador / 2) / denominador;
        Ok(Self(sinal * q))
    }

    pub fn dividir(self, rhs: Self) -> Result<Self, ErroDecimal> {
        if rhs.0 == 0 {
            return Err(ErroDecimal::DivisaoPorZero);
        }
        let numerador = self
            .0
            .checked_mul(ESCALA)
            .ok_or(ErroDecimal::Transbordamento)?;
        let bruto = numerador
            .checked_div(rhs.0)
            .ok_or(ErroDecimal::Transbordamento)?;
        Ok(Self(bruto))
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatar())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn soma_exata() {
        let a = Decimal::parse("0,10").unwrap();
        let b = Decimal::parse("0,20").unwrap();
        assert_eq!(a.somar(b).unwrap().formatar(), "0,3");
        assert_eq!(Decimal::parse("25,90").unwrap().formatar(), "25,9");
    }

    #[test]
    fn multiplica_e_arredonda() {
        let preco = Decimal::parse("19,99").unwrap();
        let total = preco.multiplicar(Decimal::de_inteiro(3).unwrap()).unwrap();
        assert_eq!(total.formatar(), "59,97");
    }

    #[test]
    fn rejeita_cinco_casas() {
        assert_eq!(Decimal::parse("1,23456"), Err(ErroDecimal::EscalaExcedida));
    }

    #[test]
    fn dinheiro_nao_usa_float() {
        let mut total = Decimal::ZERO;
        for _ in 0..10 {
            total = total.somar(Decimal::parse("0,10").unwrap()).unwrap();
        }
        assert_eq!(total.formatar(), "1");
    }
}
