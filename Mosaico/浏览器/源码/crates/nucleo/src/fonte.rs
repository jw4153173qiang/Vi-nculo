//! Localização exata de trechos de código-fonte.

use std::fmt;
use std::sync::Arc;

/// Uma fonte UTF-8 carregada, com índice de linhas calculado uma única vez.
#[derive(Clone)]
pub struct Fonte {
    nome: Arc<str>,
    conteudo: Arc<str>,
    inicios_de_linha: Arc<Vec<usize>>,
}

impl Fonte {
    pub fn nova(nome: impl Into<String>, conteudo: impl Into<String>) -> Self {
        let nome: Arc<str> = nome.into().into();
        let conteudo: Arc<str> = conteudo.into().into();
        let mut inicios = vec![0usize];
        for (i, b) in conteudo.bytes().enumerate() {
            if b == b'\n' {
                inicios.push(i + 1);
            }
        }
        Self {
            nome,
            conteudo,
            inicios_de_linha: Arc::new(inicios),
        }
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }

    pub fn conteudo(&self) -> &str {
        &self.conteudo
    }

    pub fn posicao(&self, deslocamento: usize) -> Posicao {
        let mut deslocamento = deslocamento.min(self.conteudo.len());
        while !self.conteudo.is_char_boundary(deslocamento) {
            deslocamento -= 1;
        }
        let linha = match self.inicios_de_linha.binary_search(&deslocamento) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let inicio = self.inicios_de_linha[linha];
        let coluna = self.conteudo[inicio..deslocamento].chars().count();
        Posicao {
            linha: linha + 1,
            coluna: coluna + 1,
            deslocamento,
        }
    }

    /// Linha textual sem o caractere de quebra.
    pub fn linha_texto(&self, linha: usize) -> &str {
        if linha == 0 || linha > self.inicios_de_linha.len() {
            return "";
        }
        let inicio = self.inicios_de_linha[linha - 1];
        let fim = self
            .inicios_de_linha
            .get(linha)
            .copied()
            .unwrap_or(self.conteudo.len());
        self.conteudo[inicio..fim]
            .trim_end_matches('\n')
            .trim_end_matches('\r')
    }

    pub fn trecho(&self, intervalo: std::ops::Range<usize>) -> &str {
        let mut inicio = intervalo.start.min(self.conteudo.len());
        let mut fim = intervalo.end.min(self.conteudo.len());
        while inicio > 0 && !self.conteudo.is_char_boundary(inicio) {
            inicio -= 1;
        }
        while fim < self.conteudo.len() && !self.conteudo.is_char_boundary(fim) {
            fim += 1;
        }
        if fim < inicio {
            return "";
        }
        &self.conteudo[inicio..fim]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Posicao {
    /// Linha iniciada em 1.
    pub linha: usize,
    /// Coluna em caracteres Unicode, iniciada em 1.
    pub coluna: usize,
    /// Deslocamento em bytes.
    pub deslocamento: usize,
}

impl fmt::Display for Posicao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.linha, self.coluna)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Trecho {
    pub inicio: Posicao,
    pub fim: Posicao,
}

impl Trecho {
    pub fn novo(inicio: Posicao, fim: Posicao) -> Self {
        Self { inicio, fim }
    }

    pub fn vazio(posicao: Posicao) -> Self {
        Self {
            inicio: posicao,
            fim: posicao,
        }
    }
}

impl fmt::Display for Trecho {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.inicio.linha == self.fim.linha {
            write!(f, "{}:{}", self.inicio.linha, self.inicio.coluna)
        } else {
            write!(
                f,
                "{}-{}:{}",
                self.inicio.linha, self.fim.linha, self.fim.coluna
            )
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn localiza_caracteres_acentuados_por_caractere_nao_por_byte() {
        let fonte = Fonte::nova("teste.vin", "fato ação ≡ «olá».\nrevelar ação.");
        assert_eq!(fonte.posicao(6).coluna, 7);
        assert_eq!(fonte.posicao(27).linha, 2);
        assert_eq!(fonte.linha_texto(1), "fato ação ≡ «olá».");
    }
}
