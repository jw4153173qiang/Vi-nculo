//! Ferramenta de linha de comando do Mosaico.

use mosaico::ast::ProgramaMosaico;
use mosaico::compilado::{codificar, descodificar};
use mosaico::espaco::ModeloEspacial;
use mosaico::{renderizar, MotorEspacial, Parser};
use nucleo::Fonte;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const VERSAO: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        ajuda();
        return ExitCode::SUCCESS;
    }
    let r = match args[0].as_str() {
        "ajuda" | "help" | "--ajuda" => {
            ajuda();
            Ok(())
        }
        "versão" | "versao" | "--versão" => {
            println!("Mosaico {VERSAO} — linguagem visual por relações espaciais");
            Ok(())
        }
        "verificar" => verificar(&args[1..]),
        "capturar" => capturar(&args[1..]),
        "examinar-espaço" | "examinar-espaco" => examinar(&args[1..]),
        "compilar" => compilar(&args[1..]),
        "abrir" => abrir(&args[1..]),
        "testar" => testar(&args[1..]),
        "formatar" => formatar(&args[1..]),
        "expor" => expor(&args[1..]),
        outro => {
            eprintln!("erro[MOS900]: comando desconhecido «{outro}»");
            Err(())
        }
    };
    if r.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn ajuda() {
    println!(
        "Mosaico {VERSAO} — linguagem visual nativa\n\
\n\
Uso:\n\
  mosaico verificar <arquivo.mosaico>       valida gramática, âncoras e espaço\n\
  mosaico capturar <arquivo.mosaico>        renderiza e exporta PNG\n\
  mosaico examinar-espaço <arquivo.mosaico> mostra posições e vínculos\n\
  mosaico compilar <arquivo.mosaico>        gera recurso .mosaib\n\
  mosaico abrir <arquivo>                   abre no Navegador Mosaico\n\
  mosaico testar [diretório]                executa páginas de teste\n\
  mosaico formatar <arquivo.mosaico>        normaliza o texto\n\
  mosaico expor <arquivo.mosaico>           exporta o layout em texto\n\
  mosaico versão | ajuda"
    );
}

fn carregar(caminho: &str) -> Result<(Fonte, ProgramaMosaico, PathBuf), ()> {
    let path = PathBuf::from(caminho);
    let src = fs::read_to_string(&path).map_err(|e| {
        eprintln!("erro[MOS901]: não foi possível ler «{caminho}»: {e}");
    })?;
    let fonte = Fonte::nova(caminho, src);
    let mut programa = Parser::novo(&fonte)
        .and_then(|p| p.analisar())
        .map_err(|erros| {
            for e in erros {
                eprintln!("erro[{}] em {}: {}", e.codigo, e.trecho, e.mensagem);
            }
        })?;
    // Carrega aparências irmãs em `aparencias/`.
    let mut candidatos = Vec::new();
    if let Some(dir) = path.parent() {
        candidatos.push(dir.join("aparencias"));
        if let Some(avo) = dir.parent() {
            candidatos.push(avo.join("aparencias"));
        }
    }
    for ap in candidatos {
        if ap.is_dir() {
            if let Ok(entradas) = fs::read_dir(&ap) {
                let mut arquivos: Vec<PathBuf> = entradas
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x == "mosaico").unwrap_or(false))
                    .collect();
                arquivos.sort();
                for a in arquivos {
                    if let Ok(txt) = fs::read_to_string(&a) {
                        let f = Fonte::nova(a.display().to_string(), txt);
                        if let Ok(p) = Parser::novo(&f).and_then(|p| p.analisar()) {
                            programa.aparencias.extend(p.aparencias);
                        }
                    }
                }
            }
        }
    }
    Ok((fonte, programa, path))
}

fn construir(
    caminho: &str,
    largura: Option<f64>,
    altura: Option<f64>,
) -> Result<
    (
        Fonte,
        ProgramaMosaico,
        PathBuf,
        ModeloEspacial,
        mosaico::ResultadoEspacial,
    ),
    (),
> {
    let (fonte, programa, path) = carregar(caminho)?;
    let painel = programa.paineis.first().ok_or_else(|| {
        eprintln!("erro[MOS902]: a página não declara nenhum painel");
    })?;
    let modelo = ModeloEspacial::construir_com_vinculos(painel, &programa);
    let l = largura.unwrap_or(modelo.largura);
    let a = altura.unwrap_or(modelo.altura);
    let mut motor = MotorEspacial::novo(modelo.clone());
    let resultado = motor.reencaixar(l, a);
    Ok((fonte, programa, path, modelo, resultado))
}

fn verificar(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let (_f, programa, _p, modelo, resultado) = construir(caminho, None, None)?;
    println!("página: {}", programa.paineis[0].nome);
    println!("peças: {}", resultado.nos.len() - 1);
    println!("vínculos: {}", modelo.restricoes.len());
    println!("iterações: {}", resultado.iteracoes);
    println!("resíduo obrigatório: {:.4}", resultado.residuo_obrigatorio);
    if !modelo.avisos.is_empty() {
        for a in &modelo.avisos {
            eprintln!("erro[MOS912]: {a}");
        }
        return Err(());
    }
    if resultado.conflitos.is_empty() {
        println!("espaço: consistente");
        Ok(())
    } else {
        for c in &resultado.conflitos {
            eprintln!(
                "conflito[{}] em {}: {} (resíduo {:.2})",
                c.prioridade.rotulo(),
                c.origem,
                c.descricao,
                c.residuo
            );
        }
        Err(())
    }
}

fn capturar(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let mut largura = None;
    let mut altura = None;
    let mut saida = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--largura" | "-l" => {
                i += 1;
                largura = args.get(i).and_then(|s| s.parse().ok());
            }
            "--altura" | "-a" => {
                i += 1;
                altura = args.get(i).and_then(|s| s.parse().ok());
            }
            "--saida" | "-o" => {
                i += 1;
                saida = args.get(i).cloned();
            }
            outro => {
                eprintln!("erro[MOS904]: opção desconhecida «{outro}»");
                return Err(());
            }
        }
        i += 1;
    }
    let (_f, programa, path, _modelo, resultado) = construir(caminho, largura, altura)?;
    if !resultado.conflitos.is_empty() {
        for c in &resultado.conflitos {
            eprintln!("conflito: {} (resíduo {:.2})", c.descricao, c.residuo);
        }
        return Err(());
    }
    let l = largura.unwrap_or(resultado.nos[0].largura) as u32;
    let a = altura.unwrap_or(resultado.nos[0].altura) as u32;
    let render = renderizar(&programa, &resultado, l, a);
    let destino = saida.unwrap_or_else(|| {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("captura");
        format!("{stem}.png")
    });
    render
        .pixmap
        .escrever_png(&destino)
        .map_err(|e| eprintln!("erro[MOS905]: não foi possível gravar PNG: {e}"))?;
    println!("PNG: {destino} ({l}×{a})");
    println!("peças desenhadas: {}", render.nos_desenhados);
    println!("textos: {}", render.textos_desenhados);
    println!("pixels alterados: {}", render.pixels_alterados);
    println!("iterações espaciais: {}", resultado.iteracoes);
    Ok(())
}

fn examinar(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let (_f, _programa, _p, _modelo, r) = construir(caminho, None, None)?;
    for no in &r.nos {
        println!(
            "{:<20} x={:>8.2} y={:>8.2} largura={:>8.2} altura={:>8.2} profundidade={} tipo={}",
            no.nome, no.x, no.y, no.largura, no.altura, no.profundidade, no.tipo
        );
    }
    println!("afetadas: {}", r.pecas_afetadas.join(", "));
    println!("conflitos: {}", r.conflitos.len());
    Ok(())
}

fn compilar(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let saida = if args.len() >= 3 && (args[1] == "-o" || args[1] == "--saida") {
        PathBuf::from(&args[2])
    } else {
        PathBuf::from(caminho).with_extension("mosaib")
    };
    let (_f, programa, _p, modelo, resultado) = construir(caminho, None, None)?;
    if !modelo.avisos.is_empty() {
        for a in &modelo.avisos {
            eprintln!("erro[MOS912]: {a}");
        }
        return Err(());
    }
    if !resultado.conflitos.is_empty() {
        eprintln!("erro[MOS906]: não é possível compilar página com conflito espacial");
        return Err(());
    }
    let painel = &programa.paineis[0];
    let recurso = mosaico::RecursoVisual::de_painel(painel, &programa, &modelo);
    let bytes = codificar(&recurso);
    fs::write(&saida, &bytes).map_err(|e| eprintln!("erro[MOS907]: {e}"))?;
    // Valida o recurso recém-gerado antes de anunciar sucesso.
    match descodificar(&bytes) {
        Ok(r) => {
            println!("recurso .mosaib: {}", saida.display());
            println!("bytes: {}", bytes.len());
            println!("nós: {}", r.nos.len());
            println!("restrições: {}", r.restricoes.len());
            println!("aparências: {}", r.aparencias.len());
            Ok(())
        }
        Err(e) => {
            eprintln!("erro[MOS908]: recurso gerado não valida: {e}");
            Err(())
        }
    }
}

fn abrir(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico ou .mosaib");
        return Err(());
    };
    let exe = std::env::current_exe().ok();
    let candidatos = [
        exe.as_ref()
            .and_then(|e| e.parent())
            .map(|d| d.join("navegador-mosaico")),
        Some(PathBuf::from("navegador-mosaico")),
    ];
    for c in candidatos.into_iter().flatten() {
        if c.exists() {
            let status = Command::new(&c).arg(caminho).status().map_err(|e| {
                eprintln!("erro[MOS909]: não foi possível abrir o navegador: {e}");
            })?;
            return if status.success() { Ok(()) } else { Err(()) };
        }
    }
    eprintln!(
        "erro[MOS909]: Navegador Mosaico não encontrado. Compile-o com \
         «cargo build --release --bin navegador-mosaico»."
    );
    Err(())
}

fn testar(args: &[String]) -> Result<(), ()> {
    let raiz = args.first().map(String::as_str).unwrap_or("testes");
    let p = Path::new(raiz);
    let mut arquivos = Vec::new();
    if p.is_file() {
        arquivos.push(p.to_path_buf());
    } else if p.is_dir() {
        coletar(p, &mut arquivos);
    } else {
        eprintln!("erro[MOS910]: diretório inexistente: {raiz}");
        return Err(());
    }
    arquivos.sort();
    let mut falhas = 0;
    for a in &arquivos {
        let nome = a.display().to_string();
        match construir(&nome, None, None) {
            Ok((_, _, _, _, r)) if r.conflitos.is_empty() => println!("ok    {nome}"),
            Ok((_, _, _, _, r)) => {
                falhas += 1;
                println!("falha {nome}: {} conflitos", r.conflitos.len());
            }
            Err(()) => {
                falhas += 1;
                println!("falha {nome}");
            }
        }
    }
    println!("{} páginas, {} falhas", arquivos.len(), falhas);
    if falhas == 0 {
        Ok(())
    } else {
        Err(())
    }
}

fn coletar(dir: &Path, saida: &mut Vec<PathBuf>) {
    if let Ok(es) = fs::read_dir(dir) {
        for e in es.flatten() {
            let p = e.path();
            if p.is_dir() {
                coletar(&p, saida);
            } else if p.extension().map(|x| x == "mosaico").unwrap_or(false) {
                saida.push(p);
            }
        }
    }
}

fn formatar(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let s = fs::read_to_string(caminho).map_err(|e| eprintln!("erro[MOS911]: {e}"))?;
    let mut linhas: Vec<String> = s
        .replace("\r\n", "\n")
        .lines()
        .map(|l| l.trim_end().to_string())
        .collect();
    while linhas.last().map(|l| l.is_empty()).unwrap_or(false) {
        linhas.pop();
    }
    let out = format!("{}\n", linhas.join("\n"));
    print!("{out}");
    Ok(())
}

fn expor(args: &[String]) -> Result<(), ()> {
    let Some(caminho) = args.first() else {
        eprintln!("erro[MOS903]: informe o arquivo .mosaico");
        return Err(());
    };
    let (_f, _programa, _p, modelo, r) = construir(caminho, None, None)?;
    println!("MOSAICO-LAYOUT 1");
    println!("dimensao {} {}", modelo.largura, modelo.altura);
    for no in &r.nos {
        println!(
            "peca {} {} {} {} {} {} {}",
            escapar(&no.nome),
            no.x,
            no.y,
            no.largura,
            no.altura,
            no.profundidade,
            escapar(&no.tipo)
        );
    }
    for c in &modelo.restricoes {
        println!(
            "vinculo {} {} {}",
            escapar(&c.descricao),
            c.prioridade.rotulo(),
            c.valor
        );
    }
    Ok(())
}

fn escapar(s: &str) -> String {
    s.replace(' ', "_")
}
