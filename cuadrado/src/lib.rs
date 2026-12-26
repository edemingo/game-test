//! Lógica del juego, compartida con el editor de laberintos.

mod accion;
pub mod antorchas;
pub mod cofres;
mod combate;
pub mod escena;
mod juego3d;
mod letras;
mod minimapa;
pub mod muros;
pub mod niebla;
pub mod objetos;
pub mod personaje;

use accion::{Accion, Combinacion, Tipo};
use antorchas::{Antorcha, Antorchas};
use combate::{Bola, Combate, ENERGIA, VIDA_JUGADOR};
use muros::Textura;
use niebla::Niebla;
use personaje::{Personaje, Ritmo, fotograma, pintar_2d};

use image::RgbaImage;
use minifb::{InputCallback, Key, Window, WindowOptions};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::ops::RangeInclusive;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Huecos (horizontales, verticales) si no se indican parámetros.
const HUECOS_POR_DEFECTO: (usize, usize) = (3, 3);
pub const MAX_HUECOS: usize = 50;
/// Enemigos si no se indica, y los que puede haber como mucho.
const ENEMIGOS: usize = 5;
const MAX_ENEMIGOS: usize = 100;
/// Colores de las bolas de los hechiceros, de fuera adentro.
const BOLA: [u32; 3] = [0xAA00FF, 0xE040FB, 0xFFE6FF];
/// Cofres si no se indica, y los que puede haber como mucho.
const COFRES: usize = 5;
const MAX_COFRES: usize = 100;
/// Objetos que devuelven vida, y los que puede haber como mucho.
const OBJETOS: usize = 10;
const MAX_OBJETOS: usize = 100;
/// Vida que devuelven un cofre y un objeto, si no se indica.
const VIDA_COFRE: u32 = 20;
const VIDA_OBJETO: u32 = 5;
/// Enemigos que pueden atacar a la vez, si no se indica.
const ATACANTES: usize = 2;
/// Energía, de 100, que gasta cada onda y que se recupera por segundo, si no se indica.
const COSTE_ONDA: u32 = 50;
const RECARGA_ENERGIA: u32 = 10;
/// Huecos a los que alcanza la vista del personaje, si no se indica.
const VISION: usize = 6;
/// Huecos de pasillo entre una antorcha y la siguiente, si no se indica.
const ANTORCHAS: usize = 8;
/// Cuadros en los que se parte cada hueco, a lo ancho y a lo alto, si no se indica, y
/// los que puede haber como mucho.
const DIVISIONES: usize = 5;
const MAX_DIVISIONES: usize = 10;
/// Distancia, en huecos, que guardan entre sí los cuerpos del personaje y los enemigos.
const CUERPO: f32 = 0.6;
/// Lo que se aparta un cuerpo, en huecos, de la línea y del alcance de un ataque y aun
/// así lo recibe.
const GROSOR_ATAQUE: f32 = 0.5;
/// Valores admitidos en los parámetros con decimales.
pub const RANGO_CM: RangeInclusive<f64> = 0.5..=20.0;
pub const RANGO_PX_POR_CM: RangeInclusive<f64> = 5.0..=300.0;
pub const RANGO_VELOCIDAD: RangeInclusive<f64> = 1.0..=60.0;
pub const RANGO_ALTURA: RangeInclusive<f64> = 0.1..=3.0;
pub const RANGO_INCLINACION: RangeInclusive<f64> = 20.0..=90.0;
/// Altura de los muros, en huecos, y grados de inclinación de la cámara, si no
/// se indican.
const ALTURA_MUROS: f64 = 2.0;
const INCLINACION: f64 = 55.0;
/// Lado de cada hueco en centímetros si no se indica.
const CM_POR_HUECO: f64 = 3.0;
/// Lado máximo de la ventana en píxeles.
const MAX_PX: usize = 8192;
/// Píxeles por centímetro: monitor de 1920 px y 53 cm de ancho.
const PX_POR_CM: f64 = 1920.0 / 53.0;

/// Huecos por segundo al mantener pulsada una flecha, si no se indica.
const VELOCIDAD: f64 = 12.0;
/// Tiempo que hay que mantener la flecha para que empiece el movimiento continuo.
const ESPERA: Duration = Duration::from_millis(200);
/// Lo mismo si los huecos están divididos, porque el primer paso apenas se nota.
const ESPERA_CORTA: Duration = Duration::from_millis(100);
/// Margen para soltar a la vez las dos flechas de una diagonal sin perder el rumbo.
const SOLTAR: Duration = Duration::from_millis(50);

/// Fichero con los valores por defecto; se busca en la carpeta actual.
pub const FICHERO_CONF: &str = "cuadrado.conf";

const USO: &str = "\
uso: cuadrado [OPCIONES]
  --horizontales N           huecos horizontales, de 1 a 50 (3)
  --verticales N             huecos verticales, de 1 a 50 (3)
  --tamano-hueco CM          lado de cada hueco en cm, de 0.5 a 20 (3)
  --px-por-cm N              píxeles por cm de la pantalla, de 5 a 300 (36.2)
  --divisiones N             cuadros en los que se parte cada hueco por lado, de 1 a 10;
                             los personajes avanzan de cuadro en cuadro (5)
  --velocidad N              huecos por segundo con la flecha pulsada, de 1 a 60 (12)
  --vista 3d|2d              cómo se ve el panel (3d)
  --personaje QUIEN          guerrera, ascua, cubo o una hoja .png (guerrera)
  --altura-muros N           altura de los muros en 3D, de 0.1 a 3 huecos (2)
  --textura-muros TEXTURA    piedra, tierra, ninguna (color liso) o un .png o .jpg
                             (piedra)
  --textura-suelo TEXTURA    lo mismo, para el suelo (tierra)
  --inclinacion GRADOS       cámara en 3D, de 20 a 90, que es desde arriba (55)
  --saltar-muros si|no       el salto (barra espaciadora) pasa sobre un muro (no)
  --enemigos N               enemigos repartidos al azar, de 0 a 100 (5)
  --hechiceros N             enemigos que lanzan bolas de lejos, de 0 a 100 (0)
  --cofres N                 cofres del tesoro repartidos al azar, de 0 a 100: se gana al
                             abrirlos todos y, si no hay, al acabar con los enemigos (5)
  --vida-cofre N             vida que devuelve cada cofre al abrirlo, de 0 a 100 (20)
  --objetos N                comida y cálices repartidos al azar, de 0 a 100 (10)
  --vida-objeto N            vida que devuelve cada uno, de 0 a 100 (5)
  --atacantes N              enemigos que atacan a la vez, de 0 (ninguno) a 100 (2)
  --coste-onda N             energía que gasta cada onda, de 0 (nada) a 100, que es la
                             barra llena (50)
  --recarga-energia N        energía que se recupera por segundo, de 0 a 100 (10)
  --vision N                 huecos que ve el personaje a su alrededor, de 0 a 50; el
                             resto está a oscuras, y con 0 se ve todo (6)
  --antorchas N              una antorcha cada N huecos de pasillo, de 0 (ninguna) a 50;
                             se encienden al pasar por delante (8)
  --minimapa si|no           mapa de lo descubierto, arriba a la derecha en 3D (si)
  --bloqueados N             cantidad de huecos bloqueados (0)
  --plantilla FICHEROS       huecos bloqueados por coordenadas, en lugar de al azar; si
                             son varios separados por comas, se juegan uno tras otro
                             (ninguna: no usar plantilla)
  --color COLOR              color del cuadrado
  --color-bloqueados COLOR   color de los huecos bloqueados sin textura
  --color-fondo COLOR        color de los huecos libres sin textura
  --color-lineas COLOR       color de las líneas de la rejilla
Teclas: flechas para moverse (dos a la vez, en diagonal), espacio salta, Z golpea, X lanza el poder, Esc sale.
Al acabarse la partida: 1 continuar, 2 cerrar el programa.
Lo que no se indique se lee de cuadrado.conf, si existe en la carpeta actual.";

/// Fondo de los huecos libres si no se indica.
const FONDO: u32 = 0x1E1E2E;
/// Líneas de la rejilla si no se indica.
const LINEA: u32 = 0x585B70;
/// Fondo de los huecos bloqueados si no se indica (más oscuro que el "rojo" del cuadrado).
const BLOQUEADO: u32 = 0xB71C1C;
/// Color del cuadrado si no se indica.
const CUADRO: u32 = 0xF38B47;

/// Colores que se pueden indicar por su nombre.
const COLORES: [(&str, u32); 10] = [
    ("rojo", 0xE53935),
    ("verde", 0x43A047),
    ("azul", 0x1E88E5),
    ("amarillo", 0xFDD835),
    ("naranja", CUADRO),
    ("morado", 0x8E24AA),
    ("rosa", 0xEC407A),
    ("blanco", 0xFFFFFF),
    ("gris", 0x808080),
    ("negro", 0x000000),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Colores {
    pub cuadro: u32,
    pub bloqueados: u32,
    pub fondo: u32,
    pub lineas: u32,
}

const COLORES_POR_DEFECTO: Colores = Colores {
    cuadro: CUADRO,
    bloqueados: BLOQUEADO,
    fondo: FONDO,
    lineas: LINEA,
};

/// Cómo se ve el panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aspecto {
    Plano,
    Relieve,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub columnas: usize,
    pub filas: usize,
    pub cm_por_hueco: f64,
    pub px_por_cm: f64,
    /// Cuadros en los que se parte cada hueco, a lo ancho y a lo alto.
    pub divisiones: usize,
    /// Huecos por segundo al mantener pulsada una flecha.
    pub velocidad: f64,
    pub vista: Aspecto,
    pub personaje: Personaje,
    /// Si el salto puede pasar por encima de un muro.
    pub saltar_muros: bool,
    /// Altura de los muros en la vista 3D, en huecos.
    pub altura_muros: f64,
    pub textura_muros: Textura,
    pub textura_suelo: Textura,
    /// Grados de la cámara sobre el suelo en la vista 3D.
    pub inclinacion: f64,
    /// Cantidad de cofres del tesoro.
    pub cofres: usize,
    /// Vida que devuelve cada uno.
    pub vida_cofre: u32,
    /// Cantidad de comida y cálices, y vida que devuelve cada uno.
    pub objetos: usize,
    pub vida_objeto: u32,
    /// Cantidad de enemigos.
    pub enemigos: usize,
    /// Cantidad de enemigos que atacan de lejos, además de los otros.
    pub hechiceros: usize,
    /// Los que pueden atacar a la vez.
    pub atacantes: usize,
    /// Energía, de 100, que gasta cada onda y que se recupera por segundo.
    pub coste_onda: u32,
    pub recarga_energia: u32,
    /// Huecos a los que alcanza la vista; con 0 se ve todo el panel.
    pub vision: usize,
    /// Huecos de pasillo entre una antorcha y la siguiente; con 0 no hay.
    pub antorchas: usize,
    /// Si se ve el mapa pequeño en la vista 3D.
    pub minimapa: bool,
    /// Cantidad de huecos bloqueados.
    pub bloqueados: usize,
    /// Ficheros con las coordenadas bloqueadas, uno por mapa y en el orden en que se juegan.
    /// Si no hay ninguno, se bloquea al azar.
    pub plantillas: Vec<String>,
    pub colores: Colores,
}

/// Rejilla con sus huecos bloqueados.
#[derive(Clone)]
pub struct Tablero {
    pub columnas: usize,
    pub filas: usize,
    /// Un valor por hueco, fila a fila.
    pub bloqueados: Vec<bool>,
    /// Cuadros por hueco, a lo ancho y a lo alto: 1 en el panel de los muros, y más en el
    /// que usan los personajes para moverse.
    pub divisiones: usize,
    /// Cuadros pegados a un muro o al borde, solo si los huecos están divididos.
    orilla: Vec<bool>,
}

type Hueco = (usize, usize);

impl Tablero {
    pub fn vacio(columnas: usize, filas: usize) -> Self {
        Self {
            columnas,
            filas,
            bloqueados: vec![false; columnas * filas],
            divisiones: 1,
            orilla: Vec::new(),
        }
    }

    /// El mismo panel con cada hueco partido en `n` x `n` cuadros.
    fn dividido(&self, n: usize) -> Self {
        let mut fino = Self::vacio(self.columnas * n, self.filas * n);
        fino.divisiones = n;
        for i in 0..fino.bloqueados.len() {
            let sitio = fino.hueco((i % fino.columnas, i / fino.columnas));
            fino.bloqueados[i] = self.bloqueado(sitio);
        }
        fino.marcar_orillas();
        fino
    }

    /// Anota los cuadros pegados a algo que bloquea.
    fn marcar_orillas(&mut self) {
        if self.divisiones < 3 {
            return;
        }
        let libre = |cuadro| ROSA.iter().all(|k| avanzar(cuadro, *k, 1, self).is_some());
        self.orilla = (0..self.bloqueados.len())
            .map(|i| !libre((i % self.columnas, i / self.columnas)))
            .collect();
    }

    /// Hueco del panel en el que está un cuadro.
    fn hueco(&self, (col, fila): Hueco) -> Hueco {
        (col / self.divisiones, fila / self.divisiones)
    }

    /// Cuadro central de un hueco del panel.
    fn cuadro_central(&self, (col, fila): Hueco) -> Hueco {
        let n = self.divisiones;
        (col * n + n / 2, fila * n + n / 2)
    }

    /// Pasa una posición de cuadros a huecos; en los dos casos, los números enteros son
    /// el centro.
    fn en_huecos(&self, cuadro: [f32; 2]) -> [f32; 2] {
        cuadro.map(|c| (c + 0.5) / self.divisiones as f32 - 0.5)
    }

    /// Dónde está, en huecos, el centro de un cuadro.
    fn lugar(&self, (col, fila): Hueco) -> [f32; 2] {
        self.en_huecos([col as f32, fila as f32])
    }

    /// Distancia en huecos entre dos cuadros.
    fn distancia(&self, a: Hueco, b: Hueco) -> f32 {
        let (dx, dy) = (a.0.abs_diff(b.0) as f32, a.1.abs_diff(b.1) as f32);
        dx.hypot(dy) / self.divisiones as f32
    }

    /// Si no hay ningún muro en la línea recta entre dos cuadros.
    fn despejado(&self, a: Hueco, b: Hueco) -> bool {
        self.despejado_salvo(a, b, &[])
    }

    /// Lo mismo, sin contar algunos cuadros.
    fn despejado_salvo(&self, a: Hueco, b: Hueco, salvo: &[Hueco]) -> bool {
        let pasos = 2 * a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)).max(1);
        (0..=pasos).all(|i| {
            let parte = i as f32 / pasos as f32;
            let entre = |a: usize, b: usize| {
                let (a, b) = (a as f32 + 0.5, b as f32 + 0.5);
                (a + (b - a) * parte) as usize
            };
            let cuadro = (entre(a.0, b.0), entre(a.1, b.1));
            !self.bloqueado(cuadro) || salvo.contains(&cuadro)
        })
    }
    /// Bloquea `cantidad` huecos al azar, sin tocar nunca el hueco `inicio` y
    /// dejando siempre comunicados entre sí todos los huecos libres.
    fn aleatorio(columnas: usize, filas: usize, cantidad: usize, inicio: (usize, usize)) -> Self {
        let mut candidatos: Vec<usize> = (0..columnas * filas)
            .filter(|&i| i != inicio.1 * columnas + inicio.0)
            .collect();
        // RandomState usa claves aleatorias: ordenar por su hash baraja los huecos.
        let azar = RandomState::new();
        candidatos.sort_by_cached_key(|i| azar.hash_one(i));

        let mut tablero = Self::vacio(columnas, filas);
        let mut libres = columnas * filas;
        let objetivo = libres - cantidad.min(candidatos.len());
        // Un hueco descartado por cortar el paso puede servir más adelante, así
        // que se repasan. Siempre hay alguno que se puede bloquear: en una zona
        // comunicada de dos o más huecos, al menos dos no cortan el paso.
        while libres > objetivo {
            candidatos.retain(|&i| {
                if libres == objetivo {
                    return true;
                }
                tablero.bloqueados[i] = true;
                let valido = tablero.alcanzables(inicio) == libres - 1;
                if valido {
                    libres -= 1;
                } else {
                    tablero.bloqueados[i] = false;
                }
                !valido
            });
        }
        tablero
    }

    /// Bloquea los huecos indicados en una plantilla: coordenadas "columna,fila"
    /// separadas por espacios o saltos de línea, contando desde 1,1 (arriba a la
    /// izquierda). Se admiten tramos, como "3-8,2" o "5,1-4".
    pub fn con_plantilla(
        texto: &str,
        columnas: usize,
        filas: usize,
        inicio: (usize, usize),
    ) -> Result<Self, String> {
        let mut tablero = Self::vacio(columnas, filas);
        for (i, linea) in texto.lines().enumerate() {
            // Las líneas con '=' son parámetros; las lee Config::aplicar_plantilla.
            if linea.trim_start().starts_with('#') || linea.contains('=') {
                continue;
            }
            for coordenada in linea.split_whitespace() {
                let error = |motivo: String| format!("línea {}: '{coordenada}' {motivo}", i + 1);
                let (cols, fils) = coordenada
                    .split_once(',')
                    .and_then(|(c, f)| Some((leer_tramo(c)?, leer_tramo(f)?)))
                    .ok_or_else(|| error("no es una coordenada columna,fila".into()))?;
                if *cols.end() > columnas || *fils.end() > filas {
                    return Err(error(format!(
                        "queda fuera del panel de {columnas}x{filas}"
                    )));
                }
                for f in fils {
                    for c in cols.clone() {
                        if (c - 1, f - 1) == inicio {
                            return Err(error(format!(
                                "bloquea {c},{f}, el hueco donde empieza el cuadrado"
                            )));
                        }
                        tablero.bloqueados[(f - 1) * columnas + c - 1] = true;
                    }
                }
            }
        }
        Ok(tablero)
    }

    /// Cuenta los huecos libres a los que no se puede llegar desde `inicio`.
    pub fn aislados(&self, inicio: (usize, usize)) -> usize {
        let libres = self.bloqueados.iter().filter(|b| !**b).count();
        libres - self.alcanzables(inicio)
    }

    /// Escribe los huecos bloqueados como coordenadas, una línea por fila.
    fn coordenadas(&self) -> String {
        let mut texto = String::new();
        for fila in 0..self.filas {
            let mut tramos = Vec::new();
            let mut col = 0;
            while col < self.columnas {
                let desde = col;
                while col < self.columnas && self.bloqueado((col, fila)) {
                    col += 1;
                }
                match col - desde {
                    0 => col += 1,
                    1 => tramos.push(format!("{},{}", col, fila + 1)),
                    _ => tramos.push(format!("{}-{},{}", desde + 1, col, fila + 1)),
                }
            }
            if !tramos.is_empty() {
                texto += &tramos.join(" ");
                texto.push('\n');
            }
        }
        texto
    }

    /// Cuenta los huecos libres a los que se puede llegar desde `inicio`.
    pub fn alcanzables(&self, inicio: (usize, usize)) -> usize {
        let mut visitados = self.bloqueados.clone();
        visitados[inicio.1 * self.columnas + inicio.0] = true;
        let mut pendientes = vec![inicio];
        let mut total = 0;
        while let Some((col, fila)) = pendientes.pop() {
            total += 1;
            let vecinos = [
                (col.wrapping_sub(1), fila),
                (col + 1, fila),
                (col, fila.wrapping_sub(1)),
                (col, fila + 1),
            ];
            for (c, f) in vecinos {
                if c < self.columnas && f < self.filas && !visitados[f * self.columnas + c] {
                    visitados[f * self.columnas + c] = true;
                    pendientes.push((c, f));
                }
            }
        }
        total
    }

    pub fn bloqueado(&self, (col, fila): (usize, usize)) -> bool {
        self.bloqueados[fila * self.columnas + col]
    }
}

/// Interpreta "5" o "3-8" como un tramo de posiciones, que empiezan en 1.
fn leer_tramo(texto: &str) -> Option<std::ops::RangeInclusive<usize>> {
    let (desde, hasta) = texto.split_once('-').unwrap_or((texto, texto));
    let (desde, hasta) = (desde.parse().ok()?, hasta.parse().ok()?);
    (1 <= desde && desde <= hasta).then_some(desde..=hasta)
}

/// Hueco central, donde empieza el cuadrado.
pub fn centro(columnas: usize, filas: usize) -> (usize, usize) {
    (columnas / 2, filas / 2)
}

/// Convierte un nombre de color o un código RRGGBB (con o sin '#') en un color.
fn leer_color(texto: &str) -> Result<u32, String> {
    let nombre = texto.to_lowercase();
    if let Some((_, color)) = COLORES.iter().find(|(n, _)| *n == nombre) {
        return Ok(*color);
    }
    let hex = texto.strip_prefix('#').unwrap_or(texto);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return u32::from_str_radix(hex, 16).map_err(|e| e.to_string());
    }
    let nombres = COLORES.map(|(n, _)| n).join(", ");
    Err(format!(
        "color no válido: '{texto}' (usa {nombres} o un código RRGGBB)"
    ))
}

fn leer_si_no(nombre: &str, valor: &str) -> Result<bool, String> {
    match valor.to_lowercase().as_str() {
        "si" | "sí" => Ok(true),
        "no" => Ok(false),
        _ => Err(format!(
            "valor no válido para {nombre}: '{valor}' (usa si o no)"
        )),
    }
}

/// Convierte el valor de un parámetro en un número dentro de `rango`.
fn leer_numero<T>(nombre: &str, valor: &str, rango: RangeInclusive<T>) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + std::fmt::Display,
{
    let numero = valor.parse::<T>().ok().filter(|n| rango.contains(n));
    numero.ok_or_else(|| {
        let (min, max) = (rango.start(), rango.end());
        format!("valor no válido para {nombre}: '{valor}' (debe ser de {min} a {max})")
    })
}

impl Default for Config {
    fn default() -> Self {
        let (columnas, filas) = HUECOS_POR_DEFECTO;
        Self {
            columnas,
            filas,
            cm_por_hueco: CM_POR_HUECO,
            px_por_cm: PX_POR_CM,
            divisiones: DIVISIONES,
            velocidad: VELOCIDAD,
            vista: Aspecto::Relieve,
            personaje: Personaje::Guerrera,
            saltar_muros: false,
            altura_muros: ALTURA_MUROS,
            textura_muros: Textura::Piedra,
            textura_suelo: Textura::Tierra,
            inclinacion: INCLINACION,
            cofres: COFRES,
            vida_cofre: VIDA_COFRE,
            objetos: OBJETOS,
            vida_objeto: VIDA_OBJETO,
            enemigos: ENEMIGOS,
            hechiceros: 0,
            atacantes: ATACANTES,
            coste_onda: COSTE_ONDA,
            recarga_energia: RECARGA_ENERGIA,
            vision: VISION,
            antorchas: ANTORCHAS,
            minimapa: true,
            bloqueados: 0,
            plantillas: Vec::new(),
            colores: COLORES_POR_DEFECTO,
        }
    }
}

impl Config {
    /// Cambia un parámetro. Los nombres son los mismos en el fichero y, con
    /// "--" delante, en la línea de comandos.
    fn aplicar(&mut self, nombre: &str, valor: &str) -> Result<(), String> {
        match nombre {
            "horizontales" => self.columnas = leer_numero(nombre, valor, 1..=MAX_HUECOS)?,
            "verticales" => self.filas = leer_numero(nombre, valor, 1..=MAX_HUECOS)?,
            "tamano-hueco" => self.cm_por_hueco = leer_numero(nombre, valor, RANGO_CM)?,
            "px-por-cm" => self.px_por_cm = leer_numero(nombre, valor, RANGO_PX_POR_CM)?,
            "divisiones" => self.divisiones = leer_numero(nombre, valor, 1..=MAX_DIVISIONES)?,
            "velocidad" => self.velocidad = leer_numero(nombre, valor, RANGO_VELOCIDAD)?,
            "vista" => {
                self.vista = match valor.to_lowercase().as_str() {
                    "2d" => Aspecto::Plano,
                    "3d" => Aspecto::Relieve,
                    _ => return Err(format!("vista no válida: '{valor}' (usa 2d o 3d)")),
                }
            }
            "personaje" => self.personaje = Personaje::leer(valor)?,
            "saltar-muros" => self.saltar_muros = leer_si_no(nombre, valor)?,
            "minimapa" => self.minimapa = leer_si_no(nombre, valor)?,
            "textura-muros" => self.textura_muros = Textura::leer(valor)?,
            "textura-suelo" => self.textura_suelo = Textura::leer(valor)?,
            "altura-muros" => self.altura_muros = leer_numero(nombre, valor, RANGO_ALTURA)?,
            "inclinacion" => self.inclinacion = leer_numero(nombre, valor, RANGO_INCLINACION)?,
            "vision" => self.vision = leer_numero(nombre, valor, 0..=MAX_HUECOS)?,
            "antorchas" => self.antorchas = leer_numero(nombre, valor, 0..=MAX_HUECOS)?,
            "enemigos" => self.enemigos = leer_numero(nombre, valor, 0..=MAX_ENEMIGOS)?,
            "hechiceros" => self.hechiceros = leer_numero(nombre, valor, 0..=MAX_ENEMIGOS)?,
            "cofres" => self.cofres = leer_numero(nombre, valor, 0..=MAX_COFRES)?,
            "vida-cofre" => self.vida_cofre = leer_numero(nombre, valor, 0..=VIDA_JUGADOR)?,
            "objetos" => self.objetos = leer_numero(nombre, valor, 0..=MAX_OBJETOS)?,
            "vida-objeto" => self.vida_objeto = leer_numero(nombre, valor, 0..=VIDA_JUGADOR)?,
            "atacantes" => self.atacantes = leer_numero(nombre, valor, 0..=MAX_ENEMIGOS)?,
            "coste-onda" => self.coste_onda = leer_numero(nombre, valor, 0..=100)?,
            "recarga-energia" => self.recarga_energia = leer_numero(nombre, valor, 0..=100)?,
            "bloqueados" => {
                let max = MAX_HUECOS * MAX_HUECOS - 1;
                self.bloqueados = leer_numero(nombre, valor, 0..=max)?;
            }
            "plantilla" => self.plantillas = leer_plantillas(valor)?,
            "color" => self.colores.cuadro = leer_color(valor)?,
            "color-bloqueados" => self.colores.bloqueados = leer_color(valor)?,
            "color-fondo" => self.colores.fondo = leer_color(valor)?,
            "color-lineas" => self.colores.lineas = leer_color(valor)?,
            _ => return Err(format!("parámetro desconocido: '{nombre}'")),
        }
        Ok(())
    }

    /// Enemigos de cualquier tipo.
    pub fn rivales(&self) -> usize {
        self.enemigos + self.hechiceros
    }

    /// Aplica el contenido del fichero: líneas "nombre = valor". Se ignoran las
    /// líneas vacías y las que empiezan por '#'.
    pub fn aplicar_fichero(&mut self, texto: &str) -> Result<(), String> {
        for (i, linea) in texto.lines().enumerate() {
            let linea = linea.trim();
            if linea.is_empty() || linea.starts_with('#') {
                continue;
            }
            linea
                .split_once('=')
                .ok_or_else(|| format!("se esperaba 'nombre = valor': '{linea}'"))
                .and_then(|(nombre, valor)| self.aplicar(nombre.trim(), valor.trim()))
                .map_err(|e| format!("{FICHERO_CONF}, línea {}: {e}", i + 1))?;
        }
        Ok(())
    }

    /// Aplica los parámetros que lleve una plantilla: sus líneas "nombre = valor".
    /// Las demás son coordenadas, que lee `Tablero::con_plantilla`.
    pub fn aplicar_plantilla(&mut self, texto: &str) -> Result<(), String> {
        for (i, linea) in texto.lines().enumerate() {
            if linea.trim_start().starts_with('#') {
                continue;
            }
            if let Some((nombre, valor)) = linea.split_once('=') {
                match nombre.trim() {
                    n @ ("plantilla" | "bloqueados") => {
                        Err(format!("'{n}' no se puede usar dentro de una plantilla"))
                    }
                    n => self.aplicar(n, valor.trim()),
                }
                .map_err(|e| format!("línea {}: {e}", i + 1))?;
            }
        }
        Ok(())
    }

    /// Líneas de una plantilla que `escribir_plantilla` no pone por su cuenta: otros
    /// parámetros, como los enemigos, y los comentarios de quien la hizo.
    pub fn otras_lineas(&self, texto: &str) -> Vec<String> {
        let propio = self.escribir_plantilla(&Tablero::vacio(self.columnas, self.filas), &[]);
        let nombre = |linea: &str| linea.split_once('=').map(|(n, _)| n.trim().to_string());
        let nombres: Vec<_> = propio.lines().filter_map(nombre).collect();
        let es_otra = |linea: &&str| {
            if linea.starts_with('#') {
                // El hueco inicial depende del tamaño, que puede haber cambiado.
                !linea.starts_with(INICIO) && propio.lines().all(|l| l != *linea)
            } else {
                nombre(linea).is_some_and(|n| !nombres.contains(&n))
            }
        };
        (texto.lines().map(str::trim).filter(es_otra))
            .map(String::from)
            .collect()
    }

    /// Contenido de un fichero de plantilla con estos parámetros, ese tablero y otras líneas
    /// que se quieran conservar.
    pub fn escribir_plantilla(&self, tablero: &Tablero, otras: &[String]) -> String {
        let otras: String = otras.iter().map(|linea| format!("{linea}\n")).collect();
        let (col, fila) = centro(self.columnas, self.filas);
        let Colores {
            cuadro,
            bloqueados,
            fondo,
            lineas,
        } = &self.colores;
        format!(
            "\
# Parámetros del juego: mandan sobre los de {FICHERO_CONF}.
horizontales = {}
verticales = {}
tamano-hueco = {}
px-por-cm = {}
velocidad = {}
altura-muros = {}
inclinacion = {}
color = {cuadro:06X}
color-bloqueados = {bloqueados:06X}
color-fondo = {fondo:06X}
color-lineas = {lineas:06X}
{otras}
# Huecos bloqueados: columna,fila contando desde 1,1, arriba a la izquierda.
# Un tramo como 3-8,2 bloquea las columnas 3 a 8 de la fila 2.
{INICIO} {},{}, que tiene que quedar libre.
{}",
            self.columnas,
            self.filas,
            self.cm_por_hueco,
            self.px_por_cm,
            self.velocidad,
            self.altura_muros,
            self.inclinacion,
            col + 1,
            fila + 1,
            tablero.coordenadas()
        )
    }

    /// Píxeles de cada hueco, y ancho y alto de la ventana del juego.
    pub fn tamano_px(&self) -> Result<(usize, usize, usize), String> {
        let hueco = (self.cm_por_hueco * self.px_por_cm).round() as usize;
        let (ancho, alto) = (hueco * self.columnas, hueco * self.filas);
        if ancho.max(alto) > MAX_PX {
            return Err(format!(
                "panel demasiado grande: {ancho}x{alto} px (máximo {MAX_PX} por lado)"
            ));
        }
        Ok((hueco, ancho, alto))
    }

    /// Aplica los parámetros de la línea de comandos.
    fn aplicar_args(&mut self, args: &[String]) -> Result<(), String> {
        let mut resto = args.iter();
        while let Some(arg) = resto.next() {
            let opcion = arg
                .strip_prefix("--")
                .ok_or_else(|| format!("falta el nombre del parámetro para '{arg}'"))?;
            // Se admite tanto "--opcion valor" como "--opcion=valor".
            let (nombre, valor) = match opcion.split_once('=') {
                Some(partes) => partes,
                None => {
                    let valor = resto
                        .next()
                        .ok_or_else(|| format!("falta el valor de {arg}"))?;
                    (opcion, valor.as_str())
                }
            };
            self.aplicar(nombre, valor)?;
        }
        Ok(())
    }
}

/// Lee una lista de ficheros separados por comas, o "ninguna".
fn leer_plantillas(valor: &str) -> Result<Vec<String>, String> {
    if valor == "ninguna" {
        return Ok(Vec::new());
    }
    let ficheros: Vec<String> = valor.split(',').map(|f| f.trim().to_string()).collect();
    if ficheros.iter().any(String::is_empty) {
        return Err(match ficheros.len() {
            1 => "falta el fichero de plantilla".into(),
            _ => format!("falta un fichero en la lista de plantillas: '{valor}'"),
        });
    }
    if ficheros.iter().any(|f| f == "ninguna") {
        return Err("'ninguna' no se puede mezclar con otras plantillas".into());
    }
    Ok(ficheros)
}

/// Cómo empieza el comentario de las plantillas que dice dónde se empieza.
const INICIO: &str = "# El cuadrado empieza en";

/// Reúne la configuración de un mapa, contando desde 0. De menos a más prioridad: valores
/// del programa, fichero de configuración, plantilla de ese mapa y línea de comandos.
fn leer_config(
    fichero: &str,
    args: &[String],
    mapa: usize,
    cargar: impl Fn(&str) -> Result<String, String>,
) -> Result<Config, String> {
    let con_args = |mut config: Config| {
        let resultado = config.aplicar_args(args);
        resultado
            .map(|()| config)
            .map_err(|e| format!("{e}\n{USO}"))
    };
    let mut base = Config::default();
    base.aplicar_fichero(fichero)?;
    // Pedir bloqueados al azar en la línea de comandos anula la plantilla del fichero.
    let pide_azar = args
        .iter()
        .any(|a| a == "--bloqueados" || a.starts_with("--bloqueados="));
    if pide_azar {
        base.plantillas.clear();
    }
    let mut config = con_args(base.clone())?;
    if let Some(plantilla) = config.plantillas.get(mapa) {
        base.aplicar_plantilla(&cargar(plantilla)?)
            .map_err(|e| format!("{plantilla}, {e}"))?;
        config = con_args(base)?;
    }

    // Se comprueba al final porque depende del tamaño; el hueco inicial queda libre.
    let max_bloqueados = config.columnas * config.filas - 1;
    if config.plantillas.is_empty() && config.bloqueados > max_bloqueados {
        return Err(format!(
            "demasiados huecos bloqueados: {} (máximo {max_bloqueados} en {}x{})",
            config.bloqueados, config.columnas, config.filas
        ));
    }
    Ok(config)
}

fn cargar_plantilla(fichero: &str) -> Result<String, String> {
    std::fs::read_to_string(fichero)
        .map_err(|e| format!("no se puede leer la plantilla {fichero}: {e}"))
}

/// Lee el fichero de configuración de una carpeta; si no existe, es como si
/// estuviera vacío.
pub fn leer_fichero(carpeta: &Path) -> Result<String, String> {
    match std::fs::read_to_string(carpeta.join(FICHERO_CONF)) {
        Ok(texto) => Ok(texto),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("no se puede leer {FICHERO_CONF}: {e}")),
    }
}

/// Las ocho direcciones, en contra del reloj. Las diagonales se nombran con la tecla que
/// ocupa ese lugar en el teclado numérico: 7, 1, 3 y 9.
const ROSA: [Key; 8] = [
    Key::Up,
    Key::Home,
    Key::Left,
    Key::End,
    Key::Down,
    Key::PageDown,
    Key::Right,
    Key::PageUp,
];

/// Columnas y filas que avanza una dirección en cada paso.
fn sentido(direccion: Key) -> (isize, isize) {
    match direccion {
        Key::Up => (0, -1),
        Key::Home => (-1, -1),
        Key::Left => (-1, 0),
        Key::End => (-1, 1),
        Key::Down => (0, 1),
        Key::PageDown => (1, 1),
        Key::Right => (1, 0),
        Key::PageUp => (1, -1),
        _ => (0, 0),
    }
}

/// Lo que mide un paso: en diagonal es más largo.
fn largo(direccion: Key) -> f32 {
    let (dx, dy) = sentido(direccion);
    (dx as f32).hypot(dy as f32)
}

/// Punto que queda a cierta distancia de otro en una dirección.
fn hacia(punto: [f32; 2], direccion: Key, distancia: f32) -> [f32; 2] {
    let ((dx, dy), largo) = (sentido(direccion), largo(direccion).max(1.0));
    [
        punto[0] + dx as f32 / largo * distancia,
        punto[1] + dy as f32 / largo * distancia,
    ]
}

/// La dirección que más se acerca a la que va de un cuadro a otro.
fn rumbo(desde: Hueco, hasta: Hueco) -> Key {
    let (dx, dy) = (
        hasta.0 as f32 - desde.0 as f32,
        hasta.1 as f32 - desde.1 as f32,
    );
    let parecido = |k: &Key| {
        let [x, y] = hacia([0.0; 2], *k, 1.0);
        x * dx + y * dy
    };
    (ROSA.into_iter())
        .max_by(|a, b| parecido(a).total_cmp(&parecido(b)))
        .unwrap_or(Key::Down)
}

/// Los dibujos solo miran a cuatro lados: en diagonal se usan los de costado.
fn postura(mirada: Key) -> Key {
    match sentido(mirada) {
        (-1, _) => Key::Left,
        (1, _) => Key::Right,
        _ => mirada,
    }
}

/// Hueco al que se llega avanzando `pasos` en una dirección, si está libre y dentro
/// de la rejilla. Solo se mira el final, no lo que hay por el camino.
fn avanzar(
    (col, fila): (usize, usize),
    direccion: Key,
    pasos: usize,
    tablero: &Tablero,
) -> Option<(usize, usize)> {
    let (dx, dy) = sentido(direccion);
    let mover = |desde: usize, sentido: isize, total: usize| {
        (desde.checked_add_signed(sentido * pasos as isize)).filter(|hasta| *hasta < total)
    };
    let destino = (
        mover(col, dx, tablero.columnas)?,
        mover(fila, dy, tablero.filas)?,
    );
    // En diagonal no se cuela por la esquina de un muro.
    let esquinas = [
        (destino.0.wrapping_add_signed(-dx), destino.1),
        (destino.0, destino.1.wrapping_add_signed(-dy)),
    ];
    let cabe = dx == 0 || dy == 0 || esquinas.iter().all(|e| !tablero.bloqueado(*e));
    let anda = (dx, dy) != (0, 0);
    (anda && cabe && !tablero.bloqueado(destino)).then_some(destino)
}

/// Da un paso sin salirse de la rejilla ni entrar en un hueco bloqueado u ocupado. En
/// diagonal contra un muro, resbala a lo largo de él. Devuelve también hacia dónde mira.
fn dar_paso(
    pos: Hueco,
    tecla: Key,
    tablero: &Tablero,
    ocupado: impl Fn(Hueco) -> bool,
) -> (Key, Hueco) {
    let (dx, dy) = sentido(tecla);
    let mut rumbos = vec![tecla];
    if dx != 0 && dy != 0 {
        rumbos.push(postura(tecla));
        rumbos.push(if dy < 0 { Key::Up } else { Key::Down });
    }
    (rumbos.into_iter())
        .find_map(|k| {
            let destino = avanzar(pos, k, 1, tablero).filter(|d| !ocupado(*d))?;
            Some((k, destino))
        })
        .unwrap_or((tecla, pos))
}

#[cfg(test)]
fn mover(pos: Hueco, tecla: Key, tablero: &Tablero) -> Hueco {
    dar_paso(pos, tecla, tablero, |_| false).1
}

/// Pasos que hay que dar en una dirección para recorrer una distancia en huecos.
fn pasos(distancia: f32, direccion: Key, tablero: &Tablero) -> usize {
    (distancia * tablero.divisiones as f32 / largo(direccion).max(1.0)).round() as usize
}

/// Salta dos huecos hacia donde se mira, por encima de un enemigo y también de un
/// muro si `sobre_muros`. Si no se puede caer ahí, avanza lo que se pueda; y si no se
/// puede nada, salta en el sitio.
fn saltar(
    pos: (usize, usize),
    mirada: Key,
    tablero: &Tablero,
    sobre_muros: bool,
    ocupado: impl Fn((usize, usize)) -> bool,
) -> (usize, usize) {
    (1..=pasos(2.0, mirada, tablero))
        .map(|n| avanzar(pos, mirada, n, tablero))
        .take_while(|destino| sobre_muros || destino.is_some())
        .flatten()
        .filter(|destino| !ocupado(*destino))
        .last()
        .unwrap_or(pos)
}

/// Empieza un golpe o un poder. Afecta a los huecos que tiene delante, hasta su
/// alcance máximo o hasta el primer muro, que lo para y se queda como está.
fn atacar(tipo: Tipo, pos: (usize, usize), mirada: Key, tablero: &Tablero) -> Accion {
    let libres = (1..=pasos(tipo.alcance_maximo(), mirada, tablero))
        .take_while(|n| avanzar(pos, mirada, *n, tablero).is_some())
        .count();
    let paso = largo(mirada) / tablero.divisiones as f32;
    Accion::new(tipo, libres as f32 * paso)
}

/// Si un ataque que ha avanzado `llega` huecos le da a quien está en `blanco`.
fn alcanza(desde: Hueco, mirada: Key, llega: f32, blanco: Hueco, tablero: &Tablero) -> bool {
    let (a, b) = (tablero.lugar(desde), tablero.lugar(blanco));
    let [x, y] = hacia([0.0; 2], mirada, 1.0);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (delante, aparte) = (dx * x + dy * y, (dx * y - dy * x).abs());
    let grosor = GROSOR_ATAQUE + 0.001;
    delante > 0.0
        && delante <= llega + grosor
        && aparte <= grosor
        && tablero.despejado(desde, blanco)
}

/// Oscurece en la vista 2D lo que no se ve y lo que falta por descubrir, y da el tono
/// cálido a lo que iluminan las antorchas.
fn iluminar(buffer: &mut [u32], hueco: usize, niebla: &Niebla) {
    let ancho = hueco * niebla.columnas;
    for (i, pixel) in buffer.iter_mut().enumerate() {
        let sitio = (i % ancho / hueco, i / ancho / hueco);
        let (luz, calor) = (niebla.luz_final(sitio), niebla.calor_final(sitio));
        if luz == 1.0 && calor == 0.0 {
            continue;
        }
        let [_, r, g, b] = pixel.to_be_bytes().map(|c| c as f32);
        let color = [
            r * (1.0 + 0.7 * calor) + 38.0 * calor,
            g * (1.0 + 0.3 * calor) + 18.0 * calor,
            b,
        ];
        let [r, g, b] = color.map(|c| (c * luz).min(255.0) as u8);
        *pixel = u32::from_be_bytes([0, r, g, b]);
    }
}

/// Dibuja una antorcha en la vista 2D, en el borde del muro que da al hueco libre.
fn pintar_antorcha(buffer: &mut [u32], ancho: usize, hueco: usize, antorcha: &Antorcha, luz: f32) {
    let lado = (hueco / 5).max(3).min(hueco);
    let (medio, lejos) = ((hueco - lado) / 2, hueco - lado);
    let (x, y) = match antorcha.hacia {
        Key::Down => (medio, lejos),
        Key::Up => (medio, 0),
        Key::Right => (lejos, medio),
        _ => (0, medio),
    };
    let (borde, centro) = match antorcha.encendida {
        true => (0xFF8F00, 0xFFF176),
        false => (0x4E342E, 0x212121),
    };
    let apagar =
        |color: u32| u32::from_be_bytes(color.to_be_bytes().map(|c| (c as f32 * luz) as u8));
    for dy in 0..lado {
        for dx in 0..lado {
            let fuera = dx == 0 || dy == 0 || dx + 1 == lado || dy + 1 == lado;
            let color = apagar(if fuera { borde } else { centro });
            let (px, py) = (
                antorcha.muro.0 * hueco + x + dx,
                antorcha.muro.1 * hueco + y + dy,
            );
            buffer[py * ancho + px] = color;
        }
    }
}

/// Hueco del panel en el que está un punto medido en huecos.
fn redondear(sitio: [f32; 2]) -> Hueco {
    let [x, y] = sitio.map(|c| c.round().max(0.0) as usize);
    (x, y)
}

/// Centro y radio de una bola en la vista 2D.
fn bola_en_pixeles(bola: &Bola, hueco: usize) -> (Esquina, isize) {
    let [x, y] = bola.sitio.map(|c| ((c + 0.5) * hueco as f32) as isize);
    let radio = hueco as f32 * 0.2 * bola.tamano;
    ((x, y), (radio as isize).max(2))
}

/// Dibuja una bola de energía en la vista 2D, más clara por el centro.
fn pintar_bola(buffer: &mut [u32], ancho: usize, ((cx, cy), radio): (Esquina, isize)) {
    let lado = 2 * radio as usize + 1;
    for y in 0..lado {
        for x in 0..lado {
            let (dx, dy) = (x as isize - radio, y as isize - radio);
            let lejos = (dx * dx + dy * dy) as f32 / (radio * radio) as f32;
            let color = match lejos {
                l if l > 1.0 => continue,
                l if l > 0.35 => BOLA[0],
                l if l > 0.1 => BOLA[1],
                _ => BOLA[2],
            };
            if let Some(i) = pixel(buffer.len(), ancho, (cx - radio, cy - radio), (x, y)) {
                buffer[i] = color;
            }
        }
    }
}

/// Dibuja la vida que queda en lo alto de un hueco de la vista 2D.
fn pintar_vida(buffer: &mut [u32], hueco: usize, ancho: usize, esquina: Esquina, parte: f32) {
    pintar_barra(buffer, hueco, ancho, esquina, (parte, color_vida(parte)));
}

/// Alto de las barras de la vista 2D.
fn alto_barra(hueco: usize) -> usize {
    (hueco / 12).max(2)
}

/// Dibuja una barra con una parte llena, de ese color.
fn pintar_barra(
    buffer: &mut [u32],
    hueco: usize,
    ancho: usize,
    esquina: Esquina,
    (parte, color): (f32, u32),
) {
    let interior = hueco.saturating_sub(1);
    let llena = (interior as f32 * parte).ceil() as usize;
    for y in 0..alto_barra(hueco).min(interior) {
        for x in 0..interior {
            let color = if x < llena { color } else { 0x202020 };
            if let Some(i) = pixel(buffer.len(), ancho, esquina, (x + 1, y + 1)) {
                buffer[i] = color;
            }
        }
    }
}

/// Píxel (x, y) en el que empieza un dibujo de la vista 2D, que puede salirse del panel.
type Esquina = (isize, isize);

/// Lugar en el buffer de un punto de un dibujo, si no se sale del panel.
fn pixel(total: usize, ancho: usize, esquina: Esquina, (x, y): (usize, usize)) -> Option<usize> {
    let x = esquina.0.checked_add_unsigned(x)?;
    let y = esquina.1.checked_add_unsigned(y)?;
    let dentro = x >= 0 && y >= 0 && (x as usize) < ancho && (y as usize) < total / ancho;
    dentro.then(|| y as usize * ancho + x as usize)
}

/// Esquina del dibujo de una figura: mide un hueco, y apoya los pies en su cuadro.
fn esquina(cuadro: Hueco, hueco: usize, tablero: &Tablero) -> Esquina {
    let [x, _] = tablero.lugar(cuadro);
    let pies = (cuadro.1 + 1) * hueco / tablero.divisiones;
    (
        (x * hueco as f32).round() as isize,
        pies as isize - hueco as isize,
    )
}

/// Azul si hay energía para una onda, y gris azulado si no.
fn color_energia(basta: bool) -> u32 {
    if basta { 0x29B6F6 } else { 0x546E7A }
}

/// Verde con bastante vida, amarillo con la mitad y rojo con poca.
fn color_vida(parte: f32) -> u32 {
    match parte {
        p if p > 0.5 => 0x43A047,
        p if p > 0.25 => 0xFDD835,
        _ => 0xE53935,
    }
}

/// Dibuja el panel completo: el cuadrado, si se pide, los huecos bloqueados y los libres
/// (con sus texturas, si las hay) y las líneas, también las de los cuadros en los que se
/// divide cada hueco si hay sitio para verlas. `cuadrado` es el píxel de su esquina.
#[allow(clippy::too_many_arguments)]
fn dibujar(
    buffer: &mut [u32],
    hueco: usize,
    tablero: &Tablero,
    divisiones: usize,
    cuadrado: Option<Esquina>,
    colores: &Colores,
    muro: Option<&RgbaImage>,
    suelo: Option<&RgbaImage>,
) {
    let (ancho, alto) = (hueco * tablero.columnas, hueco * tablero.filas);
    for (i, pixel) in buffer.iter_mut().enumerate() {
        let (x, y) = (i % ancho, i / ancho);
        let sitio = (x / hueco, y / hueco);
        let cubrir = |textura: Option<&RgbaImage>, liso| {
            textura.map_or(liso, |t| {
                let [r, g, b, _] = t.get_pixel(x as u32 % t.width(), y as u32 % t.height()).0;
                u32::from_be_bytes([0, r, g, b])
            })
        };
        let dentro = |(cx, cy): Esquina| {
            let interior = 1..hueco as isize;
            interior.contains(&(x as isize - cx)) && interior.contains(&(y as isize - cy))
        };
        let linea = |fuerza: f32| {
            let debajo = cubrir(suelo, colores.fondo).to_be_bytes();
            let linea = colores.lineas.to_be_bytes();
            u32::from_be_bytes(std::array::from_fn(|i| {
                let (a, b) = (debajo[i] as f32, linea[i] as f32);
                (a + (b - a) * fuerza) as u8
            }))
        };
        let fina = |v: usize| {
            let cual = |v| v % hueco * divisiones / hueco;
            hueco >= 3 * divisiones && !v.is_multiple_of(hueco) && cual(v) != cual(v - 1)
        };
        *pixel = if x == ancho - 1 || y == alto - 1 {
            colores.lineas
        } else if cuadrado.is_some_and(dentro) {
            colores.cuadro
        } else if x % hueco == 0 || y % hueco == 0 {
            match suelo {
                // Sobre la textura del suelo, las líneas son más tenues.
                Some(_) if !tablero.bloqueado(sitio) => linea(muros::LINEAS),
                _ => colores.lineas,
            }
        } else if !tablero.bloqueado(sitio) && (fina(x) || fina(y)) {
            linea(muros::LINEAS / 2.0)
        } else if tablero.bloqueado(sitio) {
            cubrir(muro, colores.bloqueados)
        } else {
            cubrir(suelo, colores.fondo)
        };
    }
}

/// Convierte las teclas en movimientos: uno al pulsar y, si la flecha se
/// mantiene, uno más cada `intervalo`.
struct Teclado {
    /// Pulsaciones aún sin atender. Se anotan en cuanto llegan: consultar el
    /// teclado una vez por fotograma pierde las que se sueltan muy rápido.
    pulsaciones: Vec<Key>,
    /// Flechas apretadas, de la primera a la última.
    apretadas: Vec<Key>,
    /// Teclas de acción apretadas: cada pulsación cuenta una sola vez, salvo los ataques,
    /// que se repiten mientras no se sueltan.
    acciones: Vec<Key>,
    /// Cuándo toca el próximo movimiento continuo.
    siguiente: Instant,
    intervalo: Duration,
    /// Si los huecos están divididos y se anda de cuadro en cuadro.
    fino: bool,
}

impl Teclado {
    /// `velocidad` son huecos por segundo.
    fn new(velocidad: f64, divisiones: usize) -> Self {
        Self {
            pulsaciones: Vec::new(),
            apretadas: Vec::new(),
            acciones: Vec::new(),
            siguiente: Instant::now(),
            intervalo: Duration::from_secs_f64(1.0 / velocidad / divisiones as f64),
            fino: divisiones > 1,
        }
    }

    fn cambiar(&mut self, tecla: Key, apretada: bool, ahora: Instant) {
        let tecla = match tecla {
            Key::NumPad1 => Key::Key1,
            Key::NumPad2 => Key::Key2,
            _ => tecla,
        };
        // Los números solo sirven al acabarse la partida.
        if matches!(tecla, Key::Space | Key::Z | Key::X | Key::Key1 | Key::Key2) {
            if !apretada {
                self.acciones.retain(|t| *t != tecla);
            } else if !self.acciones.contains(&tecla) {
                self.acciones.push(tecla);
                self.pulsaciones.push(tecla);
            }
            return;
        }
        if !matches!(tecla, Key::Left | Key::Right | Key::Up | Key::Down) {
            return;
        }
        if !apretada {
            let antes = self.apretadas.len();
            self.apretadas.retain(|t| *t != tecla);
            if self.fino && self.apretadas.len() < antes {
                self.siguiente = self.siguiente.max(ahora + SOLTAR);
            }
        } else if !self.apretadas.contains(&tecla) {
            // Se ignora la repetición automática del sistema; el ritmo es nuestro.
            self.siguiente = match (self.fino, self.apretadas.is_empty()) {
                (false, _) => ahora + ESPERA,
                (true, true) => ahora + ESPERA_CORTA,
                // Al añadir otra flecha en marcha no se detiene.
                (true, false) => ahora + self.intervalo,
            };
            self.apretadas.push(tecla);
            self.pulsaciones.extend(self.rumbo());
        }
    }

    /// Hacia dónde llevan las flechas apretadas: una de cada eje dan la diagonal, y entre
    /// dos contrarias manda la última.
    fn rumbo(&self) -> Option<Key> {
        let ultima = |eje: [Key; 2]| self.apretadas.iter().rfind(|t| eje.contains(t)).copied();
        let lado = ultima([Key::Left, Key::Right]);
        let alto = ultima([Key::Up, Key::Down]);
        match (lado, alto) {
            (Some(lado), Some(alto)) => {
                let juntas = (sentido(lado).0, sentido(alto).1);
                ROSA.into_iter().find(|k| sentido(*k) == juntas)
            }
            _ => lado.or(alto),
        }
    }

    /// Suelta todo: sin el foco no llega el aviso de que se ha soltado una tecla.
    fn soltar_todo(&mut self) {
        self.apretadas.clear();
        self.acciones.clear();
    }

    /// Olvida todo lo que se haya pulsado hasta ahora.
    fn vaciar(&mut self) {
        self.soltar_todo();
        self.pulsaciones.clear();
    }

    /// Mientras dura una acción solo se recuerdan las últimas pulsaciones, para que
    /// no se acumulen al aporrear las teclas. Los ataques que esperan se olvidan en cuanto
    /// se suelta su tecla, también los de `por_hacer`.
    fn olvidar_antiguas(&mut self, por_hacer: &mut VecDeque<Key>) {
        let sigue = |t: &Key| !matches!(t, Key::Z | Key::X) || self.acciones.contains(t);
        self.pulsaciones.retain(sigue);
        por_hacer.retain(sigue);
        let sobran = self.pulsaciones.len().saturating_sub(2);
        self.pulsaciones.drain(..sobran);
    }

    /// El último ataque cuya tecla sigue apretada.
    fn ataque(&self) -> Option<Key> {
        let ataques = [Key::Z, Key::X];
        (self.acciones.iter().rfind(|t| ataques.contains(t))).copied()
    }

    /// Si hay algo que atender en cuanto se pueda.
    fn pendiente(&self) -> bool {
        !self.pulsaciones.is_empty() || !self.apretadas.is_empty() || self.ataque().is_some()
    }

    /// Devuelve los movimientos pendientes hasta `ahora`, y el ataque que toque repetir.
    /// Solo se llama cuando no hay otra acción en marcha.
    fn movimientos(&mut self, ahora: Instant) -> Vec<Key> {
        let mut teclas = std::mem::take(&mut self.pulsaciones);
        if let Some(tecla) = self.rumbo() {
            // Tras una pausa larga del sistema no se recupera el tiempo perdido.
            if ahora.saturating_duration_since(self.siguiente) > ESPERA {
                self.siguiente = ahora;
            }
            while self.siguiente <= ahora {
                teclas.push(tecla);
                // En diagonal cada paso es más largo: se tarda más, a la misma velocidad.
                let recto = largo(tecla) == 1.0;
                self.siguiente += match recto {
                    true => self.intervalo,
                    false => self.intervalo.mul_f32(largo(tecla)),
                };
            }
        }
        if let Some(ataque) = self.ataque()
            && !teclas.contains(&ataque)
        {
            teclas.push(ataque);
        }
        teclas
    }
}

/// Hace llegar los eventos de la ventana al teclado compartido.
struct Receptor(Rc<RefCell<Teclado>>);

impl InputCallback for Receptor {
    fn add_char(&mut self, _caracter: u32) {}

    fn set_key_state(&mut self, tecla: Key, apretada: bool) {
        self.0.borrow_mut().cambiar(tecla, apretada, Instant::now());
    }
}

/// Un panel de la lista que se juega, con sus parámetros.
#[derive(Clone)]
struct Mapa {
    config: Config,
    tablero: Tablero,
}

impl Mapa {
    /// Lee el mapa que ocupa ese puesto en la lista, y comprueba que se pueda jugar.
    fn leer(fichero: &str, args: &[String], numero: usize) -> Result<Self, String> {
        let config = leer_config(fichero, args, numero, cargar_plantilla)?;
        let (columnas, filas) = (config.columnas, config.filas);
        let pos = centro(columnas, filas);
        let nombre = config.plantillas.get(numero);
        let tablero = match nombre {
            None => Tablero::aleatorio(columnas, filas, config.bloqueados, pos),
            Some(nombre) => {
                let texto = cargar_plantilla(nombre)?;
                let tablero = Tablero::con_plantilla(&texto, columnas, filas, pos)
                    .map_err(|e| format!("{nombre}, {e}"))?;
                let aislados = tablero.aislados(pos);
                if aislados > 0 {
                    eprintln!("aviso: {nombre} deja {aislados} huecos libres sin acceso");
                }
                if numero + 1 < config.plantillas.len() && config.cofres + config.rivales() == 0 {
                    eprintln!(
                        "aviso: {nombre} no tiene cofres ni enemigos, y no se pasará al siguiente"
                    );
                }
                tablero
            }
        };
        let comprobar = || {
            config.tamano_px()?;
            (config.personaje).hoja(Path::new(""), config.colores.cuadro)?;
            config.textura_muros.imagen(Path::new(""))?;
            config.textura_suelo.imagen(Path::new(""))?;
            Ok(())
        };
        comprobar().map_err(|e: String| match nombre {
            Some(nombre) => format!("{nombre}: {e}"),
            None => e,
        })?;
        Ok(Self { config, tablero })
    }
}

/// Abre la ventana del juego y no vuelve hasta que se cierra.
pub fn jugar() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fichero = leer_fichero(Path::new(""))?;
    // Se leen todos ahora: si alguno está mal, mejor saberlo antes de empezar.
    let mut mapas = vec![Mapa::leer(&fichero, &args, 0)?];
    for numero in 1..mapas[0].config.plantillas.len() {
        mapas.push(Mapa::leer(&fichero, &args, numero)?);
    }

    // El juego no escribe texto, así que prescinde del método de entrada (ibus),
    // que puede entregar las pulsaciones con retraso.
    // SAFETY: todavía no hay más hilos que puedan leer el entorno.
    unsafe { std::env::set_var("XMODIFIERS", "@im=none") };

    // La vista del primero vale para todos.
    match mapas[0].config.vista {
        Aspecto::Plano => jugar_2d(&mapas),
        Aspecto::Relieve => Ok(juego3d::jugar(mapas)?),
    }
}

/// Juega los mapas uno tras otro, y vuelve a empezar tras el último si se quiere continuar.
fn jugar_2d(mapas: &[Mapa]) -> Result<(), Box<dyn std::error::Error>> {
    let abrir = |ancho, alto| {
        let mut ventana = Window::new("Cuadrado", ancho, alto, WindowOptions::default())?;
        ventana.set_target_fps(60);
        Ok::<_, minifb::Error>(ventana)
    };
    let (_, mut ancho, mut alto) = mapas[0].config.tamano_px()?;
    let mut ventana = abrir(ancho, alto)?;
    let mut numero = 0;
    while jugar_mapa_2d(&mut ventana, &mapas[numero], numero, mapas.len())? {
        numero = (numero + 1) % mapas.len();
        // Esta ventana no puede cambiar de tamaño: si hace falta otro, se abre una nueva.
        let (_, w, h) = mapas[numero].config.tamano_px()?;
        if (w, h) != (ancho, alto) {
            ventana = abrir(w, h)?;
            (ancho, alto) = (w, h);
        }
    }
    Ok(())
}

/// Juega un mapa. Devuelve si hay que pasar al siguiente; si no, se cierra el juego.
fn jugar_mapa_2d(
    ventana: &mut Window,
    Mapa { config, tablero }: &Mapa,
    numero: usize,
    total: usize,
) -> Result<bool, Box<dyn std::error::Error>> {
    let (hueco, ancho, alto) = config.tamano_px()?;
    // Los muros y la luz van por huecos, y los personajes, por cuadros.
    let mut fino = tablero.dividido(config.divisiones);
    let inicio = fino.cuadro_central(centro(config.columnas, config.filas));
    let mut pos = inicio;
    let mut mirada = Key::Down;
    let hoja = (config.personaje).hoja(Path::new(""), config.colores.cuadro)?;
    let colores = &config.colores;

    let teclado = Rc::new(RefCell::new(Teclado::new(
        config.velocidad,
        config.divisiones,
    )));
    ventana.set_input_callback(Box::new(Receptor(Rc::clone(&teclado))));

    let mut buffer = vec![0; ancho * alto];

    let hoja_enemigos = Combate::hoja()?;
    let hoja_hechiceros = Combate::hoja_hechiceros()?;
    let muro = config.textura_muros.imagen_2d(hueco)?;
    let suelo = config.textura_suelo.imagen_2d(hueco)?;
    let mut combate = Combate::new(config, &mut fino, pos);
    let mut niebla = Niebla::new(config.vision, tablero);
    let mut antorchas = Antorchas::new(config.antorchas, tablero);
    let mut titulo = String::new();
    let mut dibujada = None;
    let mut combinacion = Combinacion::default();
    let mut accion: Option<Accion> = None;
    let mut por_hacer: VecDeque<Key> = VecDeque::new();
    let mut antes = Instant::now();
    while ventana.is_open() && !ventana.is_key_down(Key::Escape) {
        let ahora = Instant::now();
        let segundos = ahora.duration_since(antes).as_secs_f32().min(0.1);
        antes = ahora;
        if let Some(a) = &mut accion {
            let fin = a.pasar(segundos);
            combate.golpear(a, pos, mirada, &fino);
            if fin {
                accion = None;
            }
        }
        let seguia = !combate.terminada();
        combate.avanzar(segundos, pos, false, &fino);
        if combate.terminada() {
            if seguia {
                teclado.borrow_mut().vaciar();
                por_hacer.clear();
                accion = None;
            }
            let ganada = total > 1 && combate.resultado() == Some(combate::Final::Victoria);
            if ganada && numero + 1 < total {
                return Ok(true);
            }
            let pulsadas = teclado.borrow_mut().movimientos(ahora);
            if pulsadas.contains(&Key::Key2) {
                break;
            }
            if pulsadas.contains(&Key::Key1) {
                if ganada {
                    return Ok(true);
                }
                (pos, mirada) = (inicio, Key::Down);
                fino = tablero.dividido(config.divisiones);
                combate = Combate::new(config, &mut fino, pos);
                niebla = Niebla::new(config.vision, tablero);
                antorchas = Antorchas::new(config.antorchas, tablero);
                combinacion = Combinacion::default();
            }
        }
        if !ventana.is_active() {
            teclado.borrow_mut().soltar_todo();
        }
        if accion.is_some() || combate.terminada() {
            teclado.borrow_mut().olvidar_antiguas(&mut por_hacer);
        } else {
            por_hacer.extend(teclado.borrow_mut().movimientos(ahora));
        }
        while accion.is_none()
            && let Some(tecla) = por_hacer.pop_front()
        {
            match tecla {
                Key::Space => {
                    let sobre_muros = config.saltar_muros;
                    let ocupado = |hasta| combate.estorba(pos, hasta, &fino);
                    pos = saltar(pos, mirada, &fino, sobre_muros, ocupado);
                }
                // Sin energía no hay onda: ni siquiera se empieza a cargar.
                Key::X if !combate.gastar_onda() => {}
                Key::Z | Key::X => {
                    let tipo = match tecla {
                        Key::X => Tipo::Poder,
                        _ => combinacion.golpe(ahora),
                    };
                    combate.nuevo_ataque();
                    accion = Some(atacar(tipo, pos, mirada, &fino));
                }
                Key::Key1 | Key::Key2 => {}
                _ => {
                    let ocupado = |hasta| combate.estorba(pos, hasta, &fino);
                    (mirada, pos) = dar_paso(pos, tecla, &fino, ocupado);
                }
            }
        }
        let lado = postura(mirada);
        let dibujo = match &accion {
            Some(accion) => accion.fotograma(lado),
            None => fotograma(lado, Ritmo::Quieto, 0.0),
        };
        let dibujo = combate.caida(lado).unwrap_or(dibujo);
        let aqui = esquina(pos, hueco, &fino);
        let onda = accion.and_then(|a| a.onda(mirada)).map(|onda| {
            let lejos = hacia([0.0; 2], mirada, onda.distancia * hueco as f32);
            let sitio = (aqui.0 + lejos[0] as isize, aqui.1 + lejos[1] as isize);
            (sitio, onda.fotograma, onda.octavos)
        });
        let en_hueco = fino.hueco(pos);
        let otra_encendida = antorchas.pasar(en_hueco, tablero, &mut niebla);
        if niebla.mirar(en_hueco, tablero) || otra_encendida {
            dibujada = None;
        }
        // Los muertos van primero, para que no tapen a nadie.
        let mut enemigos: Vec<_> = (combate.enemigos.iter())
            .filter(|e| niebla.a_la_vista(fino.hueco(e.pos)))
            .map(|e| {
                let sitio = esquina(e.pos, hueco, &fino);
                let fotograma = e.fotograma(e.mirada, 0.0);
                (
                    e.parte_de_vida(),
                    sitio,
                    fotograma,
                    e.visible(),
                    e.hechicero,
                )
            })
            .collect();
        enemigos.sort_by_key(|(vida, ..)| *vida > 0.0);
        let bolas: Vec<_> = (combate.bolas(&fino).iter())
            .filter(|b| niebla.a_la_vista(redondear(b.sitio)))
            .map(|b| bola_en_pixeles(b, hueco))
            .collect();
        let imagen = (
            (pos, dibujo, onda),
            (combate.vida, combate.visible(), combate.resultado()),
            (combate.abiertos(), combate.objetos.len()),
            // La energía cambia sin parar: solo cuenta si se nota en la barra.
            (
                (combate.energia / ENERGIA * hueco as f32) as usize,
                combate.puede_onda(),
            ),
            (enemigos, bolas),
        );
        // Solo se repinta si algo cambia: en paneles grandes es lo más lento.
        if dibujada.as_ref() != Some(&imagen) {
            // El personaje se dibuja después, sobre el suelo.
            let cuadrado = hoja.is_none().then_some(aqui);
            let (muro, suelo) = (muro.as_ref(), suelo.as_ref());
            let n = config.divisiones;
            dibujar(
                &mut buffer,
                hueco,
                tablero,
                n,
                cuadrado,
                colores,
                muro,
                suelo,
            );
            iluminar(&mut buffer, hueco, &niebla);
            for antorcha in &antorchas.lista {
                // De la pared solo se ve la cara que da a lo descubierto.
                let luz = niebla.luz_final(antorcha.frente);
                if luz > 0.0 {
                    pintar_antorcha(&mut buffer, ancho, hueco, antorcha, luz);
                }
            }
            for objeto in &combate.objetos {
                let luz = niebla.luz_final(objeto.hueco);
                if luz > 0.0 {
                    objetos::pintar_2d(&mut buffer, ancho, hueco, objeto, luz);
                }
            }
            for cofre in &combate.cofres {
                let luz = niebla.luz_final(cofre.hueco);
                if luz > 0.0 {
                    cofres::pintar_2d(&mut buffer, ancho, hueco, cofre, luz);
                }
            }
            let (enemigos, bolas) = &imagen.4;
            for (vida, sitio, fotograma, visible, hechicero) in enemigos {
                if *visible {
                    let hoja = match hechicero {
                        true => &hoja_hechiceros,
                        false => &hoja_enemigos,
                    };
                    pintar_2d(&mut buffer, ancho, hueco, *sitio, hoja, *fotograma, 0);
                }
                if *vida > 0.0 {
                    pintar_vida(&mut buffer, hueco, ancho, *sitio, *vida);
                }
            }
            if let Some(hoja) = &hoja {
                if combate.visible() {
                    pintar_2d(&mut buffer, ancho, hueco, aqui, hoja, dibujo, 0);
                }
                if let Some((sitio, fotograma, octavos)) = onda {
                    pintar_2d(&mut buffer, ancho, hueco, sitio, hoja, fotograma, octavos);
                }
            }
            for bola in bolas {
                pintar_bola(&mut buffer, ancho, *bola);
            }
            if let Some(resultado) = combate.resultado() {
                letras::fin_de_partida(&mut buffer, ancho, resultado);
            } else {
                if config.rivales() > 0 {
                    let parte = combate.vida as f32 / VIDA_JUGADOR as f32;
                    pintar_vida(&mut buffer, hueco, ancho, aqui, parte);
                }
                if config.coste_onda > 0 {
                    let debajo = (aqui.0, aqui.1 + alto_barra(hueco) as isize);
                    let barra = (
                        combate.energia / ENERGIA,
                        color_energia(combate.puede_onda()),
                    );
                    pintar_barra(&mut buffer, hueco, ancho, debajo, barra);
                }
            }
            dibujada = Some(imagen);
        }
        let nuevo = match combate.resultado() {
            Some(resultado) => format!(
                "Cuadrado - {}: 1 continuar, 2 cerrar programa",
                resultado.titulo()
            ),
            None => {
                let mut texto = String::from("Cuadrado");
                if total > 1 {
                    texto += &format!(" - Mapa {} de {total}", numero + 1);
                }
                if config.rivales() > 0 {
                    let (vida, vivos) = (combate.vida, combate.vivos());
                    texto += &format!(" - Vida {vida} de {VIDA_JUGADOR} - Enemigos: {vivos}");
                }
                if !combate.cofres.is_empty() {
                    let (abiertos, total) = (combate.abiertos(), combate.cofres.len());
                    texto += &format!(" - Tesoros: {abiertos} de {total}");
                }
                texto
            }
        };
        if titulo != nuevo {
            ventana.set_title(&nuevo);
            titulo = nuevo;
        }
        ventana.update_with_buffer(&buffer, ancho, alto)?;
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(args: &[&str]) -> Result<Config, String> {
        config_con("", args)
    }

    fn config_con(fichero: &str, args: &[&str]) -> Result<Config, String> {
        con_laberinto(fichero, "", args)
    }

    fn con_laberinto(fichero: &str, plantilla: &str, args: &[&str]) -> Result<Config, String> {
        let args: Vec<_> = args.iter().map(|a| a.to_string()).collect();
        leer_config(fichero, &args, 0, |_| Ok(plantilla.to_string()))
    }

    #[test]
    fn mueve_un_hueco_en_cada_direccion() {
        let t = Tablero::aleatorio(3, 3, 0, (1, 1));
        assert_eq!(mover((1, 1), Key::Left, &t), (0, 1));
        assert_eq!(mover((1, 1), Key::Right, &t), (2, 1));
        assert_eq!(mover((1, 1), Key::Up, &t), (1, 0));
        assert_eq!(mover((1, 1), Key::Down, &t), (1, 2));
    }

    #[test]
    fn no_se_sale_de_un_panel_rectangular() {
        let t = Tablero::aleatorio(5, 2, 0, (2, 1));
        assert_eq!(mover((0, 0), Key::Left, &t), (0, 0));
        assert_eq!(mover((0, 0), Key::Up, &t), (0, 0));
        assert_eq!(mover((3, 1), Key::Right, &t), (4, 1));
        assert_eq!(mover((4, 1), Key::Right, &t), (4, 1));
        assert_eq!(mover((4, 1), Key::Down, &t), (4, 1));
    }

    #[test]
    fn no_entra_en_huecos_bloqueados() {
        // Todo bloqueado menos el centro: no puede moverse.
        let t = Tablero::aleatorio(3, 3, 8, (1, 1));
        for tecla in [Key::Left, Key::Right, Key::Up, Key::Down] {
            assert_eq!(mover((1, 1), tecla, &t), (1, 1));
        }
    }

    #[test]
    fn el_salto_avanza_dos_huecos() {
        let mut t = Tablero::aleatorio(6, 1, 0, (0, 0));
        let salto = |t: &Tablero, col, dir, muros| saltar((col, 0), dir, t, muros, |_| false).0;
        assert_eq!(salto(&t, 1, Key::Right, true), 3);
        assert_eq!(salto(&t, 3, Key::Left, true), 1);
        assert_eq!(salto(&t, 4, Key::Right, true), 5); // junto al borde, uno
        assert_eq!(salto(&t, 5, Key::Right, true), 5); // en el borde, en el sitio
        assert_eq!(salto(&t, 1, Key::Down, true), 1);
        // Un enemigo se puede saltar, pero no se cae encima.
        let con_enemigo = |col| saltar((col, 0), Key::Right, &t, false, |h| h == (3, 0)).0;
        assert_eq!([con_enemigo(2), con_enemigo(1)], [4, 2]);
        t.bloqueados[2] = true;
        assert_eq!(salto(&t, 1, Key::Right, true), 3); // por encima del muro
        assert_eq!(salto(&t, 1, Key::Right, false), 1);
        assert_eq!(salto(&t, 0, Key::Right, true), 1); // no cae sobre un muro
        t.bloqueados[3] = true;
        assert_eq!(salto(&t, 1, Key::Right, true), 1); // dos muros seguidos no
    }

    #[test]
    fn los_ataques_tienen_alcance_limitado_y_los_muros_los_paran() {
        let mut t = Tablero::aleatorio(9, 1, 0, (0, 0));
        let llega = |t: &Tablero, tipo, col, dir| atacar(tipo, (col, 0), dir, t).alcance;
        for golpe in [Tipo::Punos, Tipo::Patada] {
            assert_eq!(llega(&t, golpe, 0, Key::Right), 1.0);
            assert_eq!(llega(&t, golpe, 0, Key::Left), 0.0); // borde del panel
        }
        assert_eq!(llega(&t, Tipo::Poder, 0, Key::Right), 6.0);
        assert_eq!(llega(&t, Tipo::Poder, 7, Key::Right), 1.0);
        t.bloqueados[3] = true;
        assert_eq!(llega(&t, Tipo::Poder, 0, Key::Right), 2.0);
        assert_eq!(llega(&t, Tipo::Poder, 4, Key::Left), 0.0);
        assert_eq!(llega(&t, Tipo::Punos, 2, Key::Right), 0.0);
        assert_eq!(llega(&t, Tipo::Punos, 1, Key::Right), 1.0);
    }

    #[test]
    fn en_diagonal_no_se_cuela_por_las_esquinas_y_resbala() {
        let mut t = Tablero::aleatorio(3, 3, 0, (0, 0));
        for (tecla, destino) in [
            (Key::Home, (0, 0)),
            (Key::PageUp, (2, 0)),
            (Key::End, (0, 2)),
            (Key::PageDown, (2, 2)),
        ] {
            assert_eq!(mover((1, 1), tecla, &t), destino);
            assert_eq!(rumbo((1, 1), destino), tecla);
        }
        assert_eq!(mover((0, 0), Key::Home, &t), (0, 0));
        t.bloqueados[2] = true; // (2, 0)
        assert_eq!(
            dar_paso((1, 1), Key::PageUp, &t, |_| false),
            (Key::Right, (2, 1))
        );
        assert_eq!(mover((1, 0), Key::PageDown, &t), (1, 1), "corta la esquina");
        assert_eq!(mover((1, 1), Key::PageUp, &t), (2, 1));
    }

    #[test]
    fn dividido_en_cuadros_todo_mide_lo_mismo() {
        let mut grande = Tablero::aleatorio(8, 1, 0, (0, 0));
        grande.bloqueados[7] = true;
        for n in 1..=MAX_DIVISIONES {
            let t = grande.dividido(n);
            assert_eq!((t.columnas, t.filas), (8 * n, n));
            let pos = t.cuadro_central((0, 0));
            assert_eq!(t.hueco(pos), (0, 0));
            let lejos = |hasta| t.distancia(pos, hasta);
            let salto = saltar(pos, Key::Right, &t, false, |_| false);
            assert!((lejos(salto) - 2.0).abs() < 0.01, "{n}");
            let alcance = |tipo| atacar(tipo, pos, Key::Right, &t).alcance;
            assert!((alcance(Tipo::Punos) - 1.0).abs() < 0.01, "{n}");
            assert!((alcance(Tipo::Poder) - 6.0).abs() < 0.01, "{n}");
        }
        let [x, y] = grande.dividido(5).lugar((12, 2));
        assert!((x - 2.0).abs() < 1e-5 && y.abs() < 1e-5);
    }

    #[test]
    fn dos_flechas_dan_la_diagonal_a_la_misma_velocidad() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut t = Teclado::new(10.0, 5);
        t.cambiar(Key::Right, true, t0);
        assert_eq!(t.movimientos(t0), [Key::Right]);
        t.cambiar(Key::Up, true, t0);
        assert_eq!(t.movimientos(t0), [Key::PageUp]);
        let pasos = t.movimientos(ms(20)).len()
            + (1..=100)
                .map(|i| t.movimientos(ms(20 + i * 10)).len())
                .sum::<usize>();
        // 50 cuadros por segundo en recto, y 35 en diagonal.
        assert!((35..=37).contains(&pasos), "{pasos}");
        // Al soltar una hay un momento para soltar la otra sin cambiar de rumbo.
        t.cambiar(Key::Up, false, ms(1025));
        assert_eq!(t.movimientos(ms(1060)), []);
        assert_eq!(t.movimientos(ms(1080))[0], Key::Right);
    }

    #[test]
    fn mantener_el_espacio_salta_una_vez() {
        let t0 = Instant::now();
        let mut t = Teclado::new(10.0, 1);
        for apretada in [true, true, true, false, true] {
            t.cambiar(Key::Space, apretada, t0);
        }
        assert_eq!(t.movimientos(t0), [Key::Space, Key::Space]);
        assert_eq!(t.movimientos(t0 + Duration::from_secs(1)), []);
    }

    #[test]
    fn bloquea_la_cantidad_pedida_y_respeta_el_inicio() {
        for _ in 0..100 {
            let t = Tablero::aleatorio(6, 4, 7, (3, 2));
            assert_eq!(t.bloqueados.iter().filter(|b| **b).count(), 7);
            assert!(!t.bloqueado((3, 2)));
        }
        let distintos: std::collections::HashSet<_> = (0..20)
            .map(|_| Tablero::aleatorio(6, 4, 7, (3, 2)).bloqueados)
            .collect();
        assert!(distintos.len() > 1);
    }

    #[test]
    fn se_llega_a_todos_los_huecos_libres() {
        for (columnas, filas) in [(1, 1), (2, 1), (7, 1), (3, 3), (6, 4), (5, 8)] {
            let inicio = centro(columnas, filas);
            for cantidad in 0..columnas * filas {
                for _ in 0..10 {
                    let t = Tablero::aleatorio(columnas, filas, cantidad, inicio);
                    let bloqueados = t.bloqueados.iter().filter(|b| **b).count();
                    assert_eq!(bloqueados, cantidad);

                    // Recorre el panel con los mismos movimientos que el jugador.
                    let mut vistos = std::collections::HashSet::from([inicio]);
                    let mut pendientes = vec![inicio];
                    while let Some(pos) = pendientes.pop() {
                        for tecla in [Key::Left, Key::Right, Key::Up, Key::Down] {
                            let destino = mover(pos, tecla, &t);
                            if vistos.insert(destino) {
                                pendientes.push(destino);
                            }
                        }
                    }
                    assert_eq!(
                        vistos.len(),
                        columnas * filas - cantidad,
                        "{columnas}x{filas}"
                    );
                }
            }
        }
    }

    #[test]
    fn genera_rapido_el_panel_mas_grande() {
        for cantidad in [600, 1250, 2000, 2499] {
            let t0 = std::time::Instant::now();
            let t = Tablero::aleatorio(50, 50, cantidad, (25, 25));
            println!("{cantidad} bloqueados: {:?}", t0.elapsed());
            assert_eq!(t.alcanzables((25, 25)), 2500 - cantidad);
        }
    }

    #[test]
    fn lee_los_bloqueados() {
        let n = |args: &[&str]| config(args).map(|c| c.bloqueados);
        assert_eq!(
            n(&[
                "--bloqueados",
                "20",
                "--horizontales",
                "6",
                "--verticales",
                "4"
            ]),
            Ok(20)
        );
        assert_eq!(n(&["--bloqueados=8", "--color", "azul"]), Ok(8));
    }

    #[test]
    fn lee_los_parametros() {
        let c = |columnas, filas, cm_por_hueco, px_por_cm| {
            Ok(Config {
                columnas,
                filas,
                cm_por_hueco,
                px_por_cm,
                ..Config::default()
            })
        };
        assert_eq!(config(&[]), c(3, 3, 3.0, PX_POR_CM));
        assert_eq!(config(&["--horizontales", "7"]), c(7, 3, 3.0, PX_POR_CM));
        assert_eq!(config(&["--verticales", "7"]), c(3, 7, 3.0, PX_POR_CM));
        assert_eq!(
            config(&["--horizontales", "5", "--verticales", "2"]),
            c(5, 2, 3.0, PX_POR_CM)
        );
        assert_eq!(
            config(&[
                "--tamano-hueco=1.5",
                "--horizontales",
                "5",
                "--verticales",
                "2"
            ]),
            c(5, 2, 1.5, PX_POR_CM)
        );
        assert_eq!(
            config(&[
                "--horizontales",
                "5",
                "--verticales",
                "2",
                "--tamano-hueco",
                "1.5",
                "--px-por-cm",
                "40"
            ]),
            c(5, 2, 1.5, 40.0)
        );
    }

    #[test]
    fn lee_el_color() {
        let color = |args: &[&str]| config(args).map(|c| c.colores.cuadro);
        assert_eq!(color(&["--color", "azul"]), Ok(0x1E88E5));
        assert_eq!(color(&["--color=Rojo"]), Ok(0xE53935));
        assert_eq!(
            color(&[
                "--horizontales",
                "5",
                "--verticales",
                "2",
                "--color",
                "#00ff7F"
            ]),
            Ok(0x00FF7F)
        );
        assert_eq!(
            color(&[
                "--color",
                "00FF7F",
                "--horizontales",
                "5",
                "--verticales",
                "2"
            ]),
            Ok(0x00FF7F)
        );
        assert_eq!(
            config(&[
                "--color",
                "azul",
                "--horizontales",
                "5",
                "--verticales",
                "2"
            ])
            .unwrap()
            .columnas,
            5
        );
        for malo in ["", "fucsia", "12345", "+12345", "ñññ"] {
            assert!(color(&["--color", malo]).is_err(), "{malo}");
        }
        assert!(color(&["--color"]).is_err());
    }

    #[test]
    fn lee_el_color_de_los_bloqueados() {
        let c = config(&["--color-bloqueados", "verde", "--color=azul"]).unwrap();
        assert_eq!(
            (c.colores.cuadro, c.colores.bloqueados),
            (0x1E88E5, 0x43A047)
        );
        let c = config(&["--color-bloqueados=808080"]).unwrap();
        assert_eq!((c.colores.cuadro, c.colores.bloqueados), (CUADRO, 0x808080));
        assert!(config(&["--color-bloqueados", "fucsia"]).is_err());
        assert!(config(&["--color-bloqueados"]).is_err());
    }

    #[test]
    fn lee_el_color_de_fondo() {
        let c = config(&[
            "--color-fondo",
            "blanco",
            "--horizontales",
            "5",
            "--verticales",
            "2",
        ])
        .unwrap();
        assert_eq!((c.columnas, c.colores.fondo), (5, 0xFFFFFF));
        assert_eq!(
            (c.colores.cuadro, c.colores.bloqueados),
            (CUADRO, BLOQUEADO)
        );
        let c = config(&["--color-fondo=102030"]).unwrap();
        assert_eq!(c.colores.fondo, 0x102030);
        assert!(config(&["--color-fondo", "fucsia"]).is_err());
        assert!(config(&["--color-fondo"]).is_err());
    }

    #[test]
    fn lee_el_color_de_las_lineas() {
        let c = config(&[
            "--color-lineas",
            "negro",
            "--horizontales",
            "5",
            "--verticales",
            "2",
        ])
        .unwrap();
        assert_eq!((c.columnas, c.colores.lineas), (5, 0x000000));
        assert_eq!((c.colores.cuadro, c.colores.fondo), (CUADRO, FONDO));
        let c = config(&["--color-lineas=102030"]).unwrap();
        assert_eq!(c.colores.lineas, 0x102030);
        assert!(config(&["--color-lineas", "fucsia"]).is_err());
        assert!(config(&["--color-lineas"]).is_err());
    }

    #[test]
    fn dibuja_cada_zona_con_su_color() {
        let colores = Colores {
            cuadro: 1,
            bloqueados: 2,
            fondo: 3,
            lineas: 4,
        };
        let mut tablero = Tablero::aleatorio(3, 1, 0, (0, 0));
        tablero.bloqueados[1] = true;
        let mut buffer = vec![0; 12 * 4];
        dibujar(
            &mut buffer,
            4,
            &tablero,
            1,
            Some((0, 0)),
            &colores,
            None,
            None,
        );
        let interior = [4, 1, 1, 1, 4, 2, 2, 2, 4, 3, 3, 4];
        assert_eq!(buffer[..12], [4; 12]);
        assert_eq!(buffer[12..24], interior);
        assert_eq!(buffer[24..36], interior);
        assert_eq!(buffer[36..], [4; 12]);
    }

    #[test]
    fn lee_el_fichero_y_mandan_los_argumentos() {
        let fichero = "# comentario\r\n\n horizontales=6\nverticales = 4\r\n\
                       bloqueados = 5\ncolor = #00FF7F\ncolor-fondo = blanco\n";
        let c = config_con(fichero, &[]).unwrap();
        assert_eq!((c.columnas, c.filas, c.bloqueados), (6, 4, 5));
        assert_eq!((c.colores.cuadro, c.colores.fondo), (0x00FF7F, 0xFFFFFF));
        assert_eq!(c.cm_por_hueco, CM_POR_HUECO); // no está en el fichero

        let c = config_con(fichero, &["--color", "azul", "--verticales", "2"]).unwrap();
        assert_eq!((c.columnas, c.filas, c.bloqueados), (6, 2, 5));
        assert_eq!((c.colores.cuadro, c.colores.fondo), (0x1E88E5, 0xFFFFFF));
    }

    #[test]
    fn indica_la_linea_con_error_del_fichero() {
        for linea in [
            "horizontales",
            "horizontales = 0",
            "colorin = azul",
            "color =",
        ] {
            let error = config_con(&format!("# uno\n{linea}\n"), &[]).unwrap_err();
            assert!(error.starts_with("cuadrado.conf, línea 2: "), "{error}");
        }
    }

    #[test]
    fn una_pulsacion_corta_mueve_un_hueco() {
        let t0 = Instant::now();
        let mut t = Teclado::new(10.0, 1);
        // Pulsada y soltada entre dos fotogramas: no se pierde.
        t.cambiar(Key::Left, true, t0);
        t.cambiar(Key::Left, false, t0);
        t.cambiar(Key::Up, true, t0);
        assert_eq!(t.movimientos(t0), [Key::Left, Key::Up]);
        assert_eq!(t.movimientos(t0 + Duration::from_millis(199)), []);
        t.cambiar(Key::Up, false, t0);
        assert_eq!(t.movimientos(t0 + Duration::from_secs(1)), []);
    }

    #[test]
    fn mantener_la_flecha_mueve_a_la_velocidad_pedida() {
        for (velocidad, esperados) in [(5.0, 6), (10.0, 11), (50.0, 51)] {
            let t0 = Instant::now();
            let mut t = Teclado::new(velocidad, 1);
            t.cambiar(Key::Right, true, t0);
            t.cambiar(Key::A, true, t0); // otras teclas no molestan
            let mut total = 0;
            // La espera y 1 s de movimiento continuo, a 60 fotogramas por segundo.
            for ms in (0..1195).step_by(16) {
                t.cambiar(Key::Right, true, t0); // repetición del sistema
                total += t.movimientos(t0 + Duration::from_millis(ms)).len();
            }
            assert_eq!(total, esperados, "velocidad {velocidad}");
        }
    }

    #[test]
    fn manda_la_ultima_flecha_y_se_para_al_perder_el_foco() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut t = Teclado::new(10.0, 1);
        t.cambiar(Key::Down, true, t0);
        t.cambiar(Key::Up, true, t0);
        t.movimientos(t0);
        assert_eq!(t.movimientos(ms(200)), [Key::Up]);
        t.cambiar(Key::Up, false, ms(210));
        assert_eq!(t.movimientos(ms(300)), [Key::Down]);
        t.soltar_todo();
        assert_eq!(t.movimientos(ms(400)), []);
    }

    #[test]
    fn lee_una_plantilla() {
        let texto = "# comentario 1,1\n1,1 3-5,1\r\n\n  2,2-3\n";
        let t = Tablero::con_plantilla(texto, 5, 3, (2, 1)).unwrap();
        let dibujo: String = t
            .bloqueados
            .iter()
            .map(|b| if *b { '#' } else { '.' })
            .collect();
        assert_eq!(dibujo, "#.###.#....#...");
    }

    #[test]
    fn rechaza_plantillas_no_validas() {
        for mala in [
            "0,1", "6,1", "1,4", "4-6,1", "3-2,1", "1", "a,1", "1,1,1", "3,2", "1-5,1-3",
        ] {
            let error = Tablero::con_plantilla(&format!("1,1\n{mala}"), 5, 3, (2, 1))
                .err()
                .unwrap_or_else(|| panic!("{mala} debería fallar"));
            assert!(error.starts_with("línea 2: "), "{error}");
        }
    }

    #[test]
    fn elige_entre_plantilla_y_azar() {
        let plantilla = |args: &[&str]| {
            let fichero = "plantilla = a.txt\nbloqueados = 9\n"; // 9 no cabe en 3x3
            config_con(fichero, args).map(|c| c.plantillas)
        };
        assert_eq!(plantilla(&[]), Ok(vec!["a.txt".into()]));
        assert_eq!(
            plantilla(&["--plantilla", "b.txt"]),
            Ok(vec!["b.txt".into()])
        );
        assert_eq!(plantilla(&["--bloqueados", "2"]), Ok(vec![]));
        assert_eq!(
            plantilla(&["--plantilla", "ninguna", "--bloqueados=2"]),
            Ok(vec![])
        );
        assert!(plantilla(&["--plantilla", "ninguna"]).is_err());
        for mala in ["", ",", "a.txt,", "a.txt,,b.txt", "a.txt, ninguna"] {
            assert!(plantilla(&["--plantilla", mala]).is_err(), "{mala}");
        }
    }

    #[test]
    fn cada_mapa_de_la_lista_lleva_sus_parametros() {
        let fichero = "horizontales = 9\nvelocidad = 5\nplantilla = a.txt , mi mapa.txt,c.txt\n";
        let cargar = |f: &str| {
            Ok(match f {
                "a.txt" => "horizontales = 7\nvelocidad = 20\n1,1\n",
                "mi mapa.txt" => "verticales = 5\n2,1\n",
                "c.txt" => "nada = 1\n",
                _ => return Err(format!("no existe {f}")),
            }
            .to_string())
        };
        let leer = |args: &[&str], mapa| {
            let args: Vec<_> = args.iter().map(|a| a.to_string()).collect();
            leer_config(fichero, &args, mapa, cargar)
        };
        let ver = |args: &[&str], mapa| {
            let c = leer(args, mapa).unwrap();
            assert_eq!(c.plantillas.len(), 3);
            (c.columnas, c.filas, c.velocidad)
        };
        assert_eq!(ver(&[], 0), (7, 3, 20.0));
        // Lo que fija un mapa no pasa al siguiente.
        assert_eq!(ver(&[], 1), (9, 5, 5.0));
        assert_eq!(ver(&["--velocidad", "30"], 0), (7, 3, 30.0));
        assert_eq!(ver(&["--velocidad", "30"], 1), (9, 5, 30.0));
        let error = leer(&[], 2).unwrap_err();
        assert!(error.starts_with("c.txt, línea 1: "), "{error}");
    }

    #[test]
    fn la_plantilla_manda_sobre_el_fichero_y_los_argumentos_sobre_ella() {
        let fichero = "horizontales = 9\nvelocidad = 5\ncolor = azul\nplantilla = a.txt\n";
        let plantilla = "horizontales = 7\nvelocidad = 20\n1,1 2,2\n";
        let ver = |args: &[&str]| {
            let c = con_laberinto(fichero, plantilla, args).unwrap();
            (c.columnas, c.velocidad, c.colores.cuadro)
        };
        assert_eq!(ver(&[]), (7, 20.0, 0x1E88E5));
        assert_eq!(ver(&["--velocidad", "30"]), (7, 30.0, 0x1E88E5));
        // Sin plantilla, sus parámetros tampoco cuentan.
        assert_eq!(ver(&["--bloqueados", "2"]), (9, 5.0, 0x1E88E5));
        for mala in [
            "bloqueados = 3",
            "plantilla = b.txt",
            "velocidad = 0",
            "nada = 1",
        ] {
            let error = con_laberinto(fichero, &format!("1,1\n{mala}"), &[]).unwrap_err();
            assert!(error.starts_with("a.txt, línea 2: "), "{error}");
        }
    }

    #[test]
    fn conserva_lo_que_no_escribe_por_su_cuenta() {
        let texto = "# Mi nivel\nhorizontales = 7\nverticales=5\nenemigos = 12\n\
                     #cofres = 3\n# El cuadrado empieza en 9,9, que no\n1,1 2,1\n  vista = 2d\n";
        let mut config = Config::default();
        config.aplicar_plantilla(texto).unwrap();
        let tablero = Tablero::con_plantilla(texto, 7, 5, (3, 2)).unwrap();
        let otras = config.otras_lineas(texto);
        assert_eq!(
            otras,
            ["# Mi nivel", "enemigos = 12", "#cofres = 3", "vista = 2d"]
        );
        let escrito = config.escribir_plantilla(&tablero, &otras);
        let mut leida = Config::default();
        leida.aplicar_plantilla(&escrito).unwrap();
        assert_eq!((leida.enemigos, leida.vista), (12, Aspecto::Plano));
        // Por muchas veces que se guarde, no se repite nada.
        assert_eq!(leida.otras_lineas(&escrito), otras);
    }

    #[test]
    fn escribe_plantillas_que_se_leen_igual() {
        let config = Config {
            columnas: 7,
            filas: 4,
            cm_por_hueco: 1.25,
            velocidad: 33.5,
            altura_muros: 1.25,
            inclinacion: 70.5,
            colores: Colores {
                cuadro: 0x000001,
                bloqueados: 0x00FF00,
                fondo: 0xFFFFFF,
                lineas: 0x0A0B0C,
            },
            ..Config::default()
        };
        for cantidad in [0, 1, 10, 27] {
            let tablero = Tablero::aleatorio(7, 4, cantidad, centro(7, 4));
            let texto = config.escribir_plantilla(&tablero, &[]);
            let mut leida = Config::default();
            leida.aplicar_plantilla(&texto).unwrap();
            assert_eq!(leida, config);
            let leido = Tablero::con_plantilla(&texto, 7, 4, centro(7, 4)).unwrap();
            assert_eq!(leido.bloqueados, tablero.bloqueados);
        }
    }

    #[test]
    fn elige_la_vista() {
        let vista = |args: &[&str]| config_con("vista = 2D\n", args).unwrap().vista;
        assert_eq!(config(&[]).unwrap().vista, Aspecto::Relieve);
        assert_eq!(vista(&[]), Aspecto::Plano);
        assert_eq!(vista(&["--vista", "3d"]), Aspecto::Relieve);
    }

    #[test]
    fn rechaza_parametros_no_validos() {
        for args in [
            &["5"][..],
            &["5", "2"],
            &["--horizontales"],
            &["--horizontales", "0"],
            &["--horizontales", "51"],
            &["--verticales", "-1"],
            &["--verticales", "a"],
            &["--tamano-hueco", "0"],
            &["--tamano-hueco", "21"],
            &["--tamano-hueco", "NaN"],
            &["--px-por-cm", "0"],
            &["--velocidad", "0"],
            &["--vista", "4d"],
            &["--divisiones", "0"],
            &["--divisiones", "11"],
            &["--saltar-muros", "quizas"],
            &["--minimapa", "quizas"],
            &["--enemigos", "101"],
            &["--hechiceros", "101"],
            &["--cofres", "101"],
            &["--vida-cofre", "101"],
            &["--objetos", "101"],
            &["--vida-objeto", "101"],
            &["--atacantes", "101"],
            &["--coste-onda", "101"],
            &["--recarga-energia", "101"],
            &["--vision", "51"],
            &["--antorchas", "51"],
            &["--textura-muros", "madera"],
            &["--textura-suelo", "madera"],
            &["--enemigos", "-1"],
            &["--personaje", "dragon"],
            &["--altura-muros", "0"],
            &["--inclinacion", "91"],
            &["--velocidad", "61"],
            &["--bloqueados"],
            &["--bloqueados", "-1"],
            &["--bloqueados", "9"],
            &["--bloqueado", "2"],
        ] {
            assert!(config(args).is_err(), "{args:?}");
        }
    }
}
