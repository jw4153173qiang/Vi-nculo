//! Parser independente do Mosaico.

use crate::ast::*;
use crate::lexico::{Lexema, Lexer, Token};
use nucleo::{Fonte, Trecho};

#[derive(Debug, Clone)]
pub struct ErroMosaico {
    pub codigo: &'static str,
    pub mensagem: String,
    pub trecho: Trecho,
}

pub struct Parser<'a> {
    fonte: &'a Fonte,
    tokens: Vec<Lexema>,
    pos: usize,
    erros: Vec<ErroMosaico>,
}

impl<'a> Parser<'a> {
    pub fn novo(fonte: &'a Fonte) -> Result<Self, Vec<ErroMosaico>> {
        let tokens = Lexer::novo(fonte).analisar().map_err(|ds| {
            ds.into_iter()
                .map(|d| ErroMosaico {
                    codigo: "MOS003",
                    mensagem: d.mensagem,
                    trecho: d.trecho.unwrap_or_else(|| Trecho::vazio(fonte.posicao(0))),
                })
                .collect::<Vec<_>>()
        })?;
        Ok(Self {
            fonte,
            tokens,
            pos: 0,
            erros: Vec::new(),
        })
    }

    pub fn analisar(mut self) -> Result<ProgramaMosaico, Vec<ErroMosaico>> {
        let mut paineis = Vec::new();
        let mut aparencias = Vec::new();
        while !self.fim() {
            self.pular_linhas();
            if self.fim() {
                break;
            }
            let trecho = self.trecho();
            let nome = self
                .ident()
                .ok_or_else(|| vec![self.erro("MOS010", "esperado «painel» ou «aparência»")])?;
            match nome.as_str() {
                "painel" => match self.painel(trecho) {
                    Ok(p) => paineis.push(p),
                    Err(e) => {
                        self.erros.push(e);
                        self.sincronizar();
                    }
                },
                "aparência" | "aparencia" => match self.aparencia(trecho) {
                    Ok(a) => aparencias.push(a),
                    Err(e) => {
                        self.erros.push(e);
                        self.sincronizar();
                    }
                },
                outro => {
                    self.erros.push(self.erro(
                        "MOS011",
                        format!("declaração de topo desconhecida «{outro}»"),
                    ));
                    self.sincronizar();
                }
            }
        }
        if self.erros.is_empty() {
            Ok(ProgramaMosaico {
                paineis,
                aparencias,
            })
        } else {
            Err(self.erros)
        }
    }

    fn painel(&mut self, trecho: Trecho) -> Result<Painel, ErroMosaico> {
        let nome = self
            .ident()
            .ok_or_else(|| self.erro("MOS012", "esperado nome do painel"))?;
        self.exigir(Token::Losango, "após o nome do painel")?;
        self.pular_linhas();
        let mut propriedades = Vec::new();
        let mut pecas = Vec::new();
        let mut vinculos = Vec::new();
        loop {
            self.pular_linhas();
            if self.fim() {
                return Err(self.erro("MOS013", "painel não fechado com ◇"));
            }
            if matches!(self.atual(), Token::Losango) {
                self.avancar();
                break;
            }
            if self.e_ident("peça") || self.e_ident("peca") {
                pecas.push(self.peca()?);
            } else if self.e_ident("vínculos") || self.e_ident("vinculos") {
                self.avancar();
                let bloco = self.bloco()?;
                vinculos.extend(self.vinculos_bloco(&bloco)?);
            } else {
                propriedades.push(self.propriedade()?);
            }
        }
        Ok(Painel {
            nome,
            propriedades,
            pecas,
            vinculos,
            trecho,
        })
    }

    fn peca(&mut self) -> Result<Peca, ErroMosaico> {
        let trecho = self.trecho();
        self.avancar(); // peça
        let nome = self
            .ident()
            .ok_or_else(|| self.erro("MOS014", "esperado nome da peça"))?;
        self.exigir(Token::Quadrado, "após o nome da peça")?;
        self.pular_linhas();
        let mut propriedades = Vec::new();
        let mut pecas = Vec::new();
        loop {
            self.pular_linhas();
            if self.fim() {
                return Err(self.erro("MOS015", "peça não fechada com ▫"));
            }
            if matches!(self.atual(), Token::Quadrado) {
                self.avancar();
                break;
            }
            if self.e_ident("peça") || self.e_ident("peca") {
                pecas.push(self.peca()?);
            } else {
                propriedades.push(self.propriedade()?);
            }
        }
        Ok(Peca {
            nome,
            propriedades,
            pecas,
            trecho,
        })
    }

    fn propriedade(&mut self) -> Result<Propriedade, ErroMosaico> {
        let trecho = self.trecho();
        let nome = self
            .ident()
            .ok_or_else(|| self.erro("MOS016", "esperado nome de propriedade"))?;
        self.exigir(Token::Atribuicao, "em propriedade visual")?;
        let valor = self.valor_visual()?;
        self.pular_ate_linha()?;
        Ok(Propriedade {
            nome,
            valor,
            trecho,
        })
    }

    fn valor_visual(&mut self) -> Result<ValorVisual, ErroMosaico> {
        match self.avancar() {
            Token::Texto(s) => Ok(ValorVisual::Texto(s)),
            Token::Numero(v) => Ok(ValorVisual::Numero(v)),
            Token::AbreAngular => {
                let mut valores = Vec::new();
                if !matches!(self.atual(), Token::FechaAngular) {
                    loop {
                        match self.avancar() {
                            Token::Numero(v) => valores.push(v),
                            outro => {
                                return Err(self.erro(
                                    "MOS017",
                                    format!(
                                        "esperado número na tupla, encontrado {}",
                                        outro.descricao()
                                    ),
                                ))
                            }
                        }
                        if matches!(self.atual(), Token::PontoEVirgula | Token::Virgula) {
                            self.avancar();
                        } else {
                            break;
                        }
                    }
                }
                self.exigir(Token::FechaAngular, "na tupla de medidas")?;
                Ok(ValorVisual::Tupla(valores))
            }
            Token::Ident(nome) => match nome.as_str() {
                "verdadeiro" => Ok(ValorVisual::Logico(true)),
                "falso" => Ok(ValorVisual::Logico(false)),
                "texto" => {
                    if let Token::Texto(s) = self.avancar() {
                        Ok(ValorVisual::Texto(s))
                    } else {
                        Err(self.erro("MOS018", "«texto» exige um literal entre «»"))
                    }
                }
                "cor" => {
                    self.exigir(Token::AbreAngular, "após «cor»")?;
                    let mut canais = Vec::new();
                    loop {
                        match self.avancar() {
                            Token::Numero(v) => canais.push(v as u8),
                            outro => {
                                return Err(self.erro(
                                    "MOS019",
                                    format!(
                                        "esperado canal de cor, encontrado {}",
                                        outro.descricao()
                                    ),
                                ))
                            }
                        }
                        if matches!(self.atual(), Token::PontoEVirgula | Token::Virgula) {
                            self.avancar();
                        } else {
                            break;
                        }
                    }
                    self.exigir(Token::FechaAngular, "na cor")?;
                    if canais.len() < 3 {
                        return Err(self.erro("MOS020", "cor exige três canais RGB"));
                    }
                    Ok(ValorVisual::Cor(
                        canais[0],
                        canais[1],
                        canais[2],
                        *canais.get(3).unwrap_or(&255),
                    ))
                }
                "arredondado" | "sombra" | "gradiente" => {
                    if matches!(self.atual(), Token::AbreAngular) {
                        let _ = self.valor_visual()?;
                    }
                    Ok(ValorVisual::Ident(nome))
                }
                outro => Ok(ValorVisual::Ident(outro.to_string())),
            },
            Token::Bloco(_) => Ok(ValorVisual::Vazio),
            outro => Err(self.erro(
                "MOS021",
                format!("valor visual inválido: {}", outro.descricao()),
            )),
        }
    }

    fn aparencia(&mut self, trecho: Trecho) -> Result<Aparencia, ErroMosaico> {
        let nome = self
            .ident()
            .ok_or_else(|| self.erro("MOS022", "esperado nome da aparência"))?;
        self.exigir(Token::Losango, "após o nome da aparência")?;
        self.pular_linhas();
        let mut propriedades = Vec::new();
        let mut estados = Vec::new();
        loop {
            self.pular_linhas();
            if self.fim() {
                return Err(self.erro("MOS023", "aparência não fechada com ◇"));
            }
            if matches!(self.atual(), Token::Losango) {
                self.avancar();
                break;
            }
            if self.e_ident("estado") {
                self.avancar();
                let estado = self
                    .ident()
                    .ok_or_else(|| self.erro("MOS024", "esperado nome do estado"))?;
                let bruto = self.bloco()?;
                let props = self.props_de_bloco(&bruto)?;
                estados.push((estado, props));
            } else {
                propriedades.push(self.propriedade()?);
            }
        }
        Ok(Aparencia {
            nome,
            propriedades,
            estados,
            trecho,
        })
    }

    fn props_de_bloco(&self, bruto: &str) -> Result<Vec<Propriedade>, ErroMosaico> {
        let fonte = Fonte::nova("<estado de aparência>", bruto.to_string());
        let mut p = Parser::novo(&fonte).map_err(|mut e| e.remove(0))?;
        let mut props = Vec::new();
        while !p.fim() {
            p.pular_linhas();
            while matches!(p.atual(), Token::PontoEVirgula) {
                p.avancar();
            }
            if p.fim() {
                break;
            }
            props.push(p.propriedade()?);
        }
        Ok(props)
    }

    fn vinculos_bloco(&self, bruto: &str) -> Result<Vec<Vinculo>, ErroMosaico> {
        let fonte = Fonte::nova("<vínculos>", bruto.to_string());
        let mut p = Parser::novo(&fonte).map_err(|mut e| e.remove(0))?;
        let mut saida = Vec::new();
        while !p.fim() {
            p.pular_linhas();
            if p.fim() {
                break;
            }
            let trecho = p.trecho();
            let prioridade = if p.e_ident("obrigatório") || p.e_ident("obrigatorio") {
                p.avancar();
                Prioridade::Obrigatorio
            } else if p.e_ident("preferível") || p.e_ident("preferivel") {
                p.avancar();
                Prioridade::Preferivel
            } else if p.e_ident("flexível") || p.e_ident("flexivel") {
                p.avancar();
                Prioridade::Flexivel
            } else {
                Prioridade::Obrigatorio
            };
            let esquerda = p.lado()?;
            let operador = match p.avancar() {
                Token::Igualdade => OperadorEspacial::Igual,
                Token::MaiorIgual => OperadorEspacial::MaiorIgual,
                Token::MenorIgual => OperadorEspacial::MenorIgual,
                outro => {
                    return Err(p.erro(
                        "MOS025",
                        format!(
                            "esperado ≡, ≥ ou ≤ no vínculo, encontrado {}",
                            outro.descricao()
                        ),
                    ))
                }
            };
            let direita = p.expressao_linear()?;
            if matches!(p.atual(), Token::PontoEVirgula) {
                p.avancar();
            }
            saida.push(Vinculo {
                prioridade,
                esquerda,
                operador,
                direita,
                trecho,
            });
        }
        Ok(saida)
    }

    fn lado(&mut self) -> Result<Lado, ErroMosaico> {
        let peca = self
            .ident()
            .ok_or_else(|| self.erro("MOS026", "esperado nome de peça"))?;
        self.exigir(Token::Ponto, "entre peça e âncora")?;
        let ancora = self
            .ident()
            .ok_or_else(|| self.erro("MOS027", "esperado nome de âncora"))?;
        Ok(Lado { peca, ancora })
    }

    fn expressao_linear(&mut self) -> Result<ExpressaoLinear, ErroMosaico> {
        let mut expr = ExpressaoLinear::default();
        let mut sinal = 1.0;
        let mut primeiro = true;
        loop {
            if !primeiro {
                match self.atual() {
                    Token::Mais => {
                        self.avancar();
                        sinal = 1.0;
                    }
                    Token::Menos => {
                        self.avancar();
                        sinal = -1.0;
                    }
                    _ => break,
                }
            }
            primeiro = false;
            let token = self.atual().clone();
            match token {
                Token::Numero(v) => {
                    self.avancar();
                    // coeficiente aplicado a um lado, ou constante.
                    if matches!(self.atual(), Token::Vezes) {
                        self.avancar();
                        let lado = self.lado()?;
                        expr.termos.push((lado, sinal * v));
                    } else {
                        expr.constante += sinal * v;
                    }
                }
                Token::Ident(_) => {
                    let lado = self.lado()?;
                    if matches!(self.atual(), Token::Vezes) {
                        self.avancar();
                        let coef = match self.avancar() {
                            Token::Numero(v) => v,
                            outro => {
                                return Err(self.erro(
                                    "MOS028",
                                    format!(
                                        "esperado coeficiente, encontrado {}",
                                        outro.descricao()
                                    ),
                                ))
                            }
                        };
                        expr.termos.push((lado, sinal * coef));
                    } else {
                        expr.termos.push((lado, sinal));
                    }
                }
                outro => {
                    return Err(self.erro(
                        "MOS029",
                        format!("expressão linear inválida perto de {}", outro.descricao()),
                    ))
                }
            }
        }
        Ok(expr)
    }

    fn pular_ate_linha(&mut self) -> Result<(), ErroMosaico> {
        if matches!(self.atual(), Token::PontoEVirgula) {
            self.avancar();
            return Ok(());
        }
        if matches!(self.atual(), Token::NovaLinha | Token::Fim) {
            return Ok(());
        }
        Err(self.erro(
            "MOS030",
            format!(
                "token inesperado após propriedade: {}",
                self.atual().descricao()
            ),
        ))
    }

    fn atual(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .map(|t| &t.token)
            .unwrap_or(&Token::Fim)
    }

    fn avancar(&mut self) -> Token {
        let t = self.atual().clone();
        self.pos += 1;
        t
    }

    fn fim(&self) -> bool {
        self.pos >= self.tokens.len() || matches!(self.atual(), Token::Fim)
    }

    fn pular_linhas(&mut self) {
        while matches!(self.atual(), Token::NovaLinha) {
            self.pos += 1;
        }
    }

    fn e_ident(&self, s: &str) -> bool {
        matches!(self.atual(), Token::Ident(n) if n == s)
    }

    fn ident(&mut self) -> Option<String> {
        if let Token::Ident(s) = self.atual() {
            let s = s.clone();
            self.pos += 1;
            Some(s)
        } else {
            None
        }
    }

    fn exigir(&mut self, t: Token, ctx: &str) -> Result<(), ErroMosaico> {
        if *self.atual() == t {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.erro(
                "MOS031",
                format!(
                    "esperado {} {ctx}, encontrado {}",
                    t.descricao(),
                    self.atual().descricao()
                ),
            ))
        }
    }

    fn bloco(&mut self) -> Result<String, ErroMosaico> {
        match self.avancar() {
            Token::Bloco(s) | Token::Texto(s) => Ok(s),
            outro => Err(self.erro(
                "MOS032",
                format!("esperado bloco «...», encontrado {}", outro.descricao()),
            )),
        }
    }

    fn trecho(&self) -> Trecho {
        self.tokens
            .get(self.pos)
            .map(|t| t.trecho.clone())
            .unwrap_or_else(|| Trecho::vazio(self.fonte.posicao(0)))
    }

    fn erro(&self, codigo: &'static str, msg: impl Into<String>) -> ErroMosaico {
        ErroMosaico {
            codigo,
            mensagem: msg.into(),
            trecho: self.trecho(),
        }
    }

    fn sincronizar(&mut self) {
        while !self.fim() {
            if matches!(self.atual(), Token::Losango | Token::NovaLinha) {
                if matches!(self.atual(), Token::Losango) {
                    self.avancar();
                }
                return;
            }
            self.avancar();
        }
    }
}
