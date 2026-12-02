//! Restrições finitas e seus propagadores.
//!
//! Cada restrição é um objeto de primeira classe com rótulo de origem,
//! variáveis, operador e semântica de propagação. A propagação nunca executa
//! efeitos externos.

use crate::dominio::Dominio;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operador {
    Igual,
    Diferente,
    Menor,
    MenorOuIgual,
    Maior,
    MaiorOuIgual,
}

impl Operador {
    pub fn simbolo(self) -> &'static str {
        match self {
            Self::Igual => "≡",
            Self::Diferente => "≠",
            Self::Menor => "<",
            Self::MenorOuIgual => "≤",
            Self::Maior => ">",
            Self::MaiorOuIgual => "≥",
        }
    }

    pub fn avaliar(self, a: i128, b: i128) -> bool {
        match self {
            Self::Igual => a == b,
            Self::Diferente => a != b,
            Self::Menor => a < b,
            Self::MenorOuIgual => a <= b,
            Self::Maior => a > b,
            Self::MaiorOuIgual => a >= b,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FalhaDePropagacao {
    pub motivo: String,
    pub variaveis: Vec<usize>,
}

impl FalhaDePropagacao {
    pub fn nova(motivo: impl Into<String>, variaveis: Vec<usize>) -> Self {
        Self {
            motivo: motivo.into(),
            variaveis,
        }
    }
}

pub type ResultadoPropagacao = Result<Vec<usize>, FalhaDePropagacao>;

#[derive(Debug, Clone)]
pub enum Restricao {
    Linear {
        termos: Vec<(usize, i64)>,
        operador: Operador,
        lado_direito: i64,
        rotulo: String,
    },
    Intervalo {
        variavel: usize,
        minimo: i64,
        maximo: i64,
        rotulo: String,
    },
    Membro {
        variavel: usize,
        valores: BTreeSet<i64>,
        rotulo: String,
    },
    TodosDiferentes {
        variaveis: Vec<usize>,
        rotulo: String,
    },
    Contagem {
        variaveis: Vec<usize>,
        valor: i64,
        operador: Operador,
        quantidade: i64,
        rotulo: String,
    },
    NaoSobreposicao {
        inicio_a: usize,
        duracao_a: i64,
        inicio_b: usize,
        duracao_b: i64,
        rotulo: String,
    },
}

impl Restricao {
    pub fn linear(
        termos: impl IntoIterator<Item = (usize, i64)>,
        operador: Operador,
        lado_direito: i64,
        rotulo: impl Into<String>,
    ) -> Self {
        Self::Linear {
            termos: termos.into_iter().collect(),
            operador,
            lado_direito,
            rotulo: rotulo.into(),
        }
    }

    pub fn intervalo(variavel: usize, minimo: i64, maximo: i64, rotulo: impl Into<String>) -> Self {
        Self::Intervalo {
            variavel,
            minimo,
            maximo,
            rotulo: rotulo.into(),
        }
    }

    pub fn membro(
        variavel: usize,
        valores: impl IntoIterator<Item = i64>,
        rotulo: impl Into<String>,
    ) -> Self {
        Self::Membro {
            variavel,
            valores: valores.into_iter().collect(),
            rotulo: rotulo.into(),
        }
    }

    pub fn todos_diferentes(
        variaveis: impl IntoIterator<Item = usize>,
        rotulo: impl Into<String>,
    ) -> Self {
        Self::TodosDiferentes {
            variaveis: variaveis.into_iter().collect(),
            rotulo: rotulo.into(),
        }
    }

    pub fn contagem(
        variaveis: impl IntoIterator<Item = usize>,
        valor: i64,
        operador: Operador,
        quantidade: i64,
        rotulo: impl Into<String>,
    ) -> Self {
        Self::Contagem {
            variaveis: variaveis.into_iter().collect(),
            valor,
            operador,
            quantidade,
            rotulo: rotulo.into(),
        }
    }

    pub fn nao_sobreposicao(
        inicio_a: usize,
        duracao_a: i64,
        inicio_b: usize,
        duracao_b: i64,
        rotulo: impl Into<String>,
    ) -> Self {
        Self::NaoSobreposicao {
            inicio_a,
            duracao_a,
            inicio_b,
            duracao_b,
            rotulo: rotulo.into(),
        }
    }

    pub fn rotulo(&self) -> &str {
        match self {
            Self::Linear { rotulo, .. }
            | Self::Intervalo { rotulo, .. }
            | Self::Membro { rotulo, .. }
            | Self::TodosDiferentes { rotulo, .. }
            | Self::Contagem { rotulo, .. }
            | Self::NaoSobreposicao { rotulo, .. } => rotulo,
        }
    }

    pub fn variaveis(&self) -> Vec<usize> {
        match self {
            Self::Linear { termos, .. } => termos.iter().map(|(v, _)| *v).collect(),
            Self::Intervalo { variavel, .. } | Self::Membro { variavel, .. } => vec![*variavel],
            Self::TodosDiferentes { variaveis, .. } | Self::Contagem { variaveis, .. } => {
                variaveis.clone()
            }
            Self::NaoSobreposicao {
                inicio_a, inicio_b, ..
            } => vec![*inicio_a, *inicio_b],
        }
    }

    pub fn propagar(&self, dominios: &mut [Dominio]) -> ResultadoPropagacao {
        match self {
            Self::Linear {
                termos,
                operador,
                lado_direito,
                rotulo,
            } => propagar_linear(termos, *operador, *lado_direito, rotulo, dominios),
            Self::Intervalo {
                variavel,
                minimo,
                maximo,
                rotulo,
            } => {
                let d = dominios.get_mut(*variavel).ok_or_else(|| {
                    FalhaDePropagacao::nova(
                        "restrição referencia incógnita inexistente",
                        vec![*variavel],
                    )
                })?;
                let mudou = d.restringir_intervalo(*minimo, *maximo);
                if d.esta_vazio() {
                    return Err(FalhaDePropagacao::nova(
                        format!("intervalo vazio ao aplicar «{rotulo}»"),
                        vec![*variavel],
                    ));
                }
                Ok(if mudou { vec![*variavel] } else { vec![] })
            }
            Self::Membro {
                variavel,
                valores,
                rotulo,
            } => {
                let d = dominios.get_mut(*variavel).ok_or_else(|| {
                    FalhaDePropagacao::nova(
                        "restrição referencia incógnita inexistente",
                        vec![*variavel],
                    )
                })?;
                let mudou = d.restringir_conjunto(valores);
                if d.esta_vazio() {
                    return Err(FalhaDePropagacao::nova(
                        format!("nenhum valor permitido por «{rotulo}»"),
                        vec![*variavel],
                    ));
                }
                Ok(if mudou { vec![*variavel] } else { vec![] })
            }
            Self::TodosDiferentes { variaveis, rotulo } => {
                propagar_todos_diferentes(variaveis, rotulo, dominios)
            }
            Self::Contagem {
                variaveis,
                valor,
                operador,
                quantidade,
                rotulo,
            } => propagar_contagem(variaveis, *valor, *operador, *quantidade, rotulo, dominios),
            Self::NaoSobreposicao {
                inicio_a,
                duracao_a,
                inicio_b,
                duracao_b,
                rotulo,
            } => propagar_nao_sobreposicao(
                *inicio_a, *duracao_a, *inicio_b, *duracao_b, rotulo, dominios,
            ),
        }
    }

    /// Avalia a restrição quando todas as variáveis estão fixas.
    pub fn satisfeita(&self, valores: &[i64]) -> bool {
        match self {
            Self::Linear {
                termos,
                operador,
                lado_direito,
                ..
            } => {
                let soma: i128 = termos
                    .iter()
                    .map(|(v, c)| *valores.get(*v).unwrap_or(&0) as i128 * *c as i128)
                    .sum();
                operador.avaliar(soma, *lado_direito as i128)
            }
            Self::Intervalo {
                variavel,
                minimo,
                maximo,
                ..
            } => valores
                .get(*variavel)
                .map(|v| *v >= *minimo && *v <= *maximo)
                .unwrap_or(false),
            Self::Membro {
                variavel,
                valores: permitidos,
                ..
            } => valores
                .get(*variavel)
                .map(|v| permitidos.contains(v))
                .unwrap_or(false),
            Self::TodosDiferentes { variaveis, .. } => {
                let mut vistos = BTreeSet::new();
                variaveis
                    .iter()
                    .filter_map(|v| valores.get(*v).copied())
                    .all(|v| vistos.insert(v))
            }
            Self::Contagem {
                variaveis,
                valor,
                operador,
                quantidade,
                ..
            } => {
                let n = variaveis
                    .iter()
                    .filter(|v| valores.get(**v).copied() == Some(*valor))
                    .count() as i128;
                operador.avaliar(n, *quantidade as i128)
            }
            Self::NaoSobreposicao {
                inicio_a,
                duracao_a,
                inicio_b,
                duracao_b,
                ..
            } => {
                let a = valores.get(*inicio_a).copied().unwrap_or(0);
                let b = valores.get(*inicio_b).copied().unwrap_or(0);
                a.saturating_add(*duracao_a) <= b || b.saturating_add(*duracao_b) <= a
            }
        }
    }
}

fn valor_em_intervalo(d: &Dominio) -> Option<(i128, i128)> {
    Some((d.minimo()? as i128, d.maximo()? as i128))
}

fn propagar_linear(
    termos: &[(usize, i64)],
    operador: Operador,
    lado_direito: i64,
    rotulo: &str,
    dominios: &mut [Dominio],
) -> ResultadoPropagacao {
    if termos.is_empty() {
        return if operador.avaliar(0, lado_direito as i128) {
            Ok(vec![])
        } else {
            Err(FalhaDePropagacao::nova(
                format!("a restrição «{rotulo}» é falsa sem incógnitas"),
                vec![],
            ))
        };
    }
    let mut limites = Vec::with_capacity(termos.len());
    let mut soma_min: i128 = 0;
    let mut soma_max: i128 = 0;
    for (var, coef) in termos {
        let d = dominios.get(*var).ok_or_else(|| {
            FalhaDePropagacao::nova("restrição referencia incógnita inexistente", vec![*var])
        })?;
        let (lo, hi) = valor_em_intervalo(d).ok_or_else(|| {
            FalhaDePropagacao::nova(format!("domínio vazio na restrição «{rotulo}»"), vec![*var])
        })?;
        let (t_lo, t_hi) = if *coef >= 0 {
            (lo * *coef as i128, hi * *coef as i128)
        } else {
            (hi * *coef as i128, lo * *coef as i128)
        };
        soma_min += t_lo;
        soma_max += t_hi;
        limites.push((*var, *coef, t_lo, t_hi));
    }

    let alvo = lado_direito as i128;
    let compativel = match operador {
        Operador::Igual => soma_min <= alvo && alvo <= soma_max,
        Operador::Diferente => !(soma_min == alvo && soma_max == alvo),
        Operador::Menor => soma_min < alvo,
        Operador::MenorOuIgual => soma_min <= alvo,
        Operador::Maior => soma_max > alvo,
        Operador::MaiorOuIgual => soma_max >= alvo,
    };
    if !compativel {
        return Err(FalhaDePropagacao::nova(
            format!(
                "«{rotulo}» é incompatível com os domínios atuais (soma entre {soma_min} e {soma_max}, esperado {} {alvo})",
                operador.simbolo()
            ),
            termos.iter().map(|(v, _)| *v).collect(),
        ));
    }

    if operador == Operador::Diferente {
        if soma_min == soma_max {
            return Err(FalhaDePropagacao::nova(
                format!("«{rotulo}» exige valores diferentes, mas a soma está fixa em {soma_min}"),
                termos.iter().map(|(v, _)| *v).collect(),
            ));
        }
        // Só propaga quando todos os outros termos estão fixos.
        if let Some((var, coef, _, _)) = limites.iter().find(|(_, _, lo, hi)| lo != hi).copied() {
            let mut outros_fixos = true;
            let mut soma_outros = 0i128;
            for (v, _, lo, hi) in &limites {
                if *v == var {
                    continue;
                }
                if lo != hi {
                    outros_fixos = false;
                    break;
                }
                soma_outros += *lo;
            }
            if outros_fixos && coef != 0 {
                let proibido = alvo - soma_outros;
                if proibido % coef as i128 == 0 {
                    let p = (proibido / coef as i128) as i64;
                    let d = &mut dominios[var];
                    if d.contem(p) {
                        d.remover(p);
                        if d.esta_vazio() {
                            return Err(FalhaDePropagacao::nova(
                                format!("«{rotulo}» removeu o último valor de uma incógnita"),
                                vec![var],
                            ));
                        }
                        return Ok(vec![var]);
                    }
                }
            }
        }
        return Ok(vec![]);
    }

    let mut mudou = Vec::new();
    for (var, coef, t_lo, t_hi) in &limites {
        if *coef == 0 {
            continue;
        }
        let outros_min = soma_min - *t_lo;
        let outros_max = soma_max - *t_hi;
        // Bounds de coef*x.
        let (mut inf, mut sup): (Option<i128>, Option<i128>) = (None, None);
        match operador {
            Operador::Igual => {
                inf = Some(alvo - outros_max);
                sup = Some(alvo - outros_min);
            }
            Operador::MenorOuIgual | Operador::Menor => {
                let ajuste = if operador == Operador::Menor { 1 } else { 0 };
                sup = Some(alvo - outros_min - ajuste);
            }
            Operador::MaiorOuIgual | Operador::Maior => {
                let ajuste = if operador == Operador::Maior { 1 } else { 0 };
                inf = Some(alvo - outros_max + ajuste);
            }
            Operador::Diferente => {}
        }
        let c = *coef as i128;
        let mut novo_lo = i64::MIN;
        let mut novo_hi = i64::MAX;
        if let Some(b) = inf {
            if c > 0 {
                novo_lo = div_ceil(b, c) as i64;
            } else {
                novo_hi = div_floor(b, c) as i64;
            }
        }
        if let Some(b) = sup {
            if c > 0 {
                novo_hi = div_floor(b, c) as i64;
            } else {
                novo_lo = div_ceil(b, c) as i64;
            }
        }
        let d = &mut dominios[*var];
        if d.restringir_intervalo(novo_lo, novo_hi) {
            if d.esta_vazio() {
                return Err(FalhaDePropagacao::nova(
                    format!("«{rotulo}» esvaziou o domínio de uma incógnita"),
                    vec![*var],
                ));
            }
            mudou.push(*var);
        }
    }
    Ok(mudou)
}

fn div_floor(a: i128, b: i128) -> i128 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

fn div_ceil(a: i128, b: i128) -> i128 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) == (b < 0)) {
        q + 1
    } else {
        q
    }
}

fn propagar_todos_diferentes(
    variaveis: &[usize],
    rotulo: &str,
    dominios: &mut [Dominio],
) -> ResultadoPropagacao {
    let mut fixos = BTreeSet::new();
    for v in variaveis {
        let d = dominios.get(*v).ok_or_else(|| {
            FalhaDePropagacao::nova("restrição referencia incógnita inexistente", vec![*v])
        })?;
        if let Some(x) = d.fixo() {
            if !fixos.insert(x) {
                return Err(FalhaDePropagacao::nova(
                    format!("«{rotulo}»: duas incógnitas receberam o mesmo valor {x}"),
                    variaveis.to_vec(),
                ));
            }
        }
    }
    let mut uniao = BTreeSet::new();
    for v in variaveis {
        if let Some(d) = dominios.get(*v) {
            uniao.extend(d.como_conjunto());
        }
    }
    if uniao.len() < variaveis.len() {
        return Err(FalhaDePropagacao::nova(
            format!(
                "«{rotulo}»: {} incógnitas não podem ser todas diferentes com apenas {} valores disponíveis",
                variaveis.len(),
                uniao.len()
            ),
            variaveis.to_vec(),
        ));
    }
    let mut mudou = Vec::new();
    for v in variaveis {
        let d = &mut dominios[*v];
        if d.fixo().is_some() {
            continue;
        }
        let mut removeu = false;
        for x in &fixos {
            removeu |= d.remover(*x);
        }
        if d.esta_vazio() {
            return Err(FalhaDePropagacao::nova(
                format!("«{rotulo}» esvaziou um domínio"),
                vec![*v],
            ));
        }
        if removeu {
            mudou.push(*v);
        }
    }
    Ok(mudou)
}

fn propagar_contagem(
    variaveis: &[usize],
    valor: i64,
    operador: Operador,
    quantidade: i64,
    rotulo: &str,
    dominios: &mut [Dominio],
) -> ResultadoPropagacao {
    let mut fixos = 0i128;
    let mut possiveis = 0i128;
    let mut variaveis_possiveis = Vec::new();
    for v in variaveis {
        let d = dominios.get(*v).ok_or_else(|| {
            FalhaDePropagacao::nova("restrição referencia incógnita inexistente", vec![*v])
        })?;
        if d.fixo() == Some(valor) {
            fixos += 1;
        } else if d.contem(valor) {
            possiveis += 1;
            variaveis_possiveis.push(*v);
        }
    }
    let minimo = fixos;
    let maximo = fixos + possiveis;
    let alvo = quantidade as i128;
    let viavel = match operador {
        Operador::Igual => alvo >= minimo && alvo <= maximo,
        Operador::Diferente => !(minimo == alvo && maximo == alvo),
        Operador::Menor => minimo < alvo,
        Operador::MenorOuIgual => minimo <= alvo,
        Operador::Maior => maximo > alvo,
        Operador::MaiorOuIgual => maximo >= alvo,
    };
    if !viavel {
        return Err(FalhaDePropagacao::nova(
            format!(
                "«{rotulo}»: contagem possível entre {minimo} e {maximo}, exigido {} {alvo}",
                operador.simbolo()
            ),
            variaveis.to_vec(),
        ));
    }
    let mut mudou = Vec::new();
    if operador == Operador::Igual {
        if fixos == alvo {
            for v in &variaveis_possiveis {
                let d = &mut dominios[*v];
                if d.remover(valor) {
                    if d.esta_vazio() {
                        return Err(FalhaDePropagacao::nova(
                            format!("«{rotulo}» esvaziou um domínio"),
                            vec![*v],
                        ));
                    }
                    mudou.push(*v);
                }
            }
        } else if maximo == alvo {
            for v in &variaveis_possiveis {
                let d = &mut dominios[*v];
                if d.restringir_intervalo(valor, valor) {
                    mudou.push(*v);
                }
            }
        }
    }
    Ok(mudou)
}

fn propagar_nao_sobreposicao(
    inicio_a: usize,
    duracao_a: i64,
    inicio_b: usize,
    duracao_b: i64,
    rotulo: &str,
    dominios: &mut [Dominio],
) -> ResultadoPropagacao {
    let (a_min, a_max) = {
        let d = &dominios[inicio_a];
        (d.minimo(), d.maximo())
    };
    let (b_min, b_max) = {
        let d = &dominios[inicio_b];
        (d.minimo(), d.maximo())
    };
    let (Some(a_min), Some(a_max), Some(b_min), Some(b_max)) = (a_min, a_max, b_min, b_max) else {
        return Err(FalhaDePropagacao::nova(
            format!("«{rotulo}» encontrou domínio vazio"),
            vec![inicio_a, inicio_b],
        ));
    };
    // A antes de B é possível se existe a <= b - duracao_a.
    let a_antes_b = a_min.saturating_add(duracao_a) <= b_max;
    // B antes de A é possível se existe b <= a - duracao_b.
    let b_antes_a = b_min.saturating_add(duracao_b) <= a_max;
    if !a_antes_b && !b_antes_a {
        return Err(FalhaDePropagacao::nova(
            format!("«{rotulo}»: os dois intervalos não cabem sem sobreposição"),
            vec![inicio_a, inicio_b],
        ));
    }
    let mut mudou = Vec::new();
    if !a_antes_b {
        // Força B antes de A: b + duracao_b <= a.
        let d_a = &mut dominios[inicio_a];
        if d_a.restringir_intervalo(b_min.saturating_add(duracao_b), i64::MAX) {
            mudou.push(inicio_a);
        }
        let d_b = &mut dominios[inicio_b];
        if d_b.restringir_intervalo(i64::MIN, a_max.saturating_sub(duracao_b)) {
            mudou.push(inicio_b);
        }
    } else if !b_antes_a {
        // Força A antes de B: a + duracao_a <= b.
        let d_b = &mut dominios[inicio_b];
        if d_b.restringir_intervalo(a_min.saturating_add(duracao_a), i64::MAX) {
            mudou.push(inicio_b);
        }
        let d_a = &mut dominios[inicio_a];
        if d_a.restringir_intervalo(i64::MIN, b_max.saturating_sub(duracao_a)) {
            mudou.push(inicio_a);
        }
    }
    for v in &mudou {
        if dominios[*v].esta_vazio() {
            return Err(FalhaDePropagacao::nova(
                format!("«{rotulo}» esvaziou um domínio"),
                vec![*v],
            ));
        }
    }
    Ok(mudou)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn linear_propaga_dobro_nos_dois_sentidos() {
        let mut d = vec![Dominio::intervalo(0, 20), Dominio::intervalo(0, 100)];
        let r = Restricao::linear([(0, 2), (1, -1)], Operador::Igual, 0, "dobro");
        r.propagar(&mut d).unwrap();
        assert_eq!(d[0].minimo(), Some(0));
        assert_eq!(d[1].maximo(), Some(40));
        d[0] = Dominio::unitario(10);
        r.propagar(&mut d).unwrap();
        assert_eq!(d[1].fixo(), Some(20));
    }

    #[test]
    fn todos_diferentes_remove_valores() {
        let mut d = vec![
            Dominio::unitario(1),
            Dominio::intervalo(1, 3),
            Dominio::intervalo(1, 3),
        ];
        Restricao::todos_diferentes([0, 1, 2], "distintos")
            .propagar(&mut d)
            .unwrap();
        assert_eq!(d[1].valores(), vec![2, 3]);
    }

    #[test]
    fn nao_sobreposicao_forca_ordem() {
        // B não pode vir antes de A (10 + 3 > 12), então A deve vir antes.
        let mut d = vec![Dominio::intervalo(0, 12), Dominio::intervalo(10, 12)];
        Restricao::nao_sobreposicao(0, 8, 1, 3, "sem sobrepor")
            .propagar(&mut d)
            .unwrap();
        assert_eq!(d[0].maximo(), Some(4));
    }
}
