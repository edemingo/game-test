//! Personaje animado que se dirige: una hoja de 10 x 10 fotogramas.
//!
//! El juego usa las nueve primeras filas, con estas columnas:
//! 1. Quieto: de frente (4), de espaldas (2), izquierda (2) y derecha (2).
//! 2. Andar: de frente (3), de espaldas (3), izquierda (2) y derecha (2).
//! 3. Correr: igual que andar.
//! 4. Saltar: cinco fases hacia la derecha y las mismas hacia la izquierda.
//! 5. Puños: igual que saltar, como las dos siguientes.
//! 6. Patada.
//! 7. Carga del poder.
//! 8. Descarga: personaje (2) y onda (3) a la derecha, y lo mismo a la izquierda.
//! 9. Caída al quedarse sin vida: cinco fases a la derecha y cinco a la izquierda.

use crate::{Esquina, pixel};
use image::{RgbaImage, imageops};
use minifb::Key;
use std::path::Path;

const HOJA_GUERRERA: &[u8] = include_bytes!("../assets/guerrera.png");
const HOJA_ASCUA: &[u8] = include_bytes!("../assets/ascua.png");
const HOJA_ZOMBI: &[u8] = include_bytes!("../assets/zombi.png");
/// Tonos de la túnica de Ascua (sombra, base y luz), que toman el color elegido.
const TUNICA: [[u8; 3]; 3] = [[170, 97, 50], [243, 139, 71], [248, 180, 135]];
/// Fotogramas por lado, y píxeles que puede medir como mucho cada uno.
pub const POR_LADO: usize = 10;
const LADO_MAXIMO: usize = 160;

/// Quién se mueve por el panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Personaje {
    Guerrera,
    Ascua,
    /// El de los enemigos: solo tiene las filas 1, 2, 3, 5 y 9.
    Zombi,
    /// El cuadrado de siempre: un cubo en la vista 3D.
    Cubo,
    /// Otra hoja de fotogramas, en un fichero PNG.
    Fichero(String),
}

impl Personaje {
    pub fn leer(valor: &str) -> Result<Self, String> {
        match valor {
            "guerrera" => Ok(Self::Guerrera),
            "ascua" => Ok(Self::Ascua),
            "cubo" => Ok(Self::Cubo),
            _ if valor.to_lowercase().ends_with(".png") => Ok(Self::Fichero(valor.into())),
            _ => Err(format!(
                "personaje no válido: '{valor}' (usa guerrera, ascua, cubo o un fichero .png)"
            )),
        }
    }

    /// Carga su hoja de fotogramas con el fondo transparente; el cubo no tiene.
    pub fn hoja(&self, carpeta: &Path, color: u32) -> Result<Option<RgbaImage>, String> {
        let (nombre, bytes) = match self {
            Self::Cubo => return Ok(None),
            Self::Guerrera => ("guerrera", HOJA_GUERRERA.to_vec()),
            Self::Ascua => ("ascua", HOJA_ASCUA.to_vec()),
            Self::Zombi => ("zombi", HOJA_ZOMBI.to_vec()),
            Self::Fichero(f) => {
                let bytes = std::fs::read(carpeta.join(f))
                    .map_err(|e| format!("no se puede leer el personaje {f}: {e}"))?;
                (f.as_str(), bytes)
            }
        };
        let imagen = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(|e| format!("el personaje {nombre} no es un PNG válido: {e}"))?;
        let mut hoja = imagen.into_rgba8();
        let (ancho, alto) = hoja.dimensions();
        if ancho != alto || (ancho as usize) < POR_LADO {
            return Err(format!(
                "el personaje {nombre} mide {ancho}x{alto}: la hoja tiene que ser cuadrada, de 10 x 10 fotogramas"
            ));
        }
        quitar_fondo(&mut hoja);
        if *self == Self::Ascua {
            tenir(&mut hoja, color);
        }
        // Se ajusta para que los fotogramas midan un número entero de píxeles.
        let lado = ((ancho as usize / POR_LADO).min(LADO_MAXIMO) * POR_LADO) as u32;
        if ancho != lado {
            hoja = imageops::resize(&hoja, lado, lado, imageops::FilterType::Triangle);
        }
        Ok(Some(hoja))
    }
}

/// Hace transparente el fondo liso, que es el color de la primera esquina.
fn quitar_fondo(hoja: &mut RgbaImage) {
    let fondo = hoja.get_pixel(0, 0).0;
    if fondo[3] == 0 {
        return;
    }
    let parecido = |p: [u8; 4]| (0..3).all(|i| p[i].abs_diff(fondo[i]) <= 40);
    if fondo[0] < 90 && fondo[1] > 180 && fondo[2] < 90 {
        // El verde puro no forma parte del personaje: se quita entero.
        for pixel in hoja.pixels_mut().filter(|p| parecido(p.0)) {
            pixel.0 = [0; 4];
        }
        return;
    }
    // Con otro fondo, como el blanco, solo lo que rodea al personaje: así no se
    // borran los ojos o los brillos.
    let (ancho, alto) = hoja.dimensions();
    let mut pendientes: Vec<(u32, u32)> = (0..ancho)
        .flat_map(|x| [(x, 0), (x, alto - 1)])
        .chain((0..alto).flat_map(|y| [(0, y), (ancho - 1, y)]))
        .collect();
    while let Some((x, y)) = pendientes.pop() {
        let pixel = hoja.get_pixel_mut(x, y);
        if pixel.0[3] == 0 || !parecido(pixel.0) {
            continue;
        }
        pixel.0 = [0; 4];
        pendientes.extend([
            (x.saturating_sub(1), y),
            ((x + 1).min(ancho - 1), y),
            (x, y.saturating_sub(1)),
            (x, (y + 1).min(alto - 1)),
        ]);
    }
}

fn tenir(hoja: &mut RgbaImage, color: u32) {
    let [_, r, g, b] = color.to_be_bytes();
    let base = [r, g, b];
    let tonos = [
        base.map(|c| (c as f32 * 0.7) as u8),
        base,
        base.map(|c| c / 2 + 127),
    ];
    for pixel in hoja.pixels_mut() {
        if let Some(i) = TUNICA.iter().position(|t| *t == pixel.0[..3]) {
            pixel.0[..3].copy_from_slice(&tonos[i]);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ritmo {
    Quieto,
    Andando,
    Corriendo,
}

/// Fila y columna del fotograma, según hacia dónde se le ve mirar, lo que hace y
/// los segundos que lleva haciéndolo.
pub fn fotograma(mirada: Key, ritmo: Ritmo, segundos: f32) -> (usize, usize) {
    let paso = |por_segundo: f32| (segundos * por_segundo) as usize;
    let (fila, por_segundo) = match ritmo {
        Ritmo::Quieto => {
            let columna = match mirada {
                Key::Up => [4, 5][paso(1.7) % 2],
                Key::Left => [6, 7][paso(1.7) % 2],
                Key::Right => [8, 9][paso(1.7) % 2],
                // De frente, parpadea de vez en cuando.
                _ => [0, 1, 0, 1, 0, 2][paso(1.7) % 6],
            };
            return (0, columna);
        }
        Ritmo::Andando => (1, 9.0),
        Ritmo::Corriendo => (2, 14.0),
    };
    let i = paso(por_segundo) % 4;
    // Al correr de lado se alternan las dos zancadas.
    match (ritmo, mirada) {
        (Ritmo::Corriendo, Key::Left) => return (fila, 6 + i / 2),
        (Ritmo::Corriendo, Key::Right) => return (fila, 8 + i / 2),
        _ => {}
    }
    match mirada {
        Key::Up => (fila, [3, 4, 5, 4][i]),
        // De lado, el cruce de las piernas es la postura de reposo.
        Key::Left => [(fila, 6), (0, 6), (fila, 7), (0, 6)][i],
        Key::Right => [(fila, 8), (0, 8), (fila, 9), (0, 8)][i],
        _ => (fila, [0, 1, 2, 1][i]),
    }
}

/// Fotograma de un salto, según la parte recorrida, de 0 a 1.
pub fn fotograma_salto(mirada: Key, parte: f32) -> (usize, usize) {
    let fase = [0.12, 0.35, 0.65, 0.9]
        .iter()
        .filter(|limite| parte >= **limite)
        .count();
    match mirada {
        Key::Right => (3, fase),
        Key::Left => (3, 5 + fase),
        // De frente y de espaldas no hay dibujos de salto: va con los pies juntos.
        Key::Up => (2, 4),
        _ => (2, 1),
    }
}

/// Fotograma de quien se queda sin vida: cae en medio segundo y no se levanta.
pub fn fotograma_caida(mirada: Key, segundos: f32) -> (usize, usize) {
    let lado = if mirada == Key::Left { 5 } else { 0 };
    (8, lado + ((segundos * 10.0) as usize).min(4))
}

/// Dibuja un fotograma en la vista 2D, del tamaño de un hueco y girado en contra del reloj.
#[allow(clippy::too_many_arguments)]
pub fn pintar_2d(
    buffer: &mut [u32],
    ancho: usize,
    hueco: usize,
    esquina: Esquina,
    hoja: &RgbaImage,
    (fila, col): (usize, usize),
    octavos: i8,
) {
    // Se aprovecha la parte del fotograma que ocupa el personaje: lo de encima del
    // suelo, que está a 60/64 de la altura.
    let lado = hoja.width() as usize / POR_LADO;
    let recorte = lado * 60 / 64;
    let margen = (lado - recorte) / 2;
    let interior = hueco.saturating_sub(1);
    let (seno, coseno) = (octavos as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
    for y in 0..interior {
        for x in 0..interior {
            // Media de los píxeles que caen en este, para que se vea bien en pequeño.
            let tramo = |i: usize| {
                let desde = i * recorte / interior;
                desde..((i + 1) * recorte / interior).max(desde + 1)
            };
            let (mut suma, mut opacos, mut total) = ([0u32; 3], 0, 0);
            for sy in tramo(y) {
                for sx in tramo(x) {
                    // Se busca el píxel de antes de girar el dibujo.
                    let medio = (recorte - 1) as f32 / 2.0;
                    let (dx, dy) = (sx as f32 - medio, sy as f32 - medio);
                    let sx = (medio + dx * coseno - dy * seno).round();
                    let sy = (medio + dx * seno + dy * coseno).round();
                    total += 1;
                    let dentro = 0.0..recorte as f32;
                    if !dentro.contains(&sx) || !dentro.contains(&sy) {
                        continue;
                    }
                    let (sx, sy) = (sx as usize, sy as usize);
                    let (px, py) = (col * lado + margen + sx, fila * lado + sy);
                    let p = hoja.get_pixel(px as u32, py as u32).0;
                    if p[3] > 127 {
                        opacos += 1;
                        for i in 0..3 {
                            suma[i] += p[i] as u32;
                        }
                    }
                }
            }
            let Some(i) = pixel(buffer.len(), ancho, esquina, (x + 1, y + 1)) else {
                continue;
            };
            let destino = &mut buffer[i];
            let detras = destino.to_be_bytes();
            let mezcla: [u8; 3] = std::array::from_fn(|i| {
                ((suma[i] + detras[i + 1] as u32 * (total - opacos)) / total) as u8
            });
            *destino = u32::from_be_bytes([0, mezcla[0], mezcla[1], mezcla[2]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn guardar(nombre: &str, imagen: &RgbaImage) -> Personaje {
        let ruta = std::env::temp_dir().join(format!("{}-{nombre}.png", std::process::id()));
        imagen.save(&ruta).unwrap();
        Personaje::Fichero(ruta.to_str().unwrap().into())
    }

    fn cargar(p: &Personaje) -> Result<Option<RgbaImage>, String> {
        let hoja = p.hoja(Path::new(""), 0x0000FF);
        if let Personaje::Fichero(ruta) = p {
            let _ = std::fs::remove_file(ruta);
        }
        hoja
    }

    #[test]
    fn ascua_tiene_cien_fotogramas_sin_fondo_y_con_el_color_elegido() {
        let hoja = cargar(&Personaje::Ascua).unwrap().unwrap();
        assert_eq!(hoja.dimensions(), (640, 640));
        for i in 0..100u32 {
            let (x, y) = (i % 10 * 64, i / 10 * 64);
            let recorte = imageops::crop_imm(&hoja, x, y, 64, 64).to_image();
            let opacos = recorte.pixels().filter(|p| p.0[3] > 0).count();
            assert!((60..3000).contains(&opacos), "fotograma {i}: {opacos}");
        }
        assert!(hoja.pixels().all(|p| p.0[..3] != [0, 255, 0]));
        assert!(
            hoja.pixels().any(|p| p.0 == [0, 0, 255, 255]),
            "túnica azul"
        );
        assert!(
            hoja.pixels()
                .all(|p| !TUNICA.contains(&[p.0[0], p.0[1], p.0[2]]))
        );
    }

    #[test]
    fn la_guerrera_tiene_los_fotogramas_que_se_usan() {
        let hoja = cargar(&Personaje::Guerrera).unwrap().unwrap();
        assert_eq!(hoja.dimensions(), (1600, 1600));
        for i in 0..40u32 {
            let f = imageops::crop_imm(&hoja, i % 10 * 160, i / 10 * 160, 160, 160).to_image();
            let opacos: Vec<_> = f.enumerate_pixels().filter(|p| p.2.0[3] > 127).collect();
            assert!(
                (3800..8000).contains(&opacos.len()),
                "{i}: {}",
                opacos.len()
            );
            // Centrada, sin tocar los bordes y con los pies cerca del suelo (145).
            let (x0, x1) = (
                opacos.iter().map(|p| p.0).min().unwrap(),
                opacos.iter().map(|p| p.0).max().unwrap(),
            );
            let abajo = opacos.iter().map(|p| p.1).max().unwrap();
            assert!(x0 > 20 && x1 < 140, "{i}: {x0}-{x1}");
            assert!((130..=148).contains(&abajo), "{i}: {abajo}");
        }
    }

    #[test]
    fn los_golpes_y_poderes_caben_en_su_fotograma() {
        for personaje in [Personaje::Guerrera, Personaje::Ascua] {
            let hoja = cargar(&personaje).unwrap().unwrap();
            let lado = hoja.width() / 10;
            for i in 40..90u32 {
                let (x, y) = (i % 10 * lado, i / 10 * lado);
                let f = imageops::crop_imm(&hoja, x, y, lado, lado).to_image();
                let opacos = f.pixels().filter(|p| p.0[3] > 127).count() as u32;
                assert!(opacos * 60 > lado * lado, "{personaje:?} {i}: {opacos}");
                let costados = (0..lado)
                    .any(|y| f.get_pixel(0, y).0[3] > 127 || f.get_pixel(lado - 1, y).0[3] > 127);
                assert!(!costados, "{personaje:?} {i} se corta");
            }
        }
    }

    #[test]
    fn el_zombi_tiene_los_fotogramas_que_se_usan() {
        let hoja = cargar(&Personaje::Zombi).unwrap().unwrap();
        let lado = hoja.width() / 10;
        for i in (0..30).chain(40..50).chain(80..90u32) {
            let f = imageops::crop_imm(&hoja, i % 10 * lado, i / 10 * lado, lado, lado).to_image();
            let opacos = f.pixels().filter(|p| p.0[3] > 127).count() as u32;
            assert!(opacos * 10 > lado * lado, "fotograma {i}: {opacos}");
            let borde = |x| (0..lado).any(|y| f.get_pixel(x, y).0[3] > 127);
            assert!(!borde(0) && !borde(lado - 1), "el {i} se corta");
        }
    }

    #[test]
    fn admite_otras_hojas_con_fondo_blanco() {
        // Un cuadro oscuro con un "ojo" blanco dentro, que no se debe borrar.
        let mut hoja = RgbaImage::from_pixel(640, 640, Rgba([255; 4]));
        for (x, y) in (10..50).flat_map(|x| (10..50).map(move |y| (x, y))) {
            hoja.put_pixel(x, y, Rgba([20, 20, 20, 255]));
        }
        hoja.put_pixel(30, 30, Rgba([255; 4]));
        let leida = cargar(&guardar("blanca", &hoja)).unwrap().unwrap();
        assert_eq!(leida.get_pixel(5, 5).0[3], 0);
        assert_eq!(leida.get_pixel(30, 30).0, [255; 4]);

        let grande = RgbaImage::from_pixel(2048, 2048, Rgba([0, 255, 0, 255]));
        let leida = cargar(&guardar("grande", &grande)).unwrap().unwrap();
        assert_eq!(leida.dimensions(), (1600, 1600));
        let larga = RgbaImage::new(640, 320);
        assert!(
            cargar(&guardar("larga", &larga))
                .unwrap_err()
                .contains("cuadrada")
        );
        assert!(cargar(&Personaje::Fichero("no-existe.png".into())).is_err());
    }

    #[test]
    fn cada_direccion_tiene_sus_fotogramas() {
        let columnas = |mirada, ritmo| {
            let mut c: Vec<_> = (0..200)
                .map(|i| fotograma(mirada, ritmo, i as f32 * 0.05))
                .collect();
            c.sort();
            c.dedup();
            c
        };
        assert_eq!(
            columnas(Key::Down, Ritmo::Andando),
            [(1, 0), (1, 1), (1, 2)]
        );
        assert_eq!(
            columnas(Key::Up, Ritmo::Corriendo),
            [(2, 3), (2, 4), (2, 5)]
        );
        assert_eq!(
            columnas(Key::Left, Ritmo::Andando),
            [(0, 6), (1, 6), (1, 7)]
        );
        assert_eq!(columnas(Key::Right, Ritmo::Corriendo), [(2, 8), (2, 9)]);
        let salto = |mirada| [0.0, 0.2, 0.5, 0.8, 1.0].map(|p| fotograma_salto(mirada, p));
        assert_eq!(salto(Key::Right), [(3, 0), (3, 1), (3, 2), (3, 3), (3, 4)]);
        assert_eq!(salto(Key::Left), [(3, 5), (3, 6), (3, 7), (3, 8), (3, 9)]);
        assert_eq!(columnas(Key::Right, Ritmo::Quieto), [(0, 8), (0, 9)]);
    }

    #[test]
    fn el_dibujo_2d_no_se_sale_del_hueco() {
        let hoja = cargar(&Personaje::Guerrera).unwrap().unwrap();
        for hueco in [1, 2, 18, 109] {
            let ancho = hueco * 3;
            let mut buffer = vec![0xABCDEF; ancho * ancho];
            pintar_2d(
                &mut buffer,
                ancho,
                hueco,
                (hueco as isize, hueco as isize),
                &hoja,
                (0, 0),
                0,
            );
            let cambiados: Vec<_> = (0..buffer.len())
                .filter(|i| buffer[*i] != 0xABCDEF)
                .collect();
            assert!(
                cambiados
                    .iter()
                    .all(|i| i % ancho / hueco == 1 && i / ancho / hueco == 1)
            );
            assert_eq!(cambiados.is_empty(), hueco < 2, "hueco {hueco}");
        }
    }
}
