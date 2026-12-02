//! Espaço de fatos versionado, unificação e pequeno motor de regras.
//!
//! O espaço de fatos é separado do banco de dados persistente. Uma consulta
//! carrega a versão do espaço; se a versão mudar, o chamador deve invalidar o
//! resultado. Regras usam SLD com limite de profundidade e detecção de
//! repetição de átomos, portanto a terminação não é prometida para qualquer
//! programa recursivo.

use crate::dominio::Termo;
use crate::valor::Valor;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type Substituicao = BTreeMap<String, Termo>;

#[derive(Debug, Clone)]
pub struct Fato {
    pub id: u64,
    pub relacao: String,
    pub argumentos: Vec<Valor>,
    pub versao: u64,
}

#[derive(Debug, Clone)]
pub struct EspacoDeFatos {
    fatos: Vec<Fato>,
    por_relacao: HashMap<String, Vec<usize>>,
    indice: HashMap<(String, usize, Valor), Vec<usize>>,
    versao: u64,
    proximo_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FatosError {
    RelacaoVazia,
    FatoInexistente(u64),
}

impl std::fmt::Display for FatosError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RelacaoVazia => f.write_str("o nome da relação não pode ser vazio"),
            Self::FatoInexistente(id) => write!(f, "fato {id} inexistente"),
        }
    }
}

impl Default for EspacoDeFatos {
    fn default() -> Self {
        Self::novo()
    }
}

impl EspacoDeFatos {
    pub fn novo() -> Self {
        Self {
            fatos: Vec::new(),
            por_relacao: HashMap::new(),
            indice: HashMap::new(),
            versao: 0,
            proximo_id: 1,
        }
    }

    pub fn versao(&self) -> u64 {
        self.versao
    }

    pub fn quantidade(&self) -> usize {
        self.fatos.len()
    }

    pub fn relacoes(&self) -> Vec<String> {
        let mut r: Vec<String> = self.por_relacao.keys().cloned().collect();
        r.sort();
        r
    }

    /// Afirma um fato. Fatos duplicados não criam nova versão.
    pub fn afirmar(
        &mut self,
        relacao: impl Into<String>,
        argumentos: impl IntoIterator<Item = Valor>,
    ) -> Result<Option<u64>, FatosError> {
        let relacao = relacao.into();
        if relacao.trim().is_empty() {
            return Err(FatosError::RelacaoVazia);
        }
        let argumentos: Vec<Valor> = argumentos.into_iter().collect();
        if let Some(existente) = self
            .fatos
            .iter()
            .find(|f| f.relacao == relacao && f.argumentos == argumentos)
        {
            return Ok(Some(existente.id));
        }
        self.versao += 1;
        let id = self.proximo_id;
        self.proximo_id += 1;
        let posicao = self.fatos.len();
        let fato = Fato {
            id,
            relacao: relacao.clone(),
            argumentos: argumentos.clone(),
            versao: self.versao,
        };
        self.fatos.push(fato);
        self.por_relacao
            .entry(relacao.clone())
            .or_default()
            .push(posicao);
        for (i, valor) in argumentos.into_iter().enumerate() {
            self.indice
                .entry((relacao.clone(), i, valor))
                .or_default()
                .push(posicao);
        }
        Ok(Some(id))
    }

    pub fn retirar(&mut self, id: u64) -> Result<(), FatosError> {
        let posicao = self
            .fatos
            .iter()
            .position(|f| f.id == id)
            .ok_or(FatosError::FatoInexistente(id))?;
        let fato = self.fatos.remove(posicao);
        self.reindexar();
        self.versao += 1;
        let _ = fato;
        Ok(())
    }

    pub fn retirar_relacao(&mut self, relacao: &str) -> usize {
        let antes = self.fatos.len();
        self.fatos.retain(|f| f.relacao != relacao);
        let removidos = antes - self.fatos.len();
        if removidos > 0 {
            self.reindexar();
            self.versao += 1;
        }
        removidos
    }

    fn reindexar(&mut self) {
        self.por_relacao.clear();
        self.indice.clear();
        for (pos, fato) in self.fatos.iter().enumerate() {
            self.por_relacao
                .entry(fato.relacao.clone())
                .or_default()
                .push(pos);
            for (i, valor) in fato.argumentos.iter().enumerate() {
                self.indice
                    .entry((fato.relacao.clone(), i, valor.clone()))
                    .or_default()
                    .push(pos);
            }
        }
    }

    /// Consulta simples por relação e padrão, usando índice quando o primeiro
    /// argumento é um valor conhecido.
    pub fn consultar(&self, relacao: &str, padrao: &[Termo]) -> Vec<(Vec<Valor>, u64)> {
        let candidatos: Vec<&Fato> = if let Some(Termo::Valor(v)) = padrao.first() {
            self.indice
                .get(&(relacao.to_string(), 0, v.clone()))
                .map(|posicoes| {
                    posicoes
                        .iter()
                        .filter_map(|p| self.fatos.get(*p))
                        .filter(|f| f.relacao == relacao)
                        .collect()
                })
                .unwrap_or_default()
        } else {
            self.por_relacao
                .get(relacao)
                .map(|posicoes| posicoes.iter().filter_map(|p| self.fatos.get(*p)).collect())
                .unwrap_or_default()
        };
        let mut saida = Vec::new();
        for fato in candidatos {
            if fato.argumentos.len() != padrao.len() {
                continue;
            }
            let mut subs = Substituicao::new();
            if padrao
                .iter()
                .zip(fato.argumentos.iter())
                .all(|(t, v)| unificar(t, &Termo::Valor(v.clone()), &mut subs))
            {
                saida.push((fato.argumentos.clone(), self.versao));
            }
        }
        saida
    }

    /// Todos os fatos de uma relação, com versão.
    pub fn todos(&self, relacao: &str) -> Vec<Fato> {
        self.por_relacao
            .get(relacao)
            .map(|ps| {
                ps.iter()
                    .filter_map(|p| self.fatos.get(*p))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct Atom {
    pub relacao: String,
    pub termos: Vec<Termo>,
}

#[derive(Debug, Clone)]
pub enum Literal {
    Atom(Atom),
    Nao(Atom),
    Comparacao {
        esquerda: Termo,
        operador: crate::restricao::Operador,
        direita: Termo,
    },
}

#[derive(Debug, Clone)]
pub struct Regra {
    pub cabeca: Atom,
    pub corpo: Vec<Literal>,
}

#[derive(Debug, Clone)]
pub struct MotorRelacoes {
    pub espaco: EspacoDeFatos,
    regras: BTreeMap<String, Vec<Regra>>,
    profundidade_maxima: usize,
}

impl Default for MotorRelacoes {
    fn default() -> Self {
        Self::novo()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResultadoConsulta {
    pub valores: Vec<Valor>,
    pub versao: u64,
}

impl MotorRelacoes {
    pub fn novo() -> Self {
        Self {
            espaco: EspacoDeFatos::novo(),
            regras: BTreeMap::new(),
            profundidade_maxima: 64,
        }
    }

    pub fn com_profundidade_maxima(mut self, n: usize) -> Self {
        self.profundidade_maxima = n.max(1);
        self
    }

    pub fn registrar_regra(&mut self, regra: Regra) {
        self.regras
            .entry(regra.cabeca.relacao.clone())
            .or_default()
            .push(regra);
    }

    pub fn versao(&self) -> u64 {
        self.espaco.versao()
    }

    /// Consulta um átomo e devolve substituições distintas para as variáveis
    /// pedidas, com a versão do espaço de fatos.
    pub fn consultar_atom(&self, atomo: &Atom) -> Vec<Substituicao> {
        let mut saida = Vec::new();
        let mut vistos = BTreeSet::new();
        let mut pilha = BTreeSet::new();
        self.resolver_atomo(
            atomo,
            &Substituicao::new(),
            0,
            &mut pilha,
            &mut saida,
            &mut vistos,
        );
        for subs in &mut saida {
            normalizar_substituicao(subs);
        }
        saida
    }

    fn resolver_atomo(
        &self,
        atomo: &Atom,
        atual: &Substituicao,
        profundidade: usize,
        pilha: &mut BTreeSet<String>,
        saida: &mut Vec<Substituicao>,
        vistos: &mut BTreeSet<String>,
    ) {
        if profundidade > self.profundidade_maxima {
            return;
        }
        let chave = format!("{}:{:?}:{}", atomo.relacao, atomo.termos, profundidade);
        if !pilha.insert(chave.clone()) {
            return;
        }
        let mut locais = Vec::new();

        // Fatos.
        if let Some(fatos) = self.espaco.por_relacao.get(&atomo.relacao) {
            for pos in fatos {
                let fato = &self.espaco.fatos[*pos];
                if fato.argumentos.len() != atomo.termos.len() {
                    continue;
                }
                let mut subs = atual.clone();
                let mut ok = true;
                for (t, v) in atomo.termos.iter().zip(fato.argumentos.iter()) {
                    if !unificar(t, &Termo::Valor(v.clone()), &mut subs) {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    locais.push(subs);
                }
            }
        }

        // Regras.
        if let Some(regras) = self.regras.get(&atomo.relacao).cloned() {
            for regra in regras {
                let mut renomeada = regra.clone();
                let sufixo = format!("#{}", profundidade);
                renomear_regra(&mut renomeada, &sufixo);
                let mut subs = atual.clone();
                let mut ok = true;
                if renomeada.cabeca.termos.len() != atomo.termos.len() {
                    continue;
                }
                for (t, h) in atomo.termos.iter().zip(renomeada.cabeca.termos.iter()) {
                    if !unificar(t, h, &mut subs) {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    continue;
                }
                self.resolver_corpo(
                    &renomeada.corpo,
                    0,
                    &subs,
                    profundidade + 1,
                    pilha,
                    &mut locais,
                );
            }
        }

        for subs in locais {
            if profundidade == 0 {
                let chave_sol: String = format!(
                    "{:?}",
                    atomo
                        .termos
                        .iter()
                        .map(|t| resolver_termo(t, &subs))
                        .collect::<Vec<_>>()
                );
                if vistos.insert(chave_sol) {
                    saida.push(subs);
                }
            } else {
                saida.push(subs);
            }
        }
        pilha.remove(&chave);
    }

    fn resolver_corpo(
        &self,
        corpo: &[Literal],
        indice: usize,
        atual: &Substituicao,
        profundidade: usize,
        pilha: &mut BTreeSet<String>,
        saida: &mut Vec<Substituicao>,
    ) {
        if profundidade > self.profundidade_maxima {
            return;
        }
        if indice >= corpo.len() {
            saida.push(atual.clone());
            return;
        }
        match &corpo[indice] {
            Literal::Atom(atom) => {
                let mut locais = Vec::new();
                let mut vistos = BTreeSet::new();
                self.resolver_atomo(
                    atom,
                    atual,
                    profundidade + 1,
                    pilha,
                    &mut locais,
                    &mut vistos,
                );
                for subs in locais {
                    self.resolver_corpo(corpo, indice + 1, &subs, profundidade + 1, pilha, saida);
                }
            }
            Literal::Nao(atom) => {
                let mut locais = Vec::new();
                let mut vistos = BTreeSet::new();
                self.resolver_atomo(
                    atom,
                    atual,
                    profundidade + 1,
                    pilha,
                    &mut locais,
                    &mut vistos,
                );
                if locais.is_empty() {
                    self.resolver_corpo(corpo, indice + 1, atual, profundidade + 1, pilha, saida);
                }
            }
            Literal::Comparacao {
                esquerda,
                operador,
                direita,
            } => {
                let a = resolver_termo(esquerda, atual);
                let b = resolver_termo(direita, atual);
                if let (Some(Termo::Valor(a)), Some(Termo::Valor(b))) = (a, b) {
                    if comparar_valores(&a, *operador, &b) {
                        self.resolver_corpo(
                            corpo,
                            indice + 1,
                            atual,
                            profundidade + 1,
                            pilha,
                            saida,
                        );
                    }
                }
            }
        }
    }
}

fn renomear_regra(regra: &mut Regra, sufixo: &str) {
    for t in &mut regra.cabeca.termos {
        renomear_termo(t, sufixo);
    }
    for lit in &mut regra.corpo {
        match lit {
            Literal::Atom(a) | Literal::Nao(a) => {
                for t in &mut a.termos {
                    renomear_termo(t, sufixo);
                }
            }
            Literal::Comparacao {
                esquerda, direita, ..
            } => {
                renomear_termo(esquerda, sufixo);
                renomear_termo(direita, sufixo);
            }
        }
    }
}

fn renomear_termo(t: &mut Termo, sufixo: &str) {
    match t {
        Termo::Variavel(n) => {
            if !n.contains('#') {
                n.push_str(sufixo);
            }
        }
        Termo::Estrutura(_, args) => {
            for a in args {
                renomear_termo(a, sufixo);
            }
        }
        _ => {}
    }
}

fn comparar_valores(a: &Valor, op: crate::restricao::Operador, b: &Valor) -> bool {
    match (a, b) {
        (Valor::Inteiro(x), Valor::Inteiro(y)) => op.avaliar(*x as i128, *y as i128),
        (Valor::Decimal(x), Valor::Decimal(y)) => op.avaliar(x.escalado(), y.escalado()),
        (Valor::Inteiro(x), Valor::Decimal(y)) => {
            op.avaliar(*x as i128 * nucleo::decimal::ESCALA, y.escalado())
        }
        (Valor::Decimal(x), Valor::Inteiro(y)) => {
            op.avaliar(x.escalado(), *y as i128 * nucleo::decimal::ESCALA)
        }
        (Valor::Texto(x), Valor::Texto(y)) => match op {
            crate::restricao::Operador::Igual => x == y,
            crate::restricao::Operador::Diferente => x != y,
            crate::restricao::Operador::Menor => x < y,
            crate::restricao::Operador::MenorOuIgual => x <= y,
            crate::restricao::Operador::Maior => x > y,
            crate::restricao::Operador::MaiorOuIgual => x >= y,
        },
        (Valor::Logico(x), Valor::Logico(y)) => match op {
            crate::restricao::Operador::Igual => x == y,
            crate::restricao::Operador::Diferente => x != y,
            _ => false,
        },
        _ => false,
    }
}

/// Desreferencia um termo até um valor ou variável não ligada.
pub fn resolver_termo(t: &Termo, subs: &Substituicao) -> Option<Termo> {
    let mut atual = t.clone();
    let mut passos = 0;
    while let Termo::Variavel(n) = &atual {
        if passos > 128 {
            return None;
        }
        passos += 1;
        match subs.get(n) {
            Some(proximo) => atual = proximo.clone(),
            None => return Some(atual),
        }
    }
    Some(atual)
}

fn ocorre(var: &str, t: &Termo, subs: &Substituicao) -> bool {
    match t {
        Termo::Variavel(n) => {
            if n == var {
                true
            } else if let Some(prox) = subs.get(n) {
                ocorre(var, prox, subs)
            } else {
                false
            }
        }
        Termo::Estrutura(_, args) => args.iter().any(|a| ocorre(var, a, subs)),
        _ => false,
    }
}

/// Unificação com ocorrência (occurs check), evitando ciclos ilegais.
pub fn unificar(a: &Termo, b: &Termo, subs: &mut Substituicao) -> bool {
    let a = match resolver_termo(a, subs) {
        Some(t) => t,
        None => return false,
    };
    let b = match resolver_termo(b, subs) {
        Some(t) => t,
        None => return false,
    };
    match (&a, &b) {
        (Termo::Curinga, _) | (_, Termo::Curinga) => true,
        (Termo::Variavel(x), Termo::Variavel(y)) if x == y => true,
        (Termo::Variavel(x), _) => {
            if ocorre(x, &b, subs) {
                return false;
            }
            subs.insert(x.clone(), b);
            true
        }
        (_, Termo::Variavel(y)) => {
            if ocorre(y, &a, subs) {
                return false;
            }
            subs.insert(y.clone(), a);
            true
        }
        (Termo::Valor(x), Termo::Valor(y)) => x == y,
        (Termo::Estrutura(n1, a1), Termo::Estrutura(n2, a2)) => {
            n1 == n2 && a1.len() == a2.len() && a1.iter().zip(a2).all(|(x, y)| unificar(x, y, subs))
        }
        _ => false,
    }
}

fn normalizar_substituicao(subs: &mut Substituicao) {
    let chaves: Vec<String> = subs.keys().cloned().collect();
    for k in chaves {
        if let Some(v) = subs.get(&k).cloned() {
            if let Some(resolvido) = resolver_termo(&v, subs) {
                subs.insert(k, resolvido);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn consulta_fatos_e_deduplica() {
        let mut m = MotorRelacoes::novo();
        m.espaco
            .afirmar("fornece", [Valor::texto("A"), Valor::texto("P1")])
            .unwrap();
        m.espaco
            .afirmar("fornece", [Valor::texto("B"), Valor::texto("P1")])
            .unwrap();
        let atomo = Atom {
            relacao: "fornece".into(),
            termos: vec![Termo::variavel("empresa"), Termo::Valor(Valor::texto("P1"))],
        };
        let r = m.consultar_atom(&atomo);
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn regra_composta() {
        let mut m = MotorRelacoes::novo();
        m.espaco
            .afirmar("fornece", [Valor::texto("A"), Valor::texto("P1")])
            .unwrap();
        m.espaco.afirmar("ativo", [Valor::texto("A")]).unwrap();
        m.registrar_regra(Regra {
            cabeca: Atom {
                relacao: "fornecedor_de".into(),
                termos: vec![Termo::variavel("e"), Termo::variavel("p")],
            },
            corpo: vec![
                Literal::Atom(Atom {
                    relacao: "fornece".into(),
                    termos: vec![Termo::variavel("e"), Termo::variavel("p")],
                }),
                Literal::Atom(Atom {
                    relacao: "ativo".into(),
                    termos: vec![Termo::variavel("e")],
                }),
            ],
        });
        let atomo = Atom {
            relacao: "fornecedor_de".into(),
            termos: vec![Termo::variavel("e"), Termo::variavel("p")],
        };
        let r = m.consultar_atom(&atomo);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].get("p"), Some(&Termo::Valor(Valor::texto("P1"))));
    }

    #[test]
    fn occurs_check_impede_ciclo() {
        let mut subs = Substituicao::new();
        let x = Termo::variavel("x");
        let estrutura = Termo::Estrutura("par".into(), vec![x.clone(), x.clone()]);
        assert!(!unificar(&x, &estrutura, &mut subs));
    }
}
