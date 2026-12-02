use mosaico::compilado::{codificar, descodificar};
use mosaico::espaco::{acertar, ModeloEspacial};
use mosaico::{renderizar, MotorEspacial, Parser};
use nucleo::Fonte;

fn carregar(src: &str) -> (mosaico::ProgramaMosaico, ModeloEspacial) {
    let f = Fonte::nova("teste.mosaico", src);
    let p = Parser::novo(&f).unwrap().analisar().unwrap();
    let modelo = ModeloEspacial::construir_com_vinculos(&p.paineis[0], &p);
    (p, modelo)
}

#[test]
fn relacoes_espaciais_basicas() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨800; 600⟩
  peça A ▫ largura ≔ 200; altura ≔ 100; ▫
  peça B ▫ texto ≔ «B»; ▫
  vínculos «
    A.esquerda ≡ painel.esquerda + 20;
    A.topo ≡ painel.topo + 20;
    B.esquerda ≡ A.direita + 16;
    B.topo ≡ A.topo;
    B.largura ≡ 300;
    B.altura ≡ 100;
  »
◇
"#;
    let (p, modelo) = carregar(src);
    let mut motor = MotorEspacial::novo(modelo);
    let r = motor.reencaixar(800.0, 600.0);
    assert!(r.conflitos.is_empty(), "{:?}", r.conflitos);
    let a = r.nos.iter().find(|n| n.nome == "A").unwrap();
    let b = r.nos.iter().find(|n| n.nome == "B").unwrap();
    assert!((a.x - 20.0).abs() < 1.0);
    assert!((b.x - 236.0).abs() < 1.0);
    let render = renderizar(&p, &r, 800, 600);
    assert_eq!(render.nos_desenhados, 2);
    assert!(render.pixmap.png().starts_with(&[137, 80, 78, 71]));
}

#[test]
fn prioridade_soft_cede_para_hard() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨500; 400⟩
  peça A ▫ ▫
  vínculos «
    A.largura ≡ 100;
    A.esquerda ≡ painel.esquerda + 20;
    A.topo ≡ painel.topo + 20;
    A.altura ≡ 50;
    preferível A.largura ≡ 300;
  »
◇
"#;
    let (_p, modelo) = carregar(src);
    let mut motor = MotorEspacial::novo(modelo);
    let r = motor.reencaixar(500.0, 400.0);
    assert!(r.conflitos.is_empty());
    let a = r.nos.iter().find(|n| n.nome == "A").unwrap();
    assert!((a.largura - 100.0).abs() < 1.0);
}

#[test]
fn reencaixe_reporta_afetadas() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨800; 600⟩
  peça A ▫ ▫
  vínculos «
    A.esquerda ≡ painel.esquerda + 16;
    A.topo ≡ painel.topo + 16;
    A.largura ≡ painel.largura - 32;
    A.altura ≡ 80;
  »
◇
"#;
    let (_p, modelo) = carregar(src);
    let mut motor = MotorEspacial::novo(modelo);
    let a = motor.reencaixar(800.0, 600.0);
    assert!(a.conflitos.is_empty());
    let w1 = a.nos.iter().find(|n| n.nome == "A").unwrap().largura;
    let b = motor.reencaixar(1000.0, 600.0);
    let w2 = b.nos.iter().find(|n| n.nome == "A").unwrap().largura;
    assert!((w1 - 768.0).abs() < 1.0);
    println!("w1={w1} w2={w2}");
    assert!((w2 - 968.0).abs() < 1.0);
    assert!(b.pecas_afetadas.contains(&"A".to_string()));
}

#[test]
fn referencia_inexistente_e_rejeitada() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨500; 400⟩
  peça A ▫ ▫
  vínculos « A.esquerda ≡ Fantasma.direita; »
◇
"#;
    let (_p, modelo) = carregar(src);
    assert!(modelo.avisos.iter().any(|a| a.contains("Fantasma")));
}

#[test]
fn mosaib_ida_e_volta() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨500; 400⟩
  peça A ▫ texto ≔ «área»; ▫
  vínculos « A.esquerda ≡ painel.esquerda + 10; A.topo ≡ painel.topo + 10; »
◇
"#;
    let (p, modelo) = carregar(src);
    let recurso = mosaico::RecursoVisual::de_painel(&p.paineis[0], &p, &modelo);
    let bytes = codificar(&recurso);
    let d = descodificar(&bytes).unwrap();
    assert_eq!(d.nome, "P");
    assert_eq!(d.nos.len(), 2);
    assert!(!d.restricoes.is_empty());
}

#[test]
fn acerto_respeita_ordem_de_pintura() {
    let src = r#"
painel P ◇
  dimensão ≔ ⟨400; 300⟩
  peça Fundo ▫ posição ≔ ⟨0; 0⟩; dimensão ≔ ⟨200; 200⟩; ▫
  peça Frente ▫ posição ≔ ⟨50; 50⟩; dimensão ≔ ⟨100; 100⟩; ▫
◇
"#;
    let (_p, modelo) = carregar(src);
    let mut motor = MotorEspacial::novo(modelo);
    let r = motor.reencaixar(400.0, 300.0);
    let i = acertar(&r.nos, 60.0, 60.0).unwrap();
    assert_eq!(r.nos[i].nome, "Frente");
}
