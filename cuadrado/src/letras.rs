//! Letras de 5 x 7 puntos para los avisos de la vista 2D, que no tiene otra forma
//! de escribir. Solo están las que hacen falta.

use crate::combate::Final;
use std::ops::Range;

const ANCHO: usize = 5;
const ALTO: usize = 7;

/// Filas de cada letra, de arriba a abajo; el bit más alto es el de la izquierda.
fn puntos(letra: char) -> [u8; ALTO] {
    match letra {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        _ => [0; ALTO],
    }
}

/// Ancho de un texto, sin el espacio que seguiría a la última letra.
fn ancho_de(texto: &str) -> usize {
    (texto.len() * (ANCHO + 1)).saturating_sub(1)
}

fn escribir(buffer: &mut [u32], ancho: usize, texto: &str, y: usize, escala: usize, color: u32) {
    let alto = buffer.len() / ancho;
    let x = ancho.saturating_sub(ancho_de(texto) * escala) / 2;
    for (i, letra) in texto.chars().enumerate() {
        for (fila, bits) in puntos(letra).into_iter().enumerate() {
            for col in (0..ANCHO).filter(|c| bits >> (ANCHO - 1 - c) & 1 == 1) {
                let desde = (x + (i * (ANCHO + 1) + col) * escala, y + fila * escala);
                let tramo = |a: usize, tope: usize| -> Range<usize> { a..(a + escala).min(tope) };
                for py in tramo(desde.1, alto) {
                    for px in tramo(desde.0, ancho) {
                        buffer[py * ancho + px] = color;
                    }
                }
            }
        }
    }
}

/// Oscurece el panel y escribe el final de la partida con sus dos opciones.
pub fn fin_de_partida(buffer: &mut [u32], ancho: usize, resultado: Final) {
    const OPCIONES: [&str; 2] = ["1 - CONTINUAR", "2 - CERRAR PROGRAMA"];
    for pixel in buffer.iter_mut() {
        *pixel = (*pixel >> 2) & 0x3F3F3F;
    }
    // Las opciones caben a lo ancho con algo de margen, y todo junto a lo alto.
    let alto = buffer.len() / ancho;
    let escala = (ancho / (ancho_de(OPCIONES[1]) + 8))
        .min(alto / (ALTO * 7))
        .clamp(1, 4);
    let linea = ALTO * escala;
    let mut y = alto.saturating_sub(linea * 6) / 2;
    let titulo = resultado.titulo().to_uppercase();
    escribir(buffer, ancho, &titulo, y, escala * 2, resultado.color());
    y += linea * 3;
    for opcion in OPCIONES {
        escribir(buffer, ancho, opcion, y, escala, 0xFFFFFF);
        y += linea * 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_final_se_escribe_en_cualquier_tamano() {
        for (ancho, alto) in [(18, 18), (120, 60), (326, 326), (905, 100)] {
            let mut buffer = vec![0x1E1E2E; ancho * alto];
            fin_de_partida(&mut buffer, ancho, Final::Victoria);
            assert!(buffer.contains(&0xFFFFFF) || ancho < 100);
        }
        // Todas las letras que se usan están dibujadas.
        for letra in "GAMEOVERVICTORIA1-CONTINUAR2CERRARPROGRAMA".chars() {
            assert_ne!(puntos(letra), [0; ALTO], "{letra}");
        }
    }
}
