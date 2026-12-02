//! Léxico independente do Mosaico.

use nucleo::{Diagnostico, Fonte, Trecho};

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Ident(String),
    Numero(f64),
    Texto(String),
    Bloco(String),
    Atribuicao,
    Igualdade,
    Mais,
    Menos,
    Vezes,
    Dividir,
    MaiorIgual,
    MenorIgual,
    Maior,
    Menor,
    Ponto,
    DoisPontos,
    PontoEVirgula,
    Virgula,
    AbreAngular,
    FechaAngular,
    AbreColchete,
    FechaColchete,
    Losango,
    Quadrado,
    NovaLinha,
    Fim,
}

impl Token {
    pub fn descricao(&self) -> String {
        format!("{:?}", self)
    }
}

#[derive(Debug, Clone)]
pub struct Lexema {
    pub token: Token,
    pub trecho: Trecho,
}

pub struct Lexer<'a> {
    fonte: &'a Fonte,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn novo(fonte: &'a Fonte) -> Self {
        Self {
            fonte,
            bytes: fonte.conteudo().as_bytes(),
            pos: 0,
        }
    }

    pub fn analisar(mut self) -> Result<Vec<Lexema>, Vec<Diagnostico>> {
        let mut saida = Vec::new();
        loop {
            if self.pos >= self.bytes.len() {
                let p = self.fonte.posicao(self.pos);
                saida.push(Lexema {
                    token: Token::Fim,
                    trecho: Trecho::vazio(p),
                });
                break;
            }
            let c = self.avancar_char();
            let inicio = self.pos - c.len_utf8();
            let token = match c {
                '\n' => Token::NovaLinha,
                '\r' => {
                    if self.bytes.get(self.pos) == Some(&b'\n') {
                        self.pos += 1;
                    }
                    Token::NovaLinha
                }
                ' ' | '\t' => continue,
                '#' => {
                    while let Some(&b) = self.bytes.get(self.pos) {
                        if b == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                    continue;
                }
                '/' if self.bytes.get(self.pos) == Some(&b'/') => {
                    while let Some(&b) = self.bytes.get(self.pos) {
                        if b == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                    continue;
                }
                '≔' => Token::Atribuicao,
                ':' if self.bytes.get(self.pos) == Some(&b'=') => {
                    self.pos += 1;
                    Token::Atribuicao
                }
                '≡' => Token::Igualdade,
                '=' => {
                    if self.bytes.get(self.pos) == Some(&b'=') {
                        self.pos += 1;
                    }
                    Token::Igualdade
                }
                '+' => Token::Mais,
                '-' | '−' => Token::Menos,
                '*' | '×' => Token::Vezes,
                '/' | '÷' => Token::Dividir,
                '≥' => Token::MaiorIgual,
                '≤' => Token::MenorIgual,
                '>' => Token::Maior,
                '<' => Token::Menor,
                '.' => Token::Ponto,
                ':' => Token::DoisPontos,
                ';' => Token::PontoEVirgula,
                ',' => Token::Virgula,
                '⟨' => Token::AbreAngular,
                '⟩' => Token::FechaAngular,
                '[' => Token::AbreColchete,
                ']' => Token::FechaColchete,
                '◇' => Token::Losango,
                '▫' => Token::Quadrado,
                '«' => match self.ler_texto_ou_bloco() {
                    Ok(t) => t,
                    Err(d) => return Err(vec![d]),
                },
                '"' => match self.ler_texto_ascii() {
                    Ok(t) => t,
                    Err(d) => return Err(vec![d]),
                },
                c if c.is_ascii_digit() => match self.ler_numero(inicio, c) {
                    Ok(t) => t,
                    Err(d) => return Err(vec![d]),
                },
                c if c.is_alphabetic() || c == '_' => {
                    let mut s = String::from(c);
                    while self.pos < self.bytes.len() {
                        let ch = std::str::from_utf8(&self.bytes[self.pos..])
                            .ok()
                            .and_then(|s| s.chars().next())
                            .unwrap();
                        if ch.is_alphanumeric()
                            || ch == '_'
                            || (0x0300..=0x036F).contains(&(ch as u32))
                        {
                            s.push(ch);
                            self.pos += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    Token::Ident(nucleo::identificador_normalizado(&s))
                }
                outro => {
                    return Err(vec![Diagnostico::erro(
                        "MOS001",
                        format!("caractere inválido «{outro}»"),
                    )
                    .no_trecho(self.trecho(inicio, self.pos))])
                }
            };
            let fim = self.pos;
            saida.push(Lexema {
                token,
                trecho: self.trecho(inicio, fim),
            });
        }
        Ok(saida)
    }

    fn ler_numero(&mut self, inicio: usize, primeiro: char) -> Result<Token, Diagnostico> {
        let mut s = String::from(primeiro);
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_digit() {
                s.push(b as char);
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.bytes.get(self.pos) == Some(&b',')
            && self
                .bytes
                .get(self.pos + 1)
                .map(|b| b.is_ascii_digit())
                .unwrap_or(false)
        {
            s.push('.');
            self.pos += 1;
            while let Some(&b) = self.bytes.get(self.pos) {
                if b.is_ascii_digit() {
                    s.push(b as char);
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        s.parse::<f64>().map(Token::Numero).map_err(|_| {
            Diagnostico::erro("MOS002", "número inválido").no_trecho(self.trecho(inicio, self.pos))
        })
    }

    fn ler_texto_ou_bloco(&mut self) -> Result<Token, Diagnostico> {
        let inicio = self.pos;
        let mut s = String::new();
        while self.pos < self.bytes.len() {
            let c = self.avancar_char();
            if c == '»' {
                return Ok(if s.contains('\n') {
                    Token::Bloco(s)
                } else {
                    Token::Texto(s)
                });
            }
            if c == '\\' {
                let prox = self.avancar_char();
                s.push(match prox {
                    'n' => '\n',
                    't' => '\t',
                    '»' => '»',
                    '\\' => '\\',
                    outro => outro,
                });
            } else {
                s.push(c);
            }
        }
        Err(Diagnostico::erro("MOS003", "texto não fechado")
            .no_trecho(self.trecho(inicio, self.pos)))
    }

    fn ler_texto_ascii(&mut self) -> Result<Token, Diagnostico> {
        let inicio = self.pos;
        let mut s = String::new();
        while self.pos < self.bytes.len() {
            let c = self.avancar_char();
            if c == '"' {
                return Ok(Token::Texto(s));
            }
            if c == '\\' {
                let prox = self.avancar_char();
                s.push(match prox {
                    'n' => '\n',
                    't' => '\t',
                    '"' => '"',
                    '\\' => '\\',
                    outro => outro,
                });
            } else {
                s.push(c);
            }
        }
        Err(Diagnostico::erro("MOS003", "texto não fechado")
            .no_trecho(self.trecho(inicio, self.pos)))
    }

    fn avancar_char(&mut self) -> char {
        let s = std::str::from_utf8(&self.bytes[self.pos..]).expect("UTF-8");
        let c = s.chars().next().expect("fim");
        self.pos += c.len_utf8();
        c
    }

    fn trecho(&self, a: usize, b: usize) -> Trecho {
        Trecho::novo(self.fonte.posicao(a), self.fonte.posicao(b))
    }
}
