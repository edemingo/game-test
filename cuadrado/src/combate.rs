//! Enemigos, tesoros, comida, vida de cada uno y final de la partida.

use crate::accion::{Accion, Tipo};
use crate::cofres::{Cofre, repartir};
use crate::objetos::{self, Objeto};
use crate::personaje::{Personaje, Ritmo, fotograma, fotograma_caida};
use crate::{
    CUERPO, Config, Hueco, ROSA, Tablero, alcanza, atacar, avanzar, hacia, largo, postura, rumbo,
};
use image::RgbaImage;
use minifb::Key;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;

pub const VIDA_JUGADOR: u32 = 100;
pub const VIDA_ENEMIGO: u32 = 50;
/// Energía con la barra llena, que es como se empieza.
pub const ENERGIA: f32 = 100.0;
/// Lo que quita un golpe del personaje, y lo que quita uno de un enemigo.
const DANO_GOLPE: u32 = 10;
const DANO_ENEMIGO: u32 = 5;
/// Segundos que tarda en desaparecer un enemigo muerto.
const DESAPARECE: f32 = 3.0;
/// Huecos de camino a los que un enemigo descubre al personaje.
const DESCUBRE: f32 = 8.0;
/// Huecos de camino que se dejan libres alrededor del personaje al empezar, si caben.
const DISTANCIA_INICIAL: f32 = 6.0;
/// Distancia en huecos a la que un enemigo deja de acercarse.
const JUNTO: f32 = 1.0;
/// Segundos que tarda un enemigo en avanzar un hueco, en golpear al llegar junto al
/// personaje y en volver a golpear.
const PASO: f32 = 0.4;
const AL_LLEGAR: f32 = 0.3;
const ENTRE_GOLPES: f32 = 0.8;
/// Los hechiceros atacan de lejos: vida, daño de sus bolas, y huecos a los que las lanzan y a
/// los que intentan alejarse si se les acerca el personaje.
pub const VIDA_HECHICERO: u32 = 30;
const DANO_BOLA: u32 = 10;
const ALCANCE_BOLA: f32 = 5.5;
const HUYE: f32 = 2.5;
/// Segundos que tardan en preparar una bola, y en empezar otra.
const CONJURO: f32 = 0.8;
const ENTRE_BOLAS: f32 = 1.8;
/// Huecos por segundo que recorre una bola, los que dura y a los que da al personaje.
const VELOCIDAD_BOLA: f32 = 6.0;
const RECORRIDO_BOLA: f32 = 9.0;
const TOCA_BOLA: f32 = 0.45;
/// Segundos que parpadea quien recibe un golpe.
const PARPADEO: f32 = 0.4;

/// Segundos entre que se consigue el objetivo y el mensaje, para que se vea.
const CELEBRAR: f32 = 1.0;
/// Segundos que se ve la vida que se acaba de recuperar.
pub const AVISO: f32 = 1.2;

/// Cómo ha acabado la partida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Final {
    Victoria,
    Derrota,
}

impl Final {
    pub fn titulo(self) -> &'static str {
        match self {
            Final::Victoria => "Victoria",
            Final::Derrota => "Game Over",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Final::Victoria => 0x66BB6A,
            Final::Derrota => 0xE53935,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Estado {
    Quieto,
    /// Desde qué cuadro viene, los segundos que lleva y los que tarda.
    Andando(Hueco, f32, f32),
    /// Si el golpe ya ha llegado a su destino.
    Golpeando(Accion, bool),
    /// Los segundos que lleva preparando una bola.
    Conjurando(f32),
    Muerto(f32),
}

/// Bola de energía de un hechicero. Va en línea recta.
#[derive(Clone, Copy, Debug)]
pub struct Bola {
    /// Dónde está, en huecos; los números enteros son el centro.
    pub sitio: [f32; 2],
    /// De 0 a 1: crece mientras se prepara.
    pub tamano: f32,
    sentido: [f32; 2],
    recorrido: f32,
}

#[derive(Clone)]
pub struct Enemigo {
    pub pos: Hueco,
    pub vida: u32,
    /// Si ataca de lejos, en vez de acercarse a golpear.
    pub hechicero: bool,
    /// Si ha descubierto al personaje.
    alerta: bool,
    pub mirada: Key,
    estado: Estado,
    espera: f32,
    /// Si es uno de los que atacan, también entre un golpe y el siguiente.
    turno: bool,
    /// Segundos que lleva andando sin pararse.
    anda: f32,
    parpadeo: f32,
    /// Si ya le ha dado el ataque en curso: cada ataque hace daño una sola vez.
    tocado: bool,
}

impl Enemigo {
    fn new(pos: Hueco) -> Self {
        Self {
            pos,
            vida: VIDA_ENEMIGO,
            hechicero: false,
            alerta: false,
            mirada: Key::Down,
            estado: Estado::Quieto,
            espera: AL_LLEGAR,
            turno: false,
            anda: 0.0,
            parpadeo: 0.0,
            tocado: false,
        }
    }

    fn hechicero(pos: Hueco) -> Self {
        Self {
            vida: VIDA_HECHICERO,
            hechicero: true,
            ..Self::new(pos)
        }
    }

    /// Parte de la vida que le queda.
    pub fn parte_de_vida(&self) -> f32 {
        let toda = if self.hechicero {
            VIDA_HECHICERO
        } else {
            VIDA_ENEMIGO
        };
        self.vida as f32 / toda as f32
    }

    pub fn vivo(&self) -> bool {
        self.vida > 0
    }

    pub fn visible(&self) -> bool {
        encendido(self.parpadeo)
    }

    /// Dónde se ve, en cuadros, entre uno y otro mientras anda.
    pub fn sitio(&self) -> [f32; 2] {
        let hasta = [self.pos.0 as f32, self.pos.1 as f32];
        match self.estado {
            Estado::Andando(desde, segundos, tarda) => {
                let desde = [desde.0 as f32, desde.1 as f32];
                let parte = (segundos / tarda).min(1.0);
                std::array::from_fn(|i| desde[i] + (hasta[i] - desde[i]) * parte)
            }
            _ => hasta,
        }
    }

    /// Fotograma, según hacia dónde se le ve mirar en la pantalla.
    pub fn fotograma(&self, mirada: Key, reloj: f32) -> (usize, usize) {
        let mirada = postura(mirada);
        match &self.estado {
            // Un golpe recibido se le nota si no está haciendo otra cosa.
            Estado::Quieto if self.parpadeo > 0.0 => fotograma_caida(mirada, 0.0),
            Estado::Quieto => fotograma(mirada, Ritmo::Quieto, reloj),
            Estado::Andando(..) => fotograma(mirada, Ritmo::Andando, self.anda),
            Estado::Golpeando(accion, _) => accion.fotograma(mirada),
            Estado::Conjurando(lleva) => {
                // Echa los brazos atrás y los adelanta, más despacio que en un golpe.
                let fase = ((lleva / CONJURO * 3.0) as usize).min(2);
                (4, if mirada == Key::Left { 5 } else { 0 } + fase)
            }
            Estado::Muerto(segundos) => fotograma_caida(mirada, *segundos),
        }
    }
}

/// Alterna rápido entre verse y no verse.
fn encendido(parpadeo: f32) -> bool {
    ((parpadeo / 0.08) as usize).is_multiple_of(2)
}

pub struct Combate {
    pub vida: u32,
    pub energia: f32,
    /// Energía que gasta cada onda, y la que se recupera por segundo.
    coste_onda: f32,
    recarga: f32,
    pub enemigos: Vec<Enemigo>,
    /// Las que van por el aire.
    bolas: Vec<Bola>,
    /// Los que pueden atacar a la vez; los demás esperan a que uno muera o se quede lejos.
    atacantes: usize,
    parpadeo: f32,
    /// Segundos de partida, y los que han pasado desde que se acabó.
    pub reloj: f32,
    caido: f32,
    /// Hay que abrirlos todos para ganar.
    pub cofres: Vec<Cofre>,
    /// Comida y bebida sin recoger.
    pub objetos: Vec<Objeto>,
    /// Vida que devuelven un cofre y un objeto.
    vida_cofre: u32,
    vida_objeto: u32,
    /// Lo último que se ha recuperado, y los segundos que hace.
    pub curado: Option<(u32, f32)>,
    /// Si ha habido enemigos: sin cofres, se gana al acabar con ellos.
    con_enemigos: bool,
    /// Segundos que lleva conseguido el objetivo.
    ganando: f32,
    /// Lo que hay que andar desde cada cuadro hasta el personaje, y dónde estaba.
    camino: Option<(Hueco, Vec<u32>)>,
}

impl Combate {
    /// Reparte los enemigos al azar por los huecos a los que se puede llegar andando,
    /// lejos del personaje si hay sitio, y también los cofres, que bloquean el tablero.
    pub fn new(config: &Config, tablero: &mut Tablero, inicio: Hueco) -> Self {
        let camino = distancias(tablero, inicio, f32::INFINITY);
        // Cada uno empieza en el centro de un hueco del panel.
        let mut huecos: Vec<usize> = (0..camino.len())
            .filter(|&i| {
                let cuadro = (i % tablero.columnas, i / tablero.columnas);
                let centrado = tablero.cuadro_central(tablero.hueco(cuadro)) == cuadro;
                centrado && camino[i] != u32::MAX && camino[i] > 0
            })
            .collect();
        let azar = RandomState::new();
        huecos.sort_by_cached_key(|&i| {
            // Los que quedan cerca van al final, de más lejos a más cerca.
            let falta = coste(DISTANCIA_INICIAL, tablero).saturating_sub(camino[i]);
            (falta, azar.hash_one(i))
        });
        let columnas = tablero.columnas;
        let lugar = |i: &usize| (i % columnas, i / columnas);
        let azar = RandomState::new();
        let distancia_inicial = coste(DISTANCIA_INICIAL, tablero);
        let cerca = |i: &usize| camino[*i] < distancia_inicial;
        let mut sitios = huecos.clone();
        sitios.sort_by_cached_key(|i| (cerca(i), azar.hash_one(i)));
        let sitios: Vec<Hueco> = sitios.iter().map(lugar).collect();
        // Los de cerca solo se usan si no hay bastantes lejos.
        let lejos = huecos.iter().filter(|i| !cerca(i)).count();
        let bastan = if lejos >= config.cofres {
            lejos
        } else {
            sitios.len()
        };
        let cofres = repartir(&sitios[..bastan], config.cofres, inicio, tablero);
        if cofres.len() < config.cofres {
            eprintln!(
                "aviso: solo caben {} cofres de {}",
                cofres.len(),
                config.cofres
            );
        }
        // Los enemigos, en los huecos que quedan.
        let ocupados: Vec<Hueco> = cofres.iter().map(|c| c.hueco).collect();
        huecos.retain(|i| !ocupados.contains(&tablero.hueco(lugar(i))));
        // La comida y la bebida, en cualquiera de los que quedan. Sin enemigos no se pierde
        // vida y no hacen falta.
        let azar = RandomState::new();
        let mut sitios = huecos.clone();
        sitios.sort_by_cached_key(|i| azar.hash_one(i));
        let sitios: Vec<Hueco> = (sitios.iter()).map(|i| tablero.hueco(lugar(i))).collect();
        let pedidos = if config.rivales() > 0 {
            config.objetos
        } else {
            0
        };
        let objetos = objetos::repartir(&sitios, pedidos);
        if objetos.len() < pedidos {
            eprintln!("aviso: solo caben {} objetos de {pedidos}", objetos.len());
        }
        if huecos.len() < config.rivales() {
            eprintln!(
                "aviso: solo caben {} enemigos de {}",
                huecos.len(),
                config.rivales()
            );
        }
        let mut elegidos = huecos.iter().map(lugar);
        let mut enemigos: Vec<Enemigo> = (elegidos.by_ref().take(config.enemigos))
            .map(Enemigo::new)
            .collect();
        enemigos.extend(elegidos.take(config.hechiceros).map(Enemigo::hechicero));
        Self {
            vida: VIDA_JUGADOR,
            energia: ENERGIA,
            coste_onda: config.coste_onda as f32,
            recarga: config.recarga_energia as f32,
            enemigos,
            bolas: Vec::new(),
            atacantes: config.atacantes,
            parpadeo: 0.0,
            reloj: 0.0,
            caido: 0.0,
            cofres,
            objetos,
            vida_cofre: config.vida_cofre,
            vida_objeto: config.vida_objeto,
            curado: None,
            con_enemigos: config.rivales() > 0 && !huecos.is_empty(),
            ganando: 0.0,
            camino: None,
        }
    }

    /// Hoja de fotogramas de los enemigos.
    pub fn hoja() -> Result<RgbaImage, String> {
        let hoja = Personaje::Zombi.hoja(Path::new(""), 0)?;
        hoja.ok_or_else(|| "los enemigos no tienen dibujos".into())
    }

    /// Los mismos dibujos en morado, para los hechiceros.
    pub fn hoja_hechiceros() -> Result<RgbaImage, String> {
        let mut hoja = Self::hoja()?;
        for pixel in hoja.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            let (r, g, b) = (r as f32, g as f32, b as f32);
            pixel.0 = [(g * 0.85) as u8, (r * 0.6) as u8, g.max(b) as u8, a];
        }
        Ok(hoja)
    }

    /// Las bolas que se ven: las que van por el aire y las que se están preparando.
    pub fn bolas(&self, tablero: &Tablero) -> Vec<Bola> {
        let preparadas = self.enemigos.iter().filter_map(|e| {
            let Estado::Conjurando(lleva) = e.estado else {
                return None;
            };
            Some(Bola {
                sitio: hacia(tablero.lugar(e.pos), e.mirada, 0.4),
                tamano: lleva / CONJURO,
                sentido: [0.0; 2],
                recorrido: 0.0,
            })
        });
        self.bolas.iter().copied().chain(preparadas).collect()
    }

    /// Cómo ha acabado la partida, si ha acabado.
    pub fn resultado(&self) -> Option<Final> {
        if self.vida == 0 {
            Some(Final::Derrota)
        } else if self.conseguido() && self.ganando >= CELEBRAR {
            Some(Final::Victoria)
        } else {
            None
        }
    }

    /// Si se han abierto todos los cofres, queden los enemigos que queden. Si se juega sin
    /// cofres, si se ha acabado con los enemigos.
    fn conseguido(&self) -> bool {
        if self.cofres.is_empty() {
            self.con_enemigos && self.vivos() == 0
        } else {
            self.abiertos() == self.cofres.len()
        }
    }

    pub fn abiertos(&self) -> usize {
        self.cofres.iter().filter(|c| c.abierto).count()
    }

    pub fn terminada(&self) -> bool {
        self.resultado().is_some()
    }

    pub fn vivos(&self) -> usize {
        self.enemigos.iter().filter(|e| e.vivo()).count()
    }

    /// Si un enemigo vivo no deja ir de un cuadro a otro; los muertos no estorban.
    pub fn estorba(&self, desde: Hueco, hasta: Hueco, tablero: &Tablero) -> bool {
        (self.enemigos.iter()).any(|e| e.vivo() && choca(desde, hasta, e.pos, tablero))
    }

    /// Si se ve al personaje, que parpadea al recibir un golpe.
    pub fn visible(&self) -> bool {
        encendido(self.parpadeo)
    }

    /// Fotograma del personaje al quedarse sin vida.
    pub fn caida(&self, mirada: Key) -> Option<(usize, usize)> {
        (self.vida == 0).then(|| fotograma_caida(mirada, self.caido))
    }

    /// Si algo se mueve y hay que seguir repintando.
    pub fn activo(&self) -> bool {
        let quieto = |e: &Enemigo| {
            let espera = e.hechicero && e.alerta && self.vida > 0 && !self.conseguido();
            matches!(e.estado, Estado::Quieto) && e.parpadeo <= 0.0 && !espera
        };
        self.parpadeo > 0.0
            || !self.bolas.is_empty()
            || self.curado.is_some()
            || self.vida == 0 && self.caido < 1.0
            || self.vida > 0 && self.conseguido() && self.ganando < CELEBRAR
            || self.vida > 0 && self.recarga > 0.0 && self.energia < ENERGIA
            || !self.enemigos.iter().all(quieto)
    }

    /// Devuelve vida al personaje, sin pasar del máximo.
    fn curar(&mut self, puntos: u32) {
        let falta = VIDA_JUGADOR - self.vida;
        let gana = puntos.min(falta);
        if gana > 0 {
            self.vida += gana;
            self.curado = Some((gana, 0.0));
        }
    }

    /// Si queda energía para una onda.
    pub fn puede_onda(&self) -> bool {
        // Con margen para los redondeos.
        self.energia + 0.001 >= self.coste_onda
    }

    /// Gasta la energía de una onda. Devuelve si había bastante.
    pub fn gastar_onda(&mut self) -> bool {
        let puede = self.puede_onda();
        if puede {
            self.energia = (self.energia - self.coste_onda).max(0.0);
        }
        puede
    }

    /// Avisa de que el personaje empieza otro ataque.
    pub fn nuevo_ataque(&mut self) {
        for enemigo in &mut self.enemigos {
            enemigo.tocado = false;
        }
    }

    /// Hace daño a los enemigos a los que llega en este momento el ataque.
    pub fn golpear(&mut self, accion: &Accion, pos: Hueco, mirada: Key, tablero: &Tablero) {
        let Some(llega) = accion.llega() else {
            return;
        };
        // Los ataques también deshacen las bolas.
        (self.bolas).retain(|b| !alcanza(pos, mirada, llega, cuadro_de(b.sitio, tablero), tablero));
        for enemigo in &mut self.enemigos {
            if !enemigo.vivo()
                || enemigo.tocado
                || !alcanza(pos, mirada, llega, enemigo.pos, tablero)
            {
                continue;
            }
            enemigo.tocado = true;
            enemigo.parpadeo = PARPADEO;
            enemigo.vida = match accion.tipo {
                // La onda quita toda la vida.
                Tipo::Poder => 0,
                Tipo::Punos | Tipo::Patada => enemigo.vida.saturating_sub(DANO_GOLPE),
            };
            if enemigo.vida == 0 {
                enemigo.estado = Estado::Muerto(0.0);
            } else if matches!(enemigo.estado, Estado::Conjurando(_)) {
                // Un golpe le corta el conjuro.
                enemigo.estado = Estado::Quieto;
                enemigo.espera = ENTRE_BOLAS;
            }
        }
    }

    /// Deja pasar el tiempo: los enemigos persiguen al personaje y lo golpean. En el
    /// aire no lo alcanzan.
    pub fn avanzar(&mut self, segundos: f32, jugador: Hueco, en_el_aire: bool, tablero: &Tablero) {
        self.reloj += segundos;
        self.parpadeo = (self.parpadeo - segundos).max(0.0);
        self.curado = (self.curado)
            .map(|(vida, hace)| (vida, hace + segundos))
            .filter(|(_, hace)| *hace < AVISO);
        if self.vida == 0 {
            self.caido += segundos;
            self.bolas.clear();
            return;
        }
        self.energia = (self.energia + self.recarga * segundos).min(ENERGIA);
        for enemigo in &mut self.enemigos {
            enemigo.parpadeo = (enemigo.parpadeo - segundos).max(0.0);
            if let Estado::Muerto(lleva) = &mut enemigo.estado {
                *lleva += segundos;
            }
        }
        self.enemigos
            .retain(|e| !matches!(e.estado, Estado::Muerto(lleva) if lleva >= DESAPARECE));

        if !en_el_aire {
            let antes = self.abiertos();
            for cofre in &mut self.cofres {
                cofre.abierto |= cofre.al_lado(jugador, tablero);
            }
            let nuevos = (self.abiertos() - antes) as u32;
            self.curar(nuevos * self.vida_cofre);
            // Con la vida completa no se gastan: se quedan para luego.
            if self.vida < VIDA_JUGADOR {
                let a_mano = |o: &Objeto| o.al_alcance(jugador, tablero);
                if let Some(i) = self.objetos.iter().position(a_mano) {
                    self.objetos.remove(i);
                    self.curar(self.vida_objeto);
                }
            }
        }
        if self.conseguido() {
            // Con la partida ganada, los que queden ya no hacen nada.
            self.ganando += segundos;
            self.bolas.clear();
            for enemigo in self.enemigos.iter_mut().filter(|e| e.vivo()) {
                enemigo.estado = Estado::Quieto;
            }
            return;
        }
        self.mover_bolas(segundos, jugador, en_el_aire, tablero);
        if self.vivos() == 0 {
            return;
        }
        let camino = match self.camino.take() {
            Some((desde, camino)) if desde == jugador => camino,
            _ => distancias(tablero, jugador, DESCUBRE),
        };
        for i in 0..self.enemigos.len() {
            let enemigo = &mut self.enemigos[i];
            // Tiempo que le sobra de un paso para el siguiente.
            let mut sobra = 0.0;
            match &mut enemigo.estado {
                Estado::Muerto(_) => continue,
                Estado::Andando(_, lleva, tarda) => {
                    *lleva += segundos;
                    enemigo.anda += segundos;
                    if enemigo.hechicero {
                        enemigo.espera -= segundos;
                    }
                    if *lleva < *tarda {
                        continue;
                    }
                    sobra = *lleva - *tarda;
                    enemigo.estado = Estado::Quieto;
                }
                Estado::Golpeando(accion, dado) => {
                    let fin = accion.pasar(segundos);
                    if !*dado && accion.a_medias() {
                        *dado = true;
                        if !en_el_aire && a_tiro(enemigo.pos, enemigo.mirada, jugador, tablero) {
                            self.vida = self.vida.saturating_sub(DANO_ENEMIGO);
                            self.parpadeo = PARPADEO;
                        }
                    }
                    if !fin {
                        continue;
                    }
                    enemigo.estado = Estado::Quieto;
                    enemigo.espera = ENTRE_GOLPES;
                }
                Estado::Conjurando(lleva) => {
                    *lleva += segundos;
                    if *lleva < CONJURO {
                        continue;
                    }
                    // Apunta a donde está ahora, no a donde vaya a estar.
                    let sitio = tablero.lugar(enemigo.pos);
                    let hasta = tablero.lugar(jugador);
                    let (dx, dy) = (hasta[0] - sitio[0], hasta[1] - sitio[1]);
                    let largo = dx.hypot(dy).max(0.001);
                    enemigo.mirada = rumbo(enemigo.pos, jugador);
                    enemigo.estado = Estado::Quieto;
                    enemigo.espera = ENTRE_BOLAS;
                    self.bolas.push(Bola {
                        sitio,
                        tamano: 1.0,
                        sentido: [dx / largo, dy / largo],
                        recorrido: 0.0,
                    });
                    continue;
                }
                Estado::Quieto => enemigo.espera -= segundos,
            }
            if self.enemigos[i].hechicero {
                self.decidir_hechicero(i, sobra, jugador, &camino, tablero);
            } else {
                self.decidir(i, sobra, jugador, &camino, tablero);
            }
            let enemigo = &mut self.enemigos[i];
            if !matches!(enemigo.estado, Estado::Andando(..)) {
                enemigo.anda = 0.0;
            }
        }
        self.camino = Some((jugador, camino));
    }

    /// Mueve las bolas, que se deshacen al dar en algo sólido o en el personaje. En el aire
    /// le pasan por debajo.
    fn mover_bolas(&mut self, segundos: f32, jugador: Hueco, en_el_aire: bool, tablero: &Tablero) {
        let yo = tablero.lugar(jugador);
        // A pasos cortos, para no saltarse nada.
        let avance = segundos * VELOCIDAD_BOLA;
        let pasos = (avance * tablero.divisiones as f32 * 2.0).ceil().max(1.0);
        let mut dadas = 0;
        self.bolas.retain_mut(|bola| {
            for _ in 0..pasos as usize {
                for i in 0..2 {
                    bola.sitio[i] += bola.sentido[i] * avance / pasos;
                }
                let [x, y] = bola.sitio;
                let (ancho, alto) = (
                    (tablero.columnas / tablero.divisiones) as f32 - 0.5,
                    (tablero.filas / tablero.divisiones) as f32 - 0.5,
                );
                let dentro = (-0.5..ancho).contains(&x) && (-0.5..alto).contains(&y);
                if !dentro || tablero.bloqueado(cuadro_de(bola.sitio, tablero)) {
                    return false;
                }
                if !en_el_aire && (x - yo[0]).hypot(y - yo[1]) <= TOCA_BOLA {
                    dadas += 1;
                    return false;
                }
            }
            bola.recorrido += avance;
            bola.recorrido < RECORRIDO_BOLA
        });
        if dadas > 0 {
            self.vida = self.vida.saturating_sub(dadas * DANO_BOLA);
            self.parpadeo = PARPADEO;
        }
    }

    /// Elige qué hace un hechicero que está quieto: lanzar una bola, alejarse o acercarse
    /// hasta tener al personaje a tiro.
    fn decidir_hechicero(
        &mut self,
        i: usize,
        sobra: f32,
        jugador: Hueco,
        camino: &[u32],
        tablero: &Tablero,
    ) {
        let enemigo = &mut self.enemigos[i];
        let pos = enemigo.pos;
        enemigo.alerta = camino[pos.1 * tablero.columnas + pos.0] != u32::MAX;
        if !enemigo.alerta {
            enemigo.espera = AL_LLEGAR;
            return;
        }
        let lejos = tablero.distancia(pos, jugador);
        let a_tiro = lejos <= ALCANCE_BOLA && tablero.despejado(pos, jugador);
        if a_tiro {
            enemigo.mirada = rumbo(pos, jugador);
            if enemigo.espera <= 0.0 {
                enemigo.estado = Estado::Conjurando(0.0);
                return;
            }
        }
        // Detrás de un muro no huye, aunque esté cerca: sale a buscarlo.
        if !a_tiro {
            self.andar(i, sobra, jugador, camino, tablero, true);
        } else if lejos < HUYE {
            self.andar(i, sobra, jugador, camino, tablero, false);
        }
    }

    /// Elige qué hace un enemigo que está quieto: golpear, acercarse o esperar.
    fn decidir(&mut self, i: usize, sobra: f32, jugador: Hueco, camino: &[u32], tablero: &Tablero) {
        let distancia = |(col, fila): Hueco| camino[fila * tablero.columnas + col];
        let pos = self.enemigos[i].pos;
        if distancia(pos) == u32::MAX {
            self.enemigos[i].turno = false;
            return; // no lo ha descubierto
        }
        let hacia = rumbo(pos, jugador);
        let atacantes = (self.enemigos.iter())
            .filter(|e| e.vivo() && e.turno)
            .count();
        let enemigo = &mut self.enemigos[i];
        if a_tiro(pos, hacia, jugador, tablero) {
            enemigo.mirada = hacia;
            if !enemigo.turno && atacantes < self.atacantes {
                enemigo.turno = true;
                enemigo.espera = enemigo.espera.max(AL_LLEGAR);
            }
            if enemigo.turno && enemigo.espera <= 0.0 {
                enemigo.estado = Estado::Golpeando(Accion::new(Tipo::Punos, 1.0), false);
                return;
            }
            if tablero.distancia(pos, jugador) <= JUNTO {
                return;
            }
        } else {
            // La cuenta para golpear empieza al llegar a su lado.
            enemigo.turno = false;
            enemigo.espera = enemigo.espera.max(AL_LLEGAR);
        }
        self.andar(i, sobra, jugador, camino, tablero, true);
    }

    /// Da un paso para acercarse al personaje, o para alejarse, si se puede.
    fn andar(
        &mut self,
        i: usize,
        sobra: f32,
        jugador: Hueco,
        camino: &[u32],
        tablero: &Tablero,
        acercarse: bool,
    ) {
        let pos = self.enemigos[i].pos;
        // Cuanto menos, mejor. Al alejarse no se sale de donde sigue viendo al personaje.
        let distancia = |(col, fila): Hueco| match camino[fila * tablero.columnas + col] {
            lejos if acercarse || lejos == u32::MAX => lejos,
            lejos => u32::MAX - 1 - lejos,
        };
        let paso = (ROSA.into_iter())
            .filter_map(|k| Some((k, avanzar(pos, k, 1, tablero)?)))
            .filter(|(_, vecino)| distancia(*vecino) < distancia(pos))
            .filter(|(_, vecino)| !choca(pos, *vecino, jugador, tablero))
            .filter(|(_, vecino)| {
                let mut otros = self.enemigos.iter().enumerate();
                !otros.any(|(j, e)| j != i && e.vivo() && choca(pos, *vecino, e.pos, tablero))
            })
            .min_by_key(|(_, vecino)| distancia(*vecino));
        if let Some((hacia, vecino)) = paso {
            let tarda = PASO * largo(hacia) / tablero.divisiones as f32;
            let enemigo = &mut self.enemigos[i];
            enemigo.mirada = hacia;
            enemigo.estado = Estado::Andando(pos, sobra, tarda);
            enemigo.pos = vecino;
        }
    }
}

/// Si al ir de un cuadro a otro se echa encima de alguien. Alejarse siempre se puede.
fn choca(desde: Hueco, hasta: Hueco, otro: Hueco, tablero: &Tablero) -> bool {
    let queda = tablero.distancia(hasta, otro);
    queda < CUERPO && queda <= tablero.distancia(desde, otro)
}

/// Cuadro en el que está un punto medido en huecos.
fn cuadro_de(sitio: [f32; 2], tablero: &Tablero) -> Hueco {
    let [x, y] = sitio.map(|c| ((c + 0.5) * tablero.divisiones as f32).max(0.0) as usize);
    (x.min(tablero.columnas - 1), y.min(tablero.filas - 1))
}

/// Si un enemigo le daría al personaje con un golpe.
fn a_tiro(pos: Hueco, mirada: Key, jugador: Hueco, tablero: &Tablero) -> bool {
    let llega = atacar(Tipo::Punos, pos, mirada, tablero).alcance;
    alcanza(pos, mirada, llega, jugador, tablero)
}

/// Lo que cuesta andar un cuadro: en diagonal, más.
fn coste_paso(direccion: Key) -> u32 {
    (largo(direccion) * 10.0) as u32
}

/// Lo que cuesta andar unos huecos en línea recta.
fn coste(huecos: f32, tablero: &Tablero) -> u32 {
    (huecos * tablero.divisiones as f32 * coste_paso(Key::Up) as f32) as u32
}

/// Lo que cuesta andar desde `inicio` hasta cada cuadro, o `u32::MAX` si no se llega o
/// está a más de `maximo` huecos.
fn distancias(tablero: &Tablero, inicio: Hueco, maximo: f32) -> Vec<u32> {
    let indice = |(col, fila): Hueco| fila * tablero.columnas + col;
    let maximo = coste(maximo, tablero);
    let mut camino = vec![u32::MAX; tablero.columnas * tablero.filas];
    camino[indice(inicio)] = 0;
    let mut pendientes = BinaryHeap::from([Reverse((0, inicio))]);
    while let Some(Reverse((lleva, hueco))) = pendientes.pop() {
        if lleva > camino[indice(hueco)] {
            continue; // ya se ha encontrado un camino mejor
        }
        for k in ROSA {
            let Some(vecino) = avanzar(hueco, k, 1, tablero) else {
                continue;
            };
            let i = indice(vecino);
            // Pegarse a los muros sale más caro: es mejor ir por el medio.
            let orilla = tablero.orilla.get(i).copied().unwrap_or(false);
            let paso = coste_paso(k);
            let total = lleva + if orilla { paso * 3 / 2 } else { paso };
            if total <= maximo && total < camino[i] {
                camino[i] = total;
                pendientes.push(Reverse((total, vecino)));
            }
        }
    }
    camino
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.02;

    fn campo(columnas: usize, filas: usize, enemigos: &[Hueco]) -> (Combate, Tablero) {
        let mut tablero = Tablero::aleatorio(columnas, filas, 0, (0, 0));
        let config = Config {
            enemigos: 0,
            cofres: 0,
            objetos: 0,
            ..Config::default()
        };
        let mut combate = Combate::new(&config, &mut tablero, (0, 0));
        combate.con_enemigos = !enemigos.is_empty();
        combate.enemigos = enemigos.iter().copied().map(Enemigo::new).collect();
        (combate, tablero)
    }

    /// Un ataque completo hacia la derecha.
    fn atacar(c: &mut Combate, t: &Tablero, tipo: Tipo, pos: Hueco) {
        let mut accion = crate::atacar(tipo, pos, Key::Right, t);
        c.nuevo_ataque();
        loop {
            let fin = accion.pasar(DT);
            c.golpear(&accion, pos, Key::Right, t);
            if fin {
                return;
            }
        }
    }

    fn vidas(c: &Combate) -> Vec<u32> {
        c.enemigos.iter().map(|e| e.vida).collect()
    }

    #[test]
    fn aparecen_los_pedidos_lejos_y_en_huecos_distintos() {
        let inicio = (10, 10);
        for _ in 0..30 {
            let mut tablero = Tablero::aleatorio(20, 20, 100, inicio);
            let config = Config::default();
            assert_eq!(config.enemigos, 5);
            let c = Combate::new(&config, &mut tablero, inicio);
            let camino = distancias(&tablero, inicio, f32::INFINITY);
            let mut huecos: Vec<_> = c.enemigos.iter().map(|e| e.pos).collect();
            for (col, fila) in &huecos {
                assert!(!tablero.bloqueado((*col, *fila)));
                assert!(camino[fila * 20 + col] >= coste(DISTANCIA_INICIAL, &tablero));
            }
            huecos.sort();
            huecos.dedup();
            assert_eq!(huecos.len(), 5);
        }
        // Si no caben, aparecen los que se pueda y nunca encima del personaje.
        let mut tablero = Tablero::aleatorio(2, 1, 0, (0, 0));
        let config = Config {
            cofres: 0,
            ..Config::default()
        };
        let c = Combate::new(&config, &mut tablero, (0, 0));
        assert_eq!(c.enemigos.len(), 1);
        assert_eq!(c.enemigos[0].pos, (1, 0));
    }

    #[test]
    fn un_golpe_quita_diez_solo_en_el_hueco_siguiente() {
        let (mut c, t) = campo(9, 1, &[(1, 0), (2, 0)]);
        atacar(&mut c, &t, Tipo::Punos, (0, 0));
        assert_eq!(vidas(&c), [40, 50]);
        for _ in 0..3 {
            atacar(&mut c, &t, Tipo::Patada, (0, 0));
        }
        assert!(c.enemigos[0].vivo() && c.estorba((0, 0), (1, 0), &t));
        atacar(&mut c, &t, Tipo::Punos, (0, 0));
        assert_eq!((vidas(&c), c.vivos()), (vec![0, 50], 1));
        assert!(!c.estorba((0, 0), (1, 0), &t), "un muerto no corta el paso");
    }

    #[test]
    fn la_onda_mata_hasta_seis_huecos_y_no_cruza_muros() {
        let (mut c, mut t) = campo(9, 1, &[(1, 0), (6, 0), (7, 0)]);
        atacar(&mut c, &t, Tipo::Poder, (0, 0));
        assert_eq!(vidas(&c), [0, 0, 50]);
        t.bloqueados[6] = true;
        let (mut c, _) = campo(9, 1, &[(5, 0), (7, 0)]);
        atacar(&mut c, &t, Tipo::Poder, (4, 0));
        assert_eq!(vidas(&c), [0, 50]);
    }

    #[test]
    fn el_hechicero_ataca_de_lejos_y_sus_bolas_se_esquivan() {
        let grande = Tablero::aleatorio(12, 5, 0, (0, 0));
        let mut t = grande.dividido(5);
        let yo = t.cuadro_central((2, 2));
        let nuevo = |hueco| {
            let (mut c, _) = campo(1, 1, &[]);
            c.con_enemigos = true;
            c.enemigos = vec![Enemigo::hechicero(t.cuadro_central(hueco))];
            c
        };
        let lanzar = |c: &mut Combate, t: &Tablero| {
            let mut lleva = 0.0;
            while c.bolas.is_empty() {
                c.avanzar(DT, yo, false, t);
                lleva += DT;
                assert!(lleva < 5.0);
            }
        };
        // Quieto, recibe diez por bola; el hechicero no se acerca a pegar.
        let mut c = nuevo((7, 2));
        lanzar(&mut c, &t);
        assert_eq!(c.vida, 100);
        for _ in 0..60 {
            c.avanzar(DT, yo, false, &t);
        }
        assert_eq!((c.vida, c.bolas.len()), (90, 0));
        assert!(t.distancia(c.enemigos[0].pos, yo) > 4.0);
        // Va recta: basta con apartarse un hueco, o con estar en el aire.
        for (sitio, en_el_aire) in [((12, 18), false), (yo, true)] {
            let mut c = nuevo((7, 2));
            lanzar(&mut c, &t);
            while !c.bolas.is_empty() {
                c.avanzar(DT, sitio, en_el_aire, &t);
            }
            assert_eq!(c.vida, 100);
        }
        // Un golpe a tiempo la deshace.
        let mut c = nuevo((7, 2));
        lanzar(&mut c, &t);
        c.bolas[0].sitio = [2.8, 2.0];
        atacar(&mut c, &t, Tipo::Punos, yo);
        assert!(c.bolas.is_empty());
        // Si se le acercan se aleja, y con tres golpes cae.
        let mut c = nuevo((3, 2));
        c.enemigos[0].espera = 9.0;
        for _ in 0..200 {
            c.avanzar(DT, yo, false, &t);
        }
        assert!(t.distancia(c.enemigos[0].pos, yo) >= HUYE);
        let mut c = nuevo((3, 2));
        c.enemigos[0].estado = Estado::Conjurando(0.1);
        atacar(&mut c, &t, Tipo::Punos, yo);
        assert!(matches!(c.enemigos[0].estado, Estado::Quieto));
        atacar(&mut c, &t, Tipo::Punos, yo);
        atacar(&mut c, &t, Tipo::Punos, yo);
        assert_eq!(c.vivos(), 0);
        // Si empieza detrás de un muro, lo rodea y acaba lanzándolas.
        let mut tapado = Tablero::aleatorio(12, 5, 0, (0, 0));
        for fila in 1..4 {
            tapado.bloqueados[fila * 12 + 3] = true;
        }
        let tapado = tapado.dividido(5);
        let mut c = nuevo((4, 2));
        lanzar(&mut c, &tapado);
        // Los muros paran las bolas, y detrás de ellos no las lanza.
        let mut c = nuevo((7, 2));
        lanzar(&mut c, &t);
        for fila in 0..t.filas {
            t.bloqueados[fila * t.columnas + 20] = true;
        }
        for _ in 0..500 {
            c.avanzar(DT, yo, false, &t);
        }
        assert_eq!((c.vida, c.bolas.len()), (100, 0));
    }

    #[test]
    fn se_reparten_los_dos_tipos() {
        let mut t = Tablero::aleatorio(20, 20, 0, (10, 10));
        let config = Config {
            enemigos: 4,
            hechiceros: 3,
            ..Config::default()
        };
        let c = Combate::new(&config, &mut t, (10, 10));
        let magos = c.enemigos.iter().filter(|e| e.hechicero).count();
        assert_eq!((c.vivos(), magos), (7, 3));
        assert!(c.enemigos.iter().all(|e| e.parte_de_vida() == 1.0));
    }

    #[test]
    fn el_muerto_desaparece_a_los_tres_segundos() {
        let (mut c, t) = campo(9, 1, &[(1, 0)]);
        atacar(&mut c, &t, Tipo::Poder, (0, 0));
        let mut lleva = 0.0;
        while !c.enemigos.is_empty() {
            assert!(c.activo() && lleva < 4.0);
            c.avanzar(DT, (0, 0), false, &t);
            lleva += DT;
        }
        assert!((lleva - 3.0).abs() < 0.05, "{lleva}");
        assert_eq!(c.vida, VIDA_JUGADOR, "un muerto no golpea");
    }

    #[test]
    fn se_gana_al_caer_el_ultimo_enemigo() {
        let (mut c, t) = campo(9, 1, &[(1, 0), (8, 0)]);
        let pasar = |c: &mut Combate, segundos: f32| {
            for _ in 0..(segundos / DT) as usize {
                c.avanzar(DT, (0, 0), true, &t);
            }
        };
        atacar(&mut c, &t, Tipo::Poder, (0, 0));
        pasar(&mut c, 5.0);
        assert_eq!(c.resultado(), None, "queda uno");
        c.enemigos[0].pos = (1, 0);
        atacar(&mut c, &t, Tipo::Poder, (0, 0));
        pasar(&mut c, 0.8);
        assert_eq!(c.resultado(), None, "se le ve caer");
        pasar(&mut c, 0.4);
        assert_eq!(c.resultado(), Some(Final::Victoria));
        assert_eq!(c.caida(Key::Left), None, "quien gana sigue en pie");
        // El último cuerpo también desaparece.
        assert!(!c.enemigos.is_empty());
        pasar(&mut c, 2.5);
        assert!(c.enemigos.is_empty() && !c.activo());
        // Sin enemigos no se gana.
        let (mut c, _) = campo(9, 1, &[]);
        pasar(&mut c, 5.0);
        assert_eq!(c.resultado(), None);
    }

    #[test]
    fn el_enemigo_se_acerca_rodeando_muros_y_golpea() {
        let (mut c, mut t) = campo(5, 3, &[(4, 0)]);
        // Un muro en medio, con paso solo por abajo.
        t.bloqueados[2] = true;
        t.bloqueados[5 + 2] = true;
        let jugador = (0, 0);
        let mut golpes = vec![];
        for paso in 0..1000 {
            let antes = c.vida;
            c.avanzar(DT, jugador, false, &t);
            let e = &c.enemigos[0];
            assert!(!t.bloqueado(e.pos) && e.pos != jugador);
            if c.vida < antes {
                assert_eq!(antes - c.vida, 5);
                golpes.push(paso as f32 * DT);
            }
        }
        let (col, fila) = c.enemigos[0].pos;
        assert_eq!(col + fila, 1, "acaba al lado");
        // Unos siete pasos hasta llegar, y luego un golpe cada poco más de un segundo.
        assert!((2.5..4.5).contains(&golpes[0]), "{golpes:?}");
        for par in golpes.windows(2) {
            assert!((1.1..1.4).contains(&(par[1] - par[0])), "{golpes:?}");
        }
    }

    #[test]
    fn en_cuadros_pequenos_golpea_y_persigue_a_las_mismas_distancias() {
        let grande = Tablero::aleatorio(12, 5, 0, (0, 0));
        let t = grande.dividido(5);
        let yo = t.cuadro_central((2, 2));
        assert_eq!(yo, (12, 12));
        let (mut c, _) = campo(1, 1, &[]);
        c.con_enemigos = true;
        // A 1, a 1,4 un poco al lado, a 1,6 y a 1 por el costado.
        let blancos = [(17, 12), (19, 14), (20, 12), (12, 17)];
        c.enemigos = blancos.map(Enemigo::new).to_vec();
        atacar(&mut c, &t, Tipo::Punos, yo);
        assert_eq!(vidas(&c), [40, 40, 50, 50]);
        // La onda mata a seis huecos y medio, y no más allá.
        c.enemigos = [(44, 13), (46, 12)].map(Enemigo::new).to_vec();
        atacar(&mut c, &t, Tipo::Poder, yo);
        assert_eq!(vidas(&c), [0, 50]);
        // En diagonal, igual de lejos.
        c.enemigos = [(22, 22), (17, 7)].map(Enemigo::new).to_vec();
        let accion = {
            let mut a = crate::atacar(Tipo::Poder, (12, 12), Key::PageDown, &t);
            a.pasar(1.25);
            a
        };
        c.golpear(&accion, yo, Key::PageDown, &t);
        assert_eq!(vidas(&c), [0, 50]);

        // Uno se acerca, sin montarse encima, a la velocidad de siempre.
        c.enemigos = vec![Enemigo::new((42, 12))];
        let mut lleva = 0.0;
        while c.vida == VIDA_JUGADOR {
            c.avanzar(DT, yo, false, &t);
            assert!(t.distancia(c.enemigos[0].pos, yo) >= JUNTO - 0.21);
            lleva += DT;
            assert!(lleva < 5.0);
        }
        // Cinco huecos o algo menos a 0,4 s cada uno, y el golpe.
        assert!((1.9..2.7).contains(&lleva), "{lleva}");
    }

    #[test]
    fn atacan_de_dos_en_dos_y_otro_releva_al_que_muere() {
        for n in [1, 5] {
            let t = Tablero::aleatorio(5, 5, 0, (0, 0)).dividido(n);
            let yo = t.cuadro_central((2, 2));
            let (mut c, _) = campo(1, 1, &[]);
            let sitios = [(1, 2), (3, 2), (2, 1), (2, 3), (1, 1), (3, 3)];
            c.enemigos = sitios.map(|s| Enemigo::new(t.cuadro_central(s))).to_vec();
            // Devuelve quiénes han golpeado, por su sitio.
            let pelear = |c: &mut Combate, segundos: f32| {
                let mut quienes = std::collections::BTreeSet::new();
                for _ in 0..(segundos / DT) as usize {
                    c.avanzar(DT, yo, false, &t);
                    let golpean = (c.enemigos.iter())
                        .filter(|e| matches!(e.estado, Estado::Golpeando(..)))
                        .map(|e| e.pos);
                    let golpean: Vec<_> = golpean.collect();
                    assert!(golpean.len() <= 2, "{golpean:?}");
                    quienes.extend(golpean);
                }
                quienes
            };
            let primeros = pelear(&mut c, 5.0);
            assert_eq!(primeros.len(), 2, "siempre los mismos dos: {primeros:?}");
            // Dos cada 1,2 s, aunque haya seis alrededor.
            let perdida = VIDA_JUGADOR - c.vida;
            assert!((35..=45).contains(&perdida), "{perdida}");
            let caido = c.enemigos.iter_mut().find(|e| e.turno).unwrap();
            let sitio = caido.pos;
            (caido.vida, caido.estado) = (0, Estado::Muerto(0.0));
            let despues = pelear(&mut c, 2.0);
            assert!(!despues.contains(&sitio));
            assert_eq!(despues.len(), 2, "otro ocupa su lugar: {despues:?}");
            // Con otro límite.
            for limite in [0, 1] {
                c.atacantes = limite;
                c.enemigos = sitios.map(|s| Enemigo::new(t.cuadro_central(s))).to_vec();
                assert_eq!(pelear(&mut c, 3.0).len(), limite);
            }
        }
    }

    #[test]
    fn la_onda_gasta_energia_que_se_recupera_sola() {
        let (mut c, t) = campo(9, 1, &[(8, 0)]);
        assert!(!c.activo());
        assert!(c.gastar_onda() && c.gastar_onda());
        assert!(!c.gastar_onda(), "solo hay para dos seguidas");
        assert!(c.energia == 0.0 && c.activo());
        let esperar = |c: &mut Combate| {
            let mut lleva = 0.0;
            while !c.puede_onda() {
                c.avanzar(DT, (0, 0), true, &t);
                lleva += DT;
            }
            lleva
        };
        assert!((esperar(&mut c) - 5.0).abs() < 0.05);
        assert!(c.gastar_onda());
        for _ in 0..600 {
            c.avanzar(DT, (0, 0), true, &t);
        }
        assert_eq!(c.energia, ENERGIA, "no pasa del máximo");
        // Sin coste no se acaba nunca.
        c.coste_onda = 0.0;
        c.energia = 0.0;
        assert!(c.gastar_onda() && c.gastar_onda());
    }

    #[test]
    fn se_gana_al_abrir_todos_los_cofres_aunque_queden_enemigos() {
        let mut t = Tablero::aleatorio(20, 3, 0, (0, 0)).dividido(5);
        let config = Config {
            cofres: 2,
            enemigos: 1,
            ..Config::default()
        };
        let t_inicio = t.cuadro_central((0, 0));
        let mut c = Combate::new(&config, &mut t, t_inicio);
        // Un cuadro desde el que se abre cada uno, sin abrir el otro.
        let junto = |cofre: &Cofre| {
            let cuadros = (0..t.bloqueados.len()).map(|i| (i % t.columnas, i / t.columnas));
            cuadros
                .filter(|q| !t.bloqueado(*q))
                .find(|q| cofre.al_lado(*q, &t))
                .unwrap()
        };
        let sitios: Vec<_> = c.cofres.iter().map(junto).collect();
        assert!(c.cofres.iter().all(|c| c.hueco.0 + c.hueco.1 >= 4));
        // Quien está en el hueco del cofre es siempre el cofre.
        assert!(c.enemigos.iter().all(|e| !t.bloqueado(e.pos)));
        let pasar = |c: &mut Combate, sitio, aire| {
            for _ in 0..100 {
                c.avanzar(DT, sitio, aire, &t);
            }
        };
        // Acabar con los enemigos no basta.
        c.enemigos.clear();
        pasar(&mut c, t_inicio, false);
        assert_eq!((c.resultado(), c.abiertos()), (None, 0));
        c.enemigos = vec![Enemigo::new((8, 2))];
        pasar(&mut c, sitios[0], true);
        assert_eq!(c.abiertos(), 0, "por el aire no se abre");
        c.avanzar(DT, sitios[0], false, &t);
        assert_eq!((c.resultado(), c.abiertos()), (None, 1));
        c.avanzar(DT, sitios[1], false, &t);
        assert_eq!((c.resultado(), c.abiertos()), (None, 2));
        let vida = c.vida;
        pasar(&mut c, sitios[1], false);
        assert_eq!(c.resultado(), Some(Final::Victoria));
        assert_eq!((c.vivos(), c.vida), (1, vida));
        assert!(!c.activo() || c.energia < ENERGIA);
    }

    #[test]
    fn los_cofres_y_la_comida_devuelven_vida() {
        let mut t = Tablero::aleatorio(20, 3, 0, (0, 0)).dividido(5);
        let inicio = t.cuadro_central((0, 0));
        let config = Config {
            cofres: 1,
            enemigos: 1,
            objetos: 4,
            ..Config::default()
        };
        let mut c = Combate::new(&config, &mut t, inicio);
        c.enemigos.clear();
        assert_eq!(c.objetos.len(), 4);
        assert!(c.objetos.iter().all(|o| o.hueco != c.cofres[0].hueco));
        let sobre = |o: &Objeto| t.cuadro_central(o.hueco);
        let (uno, dos) = (sobre(&c.objetos[0]), sobre(&c.objetos[1]));
        // Con la vida completa se queda donde está, y saltando no se recoge.
        c.avanzar(DT, uno, false, &t);
        c.vida = 50;
        c.avanzar(DT, uno, true, &t);
        assert_eq!((c.vida, c.objetos.len()), (50, 4));
        c.avanzar(DT, uno, false, &t);
        assert_eq!((c.vida, c.objetos.len()), (55, 3));
        assert_eq!(c.curado, Some((5, 0.0)));
        c.avanzar(DT, uno, false, &t);
        assert_eq!(c.vida, 55, "solo una vez");
        // Nunca pasa del máximo.
        c.vida = 98;
        c.avanzar(DT, dos, false, &t);
        assert_eq!((c.vida, c.curado), (100, Some((2, 0.0))));
        // El cofre da más, y solo al abrirse.
        let junto = (0..t.bloqueados.len())
            .map(|i| (i % t.columnas, i / t.columnas))
            .find(|q| !t.bloqueado(*q) && c.cofres[0].al_lado(*q, &t))
            .unwrap();
        c.objetos.clear();
        c.vida = 30;
        for _ in 0..200 {
            c.avanzar(DT, junto, false, &t);
        }
        assert_eq!((c.vida, c.curado), (50, None));
        // Sin enemigos no hay comida.
        let config = Config {
            enemigos: 0,
            ..config
        };
        assert!(Combate::new(&config, &mut t, inicio).objetos.is_empty());
    }

    #[test]
    fn los_cuerpos_se_apartan_y_un_muro_protege() {
        let mut grande = Tablero::aleatorio(3, 3, 0, (0, 0));
        grande.bloqueados[4] = true;
        let t = grande.dividido(5);
        let (mut c, _) = campo(1, 1, &[]);
        c.enemigos = vec![Enemigo::new((7, 2))];
        assert!(!c.estorba((3, 2), (4, 2), &t));
        assert!(c.estorba((4, 2), (5, 2), &t));
        // Si ya está demasiado cerca, puede alejarse.
        assert!(!c.estorba((5, 2), (4, 2), &t));
        // Pegados al muro por los dos lados: no se dan.
        assert!(!a_tiro((4, 7), Key::Right, (10, 7), &t));
        assert!(!a_tiro((7, 4), Key::PageDown, (10, 7), &t));
    }

    #[test]
    fn no_golpea_a_quien_salta_ni_persigue_de_lejos() {
        let (mut c, t) = campo(30, 1, &[(1, 0), (20, 0)]);
        for _ in 0..500 {
            c.avanzar(DT, (0, 0), true, &t);
        }
        assert_eq!(c.vida, VIDA_JUGADOR);
        assert_eq!(c.enemigos[1].pos, (20, 0));
    }

    #[test]
    fn los_enemigos_no_se_pisan_y_acaban_con_el_personaje() {
        let (mut c, t) = campo(5, 5, &[(0, 0), (1, 0), (0, 1), (4, 4), (4, 3), (3, 4)]);
        let mut lleva = 0;
        while !c.terminada() {
            c.avanzar(DT, (2, 2), false, &t);
            let mut huecos: Vec<_> = c.enemigos.iter().map(|e| e.pos).collect();
            huecos.sort();
            huecos.dedup();
            assert_eq!(huecos.len(), 6);
            lleva += 1;
            assert!(lleva < 5000);
        }
        assert_eq!(c.vida, 0);
        // Con la partida acabada, cae y se queda en el suelo.
        for _ in 0..100 {
            c.avanzar(DT, (2, 2), false, &t);
        }
        assert_eq!(c.caida(Key::Left), Some((8, 9)));
    }
}
