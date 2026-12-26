//! Mapa pequeño, visto desde arriba, de lo que se ha descubierto del panel.

use crate::cofres::Cofre;
use crate::niebla::Niebla;
use crate::objetos::Objeto;
use crate::{Tablero, hacia};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};
use minifb::Key;

/// Lado mayor del mapa en puntos, y parte de la ventana que ocupa como mucho.
const LADO: f32 = 240.0;
const PARTE: f32 = 0.36;
/// Distancia a los bordes de la ventana, y marco alrededor del mapa.
const SEPARACION: f32 = 14.0;
const MARCO: f32 = 4.0;

const MURO: [f32; 3] = [176.0, 168.0, 152.0];
const SUELO: [f32; 3] = [84.0, 66.0, 52.0];
const PERSONAJE: Color32 = Color32::from_rgb(0x4F, 0xC3, 0xF7);
const COFRE: Color32 = Color32::from_rgb(0xFF, 0xC1, 0x07);
/// El que ya está abierto.
const VACIO: Color32 = Color32::from_rgb(0x8A, 0x72, 0x30);
const OBJETO: Color32 = Color32::from_rgb(0x66, 0xBB, 0x6A);
const HECHICERO: Color32 = Color32::from_rgb(0xD5, 0x5C, 0xFF);
const ENEMIGO: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);

/// Lugar que ocupa el mapa en la ventana. Gira con la cámara, a cuartos de vuelta, para
/// que las flechas lleven hacia el mismo lado en los dos sitios.
struct Plano {
    zona: Rect,
    /// Puntos que mide cada hueco.
    hueco: f32,
    /// Centro del panel, en huecos.
    medio: Vec2,
    cuadrante: usize,
}

impl Plano {
    fn new(ventana: Rect, tablero: &Tablero, cuadrante: usize) -> Self {
        let panel = vec2(tablero.columnas as f32, tablero.filas as f32);
        let lado = LADO.min(ventana.size().min_elem() * PARTE);
        let hueco = lado / panel.max_elem();
        let visto = if cuadrante % 2 == 1 {
            panel.yx()
        } else {
            panel
        };
        let borde = SEPARACION + MARCO;
        let esquina = ventana.right_top() + vec2(-borde - visto.x * hueco, borde);
        Self {
            zona: Rect::from_min_size(esquina, visto * hueco),
            hueco,
            medio: panel / 2.0,
            cuadrante,
        }
    }

    /// Dónde se ve un punto del panel, en huecos desde su esquina.
    fn punto(&self, x: f32, y: f32) -> Pos2 {
        let d = vec2(x, y) - self.medio;
        let girado = match self.cuadrante {
            1 => vec2(-d.y, d.x),
            2 => -d,
            3 => vec2(d.y, -d.x),
            _ => d,
        };
        self.zona.center() + girado * self.hueco
    }

    /// Un rectángulo por cada hueco descubierto, más claro si se ve en este momento.
    fn malla(&self, tablero: &Tablero, niebla: &Niebla) -> Mesh {
        let mut malla = Mesh::default();
        for (i, muro) in tablero.bloqueados.iter().enumerate() {
            let hueco = (i % tablero.columnas, i / tablero.columnas);
            let luz = niebla.luz(hueco);
            if luz < 0.02 {
                continue;
            }
            let calor = niebla.calor_final(hueco) * luz;
            let [r, g, b] = if *muro { MURO } else { SUELO }.map(|c| c * luz);
            let color = [r + 70.0 * calor, g + 28.0 * calor, b].map(|c| c.min(255.0) as u8);
            let (x, y) = (hueco.0 as f32, hueco.1 as f32);
            let sitio = Rect::from_two_pos(self.punto(x, y), self.punto(x + 1.0, y + 1.0));
            malla.add_colored_rect(sitio, Color32::from_rgb(color[0], color[1], color[2]));
        }
        malla
    }
}

/// Dibuja el mapa arriba a la derecha. Las posiciones van en huecos, y los números enteros
/// son el centro de cada uno.
#[allow(clippy::too_many_arguments)]
pub fn dibujar(
    pintor: &Painter,
    ventana: Rect,
    tablero: &Tablero,
    niebla: &Niebla,
    cuadrante: usize,
    cofres: &[Cofre],
    objetos: &[Objeto],
    (personaje, mirada): ([f32; 2], Key),
    enemigos: impl Iterator<Item = ([f32; 2], bool)>,
) {
    let plano = Plano::new(ventana, tablero, cuadrante);
    let marco = plano.zona.expand(MARCO);
    pintor.rect_filled(marco, 3.0, Color32::from_black_alpha(200));
    pintor.add(Shape::mesh(plano.malla(tablero, niebla)));
    let borde = Stroke::new(1.0, Color32::from_gray(110));
    pintor.rect_stroke(marco, 3.0, borde, StrokeKind::Inside);

    let ver = |[x, y]: [f32; 2]| plano.punto(x + 0.5, y + 0.5);
    // En un panel grande los huecos son diminutos: las señales no bajan de este tamaño.
    let radio = (plano.hueco * 0.35).clamp(2.5, 6.0);
    for objeto in objetos.iter().filter(|o| niebla.luz(o.hueco) > 0.02) {
        let (x, y) = objeto.hueco;
        pintor.circle_filled(ver([x as f32, y as f32]), radio * 0.8, OBJETO);
    }
    for cofre in cofres.iter().filter(|c| niebla.luz(c.hueco) > 0.02) {
        let (x, y) = cofre.hueco;
        let marca = Rect::from_center_size(ver([x as f32, y as f32]), Vec2::splat(radio * 2.0));
        pintor.rect_filled(marca.expand(1.0), 0.0, Color32::BLACK);
        pintor.rect_filled(marca, 0.0, if cofre.abierto { VACIO } else { COFRE });
    }
    for (enemigo, hechicero) in enemigos {
        let color = if hechicero { HECHICERO } else { ENEMIGO };
        pintor.circle_filled(ver(enemigo), radio, color);
    }
    // Una flecha que apunta hacia donde mira.
    let centro = ver(personaje);
    let rumbo = (ver(hacia(personaje, mirada, 1.0)) - centro).normalized();
    let punta =
        |adelante: f32, lado: f32| centro + (rumbo * adelante + rumbo.rot90() * lado) * radio;
    let flecha = vec![punta(2.0, 0.0), punta(-1.3, 1.4), punta(-1.3, -1.4)];
    let contorno = Stroke::new(1.0, Color32::BLACK);
    pintor.add(Shape::convex_polygon(flecha, PERSONAJE, contorno));
}

#[cfg(test)]
mod tests {
    use super::*;

    const VENTANA: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(900.0, 700.0),
    };

    #[test]
    fn cabe_arriba_a_la_derecha_en_cualquier_giro() {
        for (columnas, filas) in [(50, 50), (20, 5), (1, 1), (3, 40)] {
            let tablero = Tablero::vacio(columnas, filas);
            for cuadrante in 0..4 {
                let plano = Plano::new(VENTANA, &tablero, cuadrante);
                assert!(VENTANA.contains_rect(plano.zona.expand(MARCO)));
                assert!(plano.zona.left() > 600.0 && plano.zona.bottom() < 300.0);
                let (x, y) = (columnas as f32, filas as f32);
                let visto = Rect::from_two_pos(plano.punto(0.0, 0.0), plano.punto(x, y));
                assert!((visto.min - plano.zona.min).length() < 0.01);
                assert!((visto.max - plano.zona.max).length() < 0.01);
            }
        }
    }

    #[test]
    fn arriba_es_lo_mismo_que_en_la_escena() {
        let tablero = Tablero::vacio(9, 9);
        for cuadrante in 0..4 {
            let plano = Plano::new(VENTANA, &tablero, cuadrante);
            let arriba = crate::juego3d::orientar(Key::Up, cuadrante);
            let [x, y] = hacia([4.0, 4.0], arriba, 1.0);
            let va = plano.punto(x, y) - plano.punto(4.0, 4.0);
            assert!(va.y < 0.0 && va.x.abs() < 0.01, "{cuadrante}: {va:?}");
        }
    }

    #[test]
    fn solo_muestra_lo_descubierto_y_lo_recuerda() {
        let tablero = Tablero::vacio(30, 1);
        let mut niebla = Niebla::new(3, &tablero);
        let plano = Plano::new(VENTANA, &tablero, 0);
        let huecos = |n: &Niebla| plano.malla(&tablero, n).vertices.len() / 4;
        assert_eq!(huecos(&niebla), 0);
        niebla.mirar((5, 0), &tablero);
        while niebla.aclarar(0.1) {}
        assert_eq!(huecos(&niebla), 7);
        niebla.mirar((15, 0), &tablero);
        while niebla.aclarar(0.1) {}
        assert_eq!(huecos(&niebla), 14);
    }
}
