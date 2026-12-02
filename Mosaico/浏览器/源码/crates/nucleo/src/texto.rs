//! Normalização Unicode e identificadores portugueses.
//!
//! A forma canônica usada pelo compilador é NFC. Para manter o primeiro
//! bootstrap sem dependências externas, implementamos a composição canônica
//! dos caracteres latinos usados pelo português (á, é, í, ó, ú, â, ê, ô, ã, õ,
//! ç e suas maiúsculas). Outros caracteres já decompostos são preservados e
//! continuam válidos como identificadores, mas não são fundidos.

/// Combina uma letra base com um sinal diacrítico quando existe um caractere
/// pré-composto correspondente em NFC.
fn compor(base: char, marca: char) -> Option<char> {
    Some(match (base, marca) {
        ('a', '\u{0301}') => 'á',
        ('a', '\u{0300}') => 'à',
        ('a', '\u{0302}') => 'â',
        ('a', '\u{0303}') => 'ã',
        ('a', '\u{0308}') => 'ä',
        ('e', '\u{0301}') => 'é',
        ('e', '\u{0300}') => 'è',
        ('e', '\u{0302}') => 'ê',
        ('e', '\u{0308}') => 'ë',
        ('i', '\u{0301}') => 'í',
        ('i', '\u{0300}') => 'ì',
        ('i', '\u{0302}') => 'î',
        ('i', '\u{0308}') => 'ï',
        ('o', '\u{0301}') => 'ó',
        ('o', '\u{0300}') => 'ò',
        ('o', '\u{0302}') => 'ô',
        ('o', '\u{0303}') => 'õ',
        ('o', '\u{0308}') => 'ö',
        ('u', '\u{0301}') => 'ú',
        ('u', '\u{0300}') => 'ù',
        ('u', '\u{0302}') => 'û',
        ('u', '\u{0308}') => 'ü',
        ('c', '\u{0327}') => 'ç',
        ('n', '\u{0303}') => 'ñ',
        ('A', '\u{0301}') => 'Á',
        ('A', '\u{0300}') => 'À',
        ('A', '\u{0302}') => 'Â',
        ('A', '\u{0303}') => 'Ã',
        ('A', '\u{0308}') => 'Ä',
        ('E', '\u{0301}') => 'É',
        ('E', '\u{0300}') => 'È',
        ('E', '\u{0302}') => 'Ê',
        ('E', '\u{0308}') => 'Ë',
        ('I', '\u{0301}') => 'Í',
        ('I', '\u{0300}') => 'Ì',
        ('I', '\u{0302}') => 'Î',
        ('I', '\u{0308}') => 'Ï',
        ('O', '\u{0301}') => 'Ó',
        ('O', '\u{0300}') => 'Ò',
        ('O', '\u{0302}') => 'Ô',
        ('O', '\u{0303}') => 'Õ',
        ('O', '\u{0308}') => 'Ö',
        ('U', '\u{0301}') => 'Ú',
        ('U', '\u{0300}') => 'Ù',
        ('U', '\u{0302}') => 'Û',
        ('U', '\u{0308}') => 'Ü',
        ('C', '\u{0327}') => 'Ç',
        ('N', '\u{0303}') => 'Ñ',
        _ => return None,
    })
}

fn eh_marca(s: char) -> bool {
    matches!(
        s as u32,
        0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
    )
}

/// Normaliza a entrada para NFC no subconjunto latino português.
pub fn normalizar_nfc_portugues(entrada: &str) -> String {
    let mut saida = String::with_capacity(entrada.len());
    let mut base: Option<char> = None;
    for c in entrada.chars() {
        if eh_marca(c) {
            if let Some(b) = base {
                if let Some(composto) = compor(b, c) {
                    // Substitui a base já emitida.
                    saida.pop();
                    saida.push(composto);
                    base = Some(composto);
                    continue;
                }
            }
            saida.push(c);
        } else {
            saida.push(c);
            base = Some(c);
        }
    }
    saida
}

pub fn eh_letra_identificador(c: char) -> bool {
    if c == '_' {
        return true;
    }
    if c.is_ascii_alphabetic() {
        return true;
    }
    // Letras Unicode, excluindo marcas combinatórias isoladas.
    c.is_alphabetic() && !eh_marca(c)
}

pub fn eh_continuacao_identificador(c: char) -> bool {
    eh_letra_identificador(c) || c.is_ascii_digit() || matches!(c, '\u{0301}'..='\u{036F}')
}

/// Normaliza e devolve o identificador canônico.
pub fn identificador_normalizado(bruto: &str) -> String {
    normalizar_nfc_portugues(bruto)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn compoe_acentos_decompostos() {
        let decomposto = "acc\u{0327}a\u{0303}o";
        assert_eq!(normalizar_nfc_portugues(decomposto), "acção");
        assert_eq!(
            normalizar_nfc_portugues("gera\u{0063}\u{0327}a\u{0303}o"),
            "geração"
        );
    }

    #[test]
    fn aceita_identificador_com_acento() {
        assert!(eh_letra_identificador('ç'));
        assert!(eh_letra_identificador('ã'));
        assert!(eh_continuacao_identificador('9'));
    }
}
