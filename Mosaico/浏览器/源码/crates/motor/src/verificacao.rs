//! Verificador independente por enumeração exaustiva.
//!
//! Para problemas pequenos, este módulo não usa o resolvedor: percorre o
//! produto cartesiano dos domínios e avalia cada restrição diretamente. Serve
//! para cross-check dos testes e para detectar erros de propagação/poda.

use crate::dominio::Dominio;
use crate::solver::{Problema, Sentido, Solucao};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct ResultadoExaustivo {
    pub solucoes: Vec<Solucao>,
    pub melhor: Option<Solucao>,
    pub avaliacoes: u64,
}

pub fn enumerar(problema: &Problema, limite_avaliacoes: u64) -> ResultadoExaustivo {
    let dominios: Vec<Vec<i64>> = problema
        .incognitas
        .iter()
        .map(|i| i.dominio.valores())
        .collect();
    let mut atuais = vec![0usize; dominios.len()];
    let mut solucoes = Vec::new();
    let mut melhor: Option<Solucao> = None;
    let mut avaliacoes = 0u64;
    if dominios.iter().any(Vec::is_empty) {
        return ResultadoExaustivo {
            solucoes,
            melhor,
            avaliacoes,
        };
    }
    loop {
        let valores: Vec<i64> = dominios
            .iter()
            .zip(atuais.iter())
            .map(|(d, i)| d[*i])
            .collect();
        avaliacoes += 1;
        if avaliacoes > limite_avaliacoes {
            break;
        }
        if problema.restricoes.iter().all(|r| r.satisfeita(&valores)) {
            let objetivos: Vec<i64> = problema
                .objetivos
                .iter()
                .map(|o| o.avaliar(&valores))
                .collect();
            let sol = Solucao {
                valores: problema
                    .incognitas
                    .iter()
                    .zip(valores.iter())
                    .map(|(i, v)| (i.nome.clone(), *v))
                    .collect::<BTreeMap<_, _>>(),
                objetivos: objetivos.clone(),
            };
            solucoes.push(sol.clone());
            if melhor
                .as_ref()
                .map(|m| comparar_objetivos(problema, &sol, m))
                .unwrap_or(true)
            {
                melhor = Some(sol);
            }
        }
        // Avança o odômetro.
        let mut pos = atuais.len();
        loop {
            if pos == 0 {
                return ResultadoExaustivo {
                    solucoes,
                    melhor,
                    avaliacoes,
                };
            }
            pos -= 1;
            atuais[pos] += 1;
            if atuais[pos] < dominios[pos].len() {
                break;
            }
            atuais[pos] = 0;
        }
    }
    ResultadoExaustivo {
        solucoes,
        melhor,
        avaliacoes,
    }
}

fn comparar_objetivos(problema: &Problema, a: &Solucao, b: &Solucao) -> bool {
    for (i, o) in problema.objetivos.iter().enumerate() {
        let x = a.objetivos.get(i).copied().unwrap_or(0);
        let y = b.objetivos.get(i).copied().unwrap_or(0);
        match o.sentido {
            Sentido::Minimizar => {
                if x < y {
                    return true;
                }
                if x > y {
                    return false;
                }
            }
            Sentido::Maximizar => {
                if x > y {
                    return true;
                }
                if x < y {
                    return false;
                }
            }
        }
    }
    false
}

/// Verifica se uma solução é ótima por enumeração exaustiva.
pub fn confirmar_otimo(problema: &Problema, candidata: &Solucao, limite: u64) -> bool {
    let resultado = enumerar(problema, limite);
    match resultado.melhor {
        Some(m) => {
            m.objetivos == candidata.objetivos
                && m.valores
                    .iter()
                    .all(|(k, v)| candidata.valores.get(k) == Some(v))
        }
        None => false,
    }
}

#[allow(dead_code)]
fn _tipo(_: &Dominio) {}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::dominio::Dominio;
    use crate::restricao::{Operador, Restricao};
    use crate::solver::{EstadoResolucao, Objetivo, Problema};

    fn exemplo() -> Problema {
        let mut p = Problema::novo();
        let a = p.incognita("a", Dominio::intervalo(1, 5));
        let b = p.incognita("b", Dominio::intervalo(1, 5));
        p.restricao(Restricao::linear(
            [(a, 1), (b, 1)],
            Operador::Igual,
            6,
            "soma",
        ));
        p.restricao(Restricao::linear(
            [(a, 1), (b, -1)],
            Operador::MaiorOuIgual,
            0,
            "ordem",
        ));
        p.objetivo(Objetivo::novo([(a, 1)], Sentido::Minimizar, "a"));
        p
    }

    #[test]
    fn cross_check_com_busca() {
        let p = exemplo();
        let ex = enumerar(&p, 100_000);
        let buscado = p.resolver();
        assert_eq!(buscado.estado, EstadoResolucao::Otimo);
        let s = buscado.solucao.unwrap();
        assert_eq!(s.valores, ex.melhor.unwrap().valores);
        assert!(confirmar_otimo(&p, &s, 100_000));
    }
}
