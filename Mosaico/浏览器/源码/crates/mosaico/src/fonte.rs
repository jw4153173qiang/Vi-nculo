//! Fonte vetorial de bitmap própria do Mosaico.
//!
//! Não há dependência de fonte do sistema, CSS ou mecanismo de layout web.
//! Cada glifo é uma matriz 5×7 desenhada pelo renderizador. Letras minúsculas
//! são representadas pela forma maiúscula nesta versão; acentos portugueses
//! são compostos com marcas próprias. A limitação é declarada e testada.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    Agudo,
    Grave,
    Circunflexo,
    Til,
    Trema,
    Cedilha,
}

pub fn decompor(c: char) -> (char, Option<Marca>) {
    match c {
        'á' => ('a', Some(Marca::Agudo)),
        'Á' => ('A', Some(Marca::Agudo)),
        'à' => ('a', Some(Marca::Grave)),
        'À' => ('A', Some(Marca::Grave)),
        'â' => ('a', Some(Marca::Circunflexo)),
        'Â' => ('A', Some(Marca::Circunflexo)),
        'ã' => ('a', Some(Marca::Til)),
        'Ã' => ('A', Some(Marca::Til)),
        'ä' => ('a', Some(Marca::Trema)),
        'Ä' => ('A', Some(Marca::Trema)),
        'é' => ('e', Some(Marca::Agudo)),
        'É' => ('E', Some(Marca::Agudo)),
        'è' => ('e', Some(Marca::Grave)),
        'È' => ('E', Some(Marca::Grave)),
        'ê' => ('e', Some(Marca::Circunflexo)),
        'Ê' => ('E', Some(Marca::Circunflexo)),
        'ë' => ('e', Some(Marca::Trema)),
        'Ë' => ('E', Some(Marca::Trema)),
        'í' => ('i', Some(Marca::Agudo)),
        'Í' => ('I', Some(Marca::Agudo)),
        'ì' => ('i', Some(Marca::Grave)),
        'Ì' => ('I', Some(Marca::Grave)),
        'î' => ('i', Some(Marca::Circunflexo)),
        'Î' => ('I', Some(Marca::Circunflexo)),
        'ï' => ('i', Some(Marca::Trema)),
        'Ï' => ('I', Some(Marca::Trema)),
        'ó' => ('o', Some(Marca::Agudo)),
        'Ó' => ('O', Some(Marca::Agudo)),
        'ò' => ('o', Some(Marca::Grave)),
        'Ò' => ('O', Some(Marca::Grave)),
        'ô' => ('o', Some(Marca::Circunflexo)),
        'Ô' => ('O', Some(Marca::Circunflexo)),
        'õ' => ('o', Some(Marca::Til)),
        'Õ' => ('O', Some(Marca::Til)),
        'ö' => ('o', Some(Marca::Trema)),
        'Ö' => ('O', Some(Marca::Trema)),
        'ú' => ('u', Some(Marca::Agudo)),
        'Ú' => ('U', Some(Marca::Agudo)),
        'ù' => ('u', Some(Marca::Grave)),
        'Ù' => ('U', Some(Marca::Grave)),
        'û' => ('u', Some(Marca::Circunflexo)),
        'Û' => ('U', Some(Marca::Circunflexo)),
        'ü' => ('u', Some(Marca::Trema)),
        'Ü' => ('U', Some(Marca::Trema)),
        'ç' => ('c', Some(Marca::Cedilha)),
        'Ç' => ('C', Some(Marca::Cedilha)),
        'ñ' => ('n', Some(Marca::Til)),
        'Ñ' => ('N', Some(Marca::Til)),
        outro => (outro, None),
    }
}

pub fn glifo(c: char) -> [u8; 7] {
    let (c, _) = decompor(c);
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        'a' => [0, 0, 14, 1, 15, 17, 15],
        'b' => [16, 16, 30, 17, 17, 17, 30],
        'c' => [0, 0, 14, 17, 16, 17, 14],
        'd' => [1, 1, 15, 17, 17, 17, 15],
        'e' => [0, 0, 14, 17, 31, 16, 14],
        'f' => [6, 9, 8, 28, 8, 8, 8],
        'g' => [0, 0, 15, 17, 17, 15, 1],
        'h' => [16, 16, 30, 17, 17, 17, 17],
        'i' => [4, 0, 12, 4, 4, 4, 14],
        'j' => [2, 0, 6, 2, 2, 18, 12],
        'k' => [16, 16, 18, 20, 24, 20, 18],
        'l' => [12, 4, 4, 4, 4, 4, 14],
        'm' => [0, 0, 27, 21, 21, 21, 21],
        'n' => [0, 0, 30, 17, 17, 17, 17],
        'o' => [0, 0, 14, 17, 17, 17, 14],
        'p' => [0, 0, 30, 17, 17, 30, 16],
        'q' => [0, 0, 15, 17, 17, 15, 1],
        'r' => [0, 0, 22, 25, 16, 16, 16],
        's' => [0, 0, 15, 16, 14, 1, 30],
        't' => [4, 4, 31, 4, 4, 5, 2],
        'u' => [0, 0, 17, 17, 17, 17, 15],
        'v' => [0, 0, 17, 17, 17, 10, 4],
        'w' => [0, 0, 17, 17, 21, 21, 10],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 0, 17, 17, 17, 15, 1],
        'z' => [0, 0, 31, 2, 4, 8, 31],
        ' ' => [0; 7],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 4, 4, 8],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        ';' => [0, 4, 4, 0, 4, 4, 8],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '%' => [25, 26, 2, 4, 8, 11, 19],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '=' => [0, 31, 0, 31, 0, 0, 0],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '«' => [0, 5, 10, 20, 10, 5, 0],
        '»' => [0, 20, 10, 5, 10, 20, 0],
        '·' => [0, 0, 0, 4, 0, 0, 0],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '*' => [0, 21, 14, 31, 14, 21, 0],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        '"' => [10, 10, 0, 0, 0, 0, 0],
        '|' => [4, 4, 4, 4, 4, 4, 4],
        '\\' => [16, 8, 8, 4, 2, 2, 1],
        '#' => [10, 31, 10, 10, 31, 10, 0],
        '≥' => [0, 16, 8, 4, 8, 16, 31],
        '≤' => [0, 1, 2, 4, 2, 1, 31],
        '—' => [0, 0, 0, 31, 0, 0, 0],
        '…' => [0, 0, 0, 0, 0, 0, 21],
        '•' => [0, 0, 4, 14, 4, 0, 0],
        '→' => [0, 4, 2, 31, 2, 4, 0],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        _ => [31, 17, 17, 5, 4, 0, 4],
    }
}

pub fn marca(c: char) -> Option<Marca> {
    decompor(c).1
}

/// Avanço horizontal de um caractere em pixels de fonte (escala 1).
pub fn avanco(c: char) -> i32 {
    if c == ' ' {
        4
    } else {
        6
    }
}

pub fn largura_texto(texto: &str, escala: i32) -> i32 {
    texto
        .chars()
        .map(|c| if c == '\n' { 0 } else { avanco(c) * escala })
        .sum::<i32>()
        .saturating_sub(escala)
}
