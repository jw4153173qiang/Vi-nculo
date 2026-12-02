//! Diagnósticos tipados, estáveis e em português.

use crate::fonte::Trecho;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gravidade {
    Erro,
    Aviso,
    Informacao,
}

impl Gravidade {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Erro => "erro",
            Self::Aviso => "aviso",
            Self::Informacao => "informação",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Nota {
    pub mensagem: String,
    pub trecho: Option<Trecho>,
}

impl Nota {
    pub fn nova(mensagem: impl Into<String>) -> Self {
        Self {
            mensagem: mensagem.into(),
            trecho: None,
        }
    }

    pub fn no_trecho(mut self, trecho: Trecho) -> Self {
        self.trecho = Some(trecho);
        self
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostico {
    pub codigo: &'static str,
    pub gravidade: Gravidade,
    pub mensagem: String,
    pub trecho: Option<Trecho>,
    pub notas: Vec<Nota>,
}

impl Diagnostico {
    pub fn erro(codigo: &'static str, mensagem: impl Into<String>) -> Self {
        Self {
            codigo,
            gravidade: Gravidade::Erro,
            mensagem: mensagem.into(),
            trecho: None,
            notas: Vec::new(),
        }
    }

    pub fn aviso(codigo: &'static str, mensagem: impl Into<String>) -> Self {
        Self {
            codigo,
            gravidade: Gravidade::Aviso,
            mensagem: mensagem.into(),
            trecho: None,
            notas: Vec::new(),
        }
    }

    pub fn no_trecho(mut self, trecho: Trecho) -> Self {
        self.trecho = Some(trecho);
        self
    }

    pub fn com_nota(mut self, nota: Nota) -> Self {
        self.notas.push(nota);
        self
    }

    pub fn renderizar(&self, fonte: Option<&crate::fonte::Fonte>) -> String {
        let mut saida = String::new();
        let local = self
            .trecho
            .as_ref()
            .map(|t| t.to_string())
            .unwrap_or_else(|| "?".to_string());
        saida.push_str(&format!(
            "{}[{}] em {}: {}\n",
            self.gravidade.rotulo(),
            self.codigo,
            local,
            self.mensagem
        ));
        if let (Some(trecho), Some(fonte)) = (&self.trecho, fonte) {
            let linha = fonte.linha_texto(trecho.inicio.linha);
            saida.push_str(&format!("  {} | {}\n", trecho.inicio.linha, linha));
            let prefixo = format!("  {} | ", trecho.inicio.linha);
            let mut seta = String::new();
            for _ in 1..trecho.inicio.coluna {
                seta.push(' ');
            }
            let largura = if trecho.fim.linha == trecho.inicio.linha {
                trecho
                    .fim
                    .coluna
                    .saturating_sub(trecho.inicio.coluna)
                    .max(1)
            } else {
                1
            };
            for _ in 0..largura {
                seta.push('^');
            }
            saida.push_str(&format!(
                "{}{}\n",
                " ".repeat(prefixo.chars().count()),
                seta
            ));
        }
        for nota in &self.notas {
            saida.push_str(&format!("  nota: {}", nota.mensagem));
            if let Some(t) = &nota.trecho {
                saida.push_str(&format!(" ({t})"));
            }
            saida.push('\n');
        }
        saida
    }
}

impl fmt::Display for Diagnostico {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}[{}]: {}",
            self.gravidade.rotulo(),
            self.codigo,
            self.mensagem
        )
    }
}

pub type Resultado<T> = Result<T, Vec<Diagnostico>>;

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fonte::Fonte;

    #[test]
    fn renderiza_diagnostico_com_linha() {
        let fonte = Fonte::nova("x.vin", "valor a := 1.\nvalor b := @.");
        let d = Diagnostico::erro("VIN001", "caractere inválido")
            .no_trecho(Trecho::novo(fonte.posicao(24), fonte.posicao(25)));
        let texto = d.renderizar(Some(&fonte));
        assert!(texto.contains("valor b :="), "{texto}");
        assert!(texto.contains("^"), "{texto}");
    }
}
