//! Comida y cálices con bebida: devuelven un poco de vida al recogerlos.

use crate::{Hueco, Tablero, pixel};

/// Distancia en huecos a la que se recoge un objeto.
const RECOGER: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Comida,
    Caliz,
}

#[derive(Clone, Copy, Debug)]
pub struct Objeto {
    /// Hueco del panel en el que está, siempre en el centro.
    pub hueco: Hueco,
    pub tipo: Tipo,
}

impl Objeto {
    pub fn al_alcance(&self, cuadro: Hueco, tablero: &Tablero) -> bool {
        let suyo = tablero.cuadro_central(self.hueco);
        tablero.distancia(cuadro, suyo) <= RECOGER && tablero.despejado(cuadro, suyo)
    }
}

/// Pone un objeto en cada uno de los primeros huecos, alternando comida y cálices.
pub fn repartir(huecos: &[Hueco], cuantos: usize) -> Vec<Objeto> {
    let tipos = [Tipo::Comida, Tipo::Caliz].into_iter().cycle();
    (huecos.iter().take(cuantos).zip(tipos))
        .map(|(hueco, tipo)| Objeto {
            hueco: *hueco,
            tipo,
        })
        .collect()
}

/// Dibujos de la vista 2D; cada letra es un color.
const PAN: [&str; 6] = [
    "..ppppp..", //
    ".pcpcpcp.",
    "ppcpcpcpp",
    "pmmmmmmmp",
    "bbbbbbbbb",
    ".bbbbbbb.",
];
const COPA: [&str; 9] = [
    "ooooooo", //
    "ovvvvvo", "ovvvvvo", "ooooooo", ".ooooo.", "...o...", "...o...", "..ooo..", ".ooooo.",
];

/// Dibuja un objeto en el centro de su hueco de la vista 2D.
pub fn pintar_2d(buffer: &mut [u32], ancho: usize, hueco: usize, objeto: &Objeto, luz: f32) {
    let dibujo: &[&str] = match objeto.tipo {
        Tipo::Comida => &PAN,
        Tipo::Caliz => &COPA,
    };
    let (columnas, filas) = (dibujo[0].len(), dibujo.len());
    // Lo más alto o ancho ocupa algo menos de medio hueco.
    let lado = (hueco as f32 * 0.45).max(5.0);
    let escala = lado / columnas.max(filas) as f32;
    let (w, h) = (
        (columnas as f32 * escala) as usize,
        (filas as f32 * escala) as usize,
    );
    let centrar =
        |celda: usize, largo: usize| (celda * hueco + hueco / 2) as isize - largo as isize / 2;
    let esquina = (centrar(objeto.hueco.0, w), centrar(objeto.hueco.1, h));
    for y in 0..h {
        for x in 0..w {
            let letra = dibujo[y * filas / h].as_bytes()[x * columnas / w];
            let color: u32 = match letra {
                b'p' => 0xC98A3C,
                b'c' => 0xF3D39B,
                b'm' => 0x9A5F22,
                b'b' => 0xCFD8DC,
                b'o' => 0xFFC107,
                b'v' => 0xB71C3C,
                _ => continue,
            };
            if let Some(i) = pixel(buffer.len(), ancho, esquina, (x, y)) {
                let tono = color.to_be_bytes().map(|c| (c as f32 * luz) as u8);
                buffer[i] = u32::from_be_bytes(tono);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternan_y_se_recogen_de_cerca() {
        let huecos = [(0, 0), (2, 0), (1, 1)];
        let objetos = repartir(&huecos, 9);
        let tipos: Vec<_> = objetos.iter().map(|o| o.tipo).collect();
        assert_eq!(tipos, [Tipo::Comida, Tipo::Caliz, Tipo::Comida]);
        let mut grande = Tablero::vacio(3, 2);
        grande.bloqueados[1] = true;
        let fino = grande.dividido(5);
        assert!(objetos[0].al_alcance((2, 4), &fino));
        assert!(!objetos[0].al_alcance((2, 5), &fino));
        assert!(objetos[0].al_alcance((0, 2), &fino));
    }

    #[test]
    fn los_dibujos_caben_en_su_hueco() {
        for hueco in [4, 18, 109] {
            for tipo in [Tipo::Comida, Tipo::Caliz] {
                let ancho = hueco * 3;
                let mut buffer = vec![0; ancho * ancho];
                let objeto = Objeto {
                    hueco: (1, 1),
                    tipo,
                };
                pintar_2d(&mut buffer, ancho, hueco, &objeto, 1.0);
                let pintados: Vec<_> = (0..buffer.len()).filter(|i| buffer[*i] != 0).collect();
                assert!(!pintados.is_empty());
                if hueco > 4 {
                    let dentro = |i: &usize| i % ancho / hueco == 1 && i / ancho / hueco == 1;
                    assert!(pintados.iter().all(dentro), "{hueco}");
                }
            }
        }
    }
}
