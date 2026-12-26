//! Cofres del tesoro repartidos por el panel: al abrirlos todos se gana la partida.

use crate::{Esquina, Hueco, Tablero, avanzar, pixel, sentido};
use minifb::Key;

/// Distancia en huecos a la que se abre un cofre al acercarse.
const ABRIR: f32 = 0.8;
/// Lo que se arrima a la pared, en huecos, para dejar sitio para pasar.
const ARRIMAR: f32 = 0.31;

#[derive(Clone, Copy, Debug)]
pub struct Cofre {
    /// Hueco del panel en el que está.
    pub hueco: Hueco,
    /// Hacia dónde se abre: de espaldas a la pared, si tiene alguna al lado.
    pub hacia: Key,
    pub arrimado: bool,
    pub abierto: bool,
}

impl Cofre {
    fn new(cuadro: Hueco, tablero: &Tablero) -> Self {
        // Mejor contra la pared del fondo, que es la que se ve de frente al empezar.
        let pared = [
            (Key::Up, Key::Down),
            (Key::Left, Key::Right),
            (Key::Right, Key::Left),
            (Key::Down, Key::Up),
        ]
        .into_iter()
        .find(|(k, _)| (1..=tablero.divisiones).any(|n| avanzar(cuadro, *k, n, tablero).is_none()));
        Self {
            hueco: tablero.hueco(cuadro),
            hacia: pared.map_or(Key::Down, |(_, hacia)| hacia),
            arrimado: pared.is_some(),
            abierto: false,
        }
    }

    /// Dónde se ve, en huecos; los números enteros son el centro.
    pub fn sitio(&self) -> [f32; 2] {
        let (dx, dy) = sentido(self.hacia);
        let lejos = if self.arrimado { ARRIMAR } else { 0.0 };
        [
            self.hueco.0 as f32 - dx as f32 * lejos,
            self.hueco.1 as f32 - dy as f32 * lejos,
        ]
    }

    /// Si alguien que está en ese cuadro lo tiene a mano.
    pub fn al_lado(&self, cuadro: Hueco, tablero: &Tablero) -> bool {
        let suyo = tablero.cuadro_central(self.hueco);
        tablero.distancia(cuadro, suyo) <= ABRIR && tablero.despejado(cuadro, suyo)
    }
}

/// Elige sitio para los cofres. `candidatos` son los cuadros en los que se pueden poner, ya
/// barajados; se procura que queden repartidos por todo el panel.
pub fn repartir(candidatos: &[Hueco], cuantos: usize, tablero: &Tablero) -> Vec<Cofre> {
    let mut elegidos: Vec<Hueco> = Vec::new();
    if cuantos == 0 {
        return Vec::new();
    }
    // Se empieza pidiendo mucha separación, y cada vez menos hasta que caben todos.
    let mut separacion = (candidatos.len() as f32 / cuantos as f32).sqrt() * 1.5;
    loop {
        for cuadro in candidatos {
            if elegidos.len() == cuantos {
                break;
            }
            let libre =
                |otro: &Hueco| otro != cuadro && tablero.distancia(*otro, *cuadro) >= separacion;
            if elegidos.iter().all(libre) {
                elegidos.push(*cuadro);
            }
        }
        if elegidos.len() == cuantos || separacion < 0.5 {
            break;
        }
        separacion *= 0.8;
    }
    (elegidos.into_iter())
        .map(|cuadro| Cofre::new(cuadro, tablero))
        .collect()
}

/// Dibuja un cofre en la vista 2D, en la esquina del hueco en el que está.
pub fn pintar_2d(buffer: &mut [u32], ancho: usize, hueco: usize, cofre: &Cofre, luz: f32) {
    let largo = |parte: f32| ((hueco as f32 * parte) as usize).max(3);
    let (w, h) = (largo(0.6), largo(0.44));
    let [x, y] = cofre.sitio().map(|c| (c + 0.5) * hueco as f32);
    // Que no se meta en la pared a la que está arrimado.
    let dentro = |centro: f32, celda: usize, lado: usize| {
        let desde = (celda * hueco) as f32 + 1.0;
        let hasta = ((celda + 1) * hueco) as f32 - lado as f32;
        (centro - lado as f32 / 2.0).clamp(desde.min(hasta), hasta) as isize
    };
    let esquina: Esquina = (dentro(x, cofre.hueco.0, w), dentro(y, cofre.hueco.1, h));
    let banda = (w / 8).max(1);
    for fila in 0..h {
        for col in 0..w {
            let borde = col < banda || col + banda >= w || fila == 0 || fila + 1 == h;
            let cierre = col.abs_diff(w / 2) < banda && fila.abs_diff(h * 2 / 5) <= banda;
            let color = match (cofre.abierto, fila < h * 2 / 5) {
                (true, true) => 0x3E2723,
                (true, false) if !borde => 0xFFD54F,
                (false, _) if borde || cierre || fila == h * 2 / 5 => 0xFFC107,
                _ => 0x8D5524,
            };
            if let Some(i) = pixel(buffer.len(), ancho, esquina, (col, fila)) {
                let tono = (color as u32).to_be_bytes().map(|c| (c as f32 * luz) as u8);
                buffer[i] = u32::from_be_bytes(tono);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quedan_repartidos_y_en_sitios_distintos() {
        let tablero = Tablero::vacio(20, 20);
        let candidatos: Vec<Hueco> = (0..400)
            .map(|i| (i * 37 % 400) as usize)
            .map(|i| (i % 20, i / 20))
            .collect();
        for cuantos in [1, 5, 30, 400] {
            let cofres = repartir(&candidatos, cuantos, &tablero);
            assert_eq!(cofres.len(), cuantos);
            let mut huecos: Vec<_> = cofres.iter().map(|c| c.hueco).collect();
            huecos.sort();
            huecos.dedup();
            assert_eq!(huecos.len(), cuantos);
        }
        let cinco = repartir(&candidatos, 5, &tablero);
        for (i, a) in cinco.iter().enumerate() {
            for b in &cinco[i + 1..] {
                assert!(tablero.distancia(a.hueco, b.hueco) > 5.0);
            }
        }
        // Si no caben, se ponen los que se pueda.
        assert_eq!(repartir(&candidatos[..3], 9, &tablero).len(), 3);
        assert!(repartir(&candidatos, 0, &tablero).is_empty());
    }

    #[test]
    fn se_arrima_a_la_pared_y_se_abre_de_cerca() {
        let mut grande = Tablero::vacio(4, 3);
        grande.bloqueados[1] = true; // encima de (1, 1)
        grande.bloqueados[4 + 2] = true; // a su derecha
        let fino = grande.dividido(5);
        let cofre = Cofre::new(fino.cuadro_central((1, 1)), &fino);
        assert_eq!((cofre.hueco, cofre.hacia), ((1, 1), Key::Down));
        let [x, y] = cofre.sitio();
        assert!(x == 1.0 && (y - 0.69).abs() < 0.01);
        assert!(cofre.al_lado((7, 7), &fino) && cofre.al_lado((4, 7), &fino));
        assert!(!cofre.al_lado((2, 7), &fino), "demasiado lejos");
        let cofre = Cofre::new(fino.cuadro_central((3, 1)), &fino);
        assert!(!cofre.al_lado((9, 7), &fino), "hay un muro en medio");
    }
}
