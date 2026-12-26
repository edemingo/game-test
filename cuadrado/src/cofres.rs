//! Cofres del tesoro repartidos por el panel: al abrirlos todos se gana la partida.

use crate::{Esquina, Hueco, Tablero, avanzar, pixel, sentido};
use minifb::Key;
use std::collections::HashSet;

/// Distancia en huecos a la que se abre un cofre al acercarse.
const ABRIR: f32 = 0.7;
/// Lo que se arrima a la pared, en huecos, para dejar sitio para pasar.
const ARRIMAR: f32 = 0.31;
/// Medio ancho y medio fondo del cofre, en huecos.
const MEDIO: [f32; 2] = [0.3, 0.2];

#[derive(Clone, Debug)]
pub struct Cofre {
    /// Hueco del panel en el que está.
    pub hueco: Hueco,
    /// Hacia dónde se abre: de espaldas a la pared, si tiene alguna al lado.
    pub hacia: Key,
    pub arrimado: bool,
    pub abierto: bool,
    /// Cuadros que ocupa: por ellos no se puede pasar.
    cuadros: Vec<Hueco>,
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
        let mut cofre = Self {
            hueco: tablero.hueco(cuadro),
            hacia: pared.map_or(Key::Down, |(_, hacia)| hacia),
            arrimado: pared.is_some(),
            abierto: false,
            cuadros: Vec::new(),
        };
        cofre.cuadros = cofre.ocupados(tablero);
        cofre
    }

    /// Los cuadros de su hueco cuyo centro queda debajo del cofre.
    fn ocupados(&self, tablero: &Tablero) -> Vec<Hueco> {
        let n = tablero.divisiones;
        let ([x, y], (dx, _)) = (self.sitio(), sentido(self.hacia));
        let [ancho, fondo] = MEDIO;
        let medio = if dx == 0 {
            [ancho, fondo]
        } else {
            [fondo, ancho]
        };
        let lejos = |cuadro: &Hueco| {
            let [cx, cy] = tablero.lugar(*cuadro);
            [(cx - x).abs(), (cy - y).abs()]
        };
        let todos: Vec<Hueco> = (0..n * n)
            .map(|i| (self.hueco.0 * n + i % n, self.hueco.1 * n + i / n))
            .collect();
        let debajo: Vec<Hueco> = (todos.iter().copied())
            .filter(|c| lejos(c)[0] <= medio[0] + 0.001 && lejos(c)[1] <= medio[1] + 0.001)
            .collect();
        if !debajo.is_empty() {
            return debajo;
        }
        // Con cuadros grandes, el más cercano.
        let distancia = |c: &Hueco| lejos(c)[0].hypot(lejos(c)[1]);
        (todos.into_iter())
            .min_by(|a, b| distancia(a).total_cmp(&distancia(b)))
            .into_iter()
            .collect()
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

    /// Si alguien que está en ese cuadro lo tiene a mano, sin un muro en medio.
    pub fn al_lado(&self, cuadro: Hueco, tablero: &Tablero) -> bool {
        // Con cuadros grandes, vale el de al lado.
        let alcance = ABRIR.max(1.0 / tablero.divisiones as f32) + 0.001;
        self.cuadros.iter().any(|suyo| {
            tablero.distancia(cuadro, *suyo) <= alcance
                && tablero.despejado_salvo(cuadro, *suyo, &self.cuadros)
        })
    }
}

/// Pone los cofres en el panel, que queda bloqueado donde estén. `candidatos` son los cuadros
/// en los que se pueden poner, ya barajados; se procura que queden repartidos, y nunca cortan
/// el paso a ningún sitio al que se llegara desde `inicio`.
pub fn repartir(
    candidatos: &[Hueco],
    cuantos: usize,
    inicio: Hueco,
    tablero: &mut Tablero,
) -> Vec<Cofre> {
    let mut puestos: Vec<(Hueco, Cofre)> = Vec::new();
    if cuantos == 0 {
        return Vec::new();
    }
    let mut libres = tablero.alcanzables(inicio);
    let mut cortan = HashSet::new();
    // Se empieza pidiendo mucha separación, y cada vez menos hasta que caben todos.
    let mut separacion = (candidatos.len() as f32 / cuantos as f32).sqrt() * 1.5;
    loop {
        for cuadro in candidatos {
            if puestos.len() == cuantos {
                break;
            }
            let lejos = |(otro, _): &(Hueco, Cofre)| {
                otro != cuadro && tablero.distancia(*otro, *cuadro) >= separacion
            };
            if cortan.contains(cuadro) || !puestos.iter().all(lejos) {
                continue;
            }
            let cofre = Cofre::new(*cuadro, tablero);
            poner(&cofre, true, tablero);
            let quedan = libres - cofre.cuadros.len();
            if tablero.alcanzables(inicio) == quedan {
                libres = quedan;
                puestos.push((*cuadro, cofre));
            } else {
                poner(&cofre, false, tablero);
                cortan.insert(*cuadro);
            }
        }
        if puestos.len() == cuantos || separacion < 0.5 {
            break;
        }
        separacion *= 0.8;
    }
    tablero.marcar_orillas();
    puestos.into_iter().map(|(_, cofre)| cofre).collect()
}

/// Bloquea los cuadros de un cofre, o los deja libres.
fn poner(cofre: &Cofre, bloqueado: bool, tablero: &mut Tablero) {
    for (col, fila) in &cofre.cuadros {
        tablero.bloqueados[fila * tablero.columnas + col] = bloqueado;
    }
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
    use crate::centro;

    /// Los cuadros centrales de los huecos libres, menos el del inicio, revueltos.
    fn candidatos(tablero: &Tablero, inicio: Hueco) -> Vec<Hueco> {
        let (columnas, filas) = (
            tablero.columnas / tablero.divisiones,
            tablero.filas / tablero.divisiones,
        );
        let total = columnas * filas;
        (0..total)
            .map(|i| i * 37 % total)
            .map(|i| tablero.cuadro_central((i % columnas, i / columnas)))
            .filter(|c| *c != inicio && !tablero.bloqueado(*c))
            .collect()
    }

    #[test]
    fn quedan_repartidos_y_en_sitios_distintos() {
        for cuantos in [1, 5, 30] {
            let mut tablero = Tablero::vacio(20, 20);
            let sitios = candidatos(&tablero, (0, 0));
            let cofres = repartir(&sitios, cuantos, (0, 0), &mut tablero);
            assert_eq!(cofres.len(), cuantos);
            for (i, a) in cofres.iter().enumerate() {
                for b in &cofres[i + 1..] {
                    let lejos = tablero.distancia(a.hueco, b.hueco);
                    assert!(lejos >= if cuantos == 5 { 5.0 } else { 1.0 });
                }
            }
        }
        // Si no caben, se ponen los que se pueda.
        let mut tablero = Tablero::vacio(20, 20);
        let sitios = candidatos(&tablero, (0, 0));
        assert_eq!(repartir(&sitios[..3], 9, (0, 0), &mut tablero).len(), 3);
        assert!(repartir(&sitios, 0, (0, 0), &mut tablero).is_empty());
    }

    #[test]
    fn son_solidos_pero_nunca_cortan_el_paso() {
        let texto = include_str!("../laberinto.txt");
        let inicio = centro(50, 50);
        let laberinto = Tablero::con_plantilla(texto, 50, 50, inicio).unwrap();
        for n in [1, 2, 3, 5, 10] {
            let mut fino = laberinto.dividido(n);
            let inicio = fino.cuadro_central(inicio);
            let antes = fino.alcanzables(inicio);
            let sitios = candidatos(&fino, inicio);
            let cofres = repartir(&sitios, 40, inicio, &mut fino);
            assert_eq!(cofres.len(), 40, "{n}");
            let ocupan: usize = cofres.iter().map(|c| c.cuadros.len()).sum();
            assert_eq!(fino.alcanzables(inicio), antes - ocupan, "{n}");
            for cofre in &cofres {
                assert!(cofre.cuadros.iter().all(|c| fino.bloqueado(*c)));
                // Se puede llegar a algún cuadro desde el que se abre.
                let (cx, cy) = fino.cuadro_central(cofre.hueco);
                let cerca = (cx.saturating_sub(n)..=cx + n)
                    .flat_map(|x| (cy.saturating_sub(n)..=cy + n).map(move |y| (x, y)))
                    .filter(|c| c.0 < fino.columnas && c.1 < fino.filas);
                let alguno = |c: Hueco| !fino.bloqueado(c) && cofre.al_lado(c, &fino);
                assert!(cerca.into_iter().any(alguno), "{n} {cofre:?}");
            }
        }
    }

    #[test]
    fn se_arrima_a_la_pared_y_se_abre_de_cerca() {
        let mut grande = Tablero::vacio(4, 3);
        grande.bloqueados[1] = true; // encima de (1, 1)
        grande.bloqueados[4 + 2] = true; // a su derecha
        let mut fino = grande.dividido(5);
        let cofre = Cofre::new(fino.cuadro_central((1, 1)), &fino);
        poner(&cofre, true, &mut fino);
        assert_eq!((cofre.hueco, cofre.hacia), ((1, 1), Key::Down));
        let [x, y] = cofre.sitio();
        assert!(x == 1.0 && (y - 0.69).abs() < 0.01);
        // Ocupa tres cuadros de ancho y dos de fondo, y deja tres para pasar.
        let cuadros = [(6, 5), (7, 5), (8, 5), (6, 6), (7, 6), (8, 6)];
        assert_eq!(cofre.cuadros, cuadros);
        assert_eq!(avanzar((7, 7), Key::Up, 1, &fino), None);
        assert!(cofre.al_lado((7, 9), &fino) && cofre.al_lado((4, 6), &fino));
        assert!(!cofre.al_lado((2, 6), &fino), "demasiado lejos");
        let cofre = Cofre::new(fino.cuadro_central((3, 1)), &fino);
        assert_eq!(cofre.hacia, Key::Right);
        assert!(!cofre.al_lado((14, 12), &fino) && !cofre.al_lado((9, 7), &fino));
    }
}
