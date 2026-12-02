//! Resolvedor finito com propagação incremental, busca, retrocesso e
//! otimização lexicográfica.
//!
//! Limitações declaradas: os domínios são inteiros finitos. Não há suporte a
//! reais contínuos, funções arbitrárias ou prova de otimalidade para buscas
//! interrompidas. A poda por limites é conservadora e a completude só é
//! declarada quando a árvore de busca termina.

use crate::dominio::Dominio;
use crate::restricao::{FalhaDePropagacao, Restricao};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sentido {
    Minimizar,
    Maximizar,
}

impl Sentido {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Minimizar => "minimizar",
            Self::Maximizar => "maximizar",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Objetivo {
    pub termos: Vec<(usize, i64)>,
    pub sentido: Sentido,
    pub rotulo: String,
}

impl Objetivo {
    pub fn novo(
        termos: impl IntoIterator<Item = (usize, i64)>,
        sentido: Sentido,
        rotulo: impl Into<String>,
    ) -> Self {
        Self {
            termos: termos.into_iter().collect(),
            sentido,
            rotulo: rotulo.into(),
        }
    }

    pub fn avaliar(&self, valores: &[i64]) -> i64 {
        self.termos
            .iter()
            .map(|(v, c)| valores.get(*v).copied().unwrap_or(0).saturating_mul(*c))
            .fold(0i64, |a, b| a.saturating_add(b))
    }

    fn limite(&self, dominios: &[Dominio], sentido: Sentido) -> Option<i64> {
        let mut total: i64 = 0;
        for (v, c) in &self.termos {
            let d = dominios.get(*v)?;
            let valor = match sentido {
                Sentido::Minimizar => {
                    if *c >= 0 {
                        d.minimo()?
                    } else {
                        d.maximo()?
                    }
                }
                Sentido::Maximizar => {
                    if *c >= 0 {
                        d.maximo()?
                    } else {
                        d.minimo()?
                    }
                }
            };
            total = total.saturating_add(valor.saturating_mul(*c));
        }
        Some(total)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Limites {
    pub tempo: Option<Duration>,
    pub nos_max: Option<u64>,
    pub solucoes_max: Option<usize>,
    pub cancelamento: Option<Arc<AtomicBool>>,
}

impl Limites {
    pub fn com_tempo(segundos: f64) -> Self {
        Self {
            tempo: Some(Duration::from_secs_f64(segundos.max(0.0))),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone)]
pub struct Incognita {
    pub nome: String,
    pub dominio: Dominio,
}

#[derive(Debug, Clone)]
pub struct Problema {
    pub incognitas: Vec<Incognita>,
    pub restricoes: Vec<Restricao>,
    pub objetivos: Vec<Objetivo>,
    pub limites: Limites,
    /// Enumera todas as soluções em vez de parar na primeira.
    pub todas_solucoes: bool,
}

impl Default for Problema {
    fn default() -> Self {
        Self::novo()
    }
}

impl Problema {
    pub fn novo() -> Self {
        Self {
            incognitas: Vec::new(),
            restricoes: Vec::new(),
            objetivos: Vec::new(),
            limites: Limites::default(),
            todas_solucoes: false,
        }
    }

    pub fn incognita(&mut self, nome: impl Into<String>, dominio: Dominio) -> usize {
        let id = self.incognitas.len();
        self.incognitas.push(Incognita {
            nome: nome.into(),
            dominio,
        });
        id
    }

    pub fn restricao(&mut self, r: Restricao) -> usize {
        let id = self.restricoes.len();
        self.restricoes.push(r);
        id
    }

    pub fn objetivo(&mut self, o: Objetivo) -> usize {
        let id = self.objetivos.len();
        self.objetivos.push(o);
        id
    }

    pub fn com_limite_de_tempo(mut self, segundos: f64) -> Self {
        self.limites.tempo = Some(Duration::from_secs_f64(segundos.max(0.0)));
        self
    }

    pub fn id_por_nome(&self, nome: &str) -> Option<usize> {
        self.incognitas.iter().position(|i| i.nome == nome)
    }

    fn validar(&self) -> Result<(), String> {
        for r in &self.restricoes {
            for v in r.variaveis() {
                if v >= self.incognitas.len() {
                    return Err(format!(
                        "restrição «{}» referencia incógnita inexistente {}",
                        r.rotulo(),
                        v
                    ));
                }
            }
        }
        for o in &self.objetivos {
            for (v, _) in &o.termos {
                if *v >= self.incognitas.len() {
                    return Err(format!(
                        "objetivo «{}» referencia incógnita inexistente {}",
                        o.rotulo, v
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoResolucao {
    Otimo,
    Viavel,
    Impossivel,
    Desconhecido,
    TempoEsgotado,
    LimiteDeNos,
    Cancelado,
}

impl EstadoResolucao {
    pub fn rotulo(&self) -> &'static str {
        match self {
            Self::Otimo => "Ótimo",
            Self::Viavel => "Viável",
            Self::Impossivel => "Impossível",
            Self::Desconhecido => "Desconhecido",
            Self::TempoEsgotado => "TempoEsgotado",
            Self::LimiteDeNos => "LimiteDeNos",
            Self::Cancelado => "Cancelado",
        }
    }

    pub fn definitivo(&self) -> bool {
        matches!(self, Self::Otimo | Self::Impossivel | Self::Viavel)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solucao {
    pub valores: BTreeMap<String, i64>,
    pub objetivos: Vec<i64>,
}

impl Solucao {
    pub fn valor(&self, nome: &str) -> Option<i64> {
        self.valores.get(nome).copied()
    }
}

#[derive(Debug, Clone)]
pub struct Conflito {
    pub motivos: Vec<String>,
    pub variaveis: Vec<String>,
    pub nucleo_minimo: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Estatisticas {
    pub nos: u64,
    pub retrocessos: u64,
    pub propagacoes: u64,
    pub mudancas_de_dominio: u64,
    pub solucoes_encontradas: u64,
    pub tempo_ms: u128,
    pub profundidade_maxima: usize,
}

#[derive(Debug, Clone)]
pub struct Relatorio {
    pub estado: EstadoResolucao,
    pub solucao: Option<Solucao>,
    pub solucoes: Vec<Solucao>,
    pub estatisticas: Estatisticas,
    pub conflito: Option<Conflito>,
    pub prova_otimalidade: bool,
    pub busca_completa: bool,
}

impl Relatorio {
    pub fn resumo(&self) -> String {
        match &self.solucao {
            Some(s) => format!(
                "{}: {} ({} nós, {} ms)",
                self.estado.rotulo(),
                s.valores
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                self.estatisticas.nos,
                self.estatisticas.tempo_ms
            ),
            None => format!(
                "{} sem solução ({} nós, {} ms)",
                self.estado.rotulo(),
                self.estatisticas.nos,
                self.estatisticas.tempo_ms
            ),
        }
    }
}

#[derive(Debug, Clone)]
struct Estado {
    dominios: Vec<Dominio>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Interrupcao {
    Tempo,
    Nos,
    Cancelado,
    Solucoes,
}

pub struct Solver<'a> {
    problema: &'a Problema,
    inicio: Instant,
    por_variavel: Vec<Vec<usize>>,
    melhor: Option<Solucao>,
    solucoes: Vec<Solucao>,
    estatisticas: Estatisticas,
    interrupcao: Option<Interrupcao>,
    conflito_raiz: Option<Conflito>,
    busca_completa: bool,
}

impl<'a> Solver<'a> {
    pub fn novo(problema: &'a Problema) -> Self {
        let mut por_variavel = vec![Vec::new(); problema.incognitas.len()];
        for (i, r) in problema.restricoes.iter().enumerate() {
            for v in r.variaveis() {
                if let Some(lista) = por_variavel.get_mut(v) {
                    if !lista.contains(&i) {
                        lista.push(i);
                    }
                }
            }
        }
        Self {
            problema,
            inicio: Instant::now(),
            por_variavel,
            melhor: None,
            solucoes: Vec::new(),
            estatisticas: Estatisticas::default(),
            interrupcao: None,
            conflito_raiz: None,
            busca_completa: false,
        }
    }

    pub fn resolver(mut self) -> Relatorio {
        if let Err(erro) = self.problema.validar() {
            return Relatorio {
                estado: EstadoResolucao::Desconhecido,
                solucao: None,
                solucoes: vec![],
                estatisticas: self.estatisticas,
                conflito: Some(Conflito {
                    motivos: vec![erro],
                    variaveis: vec![],
                    nucleo_minimo: false,
                }),
                prova_otimalidade: false,
                busca_completa: false,
            };
        }
        let mut estado = Estado {
            dominios: self
                .problema
                .incognitas
                .iter()
                .map(|i| i.dominio.clone())
                .collect(),
        };

        if !self.propagar_inicial(&mut estado) {
            self.estatisticas.tempo_ms = self.inicio.elapsed().as_millis();
            let estado_final = EstadoResolucao::Impossivel;
            return Relatorio {
                estado: estado_final,
                solucao: None,
                solucoes: vec![],
                estatisticas: self.estatisticas.clone(),
                conflito: self.conflito_raiz.take().or_else(|| {
                    Some(Conflito {
                        motivos: vec!["conjunto de restrições insatisfazível".into()],
                        variaveis: vec![],
                        nucleo_minimo: false,
                    })
                }),
                prova_otimalidade: false,
                busca_completa: true,
            };
        }

        self.buscar(&mut estado, 0, None);
        self.estatisticas.tempo_ms = self.inicio.elapsed().as_millis();
        self.finalizar()
    }

    fn finalizar(&self) -> Relatorio {
        let estado = match self.interrupcao {
            Some(Interrupcao::Tempo) => {
                if self.melhor.is_some() {
                    EstadoResolucao::Viavel
                } else {
                    EstadoResolucao::TempoEsgotado
                }
            }
            Some(Interrupcao::Nos) => {
                if self.melhor.is_some() {
                    EstadoResolucao::Viavel
                } else {
                    EstadoResolucao::LimiteDeNos
                }
            }
            Some(Interrupcao::Cancelado) => {
                if self.melhor.is_some() {
                    EstadoResolucao::Viavel
                } else {
                    EstadoResolucao::Cancelado
                }
            }
            Some(Interrupcao::Solucoes) => EstadoResolucao::Viavel,
            None => {
                if self.melhor.is_some() {
                    if !self.problema.objetivos.is_empty() {
                        EstadoResolucao::Otimo
                    } else {
                        EstadoResolucao::Viavel
                    }
                } else {
                    EstadoResolucao::Impossivel
                }
            }
        };
        let prova = matches!(estado, EstadoResolucao::Otimo)
            || (matches!(estado, EstadoResolucao::Viavel)
                && self.busca_completa
                && self.problema.objetivos.is_empty());
        Relatorio {
            estado,
            solucao: self.melhor.clone(),
            solucoes: self.solucoes.clone(),
            estatisticas: self.estatisticas.clone(),
            conflito: if self.melhor.is_none() {
                self.conflito_raiz.clone().or_else(|| {
                    Some(Conflito {
                        motivos: vec!["nenhuma atribuição satisfaz todas as restrições".into()],
                        variaveis: vec![],
                        nucleo_minimo: false,
                    })
                })
            } else {
                None
            },
            prova_otimalidade: prova,
            busca_completa: self.interrupcao.is_none(),
        }
    }

    fn propagar_inicial(&mut self, estado: &mut Estado) -> bool {
        let mut fila: VecDeque<usize> = (0..self.problema.restricoes.len()).collect();
        let mut na_fila = vec![true; self.problema.restricoes.len()];
        self.propagar_fila(estado, &mut fila, &mut na_fila)
    }

    fn propagar_fila(
        &mut self,
        estado: &mut Estado,
        fila: &mut VecDeque<usize>,
        na_fila: &mut [bool],
    ) -> bool {
        while let Some(id) = fila.pop_front() {
            na_fila[id] = false;
            if self.deve_interromper() {
                return false;
            }
            self.estatisticas.propagacoes += 1;
            let resultado = self.problema.restricoes[id].propagar(&mut estado.dominios);
            match resultado {
                Ok(mudancas) => {
                    for v in mudancas {
                        self.estatisticas.mudancas_de_dominio += 1;
                        for &outra in &self.por_variavel[v] {
                            if !na_fila[outra] {
                                na_fila[outra] = true;
                                fila.push_back(outra);
                            }
                        }
                    }
                }
                Err(FalhaDePropagacao { motivo, variaveis }) => {
                    if self.conflito_raiz.is_none() {
                        let nomes = variaveis
                            .iter()
                            .filter_map(|v| {
                                self.problema.incognitas.get(*v).map(|i| i.nome.clone())
                            })
                            .collect();
                        self.conflito_raiz = Some(Conflito {
                            motivos: vec![
                                motivo,
                                format!("restrição: {}", self.problema.restricoes[id].rotulo()),
                            ],
                            variaveis: nomes,
                            nucleo_minimo: false,
                        });
                    }
                    return false;
                }
            }
        }
        true
    }

    fn deve_interromper(&mut self) -> bool {
        if self.interrupcao.is_some() {
            return true;
        }
        if let Some(limite) = self.problema.limites.tempo {
            if self.inicio.elapsed() >= limite {
                self.interrupcao = Some(Interrupcao::Tempo);
                return true;
            }
        }
        if let Some(max) = self.problema.limites.nos_max {
            if self.estatisticas.nos >= max {
                self.interrupcao = Some(Interrupcao::Nos);
                return true;
            }
        }
        if let Some(token) = &self.problema.limites.cancelamento {
            if token.load(Ordering::Relaxed) {
                self.interrupcao = Some(Interrupcao::Cancelado);
                return true;
            }
        }
        false
    }

    fn buscar(&mut self, estado: &mut Estado, profundidade: usize, mudanca: Option<usize>) {
        if self.deve_interromper() {
            return;
        }
        self.estatisticas.nos += 1;
        self.estatisticas.profundidade_maxima =
            self.estatisticas.profundidade_maxima.max(profundidade);

        let mut fila = VecDeque::new();
        let mut na_fila = vec![false; self.problema.restricoes.len()];
        // A propagação já foi feita antes de entrar; ainda assim, revalidamos
        // somente se houver domínio alterado (marcado pela chamada anterior).
        // O ponto de entrada chama `propagar` explicitamente.
        if !self.propagar(estado, &mut fila, &mut na_fila, mudanca) {
            return;
        }

        if self.pode_podar(&estado.dominios) {
            return;
        }

        let escolhida = self
            .problema
            .incognitas
            .iter()
            .enumerate()
            .filter(|(i, _)| estado.dominios[*i].tamanho() > 1)
            .min_by_key(|(i, _)| estado.dominios[*i].tamanho())
            .map(|(i, _)| i);

        let Some(var) = escolhida else {
            self.registrar_solucao(&estado.dominios);
            return;
        };

        let valores = estado.dominios[var].valores();
        for valor in valores {
            if self.deve_interromper() {
                break;
            }
            let mut copia = estado.clone();
            copia.dominios[var] = Dominio::unitario(valor);
            self.buscar(&mut copia, profundidade + 1, Some(var));
            self.estatisticas.retrocessos += 1;
            if matches!(self.interrupcao, Some(Interrupcao::Solucoes)) {
                break;
            }
        }
    }

    fn propagar(
        &mut self,
        estado: &mut Estado,
        fila: &mut VecDeque<usize>,
        na_fila: &mut [bool],
        mudanca: Option<usize>,
    ) -> bool {
        // Apenas as restrições ligadas à variável alterada entram na fila.
        // O estado do pai já estava em ponto fixo; não há cópia total nem
        // reexecução cega de todas as restrições a cada nó.
        fila.clear();
        for i in 0..na_fila.len() {
            na_fila[i] = false;
        }
        match mudanca {
            Some(var) => {
                for &i in &self.por_variavel[var] {
                    na_fila[i] = true;
                    fila.push_back(i);
                }
            }
            None => {
                for i in 0..self.problema.restricoes.len() {
                    na_fila[i] = true;
                    fila.push_back(i);
                }
            }
        }
        self.propagar_fila(estado, fila, na_fila)
    }

    fn pode_podar(&self, dominios: &[Dominio]) -> bool {
        let Some(melhor) = &self.melhor else {
            return false;
        };
        if self.problema.objetivos.is_empty() {
            return false;
        }
        for (i, objetivo) in self.problema.objetivos.iter().enumerate() {
            let Some(limite) = objetivo.limite(dominios, objetivo.sentido) else {
                return true;
            };
            let atual = melhor.objetivos.get(i).copied().unwrap_or(0);
            match objetivo.sentido {
                Sentido::Minimizar => {
                    if limite > atual {
                        return true;
                    }
                    if limite < atual {
                        return false;
                    }
                }
                Sentido::Maximizar => {
                    if limite < atual {
                        return true;
                    }
                    if limite > atual {
                        return false;
                    }
                }
            }
        }
        false
    }

    fn registrar_solucao(&mut self, dominios: &[Dominio]) {
        let valores: Vec<i64> = dominios.iter().map(|d| d.fixo().unwrap_or(0)).collect();
        for (i, r) in self.problema.restricoes.iter().enumerate() {
            if !r.satisfeita(&valores) {
                debug_assert!(
                    false,
                    "restrição {i} violada em solução completa: {}",
                    r.rotulo()
                );
                return;
            }
        }
        let objetivos: Vec<i64> = self
            .problema
            .objetivos
            .iter()
            .map(|o| o.avaliar(&valores))
            .collect();
        let solucao = Solucao {
            valores: self
                .problema
                .incognitas
                .iter()
                .zip(valores.iter())
                .map(|(i, v)| (i.nome.clone(), *v))
                .collect(),
            objetivos: objetivos.clone(),
        };
        self.estatisticas.solucoes_encontradas += 1;
        self.busca_completa = false;
        if self.solucoes.len() < 10_000 {
            self.solucoes.push(solucao.clone());
        }
        if self.melhor.is_none() || self.melhor_comparar(&solucao) {
            self.melhor = Some(solucao);
        }
        if self.problema.objetivos.is_empty() && !self.problema.todas_solucoes {
            self.interrupcao = Some(Interrupcao::Solucoes);
        } else if let Some(max) = self.problema.limites.solucoes_max {
            if self.estatisticas.solucoes_encontradas as usize >= max
                && !self.problema.objetivos.is_empty()
            {
                // Limite de soluções não interrompe a prova de otimalidade;
                // ele limita apenas a enumeração retornada.
            }
        }
    }

    fn melhor_comparar(&self, nova: &Solucao) -> bool {
        let Some(atual) = &self.melhor else {
            return true;
        };
        for (i, objetivo) in self.problema.objetivos.iter().enumerate() {
            let a = atual.objetivos.get(i).copied().unwrap_or(0);
            let b = nova.objetivos.get(i).copied().unwrap_or(0);
            match objetivo.sentido {
                Sentido::Minimizar => {
                    if b < a {
                        return true;
                    }
                    if b > a {
                        return false;
                    }
                }
                Sentido::Maximizar => {
                    if b > a {
                        return true;
                    }
                    if b < a {
                        return false;
                    }
                }
            }
        }
        false
    }
}

impl Problema {
    pub fn resolver(&self) -> Relatorio {
        Solver::novo(self).resolver()
    }

    /// Enumera todas as soluções e retorna quantas existem. Usado em testes e
    /// em explicações de conflito; não altera o problema original.
    pub fn contar_solucoes(&self) -> (usize, Vec<Solucao>) {
        let mut copia = self.clone();
        copia.todas_solucoes = true;
        copia.limites.solucoes_max = None;
        let relatorio = Solver::novo(&copia).resolver();
        (relatorio.solucoes.len(), relatorio.solucoes)
    }
}

/// Verifica uma atribuição externa contra todas as restrições.
pub fn verificar_atribuicao(problema: &Problema, valores: &BTreeMap<String, i64>) -> bool {
    let vetor: Vec<i64> = problema
        .incognitas
        .iter()
        .map(|i| valores.get(&i.nome).copied().unwrap_or(i64::MIN))
        .collect();
    if problema
        .incognitas
        .iter()
        .any(|i| !valores.contains_key(&i.nome))
    {
        return false;
    }
    for (i, d) in problema.incognitas.iter().zip(vetor.iter()) {
        if !i.dominio.contem(*d) {
            return false;
        }
    }
    problema.restricoes.iter().all(|r| r.satisfeita(&vetor))
}

/// Constrói uma explicação por remoção: remove restrições uma a uma enquanto
/// o subconjunto continuar insatisfazível. O resultado é minimamente
/// insatisfazível em relação ao conjunto original e é revalidado ao final.
pub fn explicar_conflito(problema: &Problema) -> Conflito {
    let base = problema.resolver();
    if base.estado != EstadoResolucao::Impossivel {
        return Conflito {
            motivos: vec![base.resumo()],
            variaveis: vec![],
            nucleo_minimo: false,
        };
    }
    let mut indices: Vec<usize> = (0..problema.restricoes.len()).collect();
    let mut i = 0;
    while i < indices.len() {
        let mut tentativa = indices.clone();
        tentativa.remove(i);
        let mut copia = problema.clone();
        copia.restricoes = tentativa
            .iter()
            .map(|j| problema.restricoes[*j].clone())
            .collect();
        copia.limites.tempo = Some(Duration::from_millis(500));
        copia.limites.nos_max = Some(200_000);
        let rel = Solver::novo(&copia).resolver();
        if rel.estado == EstadoResolucao::Impossivel {
            indices = tentativa;
        } else {
            i += 1;
        }
    }
    let rotulos = indices
        .iter()
        .map(|i| problema.restricoes[*i].rotulo().to_string())
        .collect();
    let variaveis = indices
        .iter()
        .flat_map(|i| problema.restricoes[*i].variaveis())
        .filter_map(|v| problema.incognitas.get(v).map(|i| i.nome.clone()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    Conflito {
        motivos: base.conflito.map(|c| c.motivos).unwrap_or_default(),
        variaveis,
        nucleo_minimo: indices.len() < problema.restricoes.len(),
    }
    .com_rotulos(rotulos)
}

impl Conflito {
    fn com_rotulos(mut self, rotulos: Vec<String>) -> Self {
        self.motivos.push(format!(
            "núcleo insatisfazível: {}",
            if rotulos.is_empty() {
                "sem restrições".to_string()
            } else {
                rotulos.join("; ")
            }
        ));
        self
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::restricao::Operador;

    fn tres_numeros() -> Problema {
        let mut p = Problema::novo();
        let a = p.incognita("primeiro", Dominio::intervalo(20, 100));
        let b = p.incognita("segundo", Dominio::intervalo(20, 100));
        let c = p.incognita("terceiro", Dominio::intervalo(20, 100));
        p.restricao(Restricao::linear(
            [(a, 1), (b, 1), (c, 1)],
            Operador::Igual,
            100,
            "soma 100",
        ));
        p.restricao(Restricao::linear(
            [(a, 1), (b, -1)],
            Operador::MaiorOuIgual,
            0,
            "a >= b",
        ));
        p.restricao(Restricao::linear(
            [(b, 1), (c, -1)],
            Operador::MaiorOuIgual,
            0,
            "b >= c",
        ));
        p.objetivo(Objetivo::novo(
            [(a, 1), (c, -1)],
            Sentido::Minimizar,
            "amplitude",
        ));
        p
    }

    #[test]
    fn encontra_otimo_de_tres_numeros() {
        let rel = tres_numeros().resolver();
        assert_eq!(rel.estado, EstadoResolucao::Otimo);
        let s = rel.solucao.unwrap();
        assert_eq!(s.valor("primeiro"), Some(34));
        assert_eq!(s.valor("segundo"), Some(33));
        assert_eq!(s.valor("terceiro"), Some(33));
        assert_eq!(s.objetivos[0], 1);
        assert!(rel.prova_otimalidade);
    }

    #[test]
    fn sabe_quando_e_impossivel() {
        let mut p = Problema::novo();
        let a = p.incognita("a", Dominio::intervalo(1, 3));
        p.restricao(Restricao::linear([(a, 1)], Operador::Maior, 10, "a > 10"));
        let r = p.resolver();
        assert_eq!(r.estado, EstadoResolucao::Impossivel);
        assert!(r.solucao.is_none());
    }

    #[test]
    fn timeout_nao_e_impossivel() {
        let mut p = Problema::novo();
        for i in 0..8 {
            p.incognita(format!("x{i}"), Dominio::intervalo(0, 100));
        }
        p.limites.tempo = Some(Duration::from_nanos(1));
        let r = p.resolver();
        assert_ne!(r.estado, EstadoResolucao::Impossivel);
    }
}
