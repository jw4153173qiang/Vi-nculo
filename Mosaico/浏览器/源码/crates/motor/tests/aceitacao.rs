use motor::dominio::Dominio;
use motor::restricao::{Operador, Restricao};
use motor::solver::{
    explicar_conflito, verificar_atribuicao, EstadoResolucao, Limites, Objetivo, Problema, Sentido,
};
use motor::verificacao::{confirmar_otimo, enumerar};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

fn distribuicao() -> Problema {
    let mut p = Problema::novo();
    let n = p.incognita("norte", Dominio::intervalo(10, 50));
    let s = p.incognita("sul", Dominio::intervalo(10, 50));
    let l = p.incognita("leste", Dominio::intervalo(10, 50));
    p.restricao(Restricao::linear(
        [(n, 1), (s, 1), (l, 1)],
        Operador::Igual,
        100,
        "soma 100",
    ));
    p.objetivo(Objetivo::novo(
        [(n, 3), (s, 2), (l, 4)],
        Sentido::Minimizar,
        "custo",
    ));
    p
}

#[test]
fn otimo_cross_checked() {
    let p = distribuicao();
    let r = p.resolver();
    assert_eq!(r.estado, EstadoResolucao::Otimo);
    assert!(r.prova_otimalidade);
    let sol = r.solucao.unwrap();
    assert_eq!(sol.valores["norte"], 40);
    assert_eq!(sol.valores["sul"], 50);
    assert_eq!(sol.valores["leste"], 10);
    assert!(confirmar_otimo(&p, &sol, 1_000_000));
    assert_eq!(
        enumerar(&p, 1_000_000).melhor.unwrap().objetivos,
        sol.objetivos
    );
}

#[test]
fn verificacao_independente() {
    let p = distribuicao();
    let r = p.resolver().solucao.unwrap();
    assert!(verificar_atribuicao(&p, &r.valores));
    let mut e: BTreeMap<String, i64> = r.valores.clone();
    e.insert("norte".into(), 41);
    assert!(!verificar_atribuicao(&p, &e));
}

#[test]
fn conflito_explicado() {
    let mut p = Problema::novo();
    let a = p.incognita("a", Dominio::intervalo(1, 3));
    p.restricao(Restricao::linear([(a, 1)], Operador::Maior, 10, "a > 10"));
    p.restricao(Restricao::linear([(a, 1)], Operador::Menor, 0, "a < 0"));
    assert_eq!(p.resolver().estado, EstadoResolucao::Impossivel);
    let c = explicar_conflito(&p);
    assert!(!c.motivos.is_empty());
    assert!(!c.variaveis.is_empty());
}

#[test]
fn cancelamento() {
    let mut p = Problema::novo();
    for i in 0..10 {
        p.incognita(format!("x{i}"), Dominio::intervalo(0, 100));
    }
    p.limites = Limites {
        cancelamento: Some(Arc::new(AtomicBool::new(true))),
        ..Limites::default()
    };
    assert_eq!(p.resolver().estado, EstadoResolucao::Cancelado);
}

#[test]
fn timeout_nao_e_impossivel() {
    let mut p = Problema::novo();
    for i in 0..12 {
        p.incognita(format!("x{i}"), Dominio::intervalo(0, 100));
    }
    p.limites.tempo = Some(Duration::from_micros(10));
    assert_ne!(p.resolver().estado, EstadoResolucao::Impossivel);
}

#[test]
fn todas_as_solucoes() {
    let mut p = Problema::novo();
    let a = p.incognita("a", Dominio::intervalo(0, 4));
    let b = p.incognita("b", Dominio::intervalo(0, 4));
    p.restricao(Restricao::linear(
        [(a, 1), (b, 1)],
        Operador::Igual,
        4,
        "soma",
    ));
    p.restricao(Restricao::todos_diferentes([a, b], "distintas"));
    p.todas_solucoes = true;
    assert_eq!(p.contar_solucoes().0, 4);
}

#[test]
fn lexicografico() {
    let mut p = Problema::novo();
    let a = p.incognita("a", Dominio::intervalo(0, 10));
    let b = p.incognita("b", Dominio::intervalo(0, 10));
    p.restricao(Restricao::linear(
        [(a, 1), (b, 1)],
        Operador::Igual,
        10,
        "soma",
    ));
    p.objetivo(Objetivo::novo([(a, 1)], Sentido::Maximizar, "a"));
    p.objetivo(Objetivo::novo([(b, 1)], Sentido::Minimizar, "b"));
    let r = p.resolver();
    assert_eq!(r.estado, EstadoResolucao::Otimo);
    let s = r.solucao.unwrap();
    assert_eq!((s.valores["a"], s.valores["b"]), (10, 0));
}

#[test]
fn nao_sobreposicao() {
    let mut p = Problema::novo();
    let a = p.incognita("a", Dominio::intervalo(0, 8));
    let b = p.incognita("b", Dominio::intervalo(0, 8));
    let c = p.incognita("c", Dominio::intervalo(0, 8));
    p.restricao(Restricao::todos_diferentes([a, b, c], "inícios"));
    p.restricao(Restricao::nao_sobreposicao(a, 2, b, 3, "a/b"));
    p.restricao(Restricao::nao_sobreposicao(b, 3, c, 2, "b/c"));
    let s = p.resolver().solucao.unwrap();
    let (va, vb, vc) = (s.valores["a"], s.valores["b"], s.valores["c"]);
    assert!(va + 2 <= vb || vb + 3 <= va);
    assert!(vb + 3 <= vc || vc + 2 <= vb);
}
