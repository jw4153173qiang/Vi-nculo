use mosaico::{MotorEspacial, Parser};
use nucleo::Fonte;

#[test]
fn interpreta_e_reencaixa_painel() {
    let src = std::fs::read_to_string("testes-dados/inventario.mosaico").unwrap();
    let f = Fonte::nova("inventario.mosaico", src);
    let p = Parser::novo(&f).unwrap().analisar().unwrap();
    assert_eq!(p.paineis.len(), 1);
    let painel = &p.paineis[0];
    assert_eq!(painel.pecas.len(), 3);
    let modelo = mosaico::espaco::ModeloEspacial::construir_com_vinculos(painel, &p);
    let mut motor = MotorEspacial::novo(modelo);
    let r = motor.reencaixar(1280.0, 800.0);
    assert!(r.conflitos.is_empty(), "{:?}", r.conflitos);
    let cab = r.nos.iter().find(|n| n.nome == "Cabeçalho").unwrap();
    assert!((cab.x - 16.0).abs() < 1.0, "x={}", cab.x);
    assert!((cab.y - 16.0).abs() < 1.0, "y={}", cab.y);
    assert!((cab.largura - 1248.0).abs() < 1.0, "w={}", cab.largura);
    assert!((cab.altura - 64.0).abs() < 1.0, "h={}", cab.altura);
    let menu = r.nos.iter().find(|n| n.nome == "Menu").unwrap();
    assert!((menu.y - 96.0).abs() < 1.0, "menu y={}", menu.y);
    assert!((menu.largura - 220.0).abs() < 1.0);
    assert!((menu.altura - 688.0).abs() < 1.0, "h={}", menu.altura);
    let area = r.nos.iter().find(|n| n.nome == "ÁreaPrincipal").unwrap();
    assert!((area.x - 252.0).abs() < 1.0, "x={}", area.x);
    assert!((area.y - 96.0).abs() < 1.0);
    assert!((area.largura - 1012.0).abs() < 1.0, "w={}", area.largura);
}
