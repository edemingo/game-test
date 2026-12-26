//! Escena 3D del panel: cámara, geometría y dibujo. La usan el juego y el editor.
//!
//! Un hueco mide 1 x 1. La columna crece hacia +x, la fila hacia +z y la altura
//! hacia +y; el suelo está en y = 0.

use crate::accion::Onda;
use crate::antorchas::Antorcha;
use crate::cofres::Cofre;
use crate::combate::{Bola, Combate};
use crate::muros::{LINEAS, REPETICION, Textura};
use crate::niebla::Niebla;
use crate::objetos::{self, Objeto};
use crate::personaje::{POR_LADO, Personaje};
use crate::{BOLA, Config, Tablero, centro, sentido};
use eframe::egui::{self, Pos2, Rect};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext};
use image::RgbaImage;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type V3 = [f32; 3];

/// Altura del cubo que se dirige y margen que deja con los bordes de su hueco.
const ALTURA_CUBO: f32 = 0.8;
const MARGEN_CUBO: f32 = 0.1;
/// Lado, en huecos, con el que se dibuja un fotograma del personaje, y parte de él
/// que queda por debajo de los pies.
const LADO_PERSONAJE: f32 = 1.3;
const BAJO_LOS_PIES: f32 = 6.0 / 64.0;
/// Altura a la que va la onda del poder.
const ALTURA_ONDA: f32 = 0.45;
/// Grosor de la base del panel.
const GROSOR_BASE: f32 = 0.3;
/// Inverso de la tangente de medio ángulo de visión (45 grados en vertical).
const FOCAL: f32 = 2.414_213_6;
const DISTANCIA_MINIMA: f32 = 4.0;

fn suma(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn por(a: V3, n: f32) -> V3 {
    a.map(|c| c * n)
}

fn escalar(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Cámara que gira alrededor de un punto del suelo.
#[derive(Clone, Debug)]
pub struct Camara {
    /// Punto del suelo (x, z) al que mira.
    pub objetivo: [f32; 2],
    /// Giro alrededor del eje vertical, en radianes.
    pub giro: f32,
    /// Ángulo sobre el suelo, en radianes: PI/2 es vista desde arriba.
    pub inclinacion: f32,
    pub distancia: f32,
}

impl Camara {
    pub fn new(config: &Config) -> Self {
        Self {
            objetivo: [config.columnas as f32 / 2.0, config.filas as f32 / 2.0],
            giro: 0.0,
            inclinacion: (config.inclinacion as f32).to_radians(),
            distancia: 1.0,
        }
    }

    /// Ejes de la cámara: derecha, arriba y adelante.
    fn ejes(&self) -> [V3; 3] {
        let (sg, cg) = self.giro.sin_cos();
        let (si, ci) = self.inclinacion.sin_cos();
        [
            [cg, 0.0, -sg],
            [-si * sg, ci, -si * cg],
            [-ci * sg, -si, -ci * cg],
        ]
    }

    fn ojo(&self) -> V3 {
        let [_, _, adelante] = self.ejes();
        let objetivo = [self.objetivo[0], 0.0, self.objetivo[1]];
        suma(objetivo, por(adelante, -self.distancia))
    }

    /// Matriz de proyección por columnas, como la espera OpenGL.
    fn matriz(&self, aspecto: f32) -> [f32; 16] {
        let [derecha, arriba, adelante] = self.ejes();
        let ojo = self.ojo();
        let (cerca, lejos) = (0.1, self.distancia * 3.0 + 100.0);
        let a = (lejos + cerca) / (lejos - cerca);
        let b = -2.0 * lejos * cerca / (lejos - cerca);
        let mut m = [0.0; 16];
        for i in 0..3 {
            m[i * 4] = derecha[i] * FOCAL / aspecto;
            m[i * 4 + 1] = arriba[i] * FOCAL;
            m[i * 4 + 2] = adelante[i] * a;
            m[i * 4 + 3] = adelante[i];
        }
        m[12] = -escalar(derecha, ojo) * FOCAL / aspecto;
        m[13] = -escalar(arriba, ojo) * FOCAL;
        m[14] = -escalar(adelante, ojo) * a + b;
        m[15] = -escalar(adelante, ojo);
        m
    }

    /// Punto que se ve justo encima de una figura con los pies en `pies`.
    pub fn sobre_figura(&self, pies: V3) -> V3 {
        let [_, arriba, _] = self.ejes();
        suma(pies, por(arriba, LADO_PERSONAJE))
    }

    /// Punto de la ventana donde se ve un punto de la escena.
    pub fn proyectar(&self, zona: Rect, punto: V3) -> Pos2 {
        let m = self.matriz(zona.aspect_ratio());
        let eje =
            |f: usize| m[f] * punto[0] + m[4 + f] * punto[1] + m[8 + f] * punto[2] + m[12 + f];
        let (x, y, w) = (eje(0), eje(1), eje(3));
        zona.center() + egui::vec2(x / w * zona.width() / 2.0, -y / w * zona.height() / 2.0)
    }

    /// Dirección en la que se mira por un punto de la ventana.
    fn rayo(&self, zona: Rect, punto: Pos2) -> V3 {
        let [derecha, arriba, adelante] = self.ejes();
        let d = punto - zona.center();
        let escala = 2.0 / zona.height() / FOCAL;
        suma(
            adelante,
            suma(por(derecha, d.x * escala), por(arriba, -d.y * escala)),
        )
    }

    /// Punto (x, z) que se ve en un plano horizontal a cierta altura.
    pub fn punto_en_plano(&self, zona: Rect, punto: Pos2, altura: f32) -> Option<[f32; 2]> {
        let (ojo, rayo) = (self.ojo(), self.rayo(zona, punto));
        let t = (altura - ojo[1]) / rayo[1];
        (rayo[1] < -1e-4 && t > 0.0).then(|| [ojo[0] + rayo[0] * t, ojo[2] + rayo[2] * t])
    }

    /// Hueco que se ve en un punto de la ventana, contando con que los muros tapan
    /// lo que hay detrás, y altura a la que se toca.
    pub fn senalar(
        &self,
        zona: Rect,
        punto: Pos2,
        config: &Config,
        tablero: &Tablero,
    ) -> Option<((usize, usize), f32)> {
        let (ojo, rayo) = (self.ojo(), self.rayo(zona, punto));
        let inicio = centro(tablero.columnas, tablero.filas);
        let mut cerca: Option<(f32, (usize, usize))> = None;
        for i in 0..tablero.bloqueados.len() {
            let hueco = (i % tablero.columnas, i / tablero.columnas);
            let altura = if hueco == inicio {
                ALTURA_CUBO
            } else if tablero.bloqueados[i] {
                config.altura_muros as f32
            } else {
                continue;
            };
            let (x, z) = (hueco.0 as f32, hueco.1 as f32);
            if let Some(t) = cortar_caja(ojo, rayo, [x, 0.0, z], [x + 1.0, altura, z + 1.0])
                && cerca.is_none_or(|(otro, _)| t < otro)
            {
                cerca = Some((t, hueco));
            }
        }
        if let Some((t, hueco)) = cerca {
            return Some((hueco, ojo[1] + rayo[1] * t));
        }
        let punto = self.punto_en_plano(zona, punto, 0.0)?;
        Some((hueco_de(punto, tablero.columnas, tablero.filas)?, 0.0))
    }

    /// Distancia desde la que se ve el panel entero.
    pub fn distancia_total(&self, zona: Rect, config: &Config) -> f32 {
        let (x, z) = (config.columnas as f32, config.filas as f32);
        let mut camara = Self {
            objetivo: [x / 2.0, z / 2.0],
            ..self.clone()
        };
        let marco = zona.scale_from_center(0.96);
        let (mut min, mut max) = (DISTANCIA_MINIMA, 500.0);
        for _ in 0..24 {
            camara.distancia = (min + max) / 2.0;
            let [_, _, adelante] = camara.ejes();
            let cabe = [0.0, x].into_iter().all(|px| {
                [0.0, z].into_iter().all(|pz| {
                    [-GROSOR_BASE, config.altura_muros as f32]
                        .into_iter()
                        .all(|py| {
                            let p = [px, py, pz];
                            let delante = escalar(suma(p, por(camara.ojo(), -1.0)), adelante) > 0.1;
                            delante && marco.contains(camara.proyectar(zona, p))
                        })
                })
            });
            if cabe {
                max = camara.distancia;
            } else {
                min = camara.distancia;
            }
        }
        max
    }

    /// Gira con un arrastre del ratón.
    pub fn girar(&mut self, arrastre: egui::Vec2, inclinaciones: RangeInclusive<f64>) {
        let (min, max) = (*inclinaciones.start() as f32, *inclinaciones.end() as f32);
        self.giro -= arrastre.x * 0.008;
        self.inclinacion =
            (self.inclinacion + arrastre.y * 0.006).clamp(min.to_radians(), max.to_radians());
    }

    /// Acerca o aleja con la rueda.
    pub fn acercar(&mut self, rueda: f32, total: f32) {
        let distancia = self.distancia * (-rueda * 0.003).exp();
        self.distancia = distancia.clamp(DISTANCIA_MINIMA, (total * 1.3).max(DISTANCIA_MINIMA));
    }

    /// Cuartos de vuelta, de 0 a 3, que lleva girada la cámara.
    pub fn cuadrante(&self) -> usize {
        (self.giro / std::f32::consts::FRAC_PI_2)
            .round()
            .rem_euclid(4.0) as usize
            % 4
    }
}

/// Hueco al que pertenece un punto (x, z) del panel.
pub fn hueco_de([x, z]: [f32; 2], columnas: usize, filas: usize) -> Option<(usize, usize)> {
    let dentro = x >= 0.0 && z >= 0.0 && x < columnas as f32 && z < filas as f32;
    dentro.then_some((x as usize, z as usize))
}

/// Distancia, en múltiplos de `rayo`, a la que se entra en una caja.
fn cortar_caja(ojo: V3, rayo: V3, min: V3, max: V3) -> Option<f32> {
    let (mut entra, mut sale) = (0.0f32, f32::INFINITY);
    for i in 0..3 {
        if rayo[i].abs() < 1e-9 {
            if ojo[i] < min[i] || ojo[i] > max[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((min[i] - ojo[i]) / rayo[i], (max[i] - ojo[i]) / rayo[i]);
        entra = entra.max(a.min(b));
        sale = sale.min(a.max(b));
    }
    (entra <= sale).then_some(entra)
}

// --- Geometría ---

/// Números por vértice: posición, normal, color y coordenadas dentro de la cara.
const POR_VERTICE: usize = 11;

#[derive(Default)]
struct Malla(Vec<f32>);

impl Malla {
    /// Añade una cara rectangular. Con `lineas`, se le dibuja el borde.
    fn cara(&mut self, esquina: V3, u: V3, v: V3, normal: V3, rgb: u32, lineas: bool) {
        let [_, r, g, b] = rgb.to_be_bytes().map(|c| c as f32 / 255.0);
        for (a, c) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ] {
            let p = suma(esquina, suma(por(u, a), por(v, c)));
            let uv = if lineas { [a, c] } else { [0.5, 0.5] };
            self.0.extend(p);
            self.0.extend(normal);
            self.0.extend([r, g, b]);
            self.0.extend(uv);
        }
    }

    /// Añade un círculo en horizontal.
    fn disco(&mut self, centro: V3, radio: f32, rgb: u32) {
        let [_, r, g, b] = rgb.to_be_bytes().map(|c| c as f32 / 255.0);
        const PARTES: usize = 20;
        let borde = |i: usize| {
            let (s, c) = (i as f32 / PARTES as f32 * std::f32::consts::TAU).sin_cos();
            suma(centro, [c * radio, 0.0, s * radio])
        };
        for i in 0..PARTES {
            for p in [centro, borde(i), borde(i + 1)] {
                self.0.extend(p);
                self.0.extend([0.0, 1.0, 0.0, r, g, b, 0.5, 0.5]);
            }
        }
    }

    /// Añade un bloque que da luz: todas sus caras tienen el mismo brillo.
    fn llama(&mut self, centro: V3, medio: V3, rgb: u32) {
        let desde = self.0.len();
        let (min, max) = (suma(centro, por(medio, -1.0)), suma(centro, medio));
        self.caja(min, max, rgb, false, [true; 4]);
        for vertice in self.0[desde..].chunks_exact_mut(POR_VERTICE) {
            vertice[3..6].copy_from_slice(&[0.0, 1.0, 0.0]);
        }
    }

    /// Añade la tapa y los lados que se pidan (izquierda, derecha, fondo, frente).
    fn caja(&mut self, min: V3, max: V3, rgb: u32, lineas: bool, lados: [bool; 4]) {
        let [dx, dy, dz] = suma(max, por(min, -1.0));
        let (x, y, z) = ([dx, 0.0, 0.0], [0.0, dy, 0.0], [0.0, 0.0, dz]);
        let [izquierda, derecha, fondo, frente] = lados;
        self.cara(suma(min, y), x, z, [0.0, 1.0, 0.0], rgb, lineas);
        if izquierda {
            self.cara(min, z, y, [-1.0, 0.0, 0.0], rgb, lineas);
        }
        if derecha {
            self.cara(suma(min, x), z, y, [1.0, 0.0, 0.0], rgb, lineas);
        }
        if fondo {
            self.cara(min, x, y, [0.0, 0.0, -1.0], rgb, lineas);
        }
        if frente {
            self.cara(suma(min, z), x, y, [0.0, 0.0, 1.0], rgb, lineas);
        }
    }
}

/// Suelo y base, y después los muros. Devuelve también en qué vértice empiezan estos.
fn malla_panel(config: &Config, tablero: &Tablero) -> (Malla, usize) {
    let mut malla = Malla::default();
    let (columnas, filas) = (tablero.columnas, tablero.filas);
    let colores = &config.colores;
    let altura = config.altura_muros as f32;
    // La textura pone el color, y sus piedras siguen de un muro a otro sin líneas.
    let (color, lineas) = match config.textura_muros {
        Textura::Ninguna => (colores.bloqueados, true),
        _ => (0xFFFFFF, false),
    };
    let suelo = match config.textura_suelo {
        Textura::Ninguna => colores.fondo,
        _ => 0xFFFFFF,
    };
    let mut muros = Malla::default();
    // La tapa de la base queda justo bajo el suelo, que se dibuja hueco a hueco.
    malla.caja(
        [0.0, -GROSOR_BASE, 0.0],
        [columnas as f32, -0.01, filas as f32],
        suelo,
        false,
        [true; 4],
    );
    for fila in 0..filas {
        for col in 0..columnas {
            let (x, z) = (col as f32, fila as f32);
            if !tablero.bloqueado((col, fila)) {
                let (u, v) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
                malla.cara([x, 0.0, z], u, v, [0.0, 1.0, 0.0], suelo, true);
                continue;
            }
            // Entre dos muros juntos no hace falta dibujar los lados.
            let lados = [
                col == 0 || !tablero.bloqueado((col - 1, fila)),
                col + 1 == columnas || !tablero.bloqueado((col + 1, fila)),
                fila == 0 || !tablero.bloqueado((col, fila - 1)),
                fila + 1 == filas || !tablero.bloqueado((col, fila + 1)),
            ];
            let max = [x + 1.0, altura, z + 1.0];
            muros.caja([x, 0.0, z], max, color, lineas, lados);
        }
    }
    let desde = malla.0.len() / POR_VERTICE;
    malla.0.extend(muros.0);
    (malla, desde)
}

fn mezclar(a: u32, b: u32) -> u32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    u32::from_be_bytes(std::array::from_fn(|i| {
        ((a[i] as u16 + b[i] as u16) / 2) as u8
    }))
}

/// Las antorchas que quedarían delante del personaje se alejan de la cámara: como mucho,
/// hasta la pared del fondo, en huecos, y sin bajar de esta parte de su altura.
const ALEJAR: f32 = 0.79;
const ALTURA_MINIMA: f32 = 0.03;

/// Las antorchas de las paredes descubiertas, con su llama si están encendidas.
fn malla_antorchas(
    altura: f32,
    antorchas: &[Antorcha],
    niebla: &Niebla,
    reloj: f32,
    ojo: V3,
) -> Malla {
    let mut malla = Malla::default();
    for (i, antorcha) in antorchas.iter().enumerate() {
        let luz = niebla.luz(antorcha.frente);
        if luz < 0.02 {
            continue;
        }
        let desde = malla.0.len();
        let (muro, frente) = (antorcha.muro, antorcha.frente);
        // Hacia fuera de la pared, y pegada a ella.
        let hacia = [
            frente.0 as f32 - muro.0 as f32,
            frente.1 as f32 - muro.1 as f32,
        ];
        let sitio = |sale: f32, y: f32| -> V3 {
            [
                muro.0 as f32 + 0.5 + hacia[0] * (0.5 + sale),
                y,
                muro.1 as f32 + 0.5 + hacia[1] * (0.5 + sale),
            ]
        };
        let oscuro =
            |color: u32| u32::from_be_bytes(color.to_be_bytes().map(|c| (c as f32 * luz) as u8));
        let mut bloque = |centro: V3, medio: V3, color: u32| {
            let (min, max) = (suma(centro, por(medio, -1.0)), suma(centro, medio));
            malla.caja(min, max, color, false, [true; 4]);
        };
        // En un muro bajo, todo se encoge para no asomar por encima.
        let e = (altura / 1.6).min(1.0);
        let pie = altura * 0.5;
        bloque(
            sitio(0.05, pie),
            por([0.05, 0.05, 0.05], e),
            oscuro(0x37474F),
        );
        bloque(
            sitio(0.12, pie + 0.12 * e),
            por([0.04, 0.17, 0.04], e),
            oscuro(0x795548),
        );
        bloque(
            sitio(0.12, pie + 0.3 * e),
            por([0.075, 0.04, 0.075], e),
            oscuro(0x455A64),
        );
        if antorcha.encendida {
            // Cada llama va a su aire.
            let tiempo = reloj * 9.0 + i as f32 * 2.4;
            let alto = 0.15 + 0.035 * tiempo.sin() + 0.02 * (tiempo * 1.7).sin();
            let base = pie + 0.34 * e;
            let ladeo = 0.02 * (tiempo * 0.8).sin();
            for (ancho, parte, color) in [
                (0.085, 1.0, 0xFF6D00),
                (0.06, 1.35, 0xFFB300),
                (0.035, 1.6, 0xFFF59D),
            ] {
                let mut centro = sitio(0.12, base + alto * parte * e);
                centro[0] += ladeo * parte;
                malla.llama(centro, por([ancho, alto * parte, ancho], e), color);
            }
        }
        // Si la pared está entre la cámara y el pasillo, la antorcha taparía a quien
        // pase. Se aleja por la línea de visión: se ve igual, pero detrás de él.
        let vista = [muro.0 as f32 + 0.5 - ojo[0], muro.1 as f32 + 0.5 - ojo[2]];
        let de_espaldas = vista[0] * hacia[0] + vista[1] * hacia[1];
        if de_espaldas > 0.3 * vista[0].hypot(vista[1]) {
            for vertice in malla.0[desde..].chunks_exact_mut(POR_VERTICE) {
                let rayo = suma([vertice[0], vertice[1], vertice[2]], por(ojo, -1.0));
                // Partes del rayo que faltan hasta la pared del fondo y hasta el suelo.
                let fondo = ALEJAR / rayo[0].hypot(rayo[2]).max(0.01);
                let suelo = (1.0 - ALTURA_MINIMA) * vertice[1] / (-rayo[1]).max(0.01);
                let punto = suma(ojo, por(rayo, 1.0 + fondo.min(suelo)));
                vertice[..3].copy_from_slice(&punto);
            }
        }
    }
    malla
}

/// Los cofres descubiertos: cerrados, o abiertos con el tesoro a la vista.
fn malla_cofres(cofres: &[Cofre], niebla: &Niebla) -> Malla {
    const MADERA: u32 = 0x8D5524;
    const TAPA: u32 = 0xA0662D;
    const ORO: u32 = 0xFFC107;
    let mut malla = Malla::default();
    for cofre in cofres {
        let luz = niebla.luz(cofre.hueco);
        if luz < 0.02 {
            continue;
        }
        let oscuro =
            |color: u32| u32::from_be_bytes(color.to_be_bytes().map(|c| (c as f32 * luz) as u8));
        let ([x, z], (dx, dz)) = (cofre.sitio(), sentido(cofre.hacia));
        let (dx, dz) = (dx as f32, dz as f32);
        // `lado` va a lo ancho, y `frente`, hacia donde se abre.
        let mundo = |lado: f32, y: f32, frente: f32| -> V3 {
            [
                x + 0.5 + dx * frente + dz * lado,
                y,
                z + 0.5 + dz * frente + dx * lado,
            ]
        };
        let mut bloque = |lado: [f32; 2], y: [f32; 2], frente: [f32; 2], color: u32| {
            let (a, b) = (
                mundo(lado[0], y[0], frente[0]),
                mundo(lado[1], y[1], frente[1]),
            );
            let min = std::array::from_fn(|i| a[i].min(b[i]));
            let max = std::array::from_fn(|i| a[i].max(b[i]));
            malla.caja(min, max, oscuro(color), false, [true; 4]);
        };
        // Los herrajes sobresalen un poco de la madera.
        let herrajes = [[-0.29, -0.23], [0.23, 0.29]];
        bloque([-0.28, 0.28], [0.0, 0.22], [-0.16, 0.16], MADERA);
        for lado in herrajes {
            bloque(lado, [0.0, 0.225], [-0.17, 0.17], ORO);
        }
        if cofre.abierto {
            // La tapa, levantada por detrás, y el oro asomando.
            bloque([-0.28, 0.28], [0.22, 0.46], [-0.18, -0.12], TAPA);
            for lado in herrajes {
                bloque(lado, [0.22, 0.47], [-0.185, -0.11], ORO);
            }
            bloque([-0.21, 0.21], [0.2, 0.27], [-0.11, 0.12], 0xFFE082);
            bloque([-0.1, 0.12], [0.26, 0.32], [-0.08, 0.06], 0xFFF3C0);
        } else {
            bloque([-0.28, 0.28], [0.22, 0.34], [-0.16, 0.16], TAPA);
            for lado in herrajes {
                bloque(lado, [0.22, 0.35], [-0.17, 0.17], ORO);
            }
            bloque([-0.05, 0.05], [0.15, 0.27], [0.15, 0.19], ORO);
        }
    }
    malla
}

/// Las bolas de los hechiceros, que dan luz y tiemblan un poco.
fn malla_bolas(bolas: &[Bola], reloj: f32) -> Malla {
    let mut malla = Malla::default();
    for bola in bolas {
        let (x, z) = (bola.sitio[0] + 0.5, bola.sitio[1] + 0.5);
        let r = 0.13 * bola.tamano * (1.0 + 0.12 * (reloj * 25.0).sin());
        malla.disco([x, 0.02, z], r * 1.2, 0x38104F);
        // Tres bloques cruzados parecen casi redondos.
        for (medio, color) in [
            ([r, r * 0.6, r * 0.6], BOLA[0]),
            ([r * 0.6, r, r * 0.6], BOLA[1]),
            ([r * 0.6, r * 0.6, r], BOLA[0]),
            ([r * 0.75, r * 0.75, r * 0.75], BOLA[1]),
            ([r * 0.4, r * 1.08, r * 0.4], BOLA[2]),
            ([r * 0.4, r * 0.4, r * 1.08], BOLA[2]),
        ] {
            malla.llama([x, ALTURA_ONDA, z], medio, color);
        }
    }
    malla
}

/// La comida y los cálices que se han descubierto.
fn malla_objetos(objetos: &[Objeto], niebla: &Niebla) -> Malla {
    let mut malla = Malla::default();
    for objeto in objetos {
        let luz = niebla.luz(objeto.hueco);
        if luz < 0.02 {
            continue;
        }
        let oscuro =
            |color: u32| u32::from_be_bytes(color.to_be_bytes().map(|c| (c as f32 * luz) as u8));
        let (x, z) = (objeto.hueco.0 as f32 + 0.5, objeto.hueco.1 as f32 + 0.5);
        // Centro y medio lado a lo ancho y a lo largo, y de qué altura a qué altura.
        let mut bloque = |[cx, cz]: [f32; 2], [mx, mz]: [f32; 2], [a, b]: [f32; 2], color| {
            let (min, max) = ([x + cx - mx, a, z + cz - mz], [x + cx + mx, b, z + cz + mz]);
            malla.caja(min, max, oscuro(color), false, [true; 4]);
        };
        let medio = [0.0, 0.0];
        match objeto.tipo {
            objetos::Tipo::Comida => {
                // Una hogaza con sus cortes, en un plato.
                bloque(medio, [0.24, 0.17], [0.0, 0.03], 0xCFD8DC);
                bloque(medio, [0.18, 0.1], [0.03, 0.14], 0xB87430);
                bloque(medio, [0.15, 0.08], [0.14, 0.18], 0xD59A4E);
                for lado in [-0.09, 0.0, 0.09] {
                    bloque([lado, 0.0], [0.015, 0.085], [0.17, 0.19], 0xF3D39B);
                }
            }
            objetos::Tipo::Caliz => {
                const ORO: u32 = 0xFFC107;
                bloque(medio, [0.11, 0.11], [0.0, 0.03], ORO);
                bloque(medio, [0.03, 0.03], [0.03, 0.16], ORO);
                bloque(medio, [0.08, 0.08], [0.16, 0.2], ORO);
                bloque(medio, [0.12, 0.12], [0.2, 0.36], ORO);
                bloque(medio, [0.09, 0.09], [0.35, 0.365], 0xB71C3C);
            }
        }
    }
    malla
}

/// El cubo, o la sombra del personaje, en una posición (columna, fila) con decimales
/// mientras se desliza, y el hueco señalado, si lo hay.
fn malla_movil(
    config: &Config,
    tablero: &Tablero,
    [x, y, z]: V3,
    con_personaje: bool,
    efecto: Option<Efecto>,
    enemigos: &[Figura],
    senalado: Option<(usize, usize)>,
) -> Malla {
    let mut malla = Malla::default();
    let sombra = mezclar(config.colores.fondo, 0);
    for Figura { sitio, .. } in enemigos {
        malla.disco([sitio[0] + 0.5, 0.012, sitio[1] + 0.5], 0.3, sombra);
    }
    if con_personaje {
        malla.disco([x + 0.5, 0.015, z + 0.5], 0.3, sombra);
    } else {
        let (cerca, lejos) = (MARGEN_CUBO, 1.0 - MARGEN_CUBO);
        malla.caja(
            [x + cerca, y, z + cerca],
            [x + lejos, y + ALTURA_CUBO, z + lejos],
            config.colores.cuadro,
            false,
            [true; 4],
        );
        // El cubo no tiene dibujos: lanza otro más pequeño.
        if let Some(Efecto { sitio, onda }) = efecto {
            let (x, z, r) = (sitio[0] + 0.5, sitio[1] + 0.5, 0.16 * onda.escala);
            malla.caja(
                [x - r, ALTURA_ONDA - r, z - r],
                [x + r, ALTURA_ONDA + r, z + r],
                config.colores.cuadro,
                false,
                [true; 4],
            );
        }
    }
    if let Some(hueco) = senalado {
        let (altura, color) = if tablero.bloqueado(hueco) {
            (config.altura_muros as f32, config.colores.bloqueados)
        } else {
            (0.0, config.colores.fondo)
        };
        malla.cara(
            [hueco.0 as f32, altura + 0.01, hueco.1 as f32],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            mezclar(color, 0xFFFFFF),
            false,
        );
    }
    malla
}

/// Un fotograma de la hoja colocado en la escena.
struct Cartel {
    /// Punto de apoyo y la altura del dibujo, de 0 a 1, a la que está.
    base: V3,
    apoyo: f32,
    lado: f32,
    fotograma: (usize, usize),
    /// Octavos de vuelta, en contra del reloj.
    octavos: i8,
}

impl Cartel {
    /// Rectángulo siempre de cara a la cámara. Cada vértice lleva su posición, el
    /// punto que ocuparía si estuviera de pie y su lugar en la hoja.
    fn malla(&self, camara: &Camara) -> Vec<f32> {
        let [derecha, arriba, _] = camara.ejes();
        let (fila, col) = self.fotograma;
        let (seno, coseno) = (self.octavos as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let mut malla = Vec::new();
        for (u, v) in [
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
        ] {
            let (x, y) = ((u - 0.5) * self.lado, (v - self.apoyo) * self.lado);
            let lateral = por(derecha, x * coseno - y * seno);
            let altura = x * seno + y * coseno;
            malla.extend(suma(self.base, suma(lateral, por(arriba, altura))));
            malla.extend(suma(self.base, suma(lateral, [0.0, altura, 0.0])));
            malla.push((col as f32 + u) / POR_LADO as f32);
            malla.push((fila as f32 + 1.0 - v) / POR_LADO as f32);
        }
        malla
    }
}

/// Un fotograma con los pies en un punto.
fn malla_figura(camara: &Camara, [x, y, z]: V3, fotograma: (usize, usize)) -> Vec<f32> {
    let cartel = Cartel {
        base: [x + 0.5, y, z + 0.5],
        apoyo: BAJO_LOS_PIES,
        lado: LADO_PERSONAJE,
        fotograma,
        octavos: 0,
    };
    cartel.malla(camara)
}

/// El personaje y, si la hay, la onda que lanza.
fn malla_personaje(camara: &Camara, sitio: V3, vista: &Vista) -> Vec<f32> {
    let mut malla = Vec::new();
    if vista.visible {
        malla = malla_figura(camara, sitio, vista.fotograma);
    }
    if let Some(Efecto { sitio, onda }) = vista.efecto {
        let cartel = Cartel {
            base: [sitio[0] + 0.5, ALTURA_ONDA, sitio[1] + 0.5],
            apoyo: 0.5,
            lado: LADO_PERSONAJE * onda.escala,
            fotograma: onda.fotograma,
            octavos: onda.octavos,
        };
        malla.extend(cartel.malla(camara));
    }
    malla
}

// --- Dibujo ---

const VERTICES: &str = "
uniform mat4 matriz;
layout(location = 0) in vec3 posicion;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 color;
layout(location = 3) in vec2 cara;
out vec3 v_color;
out vec2 v_cara;
out vec3 v_posicion;
out vec3 v_normal;
void main() {
    // Las caras de arriba conservan su color exacto; los lados quedan en sombra.
    vec3 luz = vec3(-0.35, 0.85, 0.5);
    float claridad = 0.45 + 0.55 * max(dot(normal, luz), 0.0) / luz.y;
    v_color = color * claridad;
    v_cara = cara;
    v_posicion = posicion;
    v_normal = normal;
    gl_Position = matriz * vec4(posicion, 1.0);
}";

const FRAGMENTOS: &str = "
precision highp float;
uniform vec3 lineas;
uniform float fuerza_lineas;
// Cuadros en los que se divide cada hueco del suelo.
uniform float divisiones;
uniform sampler2D textura;
// Huecos que ocupa la textura; 0 si no hay.
uniform float repeticion;
// Para despejar la vista: 0, no; 1, solo lo opaco; 2, solo lo translúcido.
uniform int capa;
uniform vec3 ojo;
uniform vec3 objetivo;
// Luz y calor de cada hueco, si se usan, color de lo que no se ha descubierto y
// temblor de las llamas.
uniform bool con_niebla;
uniform sampler2D niebla;
uniform vec2 panel;
uniform vec3 oscuridad;
uniform float temblor;
in vec3 v_color;
in vec2 v_cara;
in vec3 v_posicion;
in vec3 v_normal;
out vec4 salida;

// Los muros que se interponen entre la cámara y el personaje dejan ver lo de detrás.
float opacidad() {
    vec3 rayo = objetivo - ojo;
    float parte = dot(v_posicion - ojo, rayo) / dot(rayo, rayo);
    float lejos = distance(v_posicion, ojo + rayo * parte);
    float delante = 1.0 - smoothstep(-0.3, 0.1, (parte - 1.0) * length(rayo));
    return 1.0 - 0.45 * delante * (1.0 - smoothstep(0.7, 1.5, lejos));
}

void main() {
    float luz = 1.0;
    float calor = 0.0;
    if (con_niebla) {
        // Un poco hacia dentro, para que el lado de un muro tenga la luz del muro.
        vec2 sitio = (v_posicion - v_normal * 0.3).xz;
        ivec2 hueco = ivec2(clamp(sitio, vec2(0.0), panel - 1.0));
        // Suavizada, pero sin que la de un hueco se cuele en otro más oscuro.
        luz = min(texture(niebla, sitio / panel).r, texelFetch(niebla, hueco, 0).r);
        // El lado de un muro recibe la luz de lo que tiene delante, no la de detrás.
        sitio = (v_posicion + v_normal * 0.5).xz;
        hueco = ivec2(clamp(sitio, vec2(0.0), panel - 1.0));
        calor = min(texture(niebla, sitio / panel).g, texelFetch(niebla, hueco, 0).g);
        // Un muro sin descubrir no tapa lo que hay detrás.
        if (luz < 0.02 && v_posicion.y > 0.001) discard;
    }
    float alfa = 1.0;
    if (capa != 0) {
        alfa = opacidad();
        if ((alfa > 0.99) != (capa == 1)) discard;
    }
    vec3 color = v_color;
    if (repeticion > 0.0) {
        vec3 p = v_posicion / repeticion;
        vec3 n = abs(v_normal);
        vec2 sitio = n.y > 0.5 ? p.xz : vec2(n.x > 0.5 ? p.z : p.x, -p.y);
        color *= texture(textura, sitio).rgb;
    }
    // Los costados de la base, que quedan por debajo, no se dividen.
    float n = v_posicion.y > -0.005 ? divisiones : 1.0;
    vec2 cara = fract(v_cara * n);
    vec2 borde = min(cara, 1.0 - cara);
    vec2 paso = fwidth(v_cara) * n + 1e-6;
    vec2 linea = 1.0 - smoothstep(vec2(0.015), vec2(0.015) + paso, borde);
    // De lejos los cuadros no se distinguen, y las líneas lo taparían todo.
    linea *= 1.0 - smoothstep(0.25, 0.6, max(paso.x, paso.y));
    color = mix(color, lineas, fuerza_lineas * max(linea.x, linea.y));
    color = color * (1.0 + calor * temblor * vec3(0.9, 0.42, 0.0))
        + calor * temblor * vec3(0.13, 0.06, 0.01);
    salida = vec4(mix(oscuridad, color, luz), alfa);
}";

const VERTICES_PERSONAJE: &str = "
uniform mat4 matriz;
layout(location = 0) in vec3 posicion;
layout(location = 1) in vec3 de_pie;
layout(location = 2) in vec2 hoja;
out vec2 v_hoja;
void main() {
    // Se ve de cara, pero la profundidad es la de alguien de pie: así lo tapan los
    // muros de delante y no se hunde en los de detrás.
    vec4 p = matriz * vec4(posicion, 1.0);
    vec4 q = matriz * vec4(de_pie, 1.0);
    v_hoja = hoja;
    gl_Position = vec4(p.xy, q.z / q.w * p.w, p.w);
}";

const FRAGMENTOS_PERSONAJE: &str = "
precision highp float;
uniform sampler2D imagen;
in vec2 v_hoja;
out vec4 salida;
void main() {
    vec4 color = texture(imagen, v_hoja);
    if (color.a < 0.5) discard;
    salida = vec4(color.rgb / color.a, 1.0);
}";

/// Una malla en la memoria de la tarjeta gráfica.
struct Buffer {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    por_vertice: usize,
    vertices: i32,
}

impl Buffer {
    /// `partes` son los números de cada atributo del vértice.
    fn new(gl: &glow::Context, partes: &[i32]) -> Result<Self, String> {
        let por_vertice = partes.iter().sum::<i32>() as usize;
        // SAFETY: llamadas de OpenGL con el contexto activo y objetos recién creados.
        unsafe {
            let (vao, vbo) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let mut desde = 0;
            for (i, &numeros) in partes.iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                let paso = (por_vertice * 4) as i32;
                gl.vertex_attrib_pointer_f32(i as u32, numeros, glow::FLOAT, false, paso, desde);
                desde += numeros * 4;
            }
            gl.bind_vertex_array(None);
            Ok(Self {
                vao,
                vbo,
                por_vertice,
                vertices: 0,
            })
        }
    }

    fn cargar(&mut self, gl: &glow::Context, malla: &[f32]) {
        let bytes: Vec<u8> = malla.iter().flat_map(|n| n.to_ne_bytes()).collect();
        // SAFETY: el contexto está activo y el buffer es de este contexto.
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::DYNAMIC_DRAW);
        }
        self.vertices = (malla.len() / self.por_vertice) as i32;
    }
}

fn compilar(gl: &glow::Context, vertices: &str, fragmentos: &str) -> Result<glow::Program, String> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("la tarjeta gráfica no admite OpenGL 3".into());
    }
    // Las posiciones fijas de los atributos necesitan al menos GLSL 3.30.
    let cabecera = if version.is_embedded() {
        "#version 300 es\n"
    } else {
        "#version 330 core\n"
    };
    // SAFETY: llamadas de OpenGL con el contexto activo; se comprueban los errores.
    unsafe {
        let programa = gl.create_program()?;
        for (tipo, codigo) in [
            (glow::VERTEX_SHADER, vertices),
            (glow::FRAGMENT_SHADER, fragmentos),
        ] {
            let shader = gl.create_shader(tipo)?;
            gl.shader_source(shader, &format!("{cabecera}{codigo}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(programa, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(programa);
        if !gl.get_program_link_status(programa) {
            return Err(gl.get_program_info_log(programa));
        }
        Ok(programa)
    }
}

struct Pintor {
    programa: glow::Program,
    panel: Buffer,
    /// Versión de la malla del panel que está cargada.
    version: u64,
    movil: Buffer,
    programa_personaje: glow::Program,
    /// La del personaje y la de los enemigos.
    hojas: [Hoja; 3],
    /// Textura del suelo y de los muros, y la versión que está cargada.
    cubiertas: [(glow::Texture, u64); 2],
    niebla: glow::Texture,
}

/// Hoja de fotogramas en la tarjeta gráfica y lo que se dibuja con ella.
struct Hoja {
    buffer: Buffer,
    textura: glow::Texture,
    /// Versión de la imagen que está cargada.
    version: u64,
}

/// Sube una imagen a la tarjeta gráfica. Si no se repite, es una hoja de fotogramas.
fn subir(gl: &glow::Context, textura: glow::Texture, imagen: &RgbaImage, repetir: bool) {
    // El color se multiplica por la opacidad para que no asome el fondo al reducir.
    let mut pixeles = imagen.as_raw().clone();
    for p in pixeles.chunks_exact_mut(4) {
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = (*c as u16 * a / 255) as u8;
        }
    }
    // Reducir más las hojas mezclaría unos fotogramas con otros.
    let (reducciones, ampliar, borde) = match repetir {
        true => (1000, glow::LINEAR, glow::REPEAT),
        false => (3, glow::NEAREST, glow::CLAMP_TO_EDGE),
    };
    let (ancho, alto) = (imagen.width() as i32, imagen.height() as i32);
    // SAFETY: el contexto está activo y `pixeles` mide ancho x alto x 4 bytes.
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(textura));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        for (opcion, valor) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAX_LEVEL, reducciones),
            (glow::TEXTURE_MAG_FILTER, ampliar),
            (glow::TEXTURE_WRAP_S, borde),
            (glow::TEXTURE_WRAP_T, borde),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, opcion, valor as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            ancho,
            alto,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&pixeles)),
        );
        gl.generate_mipmap(glow::TEXTURE_2D);
    }
}

impl Pintor {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let hoja = || -> Result<Hoja, String> {
            Ok(Hoja {
                buffer: Buffer::new(gl, &[3, 3, 2])?,
                // SAFETY: se crea una textura con el contexto activo.
                textura: unsafe { gl.create_texture()? },
                version: 0,
            })
        };
        Ok(Self {
            programa: compilar(gl, VERTICES, FRAGMENTOS)?,
            panel: Buffer::new(gl, &[3, 3, 3, 2])?,
            version: 0,
            movil: Buffer::new(gl, &[3, 3, 3, 2])?,
            programa_personaje: compilar(gl, VERTICES_PERSONAJE, FRAGMENTOS_PERSONAJE)?,
            hojas: [hoja()?, hoja()?, hoja()?],
            // SAFETY: se crean dos texturas con el contexto activo.
            cubiertas: unsafe { [(gl.create_texture()?, 0), (gl.create_texture()?, 0)] },
            // SAFETY: igual que las anteriores.
            niebla: unsafe { gl.create_texture()? },
        })
    }

    /// Prepara el programa para dibujar colores lisos y opacos.
    ///
    /// # Safety
    /// El contexto tiene que estar activo, con `self.programa` en uso.
    unsafe fn sin_muros(&self, gl: &glow::Context) {
        let sitio = |nombre| unsafe { gl.get_uniform_location(self.programa, nombre) };
        // SAFETY: lo garantiza quien llama.
        unsafe {
            gl.uniform_1_i32(sitio("capa").as_ref(), 0);
            gl.uniform_1_i32(sitio("textura").as_ref(), 0);
            gl.uniform_1_f32(sitio("repeticion").as_ref(), 0.0);
            gl.uniform_1_f32(sitio("fuerza_lineas").as_ref(), 1.0);
            gl.uniform_1_f32(sitio("divisiones").as_ref(), 1.0);
            gl.uniform_1_i32(sitio("con_niebla").as_ref(), 0);
            // Cada textura en su sitio, aunque no se use.
            gl.uniform_1_i32(sitio("niebla").as_ref(), 1);
        }
    }

    /// Desde aquí se oscurece lo que no se ve, si hay niebla.
    ///
    /// # Safety
    /// El contexto tiene que estar activo, con `self.programa` en uso.
    unsafe fn poner_niebla(&self, gl: &glow::Context, cuadro: &Cuadro) {
        let Some((luces, columnas, filas)) = &cuadro.niebla else {
            return;
        };
        let sitio = |nombre| unsafe { gl.get_uniform_location(self.programa, nombre) };
        let [r, g, b] = cuadro.fondo;
        // SAFETY: lo garantiza quien llama; `luces` mide columnas x filas x 2 bytes.
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.niebla));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            for (opcion, valor) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, opcion, valor as i32);
            }
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RG8 as i32,
                *columnas as i32,
                *filas as i32,
                0,
                glow::RG,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(luces)),
            );
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_i32(sitio("con_niebla").as_ref(), 1);
            gl.uniform_2_f32(sitio("panel").as_ref(), *columnas as f32, *filas as f32);
            gl.uniform_3_f32(sitio("oscuridad").as_ref(), r, g, b);
            gl.uniform_1_f32(sitio("temblor").as_ref(), cuadro.temblor);
        }
    }

    /// Desde aquí se dibuja con la textura del suelo (0) o de los muros (1), si la tienen.
    ///
    /// # Safety
    /// El contexto tiene que estar activo, con `self.programa` en uso.
    unsafe fn cubrir(&self, gl: &glow::Context, cuadro: &Cuadro, cual: usize) {
        let (repeticion, lineas) = match cuadro.cubiertas[cual] {
            Some(_) => (REPETICION as f32, LINEAS),
            None => (0.0, 1.0),
        };
        // SAFETY: lo garantiza quien llama.
        unsafe {
            let sitio = gl.get_uniform_location(self.programa, "repeticion");
            gl.uniform_1_f32(sitio.as_ref(), repeticion);
            let sitio = gl.get_uniform_location(self.programa, "fuerza_lineas");
            gl.uniform_1_f32(sitio.as_ref(), lineas);
            let sitio = gl.get_uniform_location(self.programa, "divisiones");
            let divisiones = if cual == 0 { cuadro.divisiones } else { 1.0 };
            gl.uniform_1_f32(sitio.as_ref(), divisiones);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.cubiertas[cual].0));
        }
    }

    /// Dibuja los muros; `capa` elige cuáles, como en el programa.
    ///
    /// # Safety
    /// El contexto tiene que estar activo, con `self.programa` en uso.
    unsafe fn muros(&self, gl: &glow::Context, cuadro: &Cuadro, capa: i32) {
        let sitio = |nombre| unsafe { gl.get_uniform_location(self.programa, nombre) };
        // SAFETY: lo garantiza quien llama.
        unsafe {
            gl.uniform_1_i32(sitio("capa").as_ref(), capa);
            if let Some([[ox, oy, oz], [x, y, z]]) = cuadro.despejar {
                gl.uniform_3_f32(sitio("ojo").as_ref(), ox, oy, oz);
                gl.uniform_3_f32(sitio("objetivo").as_ref(), x, y, z);
            }
            self.cubrir(gl, cuadro, 1);
            gl.bind_vertex_array(Some(self.panel.vao));
            let cuantos = self.panel.vertices - cuadro.muros_desde;
            gl.draw_arrays(glow::TRIANGLES, cuadro.muros_desde, cuantos);
        }
    }

    /// Dibuja las antorchas, solo a la vista o solo su profundidad.
    ///
    /// # Safety
    /// El contexto tiene que estar activo.
    unsafe fn antorchas(&self, gl: &glow::Context, cuadro: &Cuadro, a_la_vista: bool) {
        // SAFETY: lo garantiza quien llama.
        unsafe {
            gl.use_program(Some(self.programa));
            self.sin_muros(gl);
            gl.color_mask(a_la_vista, a_la_vista, a_la_vista, a_la_vista);
            gl.depth_mask(!a_la_vista);
            gl.bind_vertex_array(Some(self.movil.vao));
            let cuantos = self.movil.vertices - cuadro.antorchas_desde;
            gl.draw_arrays(glow::TRIANGLES, cuadro.antorchas_desde, cuantos);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            let con_niebla = gl.get_uniform_location(self.programa, "con_niebla");
            gl.uniform_1_i32(con_niebla.as_ref(), cuadro.niebla.is_some() as i32);
        }
    }

    fn pintar(&mut self, gl: &glow::Context, cuadro: &Cuadro) {
        if self.version != cuadro.version {
            self.panel.cargar(gl, &cuadro.panel);
            self.version = cuadro.version;
        }
        for ((textura, cargada), cubierta) in self.cubiertas.iter_mut().zip(&cuadro.cubiertas) {
            if let Some((imagen, version)) = cubierta
                && cargada != version
            {
                subir(gl, *textura, imagen, true);
                *cargada = *version;
            }
        }
        self.movil.cargar(gl, &cuadro.movil);
        for (hoja, dibujo) in self.hojas.iter_mut().zip(&cuadro.dibujos) {
            let Some((imagen, version, malla)) = dibujo else {
                continue;
            };
            if hoja.version != *version {
                subir(gl, hoja.textura, imagen, false);
                hoja.version = *version;
            }
            hoja.buffer.cargar(gl, malla);
        }
        let [r, g, b] = cuadro.lineas;
        let [fr, fg, fb] = cuadro.fondo;
        // SAFETY: el contexto está activo y todos los objetos son suyos. egui
        // recupera su propio estado al terminar.
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.depth_mask(true);
            gl.clear_color(fr, fg, fb, 1.0);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.programa));
            let matriz = gl.get_uniform_location(self.programa, "matriz");
            gl.uniform_matrix_4_f32_slice(matriz.as_ref(), false, &cuadro.matriz);
            let lineas = gl.get_uniform_location(self.programa, "lineas");
            gl.uniform_3_f32(lineas.as_ref(), r, g, b);
            self.sin_muros(gl);
            gl.bind_vertex_array(Some(self.movil.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, cuadro.antorchas_desde);
            self.poner_niebla(gl, cuadro);
            gl.bind_vertex_array(Some(self.panel.vao));
            self.cubrir(gl, cuadro, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, cuadro.muros_desde);
            self.muros(gl, cuadro, if cuadro.despejar.is_some() { 1 } else { 0 });
            // Las antorchas no pueden tapar a nadie que esté pegado a su pared: su
            // profundidad no se anota hasta que se han dibujado los personajes.
            self.antorchas(gl, cuadro, true);
            for (hoja, dibujo) in self.hojas.iter().zip(&cuadro.dibujos) {
                if dibujo.is_none() {
                    continue;
                }
                gl.use_program(Some(self.programa_personaje));
                let matriz = gl.get_uniform_location(self.programa_personaje, "matriz");
                gl.uniform_matrix_4_f32_slice(matriz.as_ref(), false, &cuadro.matriz);
                let imagen = gl.get_uniform_location(self.programa_personaje, "imagen");
                gl.uniform_1_i32(imagen.as_ref(), 0);
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(hoja.textura));
                gl.bind_vertex_array(Some(hoja.buffer.vao));
                gl.draw_arrays(glow::TRIANGLES, 0, hoja.buffer.vertices);
            }
            self.antorchas(gl, cuadro, false);
            if cuadro.despejar.is_some() {
                // Los muros translúcidos van al final, sobre todo lo demás. Primero solo
                // su profundidad, para que se vea una sola capa y no todas sus caras.
                gl.use_program(Some(self.programa));
                gl.color_mask(false, false, false, false);
                self.muros(gl, cuadro, 2);
                gl.color_mask(true, true, true, true);
                gl.depth_func(glow::LEQUAL);
                gl.enable(glow::BLEND);
                gl.blend_equation(glow::FUNC_ADD);
                gl.blend_func_separate(
                    glow::SRC_ALPHA,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                );
                self.muros(gl, cuadro, 2);
            }
            gl.bind_vertex_array(None);
            gl.disable(glow::DEPTH_TEST);
        }
    }
}

type Dibujo = (Arc<RgbaImage>, u64, Vec<f32>);

/// Todo lo necesario para pintar un fotograma.
struct Cuadro {
    matriz: [f32; 16],
    panel: Arc<Vec<f32>>,
    version: u64,
    /// Vértice del panel en el que empiezan los muros.
    muros_desde: i32,
    /// Texturas del suelo y de los muros, y su versión.
    cubiertas: [Option<(Arc<RgbaImage>, u64)>; 2],
    /// La cámara y lo que no pueden tapar los muros.
    despejar: Option<[V3; 2]>,
    /// Luz y calor de cada hueco, columnas y filas.
    niebla: Option<(Vec<u8>, usize, usize)>,
    temblor: f32,
    movil: Vec<f32>,
    /// Vértice de `movil` en el que empiezan las antorchas.
    antorchas_desde: i32,
    /// Hoja, versión y malla del personaje y de los enemigos.
    dibujos: [Option<Dibujo>; 3],
    lineas: V3,
    divisiones: f32,
    fondo: V3,
}

/// Onda de energía en una posición (columna, fila) del panel.
#[derive(Clone, Copy)]
pub struct Efecto {
    pub(crate) sitio: [f32; 2],
    pub(crate) onda: Onda,
}

/// Un enemigo en una posición (columna, fila) del panel.
#[derive(Clone, Copy)]
pub struct Figura {
    pub(crate) hechicero: bool,
    pub(crate) sitio: [f32; 2],
    pub(crate) fotograma: (usize, usize),
    pub(crate) visible: bool,
}

/// Lo que se ve en un momento dado.
pub struct Vista<'a> {
    pub config: &'a Config,
    pub tablero: &'a Tablero,
    /// Cuadros en los que se ve dividido cada hueco del suelo.
    pub divisiones: usize,
    pub camara: &'a Camara,
    /// Posición (columna, fila) del cubo o del personaje.
    pub cubo: [f32; 2],
    /// Altura sobre el suelo, al saltar.
    pub altura: f32,
    /// Fila y columna del fotograma del personaje en su hoja.
    pub fotograma: (usize, usize),
    /// Si se dibuja el personaje: parpadea al recibir un golpe.
    pub visible: bool,
    pub efecto: Option<Efecto>,
    pub enemigos: &'a [Figura],
    pub senalado: Option<(usize, usize)>,
    /// Si los muros que tapan al personaje se ven translúcidos.
    pub despejar: bool,
    /// Lo que se ha descubierto del panel; sin ella se ve todo.
    pub niebla: Option<&'a Niebla>,
    pub antorchas: &'a [Antorcha],
    pub cofres: &'a [Cofre],
    pub objetos: &'a [Objeto],
    /// Las bolas de energía que se ven.
    pub bolas: &'a [Bola],
    /// Segundos de partida, para mover las llamas.
    pub reloj: f32,
}

/// Con qué se cubre el suelo o los muros.
#[derive(Default)]
struct Cubierta {
    /// Textura a la que corresponde la imagen guardada.
    elegida: Option<Textura>,
    imagen: Option<Arc<RgbaImage>>,
    version: u64,
}

impl Cubierta {
    fn elegir(&mut self, textura: &Textura, carpeta: &Path) {
        if self.elegida.as_ref() == Some(textura) {
            return;
        }
        let imagen = textura.imagen(carpeta).unwrap_or_else(|e| {
            eprintln!("aviso: {e}; se ve sin ella");
            None
        });
        self.imagen = imagen.map(Arc::new);
        self.version += 1;
        self.elegida = Some(textura.clone());
    }
}

/// Dibuja el panel en 3D. Solo rehace los muros cuando cambian.
#[derive(Default)]
pub struct Escena {
    pintor: Option<Arc<Mutex<Pintor>>>,
    /// Panel al que corresponde la malla guardada.
    hecho: Option<(Config, Vec<bool>)>,
    panel: Arc<Vec<f32>>,
    /// Vértice en el que empiezan los muros.
    muros_desde: i32,
    version: u64,
    /// El suelo y los muros.
    cubiertas: [Cubierta; 2],
    /// Carpeta en la que se buscan las hojas de personajes y las texturas.
    carpeta: PathBuf,
    /// Personaje y color a los que corresponde la hoja guardada.
    vestido: Option<(Personaje, u32)>,
    hoja: Option<Arc<RgbaImage>>,
    version_hoja: u64,
    /// Se carga la primera vez que hay enemigos.
    hoja_enemigos: Option<Arc<RgbaImage>>,
    hoja_hechiceros: Option<Arc<RgbaImage>>,
}

impl Escena {
    /// `carpeta` es donde se buscan las hojas de personajes.
    pub fn new(carpeta: PathBuf) -> Self {
        Self {
            carpeta,
            ..Self::default()
        }
    }

    /// Prepara la tarjeta gráfica. Sin esto se puede usar todo, pero no se dibuja.
    pub fn iniciar(&mut self, gl: &glow::Context) -> Result<(), String> {
        let pintor = Pintor::new(gl).map_err(|e| format!("no se puede dibujar en 3D: {e}"))?;
        self.pintor = Some(Arc::new(Mutex::new(pintor)));
        Ok(())
    }

    pub fn dibujar(&mut self, ui: &egui::Ui, zona: Rect, vista: &Vista) {
        let Some(pintor) = self.pintor.clone() else {
            return;
        };
        let (config, tablero) = (vista.config, vista.tablero);
        let vigente =
            (self.hecho.as_ref()).is_some_and(|(c, b)| c == config && *b == tablero.bloqueados);
        if !vigente {
            let (malla, desde) = malla_panel(config, tablero);
            self.panel = Arc::new(malla.0);
            self.muros_desde = desde as i32;
            self.version += 1;
            self.hecho = Some((config.clone(), tablero.bloqueados.clone()));
        }
        let texturas = [&config.textura_suelo, &config.textura_muros];
        for (cubierta, textura) in self.cubiertas.iter_mut().zip(texturas) {
            cubierta.elegir(textura, &self.carpeta);
        }
        let traje = (config.personaje.clone(), config.colores.cuadro);
        if self.vestido.as_ref() != Some(&traje) {
            let hoja = traje.0.hoja(&self.carpeta, traje.1).unwrap_or_else(|e| {
                eprintln!("aviso: {e}; se usa el cubo");
                None
            });
            self.hoja = hoja.map(Arc::new);
            self.version_hoja += 1;
            self.vestido = Some(traje);
        }
        let sitio = [vista.cubo[0], vista.altura, vista.cubo[1]];
        let personaje = self.hoja.as_ref().map(|hoja| {
            let malla = malla_personaje(vista.camara, sitio, vista);
            (Arc::clone(hoja), self.version_hoja, malla)
        });
        if !vista.enemigos.is_empty() && self.hoja_enemigos.is_none() {
            match (Combate::hoja(), Combate::hoja_hechiceros()) {
                (Ok(enemigos), Ok(hechiceros)) => {
                    self.hoja_enemigos = Some(Arc::new(enemigos));
                    self.hoja_hechiceros = Some(Arc::new(hechiceros));
                }
                (Err(e), _) | (_, Err(e)) => eprintln!("aviso: {e}"),
            }
        }
        let hojas = [(&self.hoja_enemigos, false), (&self.hoja_hechiceros, true)];
        let [enemigos, hechiceros] = hojas.map(|(hoja, hechicero)| {
            let hoja = hoja.as_ref()?;
            let malla = (vista.enemigos.iter())
                .filter(|e| e.visible && e.hechicero == hechicero)
                .flat_map(|e| {
                    malla_figura(vista.camara, [e.sitio[0], 0.0, e.sitio[1]], e.fotograma)
                })
                .collect();
            Some((Arc::clone(hoja), 1, malla))
        });
        let rgb = |color: u32| {
            let [_, r, g, b] = color.to_be_bytes().map(|c| c as f32 / 255.0);
            [r, g, b]
        };
        let mut movil = malla_movil(
            config,
            tablero,
            sitio,
            personaje.is_some(),
            vista.efecto,
            vista.enemigos,
            vista.senalado,
        )
        .0;
        if let Some(niebla) = vista.niebla {
            movil.extend(malla_cofres(vista.cofres, niebla).0);
            movil.extend(malla_objetos(vista.objetos, niebla).0);
        }
        movil.extend(malla_bolas(vista.bolas, vista.reloj).0);
        let antorchas_desde = (movil.len() / POR_VERTICE) as i32;
        if let Some(niebla) = vista.niebla {
            let altura = config.altura_muros as f32;
            let antorchas = malla_antorchas(
                altura,
                vista.antorchas,
                niebla,
                vista.reloj,
                vista.camara.ojo(),
            );
            movil.extend(antorchas.0);
        }
        let cuadro = Cuadro {
            matriz: vista.camara.matriz(zona.aspect_ratio()),
            panel: Arc::clone(&self.panel),
            version: self.version,
            muros_desde: self.muros_desde,
            cubiertas: (self.cubiertas.each_ref())
                .map(|c| Some((Arc::clone(c.imagen.as_ref()?), c.version))),
            despejar: vista.despejar.then(|| {
                let [x, z] = vista.cubo;
                [vista.camara.ojo(), [x + 0.5, vista.altura + 0.4, z + 0.5]]
            }),
            movil,
            antorchas_desde,
            dibujos: [personaje, enemigos, hechiceros],
            lineas: rgb(config.colores.lineas),
            divisiones: vista.divisiones as f32,
            // Alrededor del panel, el color de fondo oscurecido.
            // Con niebla es también el de lo que falta por descubrir, y casi negro.
            fondo: por(
                rgb(config.colores.fondo),
                if vista.niebla.is_some_and(Niebla::activa) {
                    0.15
                } else {
                    0.45
                },
            ),
            temblor: 1.0 + 0.06 * (vista.reloj * 8.0).sin() + 0.04 * (vista.reloj * 13.0).sin(),
            niebla: (vista.niebla).map(|n| (n.luces(), n.columnas, n.filas)),
        };
        ui.painter().add(egui::PaintCallback {
            rect: zona,
            callback: Arc::new(CallbackFn::new(move |_, p| {
                let mut pintor = pintor.lock().unwrap_or_else(|e| e.into_inner());
                pintor.pintar(p.gl(), &cuadro);
            })),
        });
    }
}

/// Opciones de ventana que necesita la escena.
pub fn opciones(ventana: egui::ViewportBuilder) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: ventana,
        depth_buffer: 24,
        multisampling: 4,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONA: Rect = Rect {
        min: Pos2::new(10.0, 50.0),
        max: Pos2::new(810.0, 650.0),
    };

    fn config() -> Config {
        Config {
            columnas: 12,
            filas: 9,
            altura_muros: 0.7,
            ..Config::default()
        }
    }

    fn camaras(config: &Config) -> Vec<Camara> {
        let mut camaras = Vec::new();
        for giro in [0.0, 0.7, 2.0, -1.6] {
            for grados in [25.0f32, 55.0, 90.0] {
                let mut camara = Camara::new(config);
                camara.giro = giro;
                camara.inclinacion = grados.to_radians();
                camara.distancia = camara.distancia_total(ZONA, config);
                camaras.push(camara);
            }
        }
        camaras
    }

    #[test]
    fn se_ve_todo_el_panel_y_cada_hueco_se_senala_donde_se_ve() {
        let config = config();
        let tablero = Tablero::aleatorio(12, 9, 0, centro(12, 9));
        for camara in camaras(&config) {
            for i in 0..12 * 9 {
                let hueco = (i % 12, i / 12);
                let punto = [hueco.0 as f32 + 0.5, 0.0, hueco.1 as f32 + 0.5];
                let pos = camara.proyectar(ZONA, punto);
                assert!(ZONA.contains(pos), "{camara:?} {hueco:?}");
                let plano = camara.punto_en_plano(ZONA, pos, 0.0).unwrap();
                assert_eq!(hueco_de(plano, 12, 9), Some(hueco), "{camara:?}");
                let (visto, _) = camara.senalar(ZONA, pos, &config, &tablero).unwrap();
                // El cubo del centro puede tapar algún hueco de detrás.
                assert!(
                    visto == hueco || visto == centro(12, 9),
                    "{camara:?} {hueco:?}"
                );
            }
        }
    }

    #[test]
    fn las_antorchas_no_tapan_al_personaje() {
        use minifb::Key;
        let config = Config {
            altura_muros: 2.0,
            ..config()
        };
        let tablero = Tablero::aleatorio(12, 9, 0, (0, 0));
        let mut niebla = Niebla::new(0, &tablero);
        niebla.aclarar(1.0);
        let frente = (6, 4);
        let mut comprobados = 0;
        let cuarto = std::f32::consts::FRAC_PI_2;
        for (muro, hacia, giro) in [
            ((6, 5), Key::Up, 0.0f32),
            ((7, 4), Key::Left, cuarto),
            ((6, 3), Key::Down, 2.0 * cuarto),
            ((5, 4), Key::Right, -cuarto),
        ] {
            let antorcha = Antorcha {
                muro,
                frente,
                hacia,
                encendida: true,
            };
            for grados in [25.0f32, 40.0, 55.0, 65.0, 75.0] {
                let mut camara = Camara::new(&config);
                camara.giro = giro;
                camara.inclinacion = grados.to_radians();
                camara.distancia = 12.0;
                let ojo = camara.ojo();
                let hacer = |ojo| malla_antorchas(2.0, &[antorcha], &niebla, 0.0, ojo).0;
                // Vista desde el otro lado del muro no se mueve: sirve para comparar.
                let normal = hacer([
                    frente.0 as f32 * 20.0 - muro.0 as f32 * 19.0,
                    5.0,
                    frente.1 as f32 * 20.0 - muro.1 as f32 * 19.0,
                ]);
                let alejada = hacer(ojo);
                assert_ne!(normal, alejada, "{hacia:?}");
                let vertices = normal.chunks(POR_VERTICE).zip(alejada.chunks(POR_VERTICE));
                for (a, b) in vertices {
                    let punto = |v: &[f32]| [v[0], v[1], v[2]];
                    let (a, b) = (punto(a), punto(b));
                    let ver = |p| camara.proyectar(ZONA, p);
                    assert!((ver(a) - ver(b)).length() < 0.1, "se ve en el mismo sitio");
                    assert!(b[1] > 0.0, "no se hunde en el suelo: {b:?}");
                    // Donde coincide con el personaje, queda más lejos que él.
                    let [derecha, arriba, _] = camara.ejes();
                    let pies = [6.5, 0.0, 4.5];
                    let relativo = suma(b, por(pies, -1.0));
                    let (u, v) = (escalar(relativo, derecha), escalar(relativo, arriba));
                    if (0.05..1.15).contains(&v) {
                        let mirar = suma(pies, por(ojo, -1.0));
                        let lejos = |p| escalar(suma(p, por(ojo, -1.0)), mirar);
                        let suyo = suma(pies, suma(por(derecha, u), [0.0, v, 0.0]));
                        assert!(lejos(b) > lejos(suyo), "{hacia:?} {grados} {b:?}");
                        comprobados += 1;
                    }
                }
            }
        }
        assert!(comprobados > 1000, "{comprobados}");
    }

    #[test]
    fn un_muro_tapa_lo_que_hay_detras() {
        let config = config();
        let mut tablero = Tablero::aleatorio(12, 9, 0, centro(12, 9));
        tablero.bloqueados[7 * 12 + 2] = true;
        for camara in camaras(&config) {
            let pos = camara.proyectar(ZONA, [2.5, 0.7, 7.5]);
            let (hueco, altura) = camara.senalar(ZONA, pos, &config, &tablero).unwrap();
            assert_eq!(hueco, (2, 7), "{camara:?}");
            assert!((altura - 0.7).abs() < 0.01, "{altura}");
        }
        // Fuera del panel no se señala nada.
        let camara = &camaras(&config)[1];
        assert!(camara.senalar(ZONA, ZONA.min, &config, &tablero).is_none());
    }

    #[test]
    fn la_malla_solo_tiene_las_caras_que_se_ven() {
        let config = Config {
            columnas: 3,
            filas: 1,
            ..config()
        };
        let mut tablero = Tablero::aleatorio(3, 1, 0, (1, 0));
        let caras = |t: &Tablero| malla_panel(&config, t).0.0.len() / POR_VERTICE / 6;
        assert_eq!(caras(&tablero), 5 + 3);
        tablero.bloqueados = vec![true, true, false];
        // Dos muros juntos: tapa y tres lados cada uno, más el hueco libre.
        assert_eq!(caras(&tablero), 5 + 4 + 4 + 1);
    }
}
