//! Vista 3D del juego.

use crate::accion::{Accion, Combinacion, Tipo};
use crate::antorchas::Antorchas;
use crate::combate::{AVISO, Combate, ENERGIA, Enemigo, Final, VIDA_JUGADOR};
use crate::escena::{Camara, Efecto, Escena, Figura, Vista, opciones};
use crate::minimapa;
use crate::niebla::Niebla;
use crate::personaje::{Ritmo, fotograma, fotograma_salto};
use crate::{
    Config, Mapa, RANGO_INCLINACION, ROSA, Tablero, Teclado, atacar, centro, color_energia,
    color_vida, dar_paso, hacia, postura, redondear, saltar,
};
use eframe::egui::{
    self, Align2, CentralPanel, Color32, Event, FontId, Frame, Rect, RichText, Sense,
    ViewportBuilder, ViewportCommand, vec2,
};
use minifb::Key;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Huecos que se ven a lo alto al empezar en un panel grande.
const HUECOS_VISIBLES: f32 = 18.0;
/// Velocidad mínima, en huecos por segundo, a la que se desliza el cubo.
const DESLIZAMIENTO: f32 = 14.0;

/// Lo que dura la animación de andar tras un movimiento, y lo que hay que llevar
/// moviéndose para empezar a correr.
const PASO: Duration = Duration::from_millis(220);
const ARRANCAR: Duration = Duration::from_millis(400);

/// Segundos que dura un salto.
const SALTO: f32 = 0.45;

/// Segundos que se anuncia el mapa al empezarlo, si hay varios.
const ANUNCIO: f32 = 2.5;

/// Salto en el aire.
struct Salto {
    desde: [f32; 2],
    /// Parte recorrida, de 0 a 1.
    parte: f32,
}

pub struct Juego {
    /// Los que se juegan, uno tras otro, y el puesto del actual.
    mapas: Vec<Mapa>,
    actual: usize,
    /// Segundos que quedan de anunciarlo.
    anuncio: f32,
    config: Config,
    tablero: Tablero,
    /// El panel dividido en cuadros, que es por donde se mueven los personajes. En él también
    /// bloquean los cofres.
    fino: Tablero,
    /// Cuadro en el que está.
    pos: (usize, usize),
    teclado: Teclado,
    /// Dónde se ve el cubo, en huecos, y los cuadros por los que aún tiene que pasar.
    cubo: [f32; 2],
    camino: VecDeque<(usize, usize)>,
    /// Cuadro en el que cae el salto pendiente, que va detrás del camino.
    caida: Option<(usize, usize)>,
    salto: Option<Salto>,
    /// Golpe o poder en curso; empieza al llegar al final del camino.
    accion: Option<Accion>,
    combinacion: Combinacion,
    combate: Combate,
    niebla: Niebla,
    antorchas: Antorchas,
    /// Teclas atendidas que esperan a que termine un salto o una acción.
    por_hacer: VecDeque<Key>,
    /// Hacia dónde mira en el panel, sin contar el giro de la cámara.
    mirada: Key,
    /// Desde cuándo está quieto o moviéndose, y hasta cuándo dura el último paso.
    desde: Instant,
    anda_hasta: Option<Instant>,
    /// Se crea al conocer el tamaño de la ventana.
    camara: Option<Camara>,
    escena: Escena,
}

/// Flecha que corresponde en el panel, según lo girada que esté la cámara: arriba
/// siempre aleja el cubo de quien mira.
pub(crate) fn orientar(tecla: Key, cuadrante: usize) -> Key {
    match ROSA.iter().position(|t| *t == tecla) {
        Some(i) => ROSA[(i + 2 * cuadrante) % 8],
        None => tecla,
    }
}

impl Juego {
    fn new(mapas: Vec<Mapa>) -> Self {
        let Mapa { config, tablero } = mapas[0].clone();
        let mut fino = tablero.dividido(config.divisiones);
        let pos = fino.cuadro_central(centro(config.columnas, config.filas));
        Self {
            combate: Combate::new(&config, &mut fino, pos),
            niebla: Niebla::new(config.vision, &tablero),
            antorchas: Antorchas::new(config.antorchas, &tablero),
            teclado: Teclado::new(config.velocidad, config.divisiones),
            cubo: fino.lugar(pos),
            camino: VecDeque::new(),
            caida: None,
            salto: None,
            accion: None,
            combinacion: Combinacion::default(),
            por_hacer: VecDeque::new(),
            mirada: Key::Down,
            desde: Instant::now(),
            anda_hasta: None,
            camara: None,
            escena: Escena::default(),
            anuncio: ANUNCIO,
            actual: 0,
            mapas,
            config,
            tablero,
            fino,
            pos,
        }
    }

    /// Si se acaba de ganar en un mapa y queda alguno por jugar.
    fn queda_otro(&self) -> bool {
        self.combate.resultado() == Some(Final::Victoria) && self.actual + 1 < self.mapas.len()
    }

    /// Cambia el mapa por el siguiente; después del último va el primero.
    fn siguiente_mapa(&mut self) {
        self.actual = (self.actual + 1) % self.mapas.len();
        Mapa {
            config: self.config,
            tablero: self.tablero,
        } = self.mapas[self.actual].clone();
        self.teclado = Teclado::new(self.config.velocidad, self.config.divisiones);
        // Puede tener otro tamaño y otra inclinación.
        self.camara = None;
        self.anuncio = ANUNCIO;
        self.reiniciar();
    }

    /// Lo que toca al continuar: repetir el mapa o, si se han ganado todos, volver al primero.
    fn continuar(&mut self) {
        if self.mapas.len() > 1 && self.combate.resultado() == Some(Final::Victoria) {
            self.siguiente_mapa();
        } else {
            self.reiniciar();
        }
    }

    /// Empieza otra partida en el mismo panel, con la cámara como estaba.
    fn reiniciar(&mut self) {
        // Sin los cofres de la partida anterior.
        self.fino = self.tablero.dividido(self.config.divisiones);
        let inicio = centro(self.config.columnas, self.config.filas);
        self.pos = self.fino.cuadro_central(inicio);
        self.cubo = self.fino.lugar(self.pos);
        self.combate = Combate::new(&self.config, &mut self.fino, self.pos);
        self.niebla = Niebla::new(self.config.vision, &self.tablero);
        self.antorchas = Antorchas::new(self.config.antorchas, &self.tablero);
        self.combinacion = Combinacion::default();
        self.mirada = Key::Down;
        self.parar();
    }

    /// Deja lo que estuviera haciendo y olvida las teclas pendientes.
    fn parar(&mut self) {
        self.camino.clear();
        self.por_hacer.clear();
        self.teclado.vaciar();
        (self.caida, self.salto, self.accion) = (None, None, None);
        self.anda_hasta = None;
        self.desde = Instant::now();
    }

    /// Atiende las teclas y mueve el cubo. Devuelve si hay que cerrar.
    fn teclas(&mut self, ui: &egui::Ui, ahora: Instant) -> bool {
        let (eventos, con_foco) = ui.input(|i| (i.events.clone(), i.focused));
        let mut cerrar = false;
        for evento in eventos {
            let Event::Key { key, pressed, .. } = evento else {
                continue;
            };
            let tecla = match key {
                egui::Key::ArrowLeft => Key::Left,
                egui::Key::ArrowRight => Key::Right,
                egui::Key::ArrowUp => Key::Up,
                egui::Key::ArrowDown => Key::Down,
                egui::Key::Space => Key::Space,
                egui::Key::Z => Key::Z,
                egui::Key::X => Key::X,
                egui::Key::Num1 => Key::Key1,
                egui::Key::Num2 => Key::Key2,
                egui::Key::Escape => {
                    cerrar |= pressed;
                    continue;
                }
                _ => continue,
            };
            self.teclado.cambiar(tecla, pressed, ahora);
        }
        if !con_foco {
            self.teclado.soltar_todo();
        }
        if self.combate.terminada() {
            let pulsadas = self.teclado.movimientos(ahora);
            if pulsadas.contains(&Key::Key1) {
                self.continuar();
            }
            return cerrar || pulsadas.contains(&Key::Key2);
        }
        let cuadrante = self.camara.as_ref().map_or(0, Camara::cuadrante);
        // Ni en el aire ni a mitad de un golpe se cambia de rumbo: lo que se pulse espera.
        if self.ocupado() {
            self.teclado.olvidar_antiguas(&mut self.por_hacer);
        } else {
            self.por_hacer.extend(self.teclado.movimientos(ahora));
        }
        while !self.ocupado()
            && let Some(tecla) = self.por_hacer.pop_front()
        {
            match tecla {
                Key::Space => {
                    let sobre_muros = self.config.saltar_muros;
                    let ocupado = |hasta| self.combate.estorba(self.pos, hasta, &self.fino);
                    self.pos = saltar(self.pos, self.mirada, &self.fino, sobre_muros, ocupado);
                    self.caida = Some(self.pos);
                    continue;
                }
                // Sin energía no hay onda: ni siquiera se empieza a cargar.
                Key::X if !self.combate.gastar_onda() => continue,
                Key::Z | Key::X => {
                    let tipo = match tecla {
                        Key::X => Tipo::Poder,
                        _ => self.combinacion.golpe(ahora),
                    };
                    self.combate.nuevo_ataque();
                    self.accion = Some(atacar(tipo, self.pos, self.mirada, &self.fino));
                    continue;
                }
                Key::Key1 | Key::Key2 => continue,
                _ => {}
            }
            // Aunque haya un muro, se vuelve hacia él.
            let ocupado = |hasta| self.combate.estorba(self.pos, hasta, &self.fino);
            let destino;
            (self.mirada, destino) =
                dar_paso(self.pos, orientar(tecla, cuadrante), &self.fino, ocupado);
            if destino != self.pos {
                if self.anda_hasta.is_none() {
                    self.desde = ahora;
                }
                self.anda_hasta = Some(ahora + PASO);
                self.pos = destino;
                self.camino.push_back(destino);
            }
        }
        cerrar
    }

    /// Si está saltando, golpeando o lanzando el poder.
    fn ocupado(&self) -> bool {
        self.caida.is_some() || self.accion.is_some()
    }

    /// Punto que queda a cierta distancia del cubo hacia donde mira.
    fn delante(&self, distancia: f32) -> [f32; 2] {
        hacia(self.cubo, self.mirada, distancia)
    }

    /// Hacia dónde se le ve mirar en la pantalla.
    fn mirada_en_pantalla(&self) -> Key {
        let cuadrante = self.camara.as_ref().map_or(0, Camara::cuadrante);
        orientar(self.mirada, 4 - cuadrante)
    }

    /// Fotograma que toca, según lo que hace y desde dónde se le mira.
    fn fotograma(&mut self, ahora: Instant) -> (usize, usize) {
        if self.camino.is_empty() && self.anda_hasta.is_some_and(|hasta| ahora >= hasta) {
            self.anda_hasta = None;
            self.desde = ahora;
        }
        let lleva = ahora.saturating_duration_since(self.desde);
        let mirada = postura(self.mirada_en_pantalla());
        if let Some(caida) = self.combate.caida(mirada) {
            return caida;
        }
        if let Some(accion) = self.accion.as_ref().filter(|_| self.camino.is_empty()) {
            return accion.fotograma(mirada);
        }
        if let Some(salto) = &self.salto {
            return fotograma_salto(mirada, salto.parte);
        }
        let ritmo = match self.anda_hasta {
            None => Ritmo::Quieto,
            Some(_) if lleva < ARRANCAR => Ritmo::Andando,
            Some(_) => Ritmo::Corriendo,
        };
        fotograma(mirada, ritmo, lleva.as_secs_f32())
    }

    /// Desliza el cubo cuadro a cuadro, para que nunca atraviese la esquina de un muro.
    fn deslizar(&mut self, segundos: f32) {
        let velocidad = DESLIZAMIENTO.max(self.config.velocidad as f32 * 1.2);
        // Si se acumulan movimientos, acelera para no quedarse atrás.
        let mut queda = segundos
            * velocidad
            * (self.camino.len() as f32 / self.config.divisiones as f32).max(1.0);
        while let Some(&cuadro) = self.camino.front() {
            let destino = self.fino.lugar(cuadro);
            let (dx, dz) = (destino[0] - self.cubo[0], destino[1] - self.cubo[1]);
            let falta = dx.hypot(dz);
            if falta > queda {
                self.cubo[0] += dx / falta * queda;
                self.cubo[1] += dz / falta * queda;
                return;
            }
            self.cubo = destino;
            self.camino.pop_front();
            queda -= falta;
        }
        self.volar(segundos);
        if let Some(accion) = &mut self.accion {
            let fin = accion.pasar(segundos);
            (self.combate).golpear(accion, self.pos, self.mirada, &self.fino);
            if fin {
                self.accion = None;
            }
        }
    }

    /// Avanza el salto, si lo hay.
    fn volar(&mut self, segundos: f32) {
        let Some(caida) = self.caida else {
            return;
        };
        let hasta = self.fino.lugar(caida);
        let salto = self.salto.get_or_insert(Salto {
            desde: self.cubo,
            parte: 0.0,
        });
        salto.parte += segundos / SALTO;
        if salto.parte >= 1.0 {
            self.cubo = hasta;
            self.caida = None;
            self.salto = None;
            return;
        }
        self.cubo =
            std::array::from_fn(|i| salto.desde[i] + (hasta[i] - salto.desde[i]) * salto.parte);
    }

    /// Altura sobre el suelo: una parábola que, si se pueden saltar, libra los
    /// muros con holgura.
    fn altura(&self) -> f32 {
        let cima = match self.config.saltar_muros {
            true => (self.config.altura_muros as f32 * 1.4).max(0.9),
            false => 0.9,
        };
        (self.salto.as_ref()).map_or(0.0, |s| cima * 4.0 * s.parte * (1.0 - s.parte))
    }

    fn mostrar(&mut self, ui: &mut egui::Ui) {
        let ahora = Instant::now();
        if self.teclas(ui, ahora) {
            cerrar_ventana(ui.ctx());
        }
        let segundos = ui.input(|i| i.stable_dt).min(0.1);
        self.deslizar(segundos);
        let seguia = !self.combate.terminada();
        let en_el_aire = self.caida.is_some();
        (self.combate).avanzar(segundos, self.pos, en_el_aire, &self.fino);
        self.anuncio = (self.anuncio - segundos).max(0.0);
        if self.queda_otro() {
            self.siguiente_mapa();
        } else if seguia && self.combate.terminada() {
            self.parar();
            self.cubo = self.fino.lugar(self.pos);
        }
        let cuadrante = self.camara.as_ref().map_or(0, Camara::cuadrante);
        let hueco = self.fino.hueco(self.pos);
        self.niebla.mirar(hueco, &self.tablero);
        (self.antorchas).pasar(hueco, &self.tablero, &mut self.niebla);
        let aclarando = self.niebla.aclarar(segundos);
        let enemigos: Vec<Figura> = (self.combate.enemigos.iter())
            .filter(|e| self.niebla.a_la_vista(self.fino.hueco(e.pos)))
            .map(|e| Figura {
                hechicero: e.hechicero,
                sitio: self.fino.en_huecos(e.sitio()),
                fotograma: e.fotograma(orientar(e.mirada, 4 - cuadrante), self.combate.reloj),
                visible: e.visible(),
            })
            .collect();

        let mut bolas = self.combate.bolas(&self.fino);
        bolas.retain(|b| self.niebla.a_la_vista(redondear(b.sitio)));

        let fotograma = self.fotograma(ahora);
        let altura = self.altura();
        let accion = self.accion.filter(|_| self.camino.is_empty());
        let cubo = self.delante(accion.map_or(0.0, |a| a.impulso()));
        let onda = accion.and_then(|a| a.onda(self.mirada_en_pantalla()));
        let efecto = onda.map(|onda| Efecto {
            sitio: self.delante(onda.distancia),
            onda,
        });

        let zona = ui.max_rect();
        let raton = ui.allocate_rect(zona, Sense::drag());
        let camara = self.camara.get_or_insert_with(|| {
            let mut camara = Camara::new(&self.config);
            // Un panel pequeño se ve entero; en uno grande, la cámara sigue al cubo.
            let total = camara.distancia_total(zona, &self.config);
            camara.distancia = total.min(HUECOS_VISIBLES * 1.2);
            camara
        });
        if raton.dragged() {
            camara.girar(raton.drag_delta(), RANGO_INCLINACION);
        }
        let total = camara.distancia_total(zona, &self.config);
        let rueda = ui.input(|i| i.smooth_scroll_delta().y);
        camara.acercar(rueda, total);
        // De lejos mira al centro del panel; al acercarse, cada vez más al cubo.
        let cerca = ((total - camara.distancia) / (total * 0.25)).clamp(0.0, 1.0);
        let medio = [self.config.columnas, self.config.filas].map(|n| n as f32 / 2.0);
        camara.objetivo =
            std::array::from_fn(|i| medio[i] + (self.cubo[i] + 0.5 - medio[i]) * cerca);

        let vista = Vista {
            config: &self.config,
            tablero: &self.tablero,
            divisiones: self.config.divisiones,
            camara,
            cubo,
            altura,
            fotograma,
            visible: self.combate.visible(),
            efecto,
            enemigos: &enemigos,
            senalado: None,
            despejar: true,
            niebla: Some(&self.niebla),
            antorchas: &self.antorchas.lista,
            cofres: &self.combate.cofres,
            objetos: &self.combate.objetos,
            bolas: &bolas,
            reloj: self.combate.reloj,
        };
        self.escena.dibujar(ui, zona, &vista);
        self.marcadores(ui, zona);
        if self.config.minimapa {
            let a_la_vista =
                |e: &&Enemigo| e.vivo() && self.niebla.a_la_vista(self.fino.hueco(e.pos));
            minimapa::dibujar(
                &ui.painter_at(zona),
                zona,
                &self.tablero,
                &self.niebla,
                cuadrante,
                &self.combate.cofres,
                &self.combate.objetos,
                (self.cubo, self.mirada),
                (self.combate.enemigos.iter())
                    .filter(a_la_vista)
                    .map(|e| (self.fino.en_huecos(e.sitio()), e.hechicero)),
            );
        }
        if let Some(resultado) = self.combate.resultado() {
            self.fin_de_partida(ui, resultado);
        }
        // Solo se repinta sin parar mientras algo se mueve.
        if self.anda_hasta.is_some()
            || self.ocupado()
            || self.combate.activo()
            || aclarando
            || self.mapas.len() > 1 && self.anuncio > 0.0
            || !self.por_hacer.is_empty()
            || self.teclado.pendiente()
        {
            ui.ctx().request_repaint();
        } else if self.antorchas.alguna_encendida() {
            // Las llamas se mueven, pero no hace falta que vayan tan fluidas.
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        } else {
            // Quieto, solo respira.
            ui.ctx().request_repaint_after(Duration::from_millis(300));
        }
    }
}

/// Pide cerrar la ventana, y otro repintado, que es cuando se cierra de verdad.
fn cerrar_ventana(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Close);
    ctx.request_repaint();
}

/// Un texto con su barra debajo.
fn marcador(pintor: &egui::Painter, esquina: egui::Pos2, texto: String, parte: f32, color: u32) {
    let letra = FontId::proportional(16.0);
    pintor.text(esquina, Align2::LEFT_TOP, texto, letra, Color32::WHITE);
    let ancha = Rect::from_min_size(esquina + vec2(0.0, 24.0), vec2(200.0, 10.0));
    barra(pintor, ancha, parte, color);
}

/// Barra con una parte llena, de ese color.
fn barra(pintor: &egui::Painter, zona: Rect, parte: f32, color: u32) {
    let [_, r, g, b] = color.to_be_bytes();
    pintor.rect_filled(zona.expand(1.0), 1.0, Color32::from_black_alpha(190));
    let llena = Rect::from_min_size(zona.min, vec2(zona.width() * parte, zona.height()));
    pintor.rect_filled(llena, 1.0, Color32::from_rgb(r, g, b));
}

impl Juego {
    /// La vida de cada enemigo sobre su cabeza, y la vida y la energía del personaje en una
    /// esquina.
    fn marcadores(&self, ui: &egui::Ui, zona: Rect) {
        let Some(camara) = &self.camara else {
            return;
        };
        let pintor = ui.painter_at(zona);
        let a_la_vista = |e: &&Enemigo| e.vivo() && self.niebla.a_la_vista(self.fino.hueco(e.pos));
        for enemigo in self.combate.enemigos.iter().filter(a_la_vista) {
            let [x, z] = self.fino.en_huecos(enemigo.sitio());
            let cabeza = camara.sobre_figura([x + 0.5, 0.0, z + 0.5]);
            let punto = |dx: f32| camara.proyectar(zona, [cabeza[0] + dx, cabeza[1], cabeza[2]]);
            // Con la cámara girada, el ancho se mide igual en cualquier dirección.
            let hueco = (punto(0.5) - punto(-0.5)).length();
            let fondo =
                camara.proyectar(zona, [cabeza[0], cabeza[1], cabeza[2] + 1.0]) - punto(0.0);
            let ancho = hueco.max(fondo.length()) * 0.7;
            let barrita = Rect::from_center_size(punto(0.0), vec2(ancho, (ancho * 0.12).max(3.0)));
            let parte = enemigo.parte_de_vida();
            barra(&pintor, barrita, parte, color_vida(parte));
        }
        if let Some((vida, hace)) = self.combate.curado {
            // Sube desde su cabeza mientras se desvanece.
            let parte = hace / AVISO;
            let [x, z] = self.cubo;
            let cabeza = camara.sobre_figura([x + 0.5, self.altura(), z + 0.5]);
            let sitio = camara.proyectar(zona, cabeza) - vec2(0.0, 8.0 + 30.0 * parte);
            let letra = FontId::proportional(22.0);
            let (verde, negro) = (Color32::from_rgb(0x69, 0xF0, 0x6E), Color32::BLACK);
            let texto = format!("+{vida}");
            for (aparte, color) in [(vec2(1.5, 1.5), negro), (vec2(0.0, 0.0), verde)] {
                let color = color.gamma_multiply(1.0 - parte * parte);
                pintor.text(
                    sitio + aparte,
                    Align2::CENTER_BOTTOM,
                    &texto,
                    letra.clone(),
                    color,
                );
            }
        }
        let mut esquina = zona.min + vec2(14.0, 12.0);
        if self.config.rivales() > 0 {
            self.marcador_vida(&pintor, esquina);
            esquina.y += 42.0;
        }
        if self.config.coste_onda > 0 {
            let energia = self.combate.energia;
            let texto = format!("Energía {energia:.0} de {ENERGIA:.0}");
            let color = color_energia(self.combate.puede_onda());
            marcador(&pintor, esquina, texto, energia / ENERGIA, color);
            esquina.y += 42.0;
        }
        let total = self.combate.cofres.len();
        if total > 0 {
            let texto = format!("Tesoros {} de {total}", self.combate.abiertos());
            let letra = FontId::proportional(16.0);
            let oro = Color32::from_rgb(0xFF, 0xD5, 0x4F);
            pintor.text(esquina, Align2::LEFT_TOP, texto, letra, oro);
            esquina.y += 24.0;
        }
        if self.mapas.len() > 1 {
            let texto = format!("Mapa {} de {}", self.actual + 1, self.mapas.len());
            let letra = FontId::proportional(16.0);
            pintor.text(esquina, Align2::LEFT_TOP, &texto, letra, Color32::WHITE);
            if self.anuncio > 0.0 {
                // En grande al empezar; el último segundo se desvanece.
                let fuerza = self.anuncio.min(1.0);
                let sitio = zona.center_top() + vec2(0.0, zona.height() * 0.25);
                let letra = FontId::proportional(44.0);
                let blanco = Color32::WHITE.gamma_multiply(fuerza);
                let texto = pintor.layout_no_wrap(texto, letra, blanco);
                let caja = Align2::CENTER_CENTER.anchor_size(sitio, texto.size());
                let fondo = Color32::from_black_alpha((170.0 * fuerza) as u8);
                pintor.rect_filled(caja.expand2(vec2(22.0, 10.0)), 8.0, fondo);
                pintor.galley(caja.min, texto, blanco);
            }
        }
    }

    fn marcador_vida(&self, pintor: &egui::Painter, esquina: egui::Pos2) {
        let vida = self.combate.vida;
        let texto = format!(
            "Vida {vida} de {VIDA_JUGADOR}   Enemigos: {}",
            self.combate.vivos()
        );
        let parte = vida as f32 / VIDA_JUGADOR as f32;
        marcador(pintor, esquina, texto, parte, color_vida(parte));
    }

    fn fin_de_partida(&mut self, ui: &egui::Ui, resultado: Final) {
        let (mut continuar, mut cerrar) = (false, false);
        egui::Modal::new(egui::Id::unique("fin")).show(ui.ctx(), |ui| {
            ui.set_width(260.0);
            ui.vertical_centered(|ui| {
                let titulo = RichText::new(resultado.titulo()).size(38.0).strong();
                let [_, r, g, b] = resultado.color().to_be_bytes();
                ui.label(titulo.color(Color32::from_rgb(r, g, b)));
                ui.add_space(12.0);
                let boton = |texto| {
                    let texto = RichText::new(texto).size(18.0);
                    egui::Button::new(texto).min_size(vec2(230.0, 36.0))
                };
                continuar = ui.add(boton("1 - Continuar")).clicked();
                ui.add_space(6.0);
                cerrar = ui.add(boton("2 - Cerrar programa")).clicked();
            });
        });
        if continuar {
            self.continuar();
            ui.ctx().request_repaint();
        }
        if cerrar {
            cerrar_ventana(ui.ctx());
        }
    }
}

impl eframe::App for Juego {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| self.mostrar(ui));
    }
}

pub(crate) fn jugar(mapas: Vec<Mapa>) -> Result<(), String> {
    let (_, ancho, alto) = mapas[0].config.tamano_px()?;
    // En una ventana muy pequeña no se distinguiría nada.
    let tamano = [ancho.max(480) as f32, alto.max(480) as f32];
    let ventana = ViewportBuilder::default().with_inner_size(tamano);
    let mut juego = Juego::new(mapas);
    eframe::run_native(
        "Cuadrado",
        opciones(ventana),
        Box::new(move |cc| {
            let gl = cc.gl.as_ref().ok_or("no hay OpenGL")?;
            juego.escena.iniciar(gl)?;
            Ok(Box::new(juego))
        }),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mover;
    use eframe::egui::{Modifiers, RawInput};

    fn juego(columnas: usize, filas: usize, bloqueados: &[(usize, usize)]) -> Juego {
        let config = Config {
            columnas,
            filas,
            enemigos: 0,
            cofres: 0,
            objetos: 0,
            divisiones: 1,
            ..Config::default()
        };
        let mut tablero = Tablero::aleatorio(columnas, filas, 0, centro(columnas, filas));
        for (col, fila) in bloqueados {
            tablero.bloqueados[fila * columnas + col] = true;
        }
        Juego::new(vec![Mapa { config, tablero }])
    }

    fn pasar(ctx: &egui::Context, juego: &mut Juego, events: Vec<Event>) {
        let entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Default::default(), vec2(600.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut salida = ctx.run_ui(entrada, |ui| juego.mostrar(ui));
        salida.textures_delta.clear();
    }

    fn tecla(key: egui::Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn las_flechas_mueven_el_cubo_y_los_muros_lo_paran() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut j = juego(5, 5, &[(2, 0)]);
        // Pulsada y soltada en el mismo fotograma.
        for flecha in [ArrowUp, ArrowUp, ArrowLeft] {
            pasar(
                &ctx,
                &mut j,
                vec![tecla(flecha, true), tecla(flecha, false)],
            );
        }
        assert_eq!(j.pos, (1, 1)); // el segundo "arriba" choca con el muro
        for _ in 0..100 {
            pasar(&ctx, &mut j, vec![]);
        }
        assert_eq!(j.cubo, [1.0, 1.0]);
        assert!(j.camino.is_empty());
    }

    #[test]
    fn al_abrir_los_cofres_se_pasa_al_siguiente_mapa() {
        let mapa = |columnas, filas, divisiones| {
            let config = Config {
                columnas,
                filas,
                divisiones,
                enemigos: 0,
                cofres: 2,
                ..Config::default()
            };
            let tablero = Tablero::aleatorio(columnas, filas, 0, centro(columnas, filas));
            Mapa { config, tablero }
        };
        let ctx = egui::Context::default();
        // El segundo es más pequeño, y con otros cuadros.
        let mut j = Juego::new(vec![mapa(15, 11, 5), mapa(5, 7, 3)]);
        let ganar = |j: &mut Juego| {
            j.combate.cofres.iter_mut().for_each(|c| c.abierto = true);
            j.pos = (0, 0);
            for _ in 0..200 {
                pasar(&ctx, j, vec![]);
            }
        };
        let pulsar = |j: &mut Juego| {
            let uno = egui::Key::Num1;
            pasar(&ctx, j, vec![tecla(uno, true), tecla(uno, false)]);
        };
        pasar(&ctx, &mut j, vec![]);
        ganar(&mut j);
        // Sin preguntar nada, y todo es del mapa nuevo.
        assert_eq!((j.actual, j.combate.resultado()), (1, None));
        assert_eq!((j.tablero.columnas, j.fino.columnas), (5, 15));
        assert_eq!((j.pos, j.cubo), ((7, 10), [2.0, 3.0]));
        assert_eq!((j.combate.cofres.len(), j.combate.abiertos()), (2, 0));
        // Si se pierde, se repite este.
        j.combate.vida = 0;
        for _ in 0..400 {
            pasar(&ctx, &mut j, vec![]);
        }
        assert_eq!(j.combate.resultado(), Some(Final::Derrota));
        pulsar(&mut j);
        assert_eq!((j.actual, j.combate.resultado()), (1, None));
        // Tras el último, victoria; y al continuar, otra vez el primero.
        ganar(&mut j);
        assert_eq!(j.combate.resultado(), Some(Final::Victoria));
        assert_eq!(j.actual, 1);
        pulsar(&mut j);
        assert_eq!((j.actual, j.combate.resultado()), (0, None));
        assert_eq!(j.tablero.columnas, 15);
    }

    #[test]
    fn el_cubo_se_desliza_sin_cortar_esquinas() {
        let mut j = juego(5, 5, &[]);
        j.camino = [(3, 2), (3, 3), (4, 3)].into();
        for _ in 0..200 {
            j.deslizar(0.004);
            let fuera = j.cubo.iter().filter(|c| c.fract() != 0.0).count();
            assert!(fuera <= 1, "en diagonal: {:?}", j.cubo);
        }
        assert_eq!(j.cubo, [4.0, 3.0]);
    }

    #[test]
    fn las_flechas_siguen_a_la_camara() {
        assert_eq!(orientar(Key::Up, 0), Key::Up);
        let config = Config::default();
        // En cada cuarto de vuelta, "arriba" aleja el cubo y "derecha" lo lleva a la derecha.
        let zona = Rect::from_min_size(Default::default(), vec2(600.0, 600.0));
        for cuarto in 0..4 {
            let mut camara = Camara::new(&config);
            camara.distancia = 10.0;
            camara.giro = cuarto as f32 * std::f32::consts::FRAC_PI_2 + 0.2;
            let tablero = Tablero::aleatorio(3, 3, 0, (1, 1));
            let ver = |(c, f): (usize, usize)| {
                camara.proyectar(zona, [c as f32 + 0.5, 0.0, f as f32 + 0.5])
            };
            let ir =
                |t| ver(mover((1, 1), orientar(t, camara.cuadrante()), &tablero)) - ver((1, 1));
            let (arriba, derecha) = (ir(Key::Up), ir(Key::Right));
            assert!(
                arriba.y < 0.0 && arriba.y.abs() > arriba.x.abs(),
                "{cuarto} {arriba:?}"
            );
            assert!(
                derecha.x > 0.0 && derecha.x > derecha.y.abs(),
                "{cuarto} {derecha:?}"
            );
        }
    }

    #[test]
    fn el_personaje_mira_hacia_donde_va_y_se_para() {
        let ctx = egui::Context::default();
        let mut j = juego(9, 9, &[(3, 4)]);
        // El muro no lo deja pasar, pero se vuelve hacia él sin andar.
        pasar(
            &ctx,
            &mut j,
            vec![
                tecla(egui::Key::ArrowLeft, true),
                tecla(egui::Key::ArrowLeft, false),
            ],
        );
        assert_eq!((j.pos, j.fotograma(Instant::now())), ((4, 4), (0, 6)));
        pasar(
            &ctx,
            &mut j,
            vec![
                tecla(egui::Key::ArrowUp, true),
                tecla(egui::Key::ArrowUp, false),
            ],
        );
        let t0 = j.desde;
        assert_eq!(j.fotograma(t0), (1, 3)); // anda de espaldas
        // Con la cámara al otro lado se le ve de frente.
        j.camara.as_mut().unwrap().giro = std::f32::consts::PI;
        assert_eq!(j.fotograma(t0), (1, 0));
        // Si sigue moviéndose, corre; al acabar el último paso, se queda quieto.
        j.anda_hasta = Some(t0 + Duration::from_secs(9));
        assert_eq!(j.fotograma(t0 + Duration::from_secs(1)).0, 2);
        j.camino.clear();
        assert_eq!(j.fotograma(t0 + Duration::from_secs(10)), (0, 0));
        assert!(j.anda_hasta.is_none());
    }

    #[test]
    fn el_espacio_salta_dos_huecos_por_encima_de_un_muro() {
        let ctx = egui::Context::default();
        let mut j = juego(9, 9, &[(5, 4)]);
        // Por defecto, los muros paran el salto.
        for key in [egui::Key::ArrowRight, egui::Key::Space] {
            pasar(&ctx, &mut j, vec![tecla(key, true), tecla(key, false)]);
        }
        assert_eq!(j.pos, (4, 4));
        assert!(j.altura() < j.config.altura_muros as f32);
        j.config.saltar_muros = true;
        j.reiniciar();
        // Mira hacia el muro, salta y, en el aire, pide bajar.
        for (key, _) in [(egui::Key::ArrowRight, 0), (egui::Key::Space, 0)] {
            pasar(&ctx, &mut j, vec![tecla(key, true), tecla(key, false)]);
        }
        assert_eq!((j.pos, j.caida), ((6, 4), Some((6, 4))));
        let abajo = vec![
            tecla(egui::Key::ArrowDown, true),
            tecla(egui::Key::ArrowDown, false),
        ];
        pasar(&ctx, &mut j, abajo);
        assert_eq!(j.pos, (6, 4), "espera a caer");
        let (mut cima, mut sobre_muro) = (0.0f32, 0.0f32);
        for _ in 0..200 {
            pasar(&ctx, &mut j, vec![]);
            cima = cima.max(j.altura());
            // Con el centro sobre el muro, tiene que ir por encima de él.
            if j.cubo[1] == 4.0 && (4.5..5.5).contains(&j.cubo[0]) {
                assert!(j.altura() > j.config.altura_muros as f32, "{}", j.altura());
                sobre_muro = 1.0;
            }
        }
        assert!(cima > 0.8 && sobre_muro > 0.0);
        assert_eq!((j.pos, j.cubo, j.altura()), ((6, 5), [6.0, 5.0], 0.0));
    }

    #[test]
    fn golpea_y_lanza_el_poder_sin_moverse() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut j = juego(9, 9, &[(7, 4)]);
        let pulsar = |j: &mut Juego, k| pasar(&ctx, j, vec![tecla(k, true), tecla(k, false)]);
        let tipo = |j: &Juego| j.accion.map(|a| (a.tipo, a.alcance));
        let muros = j.tablero.bloqueados.clone();
        pulsar(&mut j, ArrowRight);
        for _ in 0..60 {
            pasar(&ctx, &mut j, vec![]);
        }
        pulsar(&mut j, Z);
        assert_eq!(tipo(&j), Some((Tipo::Punos, 1.0)));
        // Lo que se aporree mientras tanto no se acumula.
        for _ in 0..10 {
            pulsar(&mut j, Z);
        }
        assert!(j.teclado.pulsaciones.len() <= 2);
        let terminar = |j: &mut Juego| {
            for _ in 0..200 {
                pasar(&ctx, j, vec![]);
            }
            assert!(j.accion.is_none());
        };
        terminar(&mut j);
        pulsar(&mut j, X);
        // Está en la columna 5 y hay un muro en la 7: solo un hueco libre delante.
        assert_eq!(tipo(&j), Some((Tipo::Poder, 1.0)));
        terminar(&mut j);
        assert_eq!((j.pos, j.cubo), ((5, 4), [5.0, 4.0]));
        assert_eq!(j.tablero.bloqueados, muros, "los muros no cambian");
    }

    #[test]
    fn al_soltar_la_tecla_no_quedan_ataques_en_cola() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut j = juego(9, 9, &[]);
        j.config.coste_onda = 0;
        j.reiniciar();
        // Cuenta los ataques que empiezan hasta que se queda quieto.
        let ataques = |j: &mut Juego| {
            let (mut total, mut antes) = (0, true);
            for _ in 0..300 {
                pasar(&ctx, j, vec![]);
                total += (j.accion.is_some() && !antes) as usize;
                antes = j.accion.is_some();
            }
            total
        };
        for k in [Z, X] {
            let toque = || vec![tecla(k, true), tecla(k, false)];
            // Varios toques, juntos o durante el ataque: solo se hace el primero.
            pasar(&ctx, &mut j, [toque(), toque(), toque()].concat());
            assert!(j.accion.is_some());
            pasar(&ctx, &mut j, toque());
            pasar(&ctx, &mut j, vec![tecla(k, true)]);
            assert_eq!(j.teclado.pulsaciones.len(), 1, "apretada, espera");
            pasar(&ctx, &mut j, vec![tecla(k, false)]);
            assert_eq!(ataques(&mut j), 0);
            // Mientras sigue apretada se repite, y al soltarla acaba el que está en marcha.
            pasar(&ctx, &mut j, vec![tecla(k, true)]);
            let seguidos = ataques(&mut j);
            // En los 5 s de la cuenta: cada golpe dura 0,4 s, y la onda, 1,3.
            let esperados = if k == Z { 10..=12 } else { 3..=4 };
            assert!(esperados.contains(&seguidos), "{k:?}: {seguidos}");
            pasar(&ctx, &mut j, vec![tecla(k, false)]);
            assert_eq!(ataques(&mut j), 0);
            assert!(!j.teclado.pendiente() && j.por_hacer.is_empty());
        }
        // Lo demás sigue esperando su turno, aunque se suelte.
        pasar(&ctx, &mut j, vec![tecla(Z, true), tecla(Z, false)]);
        let abajo = vec![tecla(ArrowDown, true), tecla(ArrowDown, false)];
        pasar(&ctx, &mut j, abajo);
        ataques(&mut j);
        assert_eq!(j.pos, (4, 5));
    }

    #[test]
    fn sin_energia_no_sale_la_onda_pero_si_los_golpes() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut j = juego(9, 9, &[]);
        let pulsar = |j: &mut Juego, k| pasar(&ctx, j, vec![tecla(k, true), tecla(k, false)]);
        pulsar(&mut j, X);
        assert!(j.accion.is_some() && (50.0..52.0).contains(&j.combate.energia));
        j.accion = None;
        j.combate.energia = 40.0;
        pulsar(&mut j, X);
        assert!(j.accion.is_none() && j.por_hacer.is_empty());
        assert!(j.combate.energia >= 40.0, "no gasta nada");
        pulsar(&mut j, Z);
        assert!(j.accion.is_some());
        j.accion = None;
        // Si se mantiene pulsada, sale en cuanto hay bastante.
        pasar(&ctx, &mut j, vec![tecla(X, true)]);
        let mut fotogramas = 0;
        while j.accion.is_none() {
            pasar(&ctx, &mut j, vec![]);
            fotogramas += 1;
            assert!(fotogramas < 200);
        }
        assert!(j.combate.energia < 2.0);
        j.reiniciar();
        assert_eq!(j.combate.energia, ENERGIA);
    }

    #[test]
    fn se_acaba_la_partida_y_el_uno_empieza_otra() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        // Rodeado en un panel mínimo, y sin defenderse.
        let mut j = juego(3, 3, &[]);
        j.config.enemigos = 4;
        j.reiniciar();
        let pulsar = |j: &mut Juego, k| pasar(&ctx, j, vec![tecla(k, true), tecla(k, false)]);
        pulsar(&mut j, Num1);
        assert_eq!((j.combate.vida, j.pos), (100, (1, 1)), "aún no hace nada");
        let mut fotogramas = 0;
        while !j.combate.terminada() {
            pasar(&ctx, &mut j, vec![]);
            fotogramas += 1;
            assert!(fotogramas < 20_000);
        }
        // Ya no se mueve ni pega.
        for k in [ArrowUp, Space, Z] {
            pulsar(&mut j, k);
        }
        assert!(j.pos == (1, 1) && !j.ocupado());
        for _ in 0..60 {
            pasar(&ctx, &mut j, vec![]);
        }
        assert_eq!(j.fotograma(Instant::now()), (8, 4));
        pulsar(&mut j, Num1);
        assert_eq!((j.combate.vida, j.combate.vivos()), (100, 4));
        // Con la partida en marcha, el 2 no cierra; al acabarse, sí.
        let cierra = |j: &mut Juego| {
            j.teclado.cambiar(Key::Key2, true, Instant::now());
            j.teclado.cambiar(Key::Key2, false, Instant::now());
            let mut cerrar = false;
            let _ = ctx.run_ui(RawInput::default(), |ui| {
                cerrar = j.teclas(ui, Instant::now());
            });
            cerrar
        };
        assert!(!cierra(&mut j));
        j.combate.vida = 0;
        assert!(cierra(&mut j));
    }

    #[test]
    fn un_enemigo_corta_el_paso() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut j = juego(3, 1, &[]);
        j.config.enemigos = 1;
        while j.combate.enemigos.first().is_none_or(|e| e.pos != (2, 0)) {
            j.reiniciar();
        }
        let pulsar = |j: &mut Juego, k| pasar(&ctx, j, vec![tecla(k, true), tecla(k, false)]);
        pulsar(&mut j, ArrowRight);
        assert_eq!((j.pos, j.mirada), ((1, 0), Key::Right));
        pulsar(&mut j, Z);
        for _ in 0..60 {
            pasar(&ctx, &mut j, vec![]);
        }
        assert_eq!(j.combate.enemigos[0].vida, 40);
        // Con la onda se gana la partida, y el 1 empieza otra.
        pulsar(&mut j, X);
        let mut fotogramas = 0;
        while !j.combate.terminada() {
            pasar(&ctx, &mut j, vec![]);
            fotogramas += 1;
            assert!(fotogramas < 2_000);
        }
        assert_eq!(j.combate.resultado(), Some(Final::Victoria));
        pulsar(&mut j, ArrowLeft);
        assert_eq!(j.pos, (1, 0), "acabada la partida, no se mueve");
        pulsar(&mut j, Num1);
        assert_eq!((j.combate.resultado(), j.combate.vivos()), (None, 1));
    }

    #[test]
    fn anda_en_diagonal_de_cuadro_en_cuadro() {
        use egui::Key::*;
        let ctx = egui::Context::default();
        let mut config = juego(9, 9, &[]).config;
        config.divisiones = 5;
        let mut j = Juego::new(vec![Mapa {
            config,
            tablero: Tablero::aleatorio(9, 9, 0, (4, 4)),
        }]);
        assert_eq!((j.pos, j.cubo), ((22, 22), [4.0, 4.0]));
        pasar(&ctx, &mut j, vec![tecla(ArrowUp, true)]);
        pasar(&ctx, &mut j, vec![tecla(ArrowRight, true)]);
        let soltar = vec![tecla(ArrowUp, false), tecla(ArrowRight, false)];
        pasar(&ctx, &mut j, soltar);
        assert_eq!((j.pos, j.mirada), ((23, 20), Key::PageUp));
        assert_eq!(j.fotograma(Instant::now()), (1, 8), "anda de costado");
        for _ in 0..100 {
            pasar(&ctx, &mut j, vec![]);
        }
        let [x, z] = j.cubo;
        assert!((x - 4.2).abs() < 1e-4 && (z - 3.6).abs() < 1e-4);
        assert_eq!(orientar(Key::Home, 1), Key::End);
    }

    #[test]
    fn descubre_el_panel_al_andar_y_otra_partida_lo_oscurece() {
        let ctx = egui::Context::default();
        let mut j = juego(41, 1, &[]);
        pasar(&ctx, &mut j, vec![]);
        let luz = |j: &Juego, col| j.niebla.luz_final((col, 0));
        assert_eq!([luz(&j, 14), luz(&j, 26), luz(&j, 27)], [1.0, 1.0, 0.0]);
        for _ in 0..3 {
            let derecha = egui::Key::ArrowRight;
            pasar(
                &ctx,
                &mut j,
                vec![tecla(derecha, true), tecla(derecha, false)],
            );
        }
        assert_eq!(luz(&j, 29), 1.0);
        let recuerdo = luz(&j, 14);
        assert!(recuerdo > 0.0 && recuerdo < 1.0);
        j.reiniciar();
        assert_eq!(luz(&j, 29), 0.0);
    }

    #[test]
    fn enciende_las_antorchas_de_las_paredes_que_recorre() {
        let ctx = egui::Context::default();
        let muros: Vec<_> = (0..21).map(|c| (c, 0)).collect();
        let mut j = juego(21, 3, &muros);
        let encendidas = |j: &Juego| {
            (j.antorchas.lista.iter())
                .filter(|a| a.encendida)
                .map(|a| a.muro.0)
                .collect::<Vec<_>>()
        };
        pasar(&ctx, &mut j, vec![]);
        assert!(encendidas(&j).is_empty());
        for _ in 0..3 {
            let derecha = egui::Key::ArrowRight;
            pasar(
                &ctx,
                &mut j,
                vec![tecla(derecha, true), tecla(derecha, false)],
            );
        }
        assert_eq!((j.pos, encendidas(&j)), ((13, 1), vec![12]));
        j.reiniciar();
        assert!(encendidas(&j).is_empty(), "otra partida empieza a oscuras");
    }

    #[test]
    fn en_un_panel_grande_la_camara_sigue_al_cubo() {
        let ctx = egui::Context::default();
        let mut j = juego(50, 50, &[]);
        j.pos = (3, 40);
        j.cubo = [3.0, 40.0];
        pasar(&ctx, &mut j, vec![]);
        assert_eq!(j.camara.as_ref().unwrap().objetivo, [3.5, 40.5]);
        let mut j = juego(5, 5, &[]);
        j.cubo = [0.0, 0.0];
        pasar(&ctx, &mut j, vec![]);
        assert_eq!(j.camara.as_ref().unwrap().objetivo, [2.5, 2.5]);
    }
}
