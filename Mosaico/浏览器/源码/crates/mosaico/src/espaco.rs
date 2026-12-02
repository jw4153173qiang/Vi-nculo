//! Modelo espacial e resolvedor de vínculos do Mosaico.
//!
//! O resolvedor é independente de qualquer motor de layout web. As incógnitas
//! são x, y, largura e altura de cada peça; as relações são lineares. A busca
//! é uma projeção iterativa determinística com prioridades explícitas. Ela não
//! promete otimalidade global; promete detectar violações de restrições
//! obrigatórias e devolver uma solução reprodutível.

use crate::ast::*;
use nucleo::Trecho;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Default)]
pub struct No {
    pub nome: String,
    pub pai: Option<usize>,
    pub filhos: Vec<usize>,
    pub x: f64,
    pub y: f64,
    pub largura: f64,
    pub altura: f64,
    pub profundidade: usize,
    pub propriedades: BTreeMap<String, ValorVisual>,
    pub estilo: Option<String>,
    pub texto: Option<String>,
    pub tipo: String,
    pub corte: bool,
}

impl No {
    pub fn contem(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.largura && y <= self.y + self.altura
    }
}

#[derive(Debug, Clone)]
pub struct RestricaoEspacial {
    pub coeficientes: Vec<f64>,
    pub valor: f64,
    pub operador: OperadorEspacial,
    pub prioridade: Prioridade,
    pub descricao: String,
    pub pecas: Vec<String>,
    pub origem: Trecho,
}

#[derive(Debug, Clone)]
pub struct ConflitoEspacial {
    pub descricao: String,
    pub pecas: Vec<String>,
    pub prioridade: Prioridade,
    pub residuo: f64,
    pub origem: Trecho,
    pub sugestao: String,
}

#[derive(Debug, Clone)]
pub struct ResultadoEspacial {
    pub nos: Vec<No>,
    pub conflitos: Vec<ConflitoEspacial>,
    pub iteracoes: usize,
    pub residuo_obrigatorio: f64,
    pub pecas_afetadas: Vec<String>,
    pub tempo_ms: u128,
}

#[derive(Debug, Clone)]
pub struct ModeloEspacial {
    pub largura: f64,
    pub altura: f64,
    pub nos: Vec<No>,
    pub indice: HashMap<String, usize>,
    pub restricoes: Vec<RestricaoEspacial>,
    pub avisos: Vec<String>,
    /// Vínculos declarados, guardados para reconstruir constantes do painel
    /// quando a janela muda de tamanho.
    pub vinculos: Vec<Vinculo>,
    pub n_restricoes_padrao: usize,
}

#[derive(Debug, Clone)]
struct InfoPeca {
    nome: String,
    pai: Option<usize>,
    props: BTreeMap<String, ValorVisual>,
}

impl ModeloEspacial {
    pub fn construir(painel: &Painel, programa: &ProgramaMosaico) -> Self {
        let mut modelo = Self {
            largura: 1280.0,
            altura: 800.0,
            nos: Vec::new(),
            indice: HashMap::new(),
            restricoes: Vec::new(),
            avisos: Vec::new(),
            vinculos: Vec::new(),
            n_restricoes_padrao: 0,
        };
        for p in &painel.propriedades {
            if p.nome == "dimensão" || p.nome == "dimensao" {
                if let ValorVisual::Tupla(v) = &p.valor {
                    if v.len() >= 2 {
                        modelo.largura = v[0];
                        modelo.altura = v[1];
                    }
                }
            } else if p.nome == "largura" {
                if let Some(v) = p.valor.como_numero() {
                    modelo.largura = v;
                }
            } else if p.nome == "altura" {
                if let Some(v) = p.valor.como_numero() {
                    modelo.altura = v;
                }
            }
        }
        let mut props_painel = BTreeMap::new();
        for p in &painel.propriedades {
            props_painel.insert(p.nome.clone(), p.valor.clone());
        }
        let raiz = No {
            nome: "painel".into(),
            pai: None,
            filhos: Vec::new(),
            x: 0.0,
            y: 0.0,
            largura: modelo.largura,
            altura: modelo.altura,
            profundidade: 0,
            propriedades: props_painel,
            estilo: None,
            texto: painel
                .propriedades
                .iter()
                .find(|p| p.nome == "título" || p.nome == "titulo")
                .and_then(|p| p.valor.como_texto())
                .map(str::to_string),
            tipo: "painel".into(),
            corte: true,
        };
        modelo.indice.insert("painel".into(), 0);
        modelo.nos.push(raiz);
        for p in &painel.pecas {
            modelo.construir_peca(p, 0, 1);
        }
        modelo.reconstruir_filhos();
        modelo.gerar_restricoes();
        modelo.n_restricoes_padrao = modelo.restricoes.len();
        let _ = programa;
        modelo
    }

    fn construir_peca(&mut self, peca: &Peca, pai: usize, profundidade: usize) {
        let mut props = BTreeMap::new();
        for p in &peca.propriedades {
            props.insert(p.nome.clone(), p.valor.clone());
        }
        let info = InfoPeca {
            nome: peca.nome.clone(),
            pai: Some(pai),
            props,
        };
        let pai_no = &self.nos[pai];
        let irmaos = pai_no.filhos.len() as f64;
        let (mut x, mut y) = (pai_no.x + 16.0, pai_no.y + 16.0 + irmaos * 52.0);
        let _ = profundidade;
        let mut largura = 160.0;
        let mut altura = 48.0;
        if let Some(ValorVisual::Tupla(v)) = info
            .props
            .get("dimensão")
            .or_else(|| info.props.get("dimensao"))
        {
            if v.len() >= 2 {
                largura = v[0];
                altura = v[1];
            }
        }
        if let Some(v) = info.props.get("largura").and_then(ValorVisual::como_numero) {
            largura = v;
        }
        if let Some(v) = info.props.get("altura").and_then(ValorVisual::como_numero) {
            altura = v;
        }
        if let Some(v) = info
            .props
            .get("posição")
            .or_else(|| info.props.get("posicao"))
        {
            if let ValorVisual::Tupla(t) = v {
                if t.len() >= 2 {
                    x = t[0];
                    y = t[1];
                }
            }
        }
        let texto = info
            .props
            .get("texto")
            .and_then(ValorVisual::como_texto)
            .map(str::to_string);
        if altura == 48.0 {
            if let Some(t) = &texto {
                largura = largura.max(t.chars().count() as f64 * 8.5 + 24.0);
            }
        }
        let tipo = info
            .props
            .get("tipo")
            .and_then(ValorVisual::como_texto)
            .unwrap_or("peça")
            .to_string();
        let estilo = info
            .props
            .get("aparência")
            .or_else(|| info.props.get("aparencia"))
            .and_then(ValorVisual::como_texto)
            .map(str::to_string);
        let profundidade_no = self.nos[pai].profundidade + 1;
        let no = No {
            nome: info.nome.clone(),
            pai: info.pai,
            filhos: Vec::new(),
            x,
            y,
            largura,
            altura,
            profundidade: profundidade_no,
            propriedades: info.props,
            estilo,
            texto,
            tipo,
            corte: false,
        };
        let id = self.nos.len();
        if self.indice.contains_key(&info.nome) {
            self.avisos.push(format!("peça duplicada: «{}»", info.nome));
        }
        self.indice.insert(info.nome, id);
        self.nos.push(no);
        self.nos[pai].filhos.push(id);
        for filha in &peca.pecas {
            self.construir_peca(filha, id, profundidade + 1);
        }
    }

    fn reconstruir_filhos(&mut self) {
        let pais: Vec<(usize, Option<usize>)> = self
            .nos
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.pai))
            .collect();
        for (i, pai) in pais {
            if let Some(p) = pai {
                if let Some(no) = self.nos.get_mut(p) {
                    no.filhos.push(i);
                }
            }
        }
    }

    fn gerar_restricoes(&mut self) {
        let nvars = self.nos.len() * 4;
        let mut adicionar = |coef: Vec<(usize, f64)>, valor: f64, op, pri, desc, pecas, origem| {
            let mut vetor = vec![0.0; nvars];
            for (i, c) in coef {
                vetor[i] += c;
            }
            self.restricoes.push(RestricaoEspacial {
                coeficientes: vetor,
                valor,
                operador: op,
                prioridade: pri,
                descricao: desc,
                pecas,
                origem,
            });
        };
        // Painel fixo.
        adicionar(
            vec![(0, 1.0)],
            0.0,
            OperadorEspacial::Igual,
            Prioridade::Obrigatorio,
            "painel.esquerda = 0".into(),
            vec!["painel".into()],
            Trecho::vazio(nucleo::Posicao {
                linha: 1,
                coluna: 1,
                deslocamento: 0,
            }),
        );
        adicionar(
            vec![(1, 1.0)],
            0.0,
            OperadorEspacial::Igual,
            Prioridade::Obrigatorio,
            "painel.topo = 0".into(),
            vec!["painel".into()],
            Trecho::vazio(nucleo::Posicao {
                linha: 1,
                coluna: 1,
                deslocamento: 0,
            }),
        );
        adicionar(
            vec![(2, 1.0)],
            self.largura,
            OperadorEspacial::Igual,
            Prioridade::Obrigatorio,
            "painel.largura".into(),
            vec!["painel".into()],
            Trecho::vazio(nucleo::Posicao {
                linha: 1,
                coluna: 1,
                deslocamento: 0,
            }),
        );
        adicionar(
            vec![(3, 1.0)],
            self.altura,
            OperadorEspacial::Igual,
            Prioridade::Obrigatorio,
            "painel.altura".into(),
            vec!["painel".into()],
            Trecho::vazio(nucleo::Posicao {
                linha: 1,
                coluna: 1,
                deslocamento: 0,
            }),
        );
        // Tamanhos declarados e contenção.
        let nos = self.nos.clone();
        for (i, no) in nos.iter().enumerate() {
            if i == 0 {
                continue;
            }
            let base = i * 4;
            let pai = no.pai.unwrap_or(0);
            let pbase = pai * 4;
            let dimensao = no
                .propriedades
                .get("dimensão")
                .or_else(|| no.propriedades.get("dimensao"));
            if let Some(ValorVisual::Tupla(t)) = dimensao {
                if t.len() >= 2 {
                    adicionar(
                        vec![(base + 2, 1.0)],
                        t[0],
                        OperadorEspacial::Igual,
                        Prioridade::Obrigatorio,
                        format!("{}.largura da dimensão", no.nome),
                        vec![no.nome.clone()],
                        Trecho::vazio(nucleo::Posicao {
                            linha: 1,
                            coluna: 1,
                            deslocamento: 0,
                        }),
                    );
                    adicionar(
                        vec![(base + 3, 1.0)],
                        t[1],
                        OperadorEspacial::Igual,
                        Prioridade::Obrigatorio,
                        format!("{}.altura da dimensão", no.nome),
                        vec![no.nome.clone()],
                        Trecho::vazio(nucleo::Posicao {
                            linha: 1,
                            coluna: 1,
                            deslocamento: 0,
                        }),
                    );
                }
            } else if let Some(v) = no
                .propriedades
                .get("largura")
                .and_then(ValorVisual::como_numero)
            {
                adicionar(
                    vec![(base + 2, 1.0)],
                    v,
                    OperadorEspacial::Igual,
                    Prioridade::Obrigatorio,
                    format!("{}.largura = {v}", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
            } else {
                adicionar(
                    vec![(base + 2, 1.0)],
                    no.largura,
                    OperadorEspacial::Igual,
                    Prioridade::Preferivel,
                    format!("{}.largura inicial", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
            }
            if dimensao.is_some() {
                // Já adicionada acima.
            } else if let Some(v) = no
                .propriedades
                .get("altura")
                .and_then(ValorVisual::como_numero)
            {
                adicionar(
                    vec![(base + 3, 1.0)],
                    v,
                    OperadorEspacial::Igual,
                    Prioridade::Obrigatorio,
                    format!("{}.altura = {v}", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
            } else {
                adicionar(
                    vec![(base + 3, 1.0)],
                    no.altura,
                    OperadorEspacial::Igual,
                    Prioridade::Preferivel,
                    format!("{}.altura inicial", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
            }
            // Contenção padrão.
            adicionar(
                vec![(base, 1.0), (pbase, -1.0)],
                0.0,
                OperadorEspacial::MaiorIgual,
                Prioridade::Obrigatorio,
                format!("{}.esquerda ≥ {}.esquerda", no.nome, self.nos[pai].nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
            adicionar(
                vec![(base + 1, 1.0), (pbase + 1, -1.0)],
                0.0,
                OperadorEspacial::MaiorIgual,
                Prioridade::Obrigatorio,
                format!("{}.topo ≥ {}.topo", no.nome, self.nos[pai].nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
            adicionar(
                vec![
                    (base, 1.0),
                    (base + 2, 1.0),
                    (pbase, -1.0),
                    (pbase + 2, -1.0),
                ],
                0.0,
                OperadorEspacial::MenorIgual,
                Prioridade::Obrigatorio,
                format!("{}.direita ≤ {}.direita", no.nome, self.nos[pai].nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
            adicionar(
                vec![
                    (base + 1, 1.0),
                    (base + 3, 1.0),
                    (pbase + 1, -1.0),
                    (pbase + 3, -1.0),
                ],
                0.0,
                OperadorEspacial::MenorIgual,
                Prioridade::Obrigatorio,
                format!("{}.base ≤ {}.base", no.nome, self.nos[pai].nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
            let posicao = no
                .propriedades
                .get("posição")
                .or_else(|| no.propriedades.get("posicao"));
            if let Some(ValorVisual::Tupla(t)) = posicao {
                if t.len() >= 2 {
                    adicionar(
                        vec![(base, 1.0)],
                        t[0],
                        OperadorEspacial::Igual,
                        Prioridade::Obrigatorio,
                        format!("{}.x da posição", no.nome),
                        vec![no.nome.clone()],
                        Trecho::vazio(nucleo::Posicao {
                            linha: 1,
                            coluna: 1,
                            deslocamento: 0,
                        }),
                    );
                    adicionar(
                        vec![(base + 1, 1.0)],
                        t[1],
                        OperadorEspacial::Igual,
                        Prioridade::Obrigatorio,
                        format!("{}.y da posição", no.nome),
                        vec![no.nome.clone()],
                        Trecho::vazio(nucleo::Posicao {
                            linha: 1,
                            coluna: 1,
                            deslocamento: 0,
                        }),
                    );
                }
            } else {
                adicionar(
                    vec![(base, 1.0)],
                    no.x,
                    OperadorEspacial::Igual,
                    Prioridade::Preferivel,
                    format!("{}.x inicial", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
                adicionar(
                    vec![(base + 1, 1.0)],
                    no.y,
                    OperadorEspacial::Igual,
                    Prioridade::Preferivel,
                    format!("{}.y inicial", no.nome),
                    vec![no.nome.clone()],
                    Trecho::vazio(nucleo::Posicao {
                        linha: 1,
                        coluna: 1,
                        deslocamento: 0,
                    }),
                );
            }
            adicionar(
                vec![(base + 2, 1.0)],
                0.0,
                OperadorEspacial::MaiorIgual,
                Prioridade::Obrigatorio,
                format!("{}.largura ≥ 0", no.nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
            adicionar(
                vec![(base + 3, 1.0)],
                0.0,
                OperadorEspacial::MaiorIgual,
                Prioridade::Obrigatorio,
                format!("{}.altura ≥ 0", no.nome),
                vec![no.nome.clone()],
                Trecho::vazio(nucleo::Posicao {
                    linha: 1,
                    coluna: 1,
                    deslocamento: 0,
                }),
            );
        }
        // Vínculos explícitos são adicionados pelo chamador (precisam do painel).
    }

    /// Constrói o modelo já com os vínculos declarados no painel.
    pub fn construir_com_vinculos(painel: &Painel, programa: &ProgramaMosaico) -> Self {
        let mut modelo = Self::construir(painel, programa);
        if !(modelo.largura > 0.0) || !(modelo.altura > 0.0) {
            modelo
                .avisos
                .push("dimensões do painel devem ser positivas".into());
        }
        let ancoras = [
            "esquerda",
            "direita",
            "topo",
            "base",
            "largura",
            "altura",
            "centro_horizontal",
            "centro_vertical",
            "x",
            "y",
            "w",
            "h",
            "left",
            "right",
            "bottom",
            "width",
            "height",
        ];
        for v in &painel.vinculos {
            for lado in std::iter::once(&v.esquerda).chain(v.direita.termos.iter().map(|(l, _)| l))
            {
                if lado.peca != "painel" && !modelo.indice.contains_key(&lado.peca) {
                    modelo.avisos.push(format!(
                        "vínculo referencia peça inexistente «{}» (âncora {})",
                        lado.peca, lado.ancora
                    ));
                }
                if !ancoras.contains(&lado.ancora.as_str()) {
                    modelo.avisos.push(format!(
                        "âncora desconhecida «{}.{}»",
                        lado.peca, lado.ancora
                    ));
                }
            }
        }
        // Remove as restrições de construção? Não: elas são defaults. Os
        // vínculos entram como restrições adicionais.
        modelo.vinculos = painel.vinculos.clone();
        modelo.n_restricoes_padrao = modelo.restricoes.len();
        for v in painel.vinculos.clone() {
            modelo.adicionar_vinculo(&v);
        }
        modelo
    }

    fn adicionar_vinculo(&mut self, v: &Vinculo) {
        let mut constante = v.direita.constante;
        let mut vetor = vec![0.0; self.nos.len() * 4];
        self.aplicar_lado_com_painel(&v.esquerda, 1.0, &mut vetor, &mut constante);
        for (lado, coef) in &v.direita.termos {
            self.aplicar_lado_com_painel(lado, -coef, &mut vetor, &mut constante);
        }
        let mut pecas = vec![v.esquerda.peca.clone()];
        pecas.extend(v.direita.termos.iter().map(|(l, _)| l.peca.clone()));
        pecas.sort();
        pecas.dedup();
        self.restricoes.push(RestricaoEspacial {
            coeficientes: vetor,
            valor: constante,
            operador: v.operador,
            prioridade: v.prioridade,
            descricao: format!(
                "{}.{} {} vínculo",
                v.esquerda.peca,
                v.esquerda.ancora,
                match v.operador {
                    OperadorEspacial::Igual => "≡",
                    OperadorEspacial::MaiorIgual => "≥",
                    OperadorEspacial::MenorIgual => "≤",
                }
            ),
            pecas,
            origem: v.trecho.clone(),
        });
    }

    fn aplicar_lado_com_painel(
        &self,
        lado: &Lado,
        escala: f64,
        vetor: &mut [f64],
        constante: &mut f64,
    ) {
        if lado.peca == "painel" {
            let c = match lado.ancora.as_str() {
                "esquerda" | "topo" => 0.0,
                "direita" => self.largura,
                "base" => self.altura,
                "largura" => self.largura,
                "altura" => self.altura,
                "centro_horizontal" => self.largura / 2.0,
                "centro_vertical" => self.altura / 2.0,
                _ => 0.0,
            };
            *constante -= escala * c;
            return;
        }
        let Some(&id) = self.indice.get(&lado.peca) else {
            return;
        };
        let base = id * 4;
        match lado.ancora.as_str() {
            "esquerda" | "x" => vetor[base] += escala,
            "topo" | "y" => vetor[base + 1] += escala,
            "largura" | "w" => vetor[base + 2] += escala,
            "altura" | "h" => vetor[base + 3] += escala,
            "direita" | "right" => {
                vetor[base] += escala;
                vetor[base + 2] += escala;
            }
            "base" | "bottom" => {
                vetor[base + 1] += escala;
                vetor[base + 3] += escala;
            }
            "centro_horizontal" => {
                vetor[base] += escala;
                vetor[base + 2] += escala * 0.5;
            }
            "centro_vertical" => {
                vetor[base + 1] += escala;
                vetor[base + 3] += escala * 0.5;
            }
            _ => {}
        }
    }
}

pub struct MotorEspacial {
    pub modelo: ModeloEspacial,
    anterior: Option<Vec<f64>>,
}

impl MotorEspacial {
    pub fn novo(modelo: ModeloEspacial) -> Self {
        Self {
            modelo,
            anterior: None,
        }
    }

    pub fn reencaixar(&mut self, largura: f64, altura: f64) -> ResultadoEspacial {
        let inicio = std::time::Instant::now();
        if (self.modelo.largura - largura).abs() > f64::EPSILON
            || (self.modelo.altura - altura).abs() > f64::EPSILON
        {
            self.modelo.largura = largura;
            self.modelo.altura = altura;
            for (i, no) in self.modelo.nos.iter_mut().enumerate() {
                if i == 0 {
                    no.largura = largura;
                    no.altura = altura;
                }
            }
            // Atualiza as constantes das restrições fixas do painel e
            // reconstrói os vínculos explícitos com as novas constantes.
            for r in &mut self.modelo.restricoes {
                if r.descricao == "painel.largura" {
                    r.valor = largura;
                } else if r.descricao == "painel.altura" {
                    r.valor = altura;
                }
            }
            if self.modelo.n_restricoes_padrao > 0
                && self.modelo.n_restricoes_padrao <= self.modelo.restricoes.len()
            {
                self.modelo
                    .restricoes
                    .truncate(self.modelo.n_restricoes_padrao);
                let vinculos = self.modelo.vinculos.clone();
                for v in &vinculos {
                    self.modelo.adicionar_vinculo(v);
                }
            }
        }
        let nvars = self.modelo.nos.len() * 4;
        let mut x = vec![0.0; nvars];
        for (i, no) in self.modelo.nos.iter().enumerate() {
            x[i * 4] = no.x;
            x[i * 4 + 1] = no.y;
            x[i * 4 + 2] = no.largura;
            x[i * 4 + 3] = no.altura;
        }
        if let Some(ant) = &self.anterior {
            if ant.len() == x.len() {
                x.clone_from(ant);
            }
        }
        let mut iteracoes = 0;
        // Fase 1: somente restrições obrigatórias, até estabilizar.
        for _ in 0..6000 {
            iteracoes += 1;
            for r in &self.modelo.restricoes {
                if r.prioridade == Prioridade::Obrigatorio {
                    projetar(r, &mut x, 1.0);
                }
            }
            let residuo = self.residuo_obrigatorio(&x);
            if residuo < 0.01 {
                break;
            }
        }
        // Fase 2: preferências e flexibilidades ajustam o resultado.
        for _ in 0..400 {
            iteracoes += 1;
            for r in &self.modelo.restricoes {
                if r.prioridade != Prioridade::Obrigatorio {
                    projetar(
                        r,
                        &mut x,
                        if r.prioridade == Prioridade::Preferivel {
                            0.12
                        } else {
                            0.04
                        },
                    );
                }
            }
            for r in &self.modelo.restricoes {
                if r.prioridade == Prioridade::Obrigatorio {
                    projetar(r, &mut x, 1.0);
                }
            }
        }
        // Fase 3: reparo final das obrigatórias, que sempre dominam.
        for _ in 0..6000 {
            iteracoes += 1;
            for r in &self.modelo.restricoes {
                if r.prioridade == Prioridade::Obrigatorio {
                    projetar(r, &mut x, 1.0);
                }
            }
            let residuo = self.residuo_obrigatorio(&x);
            if residuo < 0.01 {
                break;
            }
        }
        // Não negatividade é aplicada após cada fase, mas também aqui para
        // garantir que a projeção final não devolva largura/altura negativas.
        for i in 0..self.modelo.nos.len() {
            if x[i * 4 + 2] < 0.0 {
                x[i * 4 + 2] = 0.0;
            }
            if x[i * 4 + 3] < 0.0 {
                x[i * 4 + 3] = 0.0;
            }
        }
        let residuo = self.residuo_obrigatorio(&x);
        let mut nos = self.modelo.nos.clone();
        for (i, no) in nos.iter_mut().enumerate() {
            no.x = x[i * 4];
            no.y = x[i * 4 + 1];
            no.largura = x[i * 4 + 2];
            no.altura = x[i * 4 + 3];
        }
        let mut conflitos = Vec::new();
        for r in &self.modelo.restricoes {
            if r.prioridade == Prioridade::Obrigatorio {
                let v = violacao(r, &x);
                if v > 0.5 {
                    conflitos.push(ConflitoEspacial {
                        descricao: r.descricao.clone(),
                        pecas: r.pecas.clone(),
                        prioridade: r.prioridade,
                        residuo: v,
                        origem: r.origem.clone(),
                        sugestao: "reduza a rigidez da relação, aumente o espaço disponível ou revise as âncoras envolvidas".into(),
                    });
                }
            }
        }
        let mut afetadas = Vec::new();
        if let Some(ant) = &self.anterior {
            for (i, no) in nos.iter().enumerate() {
                if (ant[i * 4] - no.x).abs() > 0.5
                    || (ant[i * 4 + 1] - no.y).abs() > 0.5
                    || (ant[i * 4 + 2] - no.largura).abs() > 0.5
                    || (ant[i * 4 + 3] - no.altura).abs() > 0.5
                {
                    afetadas.push(no.nome.clone());
                }
            }
        } else {
            afetadas = nos.iter().map(|n| n.nome.clone()).collect();
        }
        self.anterior = Some(x.clone());
        // Atualiza o modelo com a solução para consultas de hit-test.
        self.modelo.nos = nos.clone();
        ResultadoEspacial {
            nos,
            conflitos,
            iteracoes,
            residuo_obrigatorio: residuo,
            pecas_afetadas: afetadas,
            tempo_ms: inicio.elapsed().as_millis(),
        }
    }
    fn residuo_obrigatorio(&self, x: &[f64]) -> f64 {
        self.modelo
            .restricoes
            .iter()
            .filter(|r| r.prioridade == Prioridade::Obrigatorio)
            .map(|r| violacao(r, x))
            .fold(0.0f64, f64::max)
    }
}

fn projetar(r: &RestricaoEspacial, x: &mut [f64], fator: f64) {
    // O resíduo assinado é essencial: usar o valor absoluto faria o solver
    // divergir em igualdades.
    let v: f64 = r
        .coeficientes
        .iter()
        .zip(x.iter())
        .map(|(c, v)| *c * *v)
        .sum::<f64>()
        - r.valor;
    let deve_projetar = match r.operador {
        OperadorEspacial::Igual => v.abs() > 1e-9,
        OperadorEspacial::MaiorIgual => v < -1e-9,
        OperadorEspacial::MenorIgual => v > 1e-9,
    };
    if !deve_projetar {
        return;
    }
    let norma: f64 = r.coeficientes.iter().map(|c| c * c).sum();
    if norma < 1e-12 {
        return;
    }
    let delta = v / norma * fator;
    for (i, c) in r.coeficientes.iter().enumerate() {
        x[i] -= delta * c;
    }
}

fn violacao(r: &RestricaoEspacial, x: &[f64]) -> f64 {
    let valor: f64 = r
        .coeficientes
        .iter()
        .zip(x)
        .map(|(c, v)| *c * *v)
        .sum::<f64>()
        - r.valor;
    match r.operador {
        OperadorEspacial::Igual => valor.abs(),
        OperadorEspacial::MaiorIgual => (-valor).max(0.0),
        OperadorEspacial::MenorIgual => valor.max(0.0),
    }
}

/// Testa qual peça está sob um ponto, em ordem de pintura (topo primeiro).
pub fn acertar(nos: &[No], x: f64, y: f64) -> Option<usize> {
    nos.iter()
        .enumerate()
        .rev()
        .find(|(_, n)| n.nome != "painel" && n.contem(x, y))
        .map(|(i, _)| i)
}

pub fn resumo_vinculos(modelo: &ModeloEspacial) -> Vec<String> {
    let mut vistos = HashSet::new();
    modelo
        .restricoes
        .iter()
        .filter(|r| vistos.insert(r.descricao.clone()))
        .map(|r| format!("{} · {}", r.prioridade.rotulo(), r.descricao))
        .collect()
}
