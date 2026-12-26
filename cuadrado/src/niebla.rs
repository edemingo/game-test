//! Lo que el personaje ha descubierto del panel, que empieza a oscuras.

use crate::Tablero;

/// Luz de lo descubierto que ya no está a la vista.
const RECUERDO: f32 = 0.4;
/// Cuánta luz se gana o se pierde por segundo.
const RAPIDEZ: f32 = 3.5;

type Hueco = (usize, usize);

pub struct Niebla {
    pub columnas: usize,
    pub filas: usize,
    /// Huecos a los que alcanza la vista; con 0 se ve todo siempre.
    radio: usize,
    /// Desde dónde se miró por última vez.
    desde: Option<Hueco>,
    a_la_vista: Vec<bool>,
    descubiertos: Vec<bool>,
    /// Fuerza de la luz de las antorchas encendidas en cada hueco; no se apaga nunca.
    alumbrados: Vec<f32>,
    /// Luz y calor de cada hueco, de 0 a 1, que cambian poco a poco.
    luz: Vec<f32>,
    calor: Vec<f32>,
}

impl Niebla {
    pub fn new(radio: usize, tablero: &Tablero) -> Self {
        let total = tablero.columnas * tablero.filas;
        Self {
            columnas: tablero.columnas,
            filas: tablero.filas,
            radio,
            desde: None,
            a_la_vista: vec![false; total],
            descubiertos: vec![false; total],
            alumbrados: vec![0.0; total],
            luz: vec![if radio == 0 { 1.0 } else { 0.0 }; total],
            calor: vec![0.0; total],
        }
    }

    pub fn activa(&self) -> bool {
        self.radio > 0
    }

    /// Descubre lo que se ve desde un hueco. Devuelve si ha cambiado algo.
    pub fn mirar(&mut self, desde: Hueco, tablero: &Tablero) -> bool {
        if !self.activa() || self.desde == Some(desde) {
            return false;
        }
        self.desde = Some(desde);
        self.a_la_vista.fill(false);
        // Rayos en todas direcciones, que se paran en el primer muro.
        const RAYOS: usize = 720;
        const PASO: f32 = 0.1;
        let centro = [desde.0 as f32 + 0.5, desde.1 as f32 + 0.5];
        for i in 0..RAYOS {
            let (s, c) = (i as f32 / RAYOS as f32 * std::f32::consts::TAU).sin_cos();
            for paso in 0..((self.radio as f32 + 0.5) / PASO) as usize {
                let lejos = paso as f32 * PASO;
                let (x, y) = (centro[0] + c * lejos, centro[1] + s * lejos);
                if x < 0.0 || y < 0.0 {
                    break;
                }
                let hueco = (x as usize, y as usize);
                if hueco.0 >= self.columnas || hueco.1 >= self.filas {
                    break;
                }
                self.a_la_vista[hueco.1 * self.columnas + hueco.0] = true;
                if tablero.bloqueado(hueco) {
                    break;
                }
            }
        }
        // Los muros que rodean a un hueco visible también se ven: sin esto faltarían
        // las esquinas, a las que no llega ningún rayo.
        let libres: Vec<Hueco> = (0..self.a_la_vista.len())
            .filter(|&i| self.a_la_vista[i] && !tablero.bloqueados[i])
            .map(|i| (i % self.columnas, i / self.columnas))
            .collect();
        for (col, fila) in libres {
            for f in fila.saturating_sub(1)..=(fila + 1).min(self.filas - 1) {
                for c in col.saturating_sub(1)..=(col + 1).min(self.columnas - 1) {
                    if tablero.bloqueado((c, f)) {
                        self.a_la_vista[f * self.columnas + c] = true;
                    }
                }
            }
        }
        for (descubierto, visto) in self.descubiertos.iter_mut().zip(&self.a_la_vista) {
            *descubierto |= visto;
        }
        true
    }

    /// Ilumina para siempre un hueco con la luz de una antorcha.
    pub fn alumbrar(&mut self, (col, fila): Hueco, calor: f32) {
        let alumbrado = &mut self.alumbrados[fila * self.columnas + col];
        *alumbrado = alumbrado.max(calor);
    }

    /// Si se ve ahora lo que hay en un hueco: lo tiene cerca o hay una antorcha.
    pub fn a_la_vista(&self, (col, fila): Hueco) -> bool {
        let i = fila * self.columnas + col;
        !self.activa() || self.a_la_vista[i] || self.alumbrados[i] > 0.0
    }

    /// Fuerza de la luz de las antorchas en un hueco.
    pub fn calor_final(&self, (col, fila): Hueco) -> f32 {
        self.alumbrados[fila * self.columnas + col]
    }

    /// Luz que le corresponde a un hueco cuando acaba de cambiar.
    pub fn luz_final(&self, (col, fila): Hueco) -> f32 {
        let i = fila * self.columnas + col;
        if self.a_la_vista((col, fila)) {
            1.0
        } else if self.descubiertos[i] {
            RECUERDO
        } else {
            0.0
        }
    }

    /// Acerca la luz de cada hueco a la que le toca. Devuelve si aún está cambiando.
    pub fn aclarar(&mut self, segundos: f32) -> bool {
        let paso = RAPIDEZ * segundos;
        let mut cambia = false;
        for i in 0..self.luz.len() {
            let final_ = self.luz_final((i % self.columnas, i / self.columnas));
            let falta = final_ - self.luz[i];
            cambia |= falta != 0.0;
            self.luz[i] += falta.clamp(-paso, paso);
            let falta = self.alumbrados[i] - self.calor[i];
            cambia |= falta != 0.0;
            self.calor[i] += falta.clamp(-paso, paso);
        }
        cambia
    }

    /// La luz y el calor de cada hueco, de 0 a 255, fila a fila.
    pub fn luces(&self) -> Vec<u8> {
        (self.luz.iter().zip(&self.calor))
            .flat_map(|(luz, calor)| [luz, calor].map(|n| (n * 255.0) as u8))
            .collect()
    }

    /// Luz que se ve en este momento en un hueco.
    pub fn luz(&self, (col, fila): Hueco) -> f32 {
        self.luz[fila * self.columnas + col]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// '#' es un muro.
    fn tablero(dibujo: &[&str]) -> Tablero {
        let mut tablero = Tablero::vacio(dibujo[0].len(), dibujo.len());
        tablero.bloqueados = dibujo.concat().chars().map(|c| c == '#').collect();
        tablero
    }

    fn visto(n: &Niebla) -> Vec<String> {
        (0..n.filas)
            .map(|f| {
                (0..n.columnas)
                    .map(|c| match n.luz_final((c, f)) {
                        1.0 => 'o',
                        0.0 => '.',
                        _ => '-',
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn los_muros_tapan_y_lo_descubierto_se_recuerda() {
        let t = tablero(&[
            "#########", //
            "#   #   #",
            "# # # # #",
            "# #   # #",
            "#########",
        ]);
        let mut n = Niebla::new(6, &t);
        assert_eq!(visto(&n), ["........."; 5]);
        assert!(n.mirar((1, 3), &t));
        // Ve el pasillo hacia arriba con sus muros, y asomar la esquina del de la derecha.
        assert_eq!(
            visto(&n),
            [
                "oooo.....",
                "ooo......",
                "ooo......",
                "ooo......",
                "ooo......"
            ]
        );
        assert!(!n.mirar((1, 3), &t), "sin moverse no cambia nada");
        n.mirar((1, 1), &t);
        n.mirar((3, 1), &t);
        assert_eq!(n.luz_final((1, 3)), RECUERDO);
        assert!(n.a_la_vista((3, 3)) && !n.a_la_vista((1, 3)));
        assert_eq!(n.luz_final((7, 1)), 0.0);
    }

    #[test]
    fn la_vista_tiene_alcance() {
        let t = tablero(&["                    "]);
        let mut n = Niebla::new(4, &t);
        n.mirar((10, 0), &t);
        let vistos: Vec<_> = (0..20).filter(|c| n.a_la_vista((*c, 0))).collect();
        assert_eq!(vistos, (6..=14).collect::<Vec<_>>());
        // Con 0 se ve todo y no hay nada que aclarar.
        let mut todo = Niebla::new(0, &t);
        assert!(!todo.mirar((10, 0), &t) && !todo.aclarar(1.0));
        assert!(todo.a_la_vista((0, 0)));
    }

    #[test]
    fn la_luz_cambia_poco_a_poco() {
        let t = tablero(&["   "]);
        let mut n = Niebla::new(3, &t);
        n.mirar((0, 0), &t);
        assert!(n.aclarar(0.1));
        let luz = n.luces()[2];
        assert!(luz > 0 && luz < 255);
        while n.aclarar(0.1) {}
        assert_eq!(n.luces(), [255, 0, 255, 0, 255, 0]);
        // La de una antorcha se queda aunque el personaje se vaya.
        n.alumbrar((2, 0), 0.8);
        while n.aclarar(0.1) {}
        assert_eq!(n.luces(), [255, 0, 255, 0, 255, 204]);
    }
}
