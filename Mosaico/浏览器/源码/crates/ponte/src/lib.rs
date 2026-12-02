//! Ponte: contrato tipado entre Vínculo e Mosaico.
//!
//! O transporte é deliberadamente independente de JavaScript. As mensagens são
//! JSON com envelope versionado e podem trafegar em processo, por pipe ou por
//! TCP. Resultados de tarefas assíncronas nunca são confundidos com o
//! identificador da tarefa.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Envelope {
    Requisicao(Requisicao),
    Resposta(Resposta),
    Progresso(Progresso),
    Evento(Evento),
    Cancelar(Cancelamento),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Requisicao {
    pub id: String,
    pub contrato: String,
    pub versao: u32,
    pub operacao: String,
    pub parametros: serde_json::Value,
    pub prazo_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resposta {
    pub id: String,
    pub ok: bool,
    pub resultado: Option<serde_json::Value>,
    pub erro: Option<ErroPonte>,
    pub duracao_ms: u64,
    pub versao: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErroPonte {
    pub codigo: String,
    pub mensagem: String,
    pub recuperavel: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Progresso {
    pub tarefa: String,
    pub estado: EstadoTarefa,
    pub nos: u64,
    pub melhores_solucoes: u64,
    pub melhor_objetivo: Option<i64>,
    pub limite_inferior: Option<i64>,
    pub decorrido_ms: u64,
    pub mensagem: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EstadoTarefa {
    Criada,
    Executando,
    Viavel,
    Otima,
    Impossivel,
    Cancelada,
    TempoEsgotado,
    Falha,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evento {
    pub nome: String,
    pub origem: String,
    pub dados: serde_json::Value,
    pub sequencia: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cancelamento {
    pub tarefa: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperacaoContrato {
    pub nome: String,
    #[serde(default)]
    pub recebe: Vec<CampoContrato>,
    pub produz: String,
    #[serde(default)]
    pub erros: Vec<String>,
    pub permissao: Option<String>,
    pub prazo_ms: Option<u64>,
    pub assincrona: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CampoContrato {
    pub nome: String,
    pub tipo: String,
    pub opcional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contrato {
    pub nome: String,
    pub versao: u32,
    pub operacoes: Vec<OperacaoContrato>,
}

impl Contrato {
    pub fn validar(&self) -> Result<(), Vec<String>> {
        let mut erros = Vec::new();
        if self.nome.trim().is_empty() {
            erros.push("nome do contrato vazio".into());
        }
        if self.versao == 0 {
            erros.push("versão deve ser positiva".into());
        }
        let mut vistos = std::collections::HashSet::new();
        for o in &self.operacoes {
            if !vistos.insert(o.nome.clone()) {
                erros.push(format!("operação duplicada: {}", o.nome));
            }
            for c in &o.recebe {
                if c.tipo.trim().is_empty() {
                    erros.push(format!("campo sem tipo em {}.{}", o.nome, c.nome));
                }
            }
        }
        if erros.is_empty() {
            Ok(())
        } else {
            Err(erros)
        }
    }

    pub fn verificar_compatibilidade(&self, anterior: &Contrato) -> Vec<String> {
        let mut avisos = Vec::new();
        if self.nome != anterior.nome {
            avisos.push("nome do contrato mudou".into());
        }
        if self.versao < anterior.versao {
            avisos.push("versão regrediu".into());
        }
        for antiga in &anterior.operacoes {
            match self.operacoes.iter().find(|o| o.nome == antiga.nome) {
                None => avisos.push(format!("operação removida: {}", antiga.nome)),
                Some(nova) => {
                    if nova.recebe.len() != antiga.recebe.len() {
                        avisos.push(format!("aridade mudou em {}", antiga.nome));
                    }
                    if nova.produz != antiga.produz {
                        avisos.push(format!("tipo de retorno mudou em {}", antiga.nome));
                    }
                }
            }
        }
        avisos
    }
}

#[derive(Debug, Clone)]
pub struct ServidorPonte {
    contrato: Contrato,
    sequencia_eventos: u64,
    tarefas: BTreeMap<String, Progresso>,
}

impl ServidorPonte {
    pub fn novo(contrato: Contrato) -> Result<Self, Vec<String>> {
        contrato.validar()?;
        Ok(Self {
            contrato,
            sequencia_eventos: 0,
            tarefas: BTreeMap::new(),
        })
    }

    pub fn contrato(&self) -> &Contrato {
        &self.contrato
    }

    pub fn receber(&mut self, texto: &str) -> Result<(Envelope, Option<String>), String> {
        let envelope: Envelope =
            serde_json::from_str(texto).map_err(|e| format!("JSON inválido: {e}"))?;
        match envelope.clone() {
            Envelope::Requisicao(r) => {
                if r.contrato != self.contrato.nome {
                    return Ok((
                        envelope,
                        Some(self.erro_json(r.id.clone(), "PONTE001", "contrato desconhecido")),
                    ));
                }
                if r.versao != self.contrato.versao {
                    return Ok((
                        envelope,
                        Some(self.erro_json(r.id.clone(), "PONTE002", "versão incompatível")),
                    ));
                }
                let Some(_op) = self
                    .contrato
                    .operacoes
                    .iter()
                    .find(|o| o.nome == r.operacao)
                else {
                    return Ok((
                        envelope,
                        Some(self.erro_json(r.id.clone(), "PONTE003", "operação desconhecida")),
                    ));
                };
                if let Some(prazo) = r.prazo_ms {
                    if prazo == 0 {
                        return Ok((
                            envelope,
                            Some(self.erro_json(r.id.clone(), "PONTE004", "prazo inválido")),
                        ));
                    }
                }
                Ok((envelope, None))
            }
            Envelope::Cancelar(c) => {
                if let Some(t) = self.tarefas.get_mut(&c.tarefa) {
                    t.estado = EstadoTarefa::Cancelada;
                    t.mensagem = Some("cancelamento solicitado".into());
                }
                Ok((envelope, None))
            }
            _ => Ok((envelope, None)),
        }
    }

    fn erro_json(&self, id: String, codigo: &str, mensagem: &str) -> String {
        serde_json::to_string(&Envelope::Resposta(Resposta {
            id,
            ok: false,
            resultado: None,
            erro: Some(ErroPonte {
                codigo: codigo.into(),
                mensagem: mensagem.into(),
                recuperavel: false,
            }),
            duracao_ms: 0,
            versao: self.contrato.versao,
        }))
        .unwrap_or_else(|_| "{}".into())
    }

    pub fn publicar_resposta(
        &self,
        id: String,
        resultado: serde_json::Value,
        duracao_ms: u64,
    ) -> String {
        serde_json::to_string(&Envelope::Resposta(Resposta {
            id,
            ok: true,
            resultado: Some(resultado),
            erro: None,
            duracao_ms,
            versao: self.contrato.versao,
        }))
        .unwrap_or_else(|_| "{}".into())
    }

    pub fn publicar_progresso(&mut self, mut p: Progresso) -> String {
        p.decorrido_ms = p.decorrido_ms.max(0);
        self.tarefas.insert(p.tarefa.clone(), p.clone());
        serde_json::to_string(&Envelope::Progresso(p)).unwrap_or_else(|_| "{}".into())
    }

    pub fn publicar_evento(
        &mut self,
        nome: &str,
        origem: &str,
        dados: serde_json::Value,
    ) -> String {
        self.sequencia_eventos += 1;
        serde_json::to_string(&Envelope::Evento(Evento {
            nome: nome.into(),
            origem: origem.into(),
            dados,
            sequencia: self.sequencia_eventos,
        }))
        .unwrap_or_else(|_| "{}".into())
    }

    pub fn tarefa(&self, id: &str) -> Option<&Progresso> {
        self.tarefas.get(id)
    }
}

/// Uma linha JSON por mensagem, sem framing proprietário.
pub fn linha(envelope: &Envelope) -> Result<String, String> {
    serde_json::to_string(envelope).map_err(|e| e.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn contrato() -> Contrato {
        Contrato {
            nome: "Planejamento".into(),
            versao: 1,
            operacoes: vec![OperacaoContrato {
                nome: "resolver".into(),
                recebe: vec![CampoContrato {
                    nome: "problema".into(),
                    tipo: "ProblemaDistribuicao".into(),
                    opcional: false,
                }],
                produz: "IdentificadorTarefa".into(),
                erros: vec!["SemPermissao".into()],
                permissao: Some("planejar".into()),
                prazo_ms: Some(10_000),
                assincrona: true,
            }],
        }
    }

    #[test]
    fn roundtrip_de_requisicao() {
        let req = Envelope::Requisicao(Requisicao {
            id: "r1".into(),
            contrato: "Planejamento".into(),
            versao: 1,
            operacao: "resolver".into(),
            parametros: serde_json::json!({"unidades": 100}),
            prazo_ms: Some(2000),
        });
        let s = linha(&req).unwrap();
        let volta: Envelope = serde_json::from_str(&s).unwrap();
        assert_eq!(req, volta);
    }

    #[test]
    fn servidor_rejeita_versao() {
        let mut s = ServidorPonte::novo(contrato()).unwrap();
        let req = Envelope::Requisicao(Requisicao {
            id: "r1".into(),
            contrato: "Planejamento".into(),
            versao: 2,
            operacao: "resolver".into(),
            parametros: serde_json::json!({}),
            prazo_ms: None,
        });
        let (_, erro) = s.receber(&serde_json::to_string(&req).unwrap()).unwrap();
        assert!(erro.unwrap().contains("PONTE002"));
    }

    #[test]
    fn progresso_nao_e_resultado() {
        let mut s = ServidorPonte::novo(contrato()).unwrap();
        let p = Progresso {
            tarefa: "t1".into(),
            estado: EstadoTarefa::Executando,
            nos: 10,
            melhores_solucoes: 0,
            melhor_objetivo: None,
            limite_inferior: None,
            decorrido_ms: 20,
            mensagem: None,
        };
        let texto = s.publicar_progresso(p);
        assert!(texto.contains("\"tipo\":\"progresso\""));
        assert!(!texto.contains("resultado"));
    }
}
