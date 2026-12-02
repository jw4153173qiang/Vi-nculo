//! Rasterizador nativo do Mosaico e codificador PNG próprio.

use crate::fonte;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub const TRANSPARENTE: Rgba = Rgba(0, 0, 0, 0);
    pub const BRANCO: Rgba = Rgba(255, 255, 255, 255);
    pub const PRETO: Rgba = Rgba(17, 24, 39, 255);

    pub fn misturar(self, fundo: Rgba) -> Rgba {
        if self.3 == 255 {
            return self;
        }
        if self.3 == 0 {
            return fundo;
        }
        let a = self.3 as u32;
        let ia = 255 - a;
        Rgba(
            ((self.0 as u32 * a + fundo.0 as u32 * ia) / 255) as u8,
            ((self.1 as u32 * a + fundo.1 as u32 * ia) / 255) as u8,
            ((self.2 as u32 * a + fundo.2 as u32 * ia) / 255) as u8,
            ((a * 255 + fundo.3 as u32 * ia) / 255) as u8,
        )
    }
}

#[derive(Debug, Clone)]
pub struct Pixmap {
    pub largura: u32,
    pub altura: u32,
    pub pixels: Vec<u8>,
}

impl Pixmap {
    pub fn novo(largura: u32, altura: u32, fundo: Rgba) -> Self {
        let mut p = Self {
            largura,
            altura,
            pixels: vec![0; largura as usize * altura as usize * 4],
        };
        p.preencher(fundo);
        p
    }

    pub fn preencher(&mut self, cor: Rgba) {
        for y in 0..self.altura {
            for x in 0..self.largura {
                self.pixel(x as i32, y as i32, cor);
            }
        }
    }

    #[inline]
    pub fn pixel(&mut self, x: i32, y: i32, cor: Rgba) {
        if x < 0 || y < 0 || x >= self.largura as i32 || y >= self.altura as i32 {
            return;
        }
        let i = (y as usize * self.largura as usize + x as usize) * 4;
        let atual = Rgba(
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        );
        let c = cor.misturar(atual);
        self.pixels[i] = c.0;
        self.pixels[i + 1] = c.1;
        self.pixels[i + 2] = c.2;
        self.pixels[i + 3] = c.3;
    }

    pub fn retangulo(&mut self, x: i32, y: i32, w: i32, h: i32, cor: Rgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        for py in y..y + h {
            for px in x..x + w {
                self.pixel(px, py, cor);
            }
        }
    }

    pub fn contorno_retangulo(&mut self, x: i32, y: i32, w: i32, h: i32, esp: i32, cor: Rgba) {
        if w <= 0 || h <= 0 || esp <= 0 {
            return;
        }
        self.retangulo(x, y, w, esp, cor);
        self.retangulo(x, y + h - esp, w, esp, cor);
        self.retangulo(x, y, esp, h, cor);
        self.retangulo(x + w - esp, y, esp, h, cor);
    }

    pub fn retangulo_arredondado(&mut self, x: i32, y: i32, w: i32, h: i32, raio: i32, cor: Rgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = raio.max(0).min(w / 2).min(h / 2);
        if r == 0 {
            self.retangulo(x, y, w, h, cor);
            return;
        }
        self.retangulo(x + r, y, w - 2 * r, h, cor);
        self.retangulo(x, y + r, r, h - 2 * r, cor);
        self.retangulo(x + w - r, y + r, r, h - 2 * r, cor);
        // Cantos por distância ao centro do arco.
        for (cx, cy) in [
            (x + r, y + r),
            (x + w - r - 1, y + r),
            (x + r, y + h - r - 1),
            (x + w - r - 1, y + h - r - 1),
        ] {
            for py in cy - r..=cy + r {
                for px in cx - r..=cx + r {
                    let dx = px - cx;
                    let dy = py - cy;
                    if dx * dx + dy * dy <= r * r {
                        self.pixel(px, py, cor);
                    }
                }
            }
        }
    }

    pub fn linha(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, cor: Rgba) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut erro = dx + dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            self.pixel(x, y, cor);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * erro;
            if e2 >= dy {
                erro += dy;
                x += sx;
            }
            if e2 <= dx {
                erro += dx;
                y += sy;
            }
        }
    }

    pub fn circulo(&mut self, cx: i32, cy: i32, r: i32, cor: Rgba) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r {
                    self.pixel(cx + x, cy + y, cor);
                }
            }
        }
    }

    pub fn poligono(&mut self, pontos: &[(i32, i32)], cor: Rgba) {
        if pontos.len() < 3 {
            return;
        }
        let min_y = pontos.iter().map(|p| p.1).min().unwrap();
        let max_y = pontos.iter().map(|p| p.1).max().unwrap();
        for y in min_y..=max_y {
            let mut intersecoes = Vec::new();
            for i in 0..pontos.len() {
                let (x1, y1) = pontos[i];
                let (x2, y2) = pontos[(i + 1) % pontos.len()];
                if (y1 <= y && y2 > y) || (y2 <= y && y1 > y) {
                    let x = x1 + (y - y1) * (x2 - x1) / (y2 - y1);
                    intersecoes.push(x);
                }
            }
            intersecoes.sort_unstable();
            for par in intersecoes.chunks(2) {
                if par.len() == 2 {
                    for x in par[0]..=par[1] {
                        self.pixel(x, y, cor);
                    }
                }
            }
        }
    }

    pub fn texto(
        &mut self,
        x: i32,
        y: i32,
        texto: &str,
        cor: Rgba,
        escala: i32,
        negrito: bool,
        clip: Option<(i32, i32, i32, i32)>,
    ) -> i32 {
        let escala = escala.max(1);
        let mut cx = x;
        let mut cy = y;
        for c in texto.chars() {
            if c == '\n' {
                cx = x;
                cy += 9 * escala;
                continue;
            }
            let (base, _) = fonte::decompor(c);
            let g = fonte::glifo(base);
            for (linha, bits) in g.iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        for sy in 0..escala {
                            for sx in 0..escala {
                                let px = cx + col * escala + sx;
                                let py = cy + linha as i32 * escala + sy;
                                if dentro(px, py, clip) {
                                    self.pixel(px, py, cor);
                                }
                                if negrito && dentro(px + 1, py, clip) {
                                    self.pixel(px + 1, py, cor);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(marca) = fonte::marca(c) {
                let my = match marca {
                    fonte::Marca::Cedilha => cy + 7 * escala,
                    _ => cy - 2 * escala,
                };
                let (dx, largura) = match marca {
                    fonte::Marca::Agudo => (3, 2),
                    fonte::Marca::Grave => (1, 2),
                    fonte::Marca::Circunflexo => (1, 3),
                    fonte::Marca::Til => (1, 3),
                    fonte::Marca::Trema => (1, 3),
                    fonte::Marca::Cedilha => (2, 2),
                };
                for i in 0..largura {
                    let px = cx + (dx + i) * escala;
                    let py = match marca {
                        fonte::Marca::Agudo => my + (largura - 1 - i) * escala,
                        fonte::Marca::Grave => my + i * escala,
                        fonte::Marca::Circunflexo => {
                            if i == 1 {
                                my + escala
                            } else {
                                my
                            }
                        }
                        fonte::Marca::Til => {
                            if i == 1 {
                                my + escala
                            } else {
                                my
                            }
                        }
                        fonte::Marca::Trema => {
                            if i == 0 {
                                my
                            } else {
                                my
                            }
                        }
                        fonte::Marca::Cedilha => my,
                    };
                    for sy in 0..escala {
                        for sx in 0..escala {
                            if dentro(px + sx, py + sy, clip) {
                                self.pixel(px + sx, py + sy, cor);
                            }
                        }
                    }
                }
            }
            cx += fonte::avanco(c) * escala;
        }
        cx - x
    }

    pub fn escrever_png(&self, caminho: impl AsRef<Path>) -> io::Result<()> {
        let bytes = self.png();
        fs::write(caminho, bytes)
    }

    pub fn png(&self) -> Vec<u8> {
        let mut saida = Vec::new();
        saida.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&self.largura.to_be_bytes());
        ihdr.extend_from_slice(&self.altura.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut saida, b"IHDR", &ihdr);
        let mut cru = Vec::with_capacity((self.largura as usize * 4 + 1) * self.altura as usize);
        for y in 0..self.altura {
            cru.push(0);
            let inicio = y as usize * self.largura as usize * 4;
            cru.extend_from_slice(&self.pixels[inicio..inicio + self.largura as usize * 4]);
        }
        let mut zlib = vec![0x78, 0x01];
        let mut pos = 0;
        while pos < cru.len() {
            let n = (cru.len() - pos).min(65535);
            let final_ = pos + n >= cru.len();
            zlib.push(if final_ { 1 } else { 0 });
            zlib.extend_from_slice(&(n as u16).to_le_bytes());
            zlib.extend_from_slice(&(!(n as u16)).to_le_bytes());
            zlib.extend_from_slice(&cru[pos..pos + n]);
            pos += n;
        }
        zlib.extend_from_slice(&adler32(&cru).to_be_bytes());
        chunk(&mut saida, b"IDAT", &zlib);
        chunk(&mut saida, b"IEND", &[]);
        saida
    }
}

fn dentro(x: i32, y: i32, clip: Option<(i32, i32, i32, i32)>) -> bool {
    match clip {
        Some((cx, cy, cw, ch)) => x >= cx && y >= cy && x < cx + cw && y < cy + ch,
        None => true,
    }
}

fn chunk(saida: &mut Vec<u8>, tipo: &[u8; 4], dados: &[u8]) {
    saida.extend_from_slice(&(dados.len() as u32).to_be_bytes());
    saida.extend_from_slice(tipo);
    saida.extend_from_slice(dados);
    let mut crc_dados = Vec::with_capacity(4 + dados.len());
    crc_dados.extend_from_slice(tipo);
    crc_dados.extend_from_slice(dados);
    saida.extend_from_slice(&crc32(&crc_dados).to_be_bytes());
}

fn crc32(dados: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in dados {
        crc ^= b as u32;
        for _ in 0..8 {
            let mascara = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mascara);
        }
    }
    !crc
}

fn adler32(dados: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &x in dados {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn png_tem_assinatura_e_chunks() {
        let p = Pixmap::novo(10, 10, Rgba(1, 2, 3, 255));
        let bytes = p.png();
        assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(bytes.windows(4).any(|w| w == b"IEND"));
    }

    #[test]
    fn texto_desenhado_altera_pixels() {
        let mut p = Pixmap::novo(50, 20, Rgba::BRANCO);
        let antes = p.pixels.clone();
        p.texto(2, 2, "ÁREA", Rgba::PRETO, 1, false, None);
        assert_ne!(antes, p.pixels);
    }

    #[test]
    fn retangulo_arredondado_nao_pinta_fora() {
        let mut p = Pixmap::novo(20, 20, Rgba::BRANCO);
        p.retangulo_arredondado(5, 5, 10, 10, 4, Rgba::PRETO);
        assert_eq!(p.pixels[(0 * 20 + 0) * 4], 255);
        assert_eq!(p.pixels[(10 * 20 + 10) * 4], 17);
    }
}
