//! Renderização nativa de um painel Mosaico já resolvido.
//!
//! Todas as formas são rasterizadas pelo próprio Mosaico. Nenhum DOM, CSS,
//! HTML, WebView ou biblioteca de gráficos web participa do caminho.

use crate::ast::*;
use crate::desenho::{Pixmap, Rgba};
use crate::espaco::{No, ResultadoEspacial};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Renderizacao {
    pub pixmap: Pixmap,
    pub nos_desenhados: usize,
    pub textos_desenhados: usize,
    pub pixels_alterados: u64,
}

struct Contexto<'a> {
    aparencias: &'a BTreeMap<String, &'a Aparencia>,
}

impl<'a> Contexto<'a> {
    fn propriedade(&self, no: &No, chave: &str) -> Option<ValorVisual> {
        if let Some(v) = no.propriedades.get(chave) {
            return Some(v.clone());
        }
        let estilo = no.estilo.as_ref()?;
        let ap = self.aparencias.get(estilo)?;
        ap.propriedades
            .iter()
            .rev()
            .find(|p| p.nome == chave)
            .map(|p| p.valor.clone())
    }

    fn cor(&self, no: &No, chave: &str, padrao: Rgba) -> Rgba {
        self.propriedade(no, chave)
            .and_then(|v| v.como_cor())
            .map(|(r, g, b, a)| Rgba(r, g, b, a))
            .unwrap_or(padrao)
    }

    fn numero(&self, no: &No, chave: &str, padrao: f64) -> f64 {
        self.propriedade(no, chave)
            .and_then(|v| v.como_numero())
            .unwrap_or(padrao)
    }

    fn texto(&self, no: &No, chave: &str) -> Option<String> {
        self.propriedade(no, chave)
            .and_then(|v| v.como_texto().map(str::to_string))
    }

    fn logico(&self, no: &No, chave: &str, padrao: bool) -> bool {
        match self.propriedade(no, chave) {
            Some(ValorVisual::Logico(b)) => b,
            _ => padrao,
        }
    }
}

pub fn renderizar(
    programa: &ProgramaMosaico,
    resultado: &ResultadoEspacial,
    largura: u32,
    altura: u32,
) -> Renderizacao {
    let mut mapa = BTreeMap::new();
    for ap in &programa.aparencias {
        mapa.insert(ap.nome.clone(), ap);
    }
    let ctx = Contexto { aparencias: &mapa };
    let fundo = resultado
        .nos
        .first()
        .map(|n| ctx.cor(n, "fundo", Rgba(246, 248, 251, 255)))
        .unwrap_or(Rgba(246, 248, 251, 255));
    let mut pix = Pixmap::novo(largura, altura, fundo);
    let mut nos_desenhados = 0usize;
    let mut textos = 0usize;
    // Ordem de árvore: pais antes de filhos.
    for (i, no) in resultado.nos.iter().enumerate() {
        if i == 0 {
            continue;
        }
        desenhar_no(
            &mut pix,
            &ctx,
            no,
            resultado,
            &mut nos_desenhados,
            &mut textos,
        );
    }
    let pixels_alterados = pix
        .pixels
        .chunks_exact(4)
        .filter(|p| !(p[0] == fundo.0 && p[1] == fundo.1 && p[2] == fundo.2 && p[3] == fundo.3))
        .count() as u64;
    Renderizacao {
        pixmap: pix,
        nos_desenhados,
        textos_desenhados: textos,
        pixels_alterados,
    }
}

fn desenhar_no(
    pix: &mut Pixmap,
    ctx: &Contexto,
    no: &No,
    resultado: &ResultadoEspacial,
    nos_desenhados: &mut usize,
    textos: &mut usize,
) {
    if no.largura <= 0.0 || no.altura <= 0.0 {
        return;
    }
    let x = no.x.round() as i32;
    let y = no.y.round() as i32;
    let w = no.largura.round() as i32;
    let h = no.altura.round() as i32;
    if w <= 0 || h <= 0 {
        return;
    }
    let _clip_pai = no
        .pai
        .and_then(|p| resultado.nos.get(p))
        .map(|p| {
            (
                p.x.round() as i32,
                p.y.round() as i32,
                p.largura.round() as i32,
                p.altura.round() as i32,
            )
        })
        .unwrap_or((0, 0, pix.largura as i32, pix.altura as i32));
    let raio = ctx.numero(no, "raio", 0.0).max(0.0) as i32;
    let sem_fundo = ctx.logico(no, "sem_fundo", false);
    let sombra = ctx.logico(no, "sombra", false) && !sem_fundo;
    if sombra {
        pix.retangulo_arredondado(x + 3, y + 4, w, h, raio, Rgba(15, 23, 42, 28));
    }
    let eh_botao = matches!(no.tipo.as_str(), "botão" | "botao");
    let eh_entrada = matches!(
        no.tipo.as_str(),
        "entrada" | "senha" | "pesquisa" | "área_texto" | "area_texto"
    );
    let fundo_padrao = if eh_botao {
        Rgba(15, 118, 110, 255)
    } else if no.depth() == 1 {
        Rgba(255, 255, 255, 255)
    } else {
        Rgba(255, 255, 255, 255)
    };
    let fundo = ctx.cor(no, "fundo", fundo_padrao);
    if !sem_fundo {
        pix.retangulo_arredondado(x, y, w, h, raio, fundo);
    }
    if !sem_fundo && ctx.logico(no, "gradiente", false) {
        for i in 0..h / 2 {
            let a = (18.0 * (1.0 - i as f64 / (h as f64 / 2.0).max(1.0))) as u8;
            pix.retangulo(x + 1, y + i, w - 2, 1, Rgba(255, 255, 255, a));
        }
    }
    let foco = matches!(
        no.propriedades.get("_foco"),
        Some(ValorVisual::Logico(true))
    );
    let borda = if foco {
        Rgba(13, 148, 136, 255)
    } else {
        ctx.cor(
            no,
            "borda",
            if eh_entrada || eh_botao {
                Rgba(203, 213, 225, 255)
            } else {
                Rgba(226, 232, 240, 255)
            },
        )
    };
    let esp = ctx.numero(no, "espessura_borda", if eh_entrada { 1.0 } else { 1.0 }) as i32;
    if !sem_fundo && esp > 0 {
        pix.contorno_retangulo(x, y, w, h, esp, borda);
    }
    if no.tipo == "barra_lateral" {
        pix.retangulo(x + w - 1, y, 1, h, Rgba(226, 232, 240, 255));
    }
    let texto = no.texto.clone().or_else(|| ctx.texto(no, "texto"));
    if let Some(t) = texto {
        let t = t.as_str();
        let cor = ctx.cor(
            no,
            "frente",
            if eh_botao {
                Rgba::BRANCO
            } else {
                Rgba(15, 23, 42, 255)
            },
        );
        let tamanho = ctx.numero(no, "tamanho_fonte", if eh_botao { 15.0 } else { 15.0 });
        let escala = ((tamanho / 7.0).round() as i32).max(1);
        let negrito = ctx.logico(no, "negrito", eh_botao);
        let margem = ctx.numero(no, "margem_interna", 14.0) as i32;
        let alinhamento_owned = ctx.texto(no, "alinhamento");
        let alinhamento = alinhamento_owned.as_deref().unwrap_or("esquerda");
        let largura_texto = crate::fonte::largura_texto(t, escala);
        let tx = match alinhamento {
            "centro" | "center" => x + (w - largura_texto) / 2,
            "direita" | "right" => x + w - margem - largura_texto,
            _ => x + margem,
        };
        let ty = if no.tipo == "tabela" {
            y + 12
        } else if t.contains('\n') {
            y + margem
        } else {
            y + (h - 7 * escala) / 2
        };
        let clip = (x + 1, y + 1, w - 2, h - 2);
        pix.texto(tx.max(x + 2), ty, t, cor, escala, negrito, Some(clip));
        if foco {
            let cursor_x = tx + largura_texto + 2;
            pix.retangulo(cursor_x, ty, 2, 7 * escala, Rgba(13, 148, 136, 255));
        }
        *textos += 1;
    }
    // Conteúdo de tabela: cabeçalho e linhas simples.
    if no.tipo == "tabela" {
        let colunas = ctx
            .propriedade(no, "colunas")
            .and_then(|v| match v {
                ValorVisual::Texto(s) => Some(s.split('|').map(str::to_string).collect::<Vec<_>>()),
                _ => None,
            })
            .unwrap_or_else(|| vec!["CÓDIGO".into(), "NOME".into(), "QUANTIDADE".into()]);
        let linhas = ctx.numero(no, "linhas", 5.0).max(0.0) as usize;
        let linha_h = 34;
        let col_w = w / colunas.len().max(1) as i32;
        for (i, c) in colunas.iter().enumerate() {
            let cor = Rgba(71, 85, 105, 255);
            pix.texto(
                x + i as i32 * col_w + 12,
                y + 44,
                c,
                cor,
                1,
                true,
                Some((x + 1, y + 1, w - 2, h - 2)),
            );
        }
        pix.retangulo(x, y + 64, w, 1, Rgba(226, 232, 240, 255));
        for i in 0..linhas {
            let ly = y + 66 + i as i32 * linha_h;
            if ly + linha_h > y + h {
                break;
            }
            if i % 2 == 1 {
                pix.retangulo(x + 1, ly, w - 2, linha_h, Rgba(248, 250, 252, 255));
            }
            for j in 0..colunas.len() {
                let exemplo = format!("{}{:02}", (b'A' + (j as u8 % 26)) as char, i + 1);
                pix.texto(
                    x + j as i32 * col_w + 12,
                    ly + 12,
                    &exemplo,
                    Rgba(51, 65, 85, 255),
                    1,
                    false,
                    Some((x + 1, ly, w - 2, linha_h)),
                );
            }
        }
    }
    // Indicador de status simples para tipos de cartão.
    if no.tipo == "cartão" || no.tipo == "cartao" {
        pix.retangulo_arredondado(x + 16, y + 16, 4, h - 32, 2, Rgba(13, 148, 136, 255));
    }
    *nos_desenhados += 1;
}

impl No {
    fn depth(&self) -> usize {
        self.profundidade
    }
}
