//! Antorchas de las paredes: se encienden al pasar por delante y ya no se apagan.

use crate::niebla::Niebla;
use crate::{Tablero, avanzar};
use minifb::Key;

/// Huecos de pared que ilumina a cada lado.
const ALCANCE: usize = 2;
/// Huecos de distancia a los que se pasa "por delante".
const CERCA: usize = 2;
/// Fuerza de la luz en su hueco, en el siguiente y en el último.
const CALOR: [f32; ALCANCE + 1] = [1.0, 0.8, 0.55];

type Hueco = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Antorcha {
    pub muro: Hueco,
    /// Hueco libre que tiene delante, y hacia dónde queda desde el muro.
    pub frente: Hueco,
    pub hacia: Key,
    pub encendida: bool,
}

pub struct Antorchas {
    pub lista: Vec<Antorcha>,
    /// Último hueco por el que se pasó.
    desde: Option<Hueco>,
}

impl Antorchas {
    /// Pone una cada tantos huecos de pasillo, empezando a medio camino. Un pasillo es
    /// un tramo recto de huecos libres con pared en algún costado: si la tiene en los
    /// dos, comparten la cuenta. Con 0 no pone ninguna.
    pub fn new(cada: usize, tablero: &Tablero) -> Self {
        let mut lista: Vec<Antorcha> = Vec::new();
        for tumbado in [true, false] {
            let (lineas, largo) = match tumbado {
                true => (tablero.filas, tablero.columnas),
                false => (tablero.columnas, tablero.filas),
            };
            for linea in 0..lineas {
                let (mut tramo, mut puestas) = (0, 0);
                for i in 0..largo {
                    let frente = if tumbado { (i, linea) } else { (linea, i) };
                    let paredes = match tablero.bloqueado(frente) {
                        true => Vec::new(),
                        false => paredes(frente, tumbado, tablero),
                    };
                    if paredes.is_empty() {
                        tramo = 0;
                        continue;
                    }
                    let toca = cada > 0 && tramo % cada == cada / 2;
                    if toca && !lista.iter().any(|a| a.frente == frente) {
                        // En los pasillos tumbados, mejor la pared del fondo: la llama no
                        // tapa al personaje. En los otros, se van alternando.
                        let cual = if tumbado { 0 } else { puestas % paredes.len() };
                        let (muro, hacia) = paredes[cual];
                        lista.push(Antorcha {
                            muro,
                            frente,
                            hacia,
                            encendida: false,
                        });
                        puestas += 1;
                    }
                    tramo += 1;
                }
            }
        }
        Self { lista, desde: None }
    }

    /// Enciende las que se tienen al lado al llegar a un hueco, e ilumina su zona.
    /// Devuelve si se ha encendido alguna.
    pub fn pasar(&mut self, hasta: Hueco, tablero: &Tablero, niebla: &mut Niebla) -> bool {
        if self.desde == Some(hasta) {
            return false;
        }
        let desde = self.desde.replace(hasta).unwrap_or(hasta);
        // Al saltar también se pasa por el hueco de en medio.
        let mut camino = vec![hasta];
        if desde.0 == hasta.0 {
            camino.extend((desde.1.min(hasta.1)..desde.1.max(hasta.1)).map(|f| (hasta.0, f)));
        } else if desde.1 == hasta.1 {
            camino.extend((desde.0.min(hasta.0)..desde.0.max(hasta.0)).map(|c| (c, hasta.1)));
        } else if desde.0.abs_diff(hasta.0) == desde.1.abs_diff(hasta.1) {
            let entre = |a: usize, b: usize, n| if a < b { a + n } else { a - n };
            camino.extend(
                (0..desde.0.abs_diff(hasta.0))
                    .map(|n| (entre(desde.0, hasta.0, n), entre(desde.1, hasta.1, n))),
            );
        }
        let mut alguna = false;
        for antorcha in self.lista.iter_mut().filter(|a| !a.encendida) {
            let delante = (1..=CERCA)
                .map_while(|n| avanzar(antorcha.muro, antorcha.hacia, n, tablero))
                .any(|hueco| camino.contains(&hueco));
            if delante {
                antorcha.encendida = true;
                antorcha.alumbrar(tablero, niebla);
                alguna = true;
            }
        }
        alguna
    }

    pub fn alguna_encendida(&self) -> bool {
        self.lista.iter().any(|a| a.encendida)
    }
}

/// Muros a los costados de un hueco de pasillo, y hacia dónde queda el hueco desde
/// cada uno.
fn paredes((col, fila): Hueco, tumbado: bool, tablero: &Tablero) -> Vec<(Hueco, Key)> {
    let costados = match tumbado {
        true => [
            ((col, fila.wrapping_sub(1)), Key::Down),
            ((col, fila + 1), Key::Up),
        ],
        false => [
            ((col.wrapping_sub(1), fila), Key::Right),
            ((col + 1, fila), Key::Left),
        ],
    };
    (costados.into_iter())
        .filter(|(m, _)| m.0 < tablero.columnas && m.1 < tablero.filas && tablero.bloqueado(*m))
        .collect()
}

impl Antorcha {
    /// Ilumina la pared y el suelo de delante, a los dos lados, hasta donde lo corte
    /// otro muro.
    fn alumbrar(&self, tablero: &Tablero, niebla: &mut Niebla) {
        let lados = match self.hacia {
            Key::Down | Key::Up => [Key::Left, Key::Right],
            _ => [Key::Up, Key::Down],
        };
        niebla.alumbrar(self.muro, CALOR[0]);
        niebla.alumbrar(self.frente, CALOR[0]);
        for lado in lados {
            for (n, calor) in CALOR.iter().enumerate().skip(1) {
                let Some(frente) = avanzar(self.frente, lado, n, tablero) else {
                    break;
                };
                niebla.alumbrar(frente, *calor);
                // La pared que queda detrás de ese hueco, si sigue ahí.
                let (dx, dy) = (
                    self.muro.0 as isize - self.frente.0 as isize,
                    self.muro.1 as isize - self.frente.1 as isize,
                );
                let pared = (
                    frente.0.wrapping_add_signed(dx),
                    frente.1.wrapping_add_signed(dy),
                );
                if tablero.bloqueado(pared) {
                    niebla.alumbrar(pared, *calor);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tablero(dibujo: &[&str]) -> Tablero {
        let mut tablero = Tablero::vacio(dibujo[0].len(), dibujo.len());
        tablero.bloqueados = dibujo.concat().chars().map(|c| c == '#').collect();
        tablero
    }

    const PASILLO: [&str; 4] = [
        "##############", //
        "              ",
        "              ",
        "              ",
    ];

    #[test]
    fn hay_una_cada_cinco_huecos_de_pared() {
        let t = tablero(&PASILLO);
        let a = Antorchas::new(5, &t);
        let muros: Vec<_> = a.lista.iter().map(|a| a.muro).collect();
        assert_eq!(muros, [(2, 0), (7, 0), (12, 0)]);
        assert!(a.lista.iter().all(|a| !a.encendida && a.hacia == Key::Down));
        assert!(Antorchas::new(0, &t).lista.is_empty());
        // Las dos paredes comparten la cuenta, aunque una tenga un hueco.
        let t = tablero(&["#### #####", "          ", "##########"]);
        let a = Antorchas::new(5, &t);
        let muros: Vec<_> = a.lista.iter().map(|a| a.muro).collect();
        assert_eq!(muros, [(2, 0), (7, 0)]);
    }

    #[test]
    fn en_un_pasillo_de_pie_se_alternan_las_paredes() {
        let t = tablero(&["# #"; 14]);
        let a = Antorchas::new(5, &t);
        let puestas: Vec<_> = a.lista.iter().map(|a| (a.muro, a.hacia)).collect();
        assert_eq!(
            puestas,
            [
                ((0, 2), Key::Right),
                ((2, 7), Key::Left),
                ((0, 12), Key::Right)
            ]
        );
    }

    #[test]
    fn se_encienden_al_pasar_y_no_se_apagan() {
        let t = tablero(&PASILLO);
        let mut a = Antorchas::new(5, &t);
        let mut n = Niebla::new(1, &t);
        let encendidas = |a: &Antorchas| a.lista.iter().map(|a| a.encendida).collect::<Vec<_>>();
        assert!(!a.pasar((1, 1), &t, &mut n));
        assert!(!a.pasar((1, 3), &t, &mut n));
        assert!(!a.pasar((2, 3), &t, &mut n), "demasiado lejos de la pared");
        a.pasar((1, 3), &t, &mut n);
        a.pasar((1, 1), &t, &mut n);
        // Un salto por encima del hueco de delante también vale.
        assert!(a.pasar((3, 1), &t, &mut n));
        assert_eq!(encendidas(&a), [true, false, false]);
        a.pasar((3, 3), &t, &mut n);
        assert_eq!(encendidas(&a), [true, false, false]);
        // Ilumina dos huecos a cada lado, en la pared y delante de ella.
        n.mirar((13, 3), &t);
        for fila in [0, 1] {
            let luz: Vec<_> = (0..7).map(|c| n.luz_final((c, fila))).collect();
            assert_eq!(luz, [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0]);
        }
        assert_eq!(n.luz_final((2, 2)), 0.0);
        assert!(n.calor_final((2, 0)) > n.calor_final((4, 0)));
    }

    #[test]
    fn la_luz_no_atraviesa_muros() {
        let t = tablero(&["#####", " #   ", " #   "]);
        let mut a = Antorchas::new(5, &t);
        a.lista.retain(|a| a.hacia == Key::Down);
        a.lista[0].frente = (2, 1);
        a.lista[0].muro = (2, 0);
        let mut n = Niebla::new(1, &t);
        assert!(a.pasar((2, 1), &t, &mut n));
        assert_eq!(n.luz_final((0, 1)), 0.0);
        assert_eq!(n.luz_final((4, 1)), 1.0);
    }
}
