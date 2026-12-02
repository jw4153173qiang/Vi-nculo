//! Formato binário .mosaib.
//!
//! O recurso contém a árvore de peças já compilada, propriedades visuais,
//! restrições espaciais e aparências. Não contém HTML, CSS, JavaScript nem
//! código-fonte de outra linguagem. O cabeçalho tem versão e CRC32; a carga é
//! lida com limites explícitos para evitar alocações arbitrárias.

use crate::ast::*;
use crate::espaco::{ModeloEspacial, No, RestricaoEspacial};
use nucleo::{Posicao, Trecho};
use std::collections::{BTreeMap, HashMap};

const MAGIA: &[u8; 8] = b"MOSAIB\x00\x01";
const VERSAO: u32 = 1;

#[derive(Debug, Clone)]
pub struct RecursoVisual {
    pub nome: String,
    pub largura: f64,
    pub altura: f64,
    pub nos: Vec<No>,
    pub restricoes: Vec<RestricaoEspacial>,
    pub aparencias: Vec<Aparencia>,
}

impl RecursoVisual {
    pub fn de_painel(painel: &Painel, programa: &ProgramaMosaico, modelo: &ModeloEspacial) -> Self {
        Self {
            nome: painel.nome.clone(),
            largura: modelo.largura,
            altura: modelo.altura,
            nos: modelo.nos.clone(),
            restricoes: modelo.restricoes.clone(),
            aparencias: programa.aparencias.clone(),
        }
    }

    pub fn em_modelo(&self) -> ModeloEspacial {
        let mut modelo = ModeloEspacial {
            largura: self.largura,
            altura: self.altura,
            nos: self.nos.clone(),
            indice: HashMap::new(),
            restricoes: self.restricoes.clone(),
            avisos: Vec::new(),
            vinculos: Vec::new(),
            n_restricoes_padrao: self.restricoes.len(),
        };
        for (i, no) in modelo.nos.iter().enumerate() {
            modelo.indice.insert(no.nome.clone(), i);
        }
        modelo
    }
}

pub fn codificar(r: &RecursoVisual) -> Vec<u8> {
    let mut p = Vec::new();
    texto(&mut p, &r.nome);
    f64v(&mut p, r.largura);
    f64v(&mut p, r.altura);
    u32v(&mut p, r.nos.len() as u32);
    for no in &r.nos {
        texto(&mut p, &no.nome);
        u32v(&mut p, no.pai.map(|x| x as u32).unwrap_or(u32::MAX));
        f64v(&mut p, no.x);
        f64v(&mut p, no.y);
        f64v(&mut p, no.largura);
        f64v(&mut p, no.altura);
        u32v(&mut p, no.profundidade as u32);
        texto(&mut p, no.estilo.as_deref().unwrap_or(""));
        texto(&mut p, no.texto.as_deref().unwrap_or(""));
        texto(&mut p, &no.tipo);
        u8v(&mut p, no.corte as u8);
        u32v(&mut p, no.propriedades.len() as u32);
        for (k, v) in &no.propriedades {
            texto(&mut p, k);
            valor(&mut p, v);
        }
    }
    u32v(&mut p, r.restricoes.len() as u32);
    for c in &r.restricoes {
        u32v(&mut p, c.coeficientes.len() as u32);
        for v in &c.coeficientes {
            f64v(&mut p, *v);
        }
        f64v(&mut p, c.valor);
        u8v(
            &mut p,
            match c.operador {
                OperadorEspacial::Igual => 0,
                OperadorEspacial::MaiorIgual => 1,
                OperadorEspacial::MenorIgual => 2,
            },
        );
        u8v(
            &mut p,
            match c.prioridade {
                Prioridade::Obrigatorio => 0,
                Prioridade::Preferivel => 1,
                Prioridade::Flexivel => 2,
            },
        );
        texto(&mut p, &c.descricao);
        u32v(&mut p, c.pecas.len() as u32);
        for peca in &c.pecas {
            texto(&mut p, peca);
        }
        u32v(&mut p, c.origem.inicio.linha as u32);
        u32v(&mut p, c.origem.inicio.coluna as u32);
    }
    u32v(&mut p, r.aparencias.len() as u32);
    for ap in &r.aparencias {
        texto(&mut p, &ap.nome);
        u32v(&mut p, ap.propriedades.len() as u32);
        for prop in &ap.propriedades {
            texto(&mut p, &prop.nome);
            valor(&mut p, &prop.valor);
        }
        u32v(&mut p, ap.estados.len() as u32);
        for (nome, props) in &ap.estados {
            texto(&mut p, nome);
            u32v(&mut p, props.len() as u32);
            for prop in props {
                texto(&mut p, &prop.nome);
                valor(&mut p, &prop.valor);
            }
        }
    }
    let mut saida = Vec::new();
    saida.extend_from_slice(MAGIA);
    saida.extend_from_slice(&VERSAO.to_le_bytes());
    saida.extend_from_slice(&(p.len() as u32).to_le_bytes());
    saida.extend_from_slice(&crc32(&p).to_le_bytes());
    saida.extend_from_slice(&p);
    saida
}

pub fn descodificar(bytes: &[u8]) -> Result<RecursoVisual, String> {
    if bytes.len() < 20 {
        return Err("recurso .mosaib truncado".into());
    }
    if &bytes[..8] != MAGIA {
        return Err("assinatura .mosaib inválida".into());
    }
    let versao = u32le(&bytes[8..12]);
    if versao != VERSAO {
        return Err(format!("versão .mosaib não suportada: {versao}"));
    }
    let n = u32le(&bytes[12..16]) as usize;
    let crc = u32le(&bytes[16..20]);
    if n > bytes.len().saturating_sub(20) || n > 64 * 1024 * 1024 {
        return Err("tamanho de carga .mosaib inválido".into());
    }
    let carga = &bytes[20..20 + n];
    if crc32(carga) != crc {
        return Err("CRC .mosaib não confere".into());
    }
    let mut l = Leitor { b: carga, p: 0 };
    let nome = l.texto()?;
    let largura = l.f64v()?;
    let altura = l.f64v()?;
    let n_nos = l.u32v()? as usize;
    if n_nos > 100_000 {
        return Err("número de nós excessivo".into());
    }
    let mut nos = Vec::with_capacity(n_nos);
    for _ in 0..n_nos {
        let nome = l.texto()?;
        let pai = l.u32v()?;
        let x = l.f64v()?;
        let y = l.f64v()?;
        let largura = l.f64v()?;
        let altura = l.f64v()?;
        let profundidade = l.u32v()? as usize;
        let estilo = l.texto()?;
        let texto = l.texto()?;
        let tipo = l.texto()?;
        let corte = l.u8v()? != 0;
        let n_props = l.u32v()? as usize;
        if n_props > 10_000 {
            return Err("propriedades excessivas".into());
        }
        let mut propriedades = BTreeMap::new();
        for _ in 0..n_props {
            propriedades.insert(l.texto()?, l.valor()?);
        }
        nos.push(No {
            nome,
            pai: if pai == u32::MAX {
                None
            } else {
                Some(pai as usize)
            },
            filhos: Vec::new(),
            x,
            y,
            largura,
            altura,
            profundidade,
            propriedades,
            estilo: if estilo.is_empty() {
                None
            } else {
                Some(estilo)
            },
            texto: if texto.is_empty() { None } else { Some(texto) },
            tipo,
            corte,
        });
    }
    let n_res = l.u32v()? as usize;
    if n_res > 1_000_000 {
        return Err("restrições excessivas".into());
    }
    let mut restricoes = Vec::with_capacity(n_res);
    for _ in 0..n_res {
        let n_coef = l.u32v()? as usize;
        if n_coef > 100_000 {
            return Err("coeficientes excessivos".into());
        }
        let mut coeficientes = Vec::with_capacity(n_coef);
        for _ in 0..n_coef {
            coeficientes.push(l.f64v()?);
        }
        let valor = l.f64v()?;
        let operador = match l.u8v()? {
            0 => OperadorEspacial::Igual,
            1 => OperadorEspacial::MaiorIgual,
            2 => OperadorEspacial::MenorIgual,
            _ => return Err("operador espacial inválido".into()),
        };
        let prioridade = match l.u8v()? {
            0 => Prioridade::Obrigatorio,
            1 => Prioridade::Preferivel,
            2 => Prioridade::Flexivel,
            _ => return Err("prioridade espacial inválida".into()),
        };
        let descricao = l.texto()?;
        let n_pecas = l.u32v()? as usize;
        if n_pecas > 100_000 {
            return Err("lista de peças excessiva".into());
        }
        let mut pecas = Vec::with_capacity(n_pecas);
        for _ in 0..n_pecas {
            pecas.push(l.texto()?);
        }
        let linha = l.u32v()? as usize;
        let coluna = l.u32v()? as usize;
        restricoes.push(RestricaoEspacial {
            coeficientes,
            valor,
            operador,
            prioridade,
            descricao,
            pecas,
            origem: Trecho::novo(
                Posicao {
                    linha,
                    coluna,
                    deslocamento: 0,
                },
                Posicao {
                    linha,
                    coluna,
                    deslocamento: 0,
                },
            ),
        });
    }
    let n_ap = l.u32v()? as usize;
    if n_ap > 100_000 {
        return Err("aparências excessivas".into());
    }
    let mut aparencias = Vec::with_capacity(n_ap);
    for _ in 0..n_ap {
        let nome = l.texto()?;
        let n_props = l.u32v()? as usize;
        let mut propriedades = Vec::with_capacity(n_props);
        for _ in 0..n_props {
            propriedades.push(Propriedade {
                nome: l.texto()?,
                valor: l.valor()?,
                trecho: vazio(),
            });
        }
        let n_estados = l.u32v()? as usize;
        let mut estados = Vec::with_capacity(n_estados);
        for _ in 0..n_estados {
            let nome_estado = l.texto()?;
            let n = l.u32v()? as usize;
            let mut props = Vec::with_capacity(n);
            for _ in 0..n {
                props.push(Propriedade {
                    nome: l.texto()?,
                    valor: l.valor()?,
                    trecho: vazio(),
                });
            }
            estados.push((nome_estado, props));
        }
        aparencias.push(Aparencia {
            nome,
            propriedades,
            estados,
            trecho: vazio(),
        });
    }
    if l.p != carga.len() {
        return Err("bytes excedentes na carga .mosaib".into());
    }
    Ok(RecursoVisual {
        nome,
        largura,
        altura,
        nos,
        restricoes,
        aparencias,
    })
}

fn u32le(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

fn vazio() -> Trecho {
    Trecho::vazio(Posicao {
        linha: 1,
        coluna: 1,
        deslocamento: 0,
    })
}

fn texto(s: &mut Vec<u8>, v: &str) {
    u32v(s, v.len() as u32);
    s.extend_from_slice(v.as_bytes());
}
fn u32v(s: &mut Vec<u8>, v: u32) {
    s.extend_from_slice(&v.to_le_bytes());
}
fn u8v(s: &mut Vec<u8>, v: u8) {
    s.push(v);
}
fn f64v(s: &mut Vec<u8>, v: f64) {
    s.extend_from_slice(&v.to_bits().to_le_bytes());
}

fn valor(s: &mut Vec<u8>, v: &ValorVisual) {
    match v {
        ValorVisual::Texto(x) => {
            u8v(s, 0);
            texto(s, x);
        }
        ValorVisual::Numero(x) => {
            u8v(s, 1);
            f64v(s, *x);
        }
        ValorVisual::Cor(r, g, b, a) => {
            u8v(s, 2);
            s.extend_from_slice(&[*r, *g, *b, *a]);
        }
        ValorVisual::Tupla(vs) => {
            u8v(s, 3);
            u32v(s, vs.len() as u32);
            for x in vs {
                f64v(s, *x);
            }
        }
        ValorVisual::Ident(x) => {
            u8v(s, 4);
            texto(s, x);
        }
        ValorVisual::Logico(x) => {
            u8v(s, 5);
            u8v(s, *x as u8);
        }
        ValorVisual::Vazio => u8v(s, 6),
    }
}

struct Leitor<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Leitor<'a> {
    fn u32v(&mut self) -> Result<u32, String> {
        if self.p + 4 > self.b.len() {
            return Err("fim inesperado do .mosaib".into());
        }
        let v = u32::from_le_bytes(self.b[self.p..self.p + 4].try_into().unwrap());
        self.p += 4;
        Ok(v)
    }
    fn u8v(&mut self) -> Result<u8, String> {
        if self.p >= self.b.len() {
            return Err("fim inesperado do .mosaib".into());
        }
        let v = self.b[self.p];
        self.p += 1;
        Ok(v)
    }
    fn f64v(&mut self) -> Result<f64, String> {
        if self.p + 8 > self.b.len() {
            return Err("fim inesperado do .mosaib".into());
        }
        let v = f64::from_le_bytes(self.b[self.p..self.p + 8].try_into().unwrap());
        self.p += 8;
        if !v.is_finite() {
            return Err("número não finito no .mosaib".into());
        }
        Ok(v)
    }
    fn texto(&mut self) -> Result<String, String> {
        let n = self.u32v()? as usize;
        if n > 8 * 1024 * 1024 || self.p + n > self.b.len() {
            return Err("texto inválido no .mosaib".into());
        }
        let s = std::str::from_utf8(&self.b[self.p..self.p + n])
            .map_err(|_| "texto não UTF-8 no .mosaib".to_string())?
            .to_string();
        self.p += n;
        Ok(s)
    }
    fn valor(&mut self) -> Result<ValorVisual, String> {
        match self.u8v()? {
            0 => Ok(ValorVisual::Texto(self.texto()?)),
            1 => Ok(ValorVisual::Numero(self.f64v()?)),
            2 => {
                if self.p + 4 > self.b.len() {
                    return Err("cor truncada".into());
                }
                let c = &self.b[self.p..self.p + 4];
                self.p += 4;
                Ok(ValorVisual::Cor(c[0], c[1], c[2], c[3]))
            }
            3 => {
                let n = self.u32v()? as usize;
                if n > 100_000 {
                    return Err("tupla excessiva".into());
                }
                let mut vs = Vec::with_capacity(n);
                for _ in 0..n {
                    vs.push(self.f64v()?);
                }
                Ok(ValorVisual::Tupla(vs))
            }
            4 => Ok(ValorVisual::Ident(self.texto()?)),
            5 => Ok(ValorVisual::Logico(self.u8v()? != 0)),
            6 => Ok(ValorVisual::Vazio),
            _ => Err("valor visual desconhecido".into()),
        }
    }
}

fn crc32(dados: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in dados {
        crc ^= b as u32;
        for _ in 0..8 {
            let mascara = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mascara);
        }
    }
    !crc
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta() {
        let r = RecursoVisual {
            nome: "Teste".into(),
            largura: 100.0,
            altura: 80.0,
            nos: vec![],
            restricoes: vec![],
            aparencias: vec![],
        };
        let b = codificar(&r);
        let d = descodificar(&b).unwrap();
        assert_eq!(d.nome, "Teste");
        assert_eq!(d.largura, 100.0);
    }

    #[test]
    fn rejeita_corrupcao() {
        let r = RecursoVisual {
            nome: "Teste".into(),
            largura: 100.0,
            altura: 80.0,
            nos: vec![],
            restricoes: vec![],
            aparencias: vec![],
        };
        let mut b = codificar(&r);
        let n = b.len();
        b[n - 1] ^= 0xff;
        assert!(descodificar(&b).is_err());
    }
}
