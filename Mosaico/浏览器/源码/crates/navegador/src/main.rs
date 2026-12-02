//! Navegador Mosaico: janela nativa macOS, framebuffer próprio do Mosaico.
//!
//! A janela e a entrada do sistema são fornecidas pelo AppKit, uma interface
//! nativa do sistema operacional. Todo o conteúdo da página é resolvido,
//! rasterizado e enviado como pixels pelo motor Mosaico; não há WebView, DOM,
//! HTML, CSS ou JavaScript.

#![allow(unsafe_op_in_unsafe_fn)]

use std::cell::RefCell;
use std::path::PathBuf;

use mosaico::ast::ProgramaMosaico;
use mosaico::compilado::descodificar;
use mosaico::desenho::Pixmap;
use mosaico::espaco::{acertar, ModeloEspacial, ResultadoEspacial};
use mosaico::{renderizar, MotorEspacial, Parser, RecursoVisual};
use nucleo::Fonte;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSBitmapImageRep, NSEvent, NSImage, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize,
};

struct EstadoVisual {
    programa: ProgramaMosaico,
    motor: MotorEspacial,
    resultado: ResultadoEspacial,
    pixmap: Pixmap,
    selecionada: Option<String>,
    titulo: String,
    base: PathBuf,
    campos: std::collections::BTreeMap<String, String>,
    foco: Option<String>,
}

thread_local! {
    static ESTADO: RefCell<Option<EstadoVisual>> = const { RefCell::new(None) };
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(caminho) = args.first() else {
        eprintln!("uso: navegador-mosaico <arquivo.mosaico|arquivo.mosaib>");
        std::process::exit(2);
    };
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("erro[NAV001]: o Navegador Mosaico deve iniciar na thread principal");
        std::process::exit(2);
    };
    let base = PathBuf::from(caminho)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let pagina = match carregar(caminho) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let largura = pagina.0;
    let altura = pagina.1;
    let programa = pagina.2;
    let recurso = pagina.3;
    inicializar_estado(programa, recurso, largura, altura, base);
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(largura, altura));
    let estilo = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    let janela = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            rect,
            estilo,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { janela.setReleasedWhenClosed(false) };
    let titulo = ESTADO.with(|e| {
        e.borrow()
            .as_ref()
            .map(|x| x.titulo.clone())
            .unwrap_or_else(|| "Mosaico".into())
    });
    janela.setTitle(&objc2_foundation::NSString::from_str(&titulo));
    janela.center();
    janela.setContentMinSize(NSSize::new(640.0, 480.0));
    let vista = VisualView::nova(mtm, rect);
    janela.setContentView(Some(&vista));
    janela.makeKeyAndOrderFront(None);
    let _ = janela.makeFirstResponder(Some(&vista));
    let delegado = Delegado::novo(mtm);
    janela.setDelegate(Some(ProtocolObject::from_ref(&*delegado)));
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    app.run();
}

fn carregar(caminho: &str) -> Result<(f64, f64, ProgramaMosaico, Option<RecursoVisual>), String> {
    let path = PathBuf::from(caminho);
    let bytes = std::fs::read(&path).map_err(|e| format!("erro[NAV002]: {e}"))?;
    if path.extension().map(|x| x == "mosaib").unwrap_or(false) {
        let recurso = descodificar(&bytes)?;
        let programa = ProgramaMosaico {
            paineis: Vec::new(),
            aparencias: recurso.aparencias.clone(),
        };
        return Ok((recurso.largura, recurso.altura, programa, Some(recurso)));
    }
    let texto = String::from_utf8(bytes).map_err(|_| "arquivo .mosaico não é UTF-8".to_string())?;
    let fonte = Fonte::nova(caminho, texto);
    let programa = Parser::novo(&fonte)
        .and_then(|p| p.analisar())
        .map_err(|erros| {
            erros
                .into_iter()
                .map(|e| format!("erro[{}] em {}: {}", e.codigo, e.trecho, e.mensagem))
                .collect::<Vec<_>>()
                .join("\n")
        })?;
    let mut programa = programa;
    let mut candidatos = Vec::new();
    if let Some(dir) = path.parent() {
        candidatos.push(dir.join("aparencias"));
        if let Some(avo) = dir.parent() {
            candidatos.push(avo.join("aparencias"));
        }
    }
    for ap in candidatos {
        if ap.is_dir() {
            if let Ok(entradas) = std::fs::read_dir(&ap) {
                let mut arquivos: Vec<PathBuf> = entradas
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x == "mosaico").unwrap_or(false))
                    .collect();
                arquivos.sort();
                for a in arquivos {
                    if let Ok(txt) = std::fs::read_to_string(&a) {
                        let f = Fonte::nova(a.display().to_string(), txt);
                        if let Ok(p) = Parser::novo(&f).and_then(|p| p.analisar()) {
                            programa.aparencias.extend(p.aparencias);
                        }
                    }
                }
            }
        }
    }
    let painel = programa
        .paineis
        .first()
        .ok_or_else(|| "a página não declara painel".to_string())?;
    let modelo = ModeloEspacial::construir_com_vinculos(painel, &programa);
    Ok((modelo.largura, modelo.altura, programa, None))
}

fn inicializar_estado(
    programa: ProgramaMosaico,
    recurso: Option<RecursoVisual>,
    largura: f64,
    altura: f64,
    base: PathBuf,
) {
    let modelo = if let Some(r) = recurso {
        r.em_modelo()
    } else {
        let painel = programa.paineis.first().expect("painel");
        ModeloEspacial::construir_com_vinculos(painel, &programa)
    };
    let titulo = programa
        .paineis
        .first()
        .map(|p| p.nome.clone())
        .unwrap_or_else(|| "Mosaico".into());
    let mut motor = MotorEspacial::novo(modelo);
    let mut resultado = motor.reencaixar(largura, altura);
    let mut campos = std::collections::BTreeMap::new();
    for no in &resultado.nos {
        let editavel = no
            .propriedades
            .get("editavel")
            .and_then(|v| match v {
                mosaico::ast::ValorVisual::Logico(b) => Some(*b),
                _ => None,
            })
            .unwrap_or(false);
        if editavel {
            campos.insert(no.nome.clone(), no.texto.clone().unwrap_or_default());
        }
    }
    // Executa o serviço local declarado pela página, se houver. O comando é
    // infraestrutura declarada no próprio projeto; o navegador não contém a
    // lógica de negócio.
    if let Some(cmd) = resultado
        .nos
        .first()
        .and_then(|n| n.propriedades.get("comando"))
        .and_then(|v| v.como_texto())
        .map(str::to_string)
    {
        let cmd = substituir_comando(&cmd, &campos);
        let bruto = executar_servico(&cmd, &base);
        let (saida, resumo_estado, resumo_prova) = match processar_saida(&bruto) {
            Some((texto, e, p)) => (texto, e, p),
            None => (bruto, "erro".into(), "não".into()),
        };
        let alvo = resultado
            .nos
            .first()
            .and_then(|n| n.propriedades.get("saida_em"))
            .and_then(|v| v.como_texto())
            .map(str::to_string)
            .unwrap_or_else(|| "SaidaSolver".into());
        if let Some(no) = resultado.nos.iter_mut().find(|n| n.nome == alvo) {
            no.texto = Some(saida.clone());
            if let Some(m) = motor.modelo.nos.iter_mut().find(|n| n.nome == alvo) {
                m.texto = Some(saida);
            }
        }
        aplicar_resumo(
            &mut resultado,
            &mut motor.modelo,
            &resumo_estado,
            &resumo_prova,
        );
    }
    let render = renderizar(&programa, &resultado, largura as u32, altura as u32);
    ESTADO.with(|e| {
        *e.borrow_mut() = Some(EstadoVisual {
            programa,
            motor,
            resultado,
            pixmap: render.pixmap,
            selecionada: None,
            titulo,
            base,
            campos,
            foco: None,
        });
    });
}

fn substituir_comando(
    comando: &str,
    campos: &std::collections::BTreeMap<String, String>,
) -> String {
    let mut saida = String::new();
    let mut chars = comando.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut nome = String::new();
            let mut fechou = false;
            for d in chars.by_ref() {
                if d == '}' {
                    fechou = true;
                    break;
                }
                nome.push(d);
            }
            if fechou {
                saida.push_str(campos.get(&nome).map(String::as_str).unwrap_or(""));
            } else {
                saida.push('{');
                saida.push_str(&nome);
            }
        } else {
            saida.push(c);
        }
    }
    saida
}

fn rerenderizar(estado: &mut EstadoVisual) {
    let programa = estado.programa.clone();
    let l = estado.pixmap.largura;
    let a = estado.pixmap.altura;
    let render = renderizar(&programa, &estado.resultado, l, a);
    estado.pixmap = render.pixmap;
}

fn definir_foco(estado: &mut EstadoVisual, nome: Option<String>) {
    let anterior = estado.foco.clone();
    estado.foco = nome.clone();
    for lista in [&mut estado.resultado.nos, &mut estado.motor.modelo.nos] {
        for no in lista.iter_mut() {
            if Some(&no.nome) == anterior.as_ref() || Some(&no.nome) == nome.as_ref() {
                no.propriedades.remove("_foco");
            }
            if Some(&no.nome) == nome.as_ref() {
                no.propriedades
                    .insert("_foco".into(), mosaico::ast::ValorVisual::Logico(true));
            }
        }
    }
}

fn atualizar_campo(estado: &mut EstadoVisual, nome: &str, valor: String) {
    estado.campos.insert(nome.to_string(), valor.clone());
    for lista in [&mut estado.resultado.nos, &mut estado.motor.modelo.nos] {
        if let Some(no) = lista.iter_mut().find(|n| n.nome == nome) {
            no.texto = Some(valor.clone());
        }
    }
}

fn formatar_resultado_json(bruto: &str) -> Option<(String, String, String)> {
    let v: serde_json::Value = serde_json::from_str(bruto).ok()?;
    formatar_resultado_valor(&v)
}

fn formatar_resultado_valor(v: &serde_json::Value) -> Option<(String, String, String)> {
    let estado = v.get("estado")?.as_str()?.to_string();
    let prova = v
        .get("prova_otimalidade")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let mut linhas = vec![format!("estado: {estado}")];
    if let Some(sol) = v.get("solucao").and_then(|x| x.as_object()) {
        let mut nomes: Vec<&String> = sol.keys().collect();
        nomes.sort();
        for n in nomes {
            if let Some(valor) = sol[n].as_i64() {
                linhas.push(format!("{n} = {valor}"));
            }
        }
    }
    if let Some(objs) = v.get("objetivos").and_then(|x| x.as_array()) {
        let vals: Vec<String> = objs
            .iter()
            .filter_map(|x| x.as_i64())
            .map(|x| x.to_string())
            .collect();
        if !vals.is_empty() {
            linhas.push(format!("objetivos: {}", vals.join(", ")));
        }
    }
    if let Some(nos) = v.get("nos").and_then(|x| x.as_u64()) {
        linhas.push(format!("busca: {nos} nós"));
    }
    linhas.push(format!(
        "prova_de_otimalidade: {}",
        if prova { "sim" } else { "não" }
    ));
    Some((
        linhas.join("\n"),
        estado,
        if prova { "sim" } else { "não" }.into(),
    ))
}

fn processar_saida(bruto: &str) -> Option<(String, String, String)> {
    if let Ok(ponte::Envelope::Resposta(resposta)) =
        serde_json::from_str::<ponte::Envelope>(bruto.trim())
    {
        if !resposta.ok {
            let msg = resposta
                .erro
                .map(|e| format!("{}: {}", e.codigo, e.mensagem))
                .unwrap_or_else(|| "resposta Ponte sem resultado".into());
            return Some((msg, "erro".into(), "não".into()));
        }
        if let Some(resultado) = resposta.resultado {
            let contrato_ok = resultado
                .get("contrato")
                .and_then(|x| x.as_str())
                .map(|x| x == "Planejamento")
                .unwrap_or(false)
                && resultado.get("versao").and_then(|x| x.as_u64()) == Some(1);
            if !contrato_ok {
                return Some((
                    "erro: contrato/versão Ponte incompatível".into(),
                    "erro".into(),
                    "não".into(),
                ));
            }
            if let Some(v) = formatar_resultado_valor(&resultado) {
                return Some(v);
            }
        }
    }
    formatar_resultado_json(bruto)
}

fn aplicar_resumo(
    resultado: &mut mosaico::ResultadoEspacial,
    modelo: &mut mosaico::espaco::ModeloEspacial,
    estado: &str,
    prova: &str,
) {
    let raiz = resultado.nos.first().cloned();
    let nome_estado = raiz
        .as_ref()
        .and_then(|n| n.propriedades.get("estado_em"))
        .and_then(|v| v.como_texto())
        .unwrap_or("ResumoEstadoValor")
        .to_string();
    let nome_prova = raiz
        .as_ref()
        .and_then(|n| n.propriedades.get("prova_em"))
        .and_then(|v| v.como_texto())
        .unwrap_or("ResumoProvaValor")
        .to_string();
    for lista in [&mut resultado.nos, &mut modelo.nos] {
        if let Some(no) = lista.iter_mut().find(|n| n.nome == nome_estado) {
            no.texto = Some(estado.to_string());
        }
        if let Some(no) = lista.iter_mut().find(|n| n.nome == nome_prova) {
            no.texto = Some(prova.to_string());
        }
    }
}

fn executar_comando_de(estado: &mut EstadoVisual, cmd: &str) -> Option<String> {
    let cmd = substituir_comando(cmd, &estado.campos);
    let bruto = executar_servico(&cmd, &estado.base);
    let (saida, resumo_estado, resumo_prova) = match formatar_resultado_json(&bruto) {
        Some((texto, e, p)) => (texto, e, p),
        None => (bruto, "erro".into(), "não".into()),
    };
    aplicar_resumo(
        &mut estado.resultado,
        &mut estado.motor.modelo,
        &resumo_estado,
        &resumo_prova,
    );
    let alvo = estado
        .resultado
        .nos
        .first()
        .and_then(|n| n.propriedades.get("saida_em"))
        .and_then(|v| v.como_texto())
        .map(str::to_string)
        .unwrap_or_else(|| "SaidaSolver".into());
    if let Some(no) = estado.resultado.nos.iter_mut().find(|n| n.nome == alvo) {
        no.texto = Some(saida.clone());
        if let Some(m) = estado.motor.modelo.nos.iter_mut().find(|n| n.nome == alvo) {
            m.texto = Some(saida.clone());
        }
    }
    Some(saida)
}

fn executar_servico(comando: &str, base: &std::path::Path) -> String {
    let partes: Vec<&str> = comando.split_whitespace().collect();
    let Some((programa, args)) = partes.split_first() else {
        return "erro: comando vazio".into();
    };
    match std::process::Command::new(programa)
        .args(args)
        .current_dir(base)
        .env("VINCULO_PONTE", "1")
        .env(
            "VINCULO_REQ_ID",
            format!(
                "mosaico-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ),
        )
        .output()
    {
        Ok(saida) => {
            let mut texto = String::from_utf8_lossy(&saida.stdout).to_string();
            if !saida.status.success() {
                texto.push_str(&format!("\n[processo terminou com {}]", saida.status));
                texto.push_str(&String::from_utf8_lossy(&saida.stderr));
            }
            let linhas: Vec<&str> = texto.lines().take(14).collect();
            linhas.join("\n")
        }
        Err(e) => format!("erro ao executar «{programa}»: {e}"),
    }
}

fn redesenhar_pela_largura(largura: f64, altura: f64) {
    ESTADO.with(|e| {
        let mut guard = e.borrow_mut();
        let Some(estado) = guard.as_mut() else { return };
        estado.resultado = estado.motor.reencaixar(largura, altura);
        let programa = estado.programa.clone();
        let render = renderizar(&programa, &estado.resultado, largura as u32, altura as u32);
        estado.pixmap = render.pixmap;
    });
}

struct DelegadoIvars;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = DelegadoIvars]
    struct Delegado;

    unsafe impl NSObjectProtocol for Delegado {}

    unsafe impl NSApplicationDelegate for Delegado {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminar_ao_fechar(&self, _app: &NSApplication) -> bool {
            true
        }
    }

    unsafe impl NSWindowDelegate for Delegado {
        #[unsafe(method(windowWillClose:))]
        fn janela_fechando(&self, _notificacao: &NSNotification) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

impl Delegado {
    fn novo(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DelegadoIvars);
        unsafe { msg_send![super(this), init] }
    }
}

struct VisualViewIvars;

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = VisualViewIvars]
    struct VisualView;

    impl VisualView {
        #[unsafe(method(isFlipped))]
        fn invertida(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn aceita_foco(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn desenhar(&self, _sujo: NSRect) {
            let pixmap = ESTADO.with(|e| e.borrow().as_ref().map(|s| s.pixmap.clone()));
            let Some(pixmap) = pixmap else { return };
            if let Some(imagem) = imagem_de_pixmap(&pixmap) {
                imagem.drawInRect(self.bounds());
            }
        }

        #[unsafe(method(setFrameSize:))]
        fn mudar_tamanho(&self, tamanho: NSSize) {
            let _: () = unsafe { msg_send![super(self), setFrameSize: tamanho] };
            redesenhar_pela_largura(tamanho.width, tamanho.height);
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseDown:))]
        fn clicar(&self, evento: &NSEvent) {
            let p = self.convertPoint_fromView(evento.locationInWindow(), None);
            let mut titulo_novo = None;
            ESTADO.with(|e| {
                let mut guard = e.borrow_mut();
                let Some(estado) = guard.as_mut() else { return };
                let mut comando = None;
                let mut editavel = false;
                let mut nome_clicado = None;
                if let Some(i) = acertar(&estado.resultado.nos, p.x, p.y) {
                    let no = &estado.resultado.nos[i];
                    let nome = no.nome.clone();
                    nome_clicado = Some(nome.clone());
                    estado.selecionada = Some(nome.clone());
                    titulo_novo = Some(format!("{} — {}", estado.titulo, nome));
                    editavel = no
                        .propriedades
                        .get("editavel")
                        .and_then(|v| match v {
                            mosaico::ast::ValorVisual::Logico(b) => Some(*b),
                            _ => None,
                        })
                        .unwrap_or(false);
                    comando = no
                        .propriedades
                        .get("comando")
                        .and_then(|v| v.como_texto())
                        .map(str::to_string);
                }
                if editavel {
                    definir_foco(estado, nome_clicado);
                    rerenderizar(estado);
                } else if let Some(cmd) = comando {
                    definir_foco(estado, None);
                    executar_comando_de(estado, &cmd);
                    rerenderizar(estado);
                }
            });
            self.setNeedsDisplay(true);
            if let Some(t) = titulo_novo {
                if let Some(janela) = self.window() {
                    janela.setTitle(&objc2_foundation::NSString::from_str(&t));
                }
            }
        }

        #[unsafe(method(keyDown:))]
        fn tecla(&self, evento: &NSEvent) {
            if evento.keyCode() == 53 {
                NSApplication::sharedApplication(self.mtm()).terminate(None);
                return;
            }
            let mut precisa_redesenhar = false;
            ESTADO.with(|e| {
                let mut guard = e.borrow_mut();
                let Some(estado) = guard.as_mut() else { return };
                let foco = estado.foco.clone();
                let codigo = evento.keyCode();
                if codigo == 36 {
                    if let Some(cmd) = estado
                        .resultado
                        .nos
                        .first()
                        .and_then(|n| n.propriedades.get("comando"))
                        .and_then(|v| v.como_texto())
                        .map(str::to_string)
                    {
                        executar_comando_de(estado, &cmd);
                        precisa_redesenhar = true;
                    }
                    return;
                }
                let Some(nome) = foco else { return };
                let mut valor = estado.campos.get(&nome).cloned().unwrap_or_default();
                if codigo == 51 {
                    valor.pop();
                } else if let Some(chars) = evento.characters() {
                    let texto = chars.to_string();
                    for c in texto.chars() {
                        if c.is_ascii_digit() && valor.len() < 12 {
                            valor.push(c);
                        }
                    }
                }
                atualizar_campo(estado, &nome, valor);
                precisa_redesenhar = true;
            });
            if precisa_redesenhar {
                ESTADO.with(|e| {
                    if let Some(estado) = e.borrow_mut().as_mut() {
                        rerenderizar(estado);
                    }
                });
                self.setNeedsDisplay(true);
            }
        }
    }
);

impl VisualView {
    fn nova(mtm: MainThreadMarker, quadro: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(VisualViewIvars);
        unsafe { msg_send![super(this), initWithFrame: quadro] }
    }
}

fn imagem_de_pixmap(pixmap: &Pixmap) -> Option<Retained<NSImage>> {
    let w = pixmap.largura as isize;
    let h = pixmap.altura as isize;
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w,
            h,
            8,
            4,
            true,
            false,
            objc2_app_kit::NSDeviceRGBColorSpace,
            w * 4,
            32,
        )
    }?;
    let ptr = rep.bitmapData();
    if ptr.is_null() {
        return None;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(pixmap.pixels.as_ptr(), ptr, pixmap.pixels.len());
    }
    let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64, h as f64));
    img.addRepresentation(&rep);
    Some(img)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn substitui_campo_no_comando() {
        let mut campos = BTreeMap::new();
        campos.insert("CampoCentro1".to_string(), "90".to_string());
        assert_eq!(
            substituir_comando("./motor {CampoCentro1}", &campos),
            "./motor 90"
        );
        assert_eq!(
            substituir_comando("./motor {Inexistente}", &campos),
            "./motor "
        );
        campos.insert("CampoCentro2".into(), "50".into());
        assert_eq!(
            substituir_comando("./motor {CampoCentro1} {CampoCentro2}", &campos),
            "./motor 90 50"
        );
    }

    #[test]
    fn formata_resultado_json() {
        let bruto = r#"{"estado":"Ótimo","solucao":{"a":30,"b":50},"objetivos":[230],"prova_otimalidade":true,"nos":12}"#;
        let (texto, estado, prova) = formatar_resultado_json(bruto).unwrap();
        assert_eq!(estado, "Ótimo");
        assert_eq!(prova, "sim");
        assert!(texto.contains("a = 30"));
        assert!(texto.contains("objetivos: 230"));
        assert!(texto.contains("busca: 12 nós"));
    }

    #[test]
    fn processa_envelope_ponte() {
        let bruto = r#"{"tipo":"resposta","id":"r1","ok":true,"resultado":{"contrato":"Planejamento","versao":1,"operacao":"resolver_distribuição","estado":"Ótimo","solucao":{"norte":30},"objetivos":[230],"prova_otimalidade":true,"nos":7},"erro":null,"duracao_ms":1,"versao":1}"#;
        let (texto, estado, prova) = processar_saida(bruto).unwrap();
        assert_eq!(estado, "Ótimo");
        assert_eq!(prova, "sim");
        assert!(texto.contains("norte = 30"));
    }

    #[test]
    fn rejeita_envelope_de_outro_contrato() {
        let bruto = r#"{"tipo":"resposta","id":"r1","ok":true,"resultado":{"contrato":"Outro","versao":1,"estado":"Ótimo"},"erro":null,"duracao_ms":0,"versao":1}"#;
        let (_, estado, _) = processar_saida(bruto).unwrap();
        assert_eq!(estado, "erro");
    }
}
