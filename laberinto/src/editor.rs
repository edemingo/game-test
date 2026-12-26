use cuadrado::escena::{Camara, Escena, Vista, hueco_de};
use cuadrado::{
    Aspecto, Config, MAX_HUECOS, RANGO_ALTURA, RANGO_CM, RANGO_INCLINACION, RANGO_PX_POR_CM,
    RANGO_VELOCIDAD, Tablero, centro, leer_fichero,
};
use eframe::egui::{
    self, CentralPanel, Color32, DragValue, Frame, Grid, Id, Modal, Panel, PointerButton, Pos2,
    Rect, Sense, TextEdit, Ui, ViewportCommand, vec2,
};
use eframe::glow;
use std::path::PathBuf;

/// Lo que se hace tras confirmar un aviso.
#[derive(Clone)]
enum Accion {
    Guardar(String),
    Abrir(String),
    Cerrar,
}

/// Ventana abierta encima del panel.
enum Dialogo {
    Configuracion(Box<Config>),
    Confirmar(String, Accion),
}

/// Arrastre en curso con el botón izquierdo o el derecho.
#[derive(Clone, Copy)]
struct Trazo {
    /// Si pone bloques o los quita.
    bloquear: bool,
    /// Último punto del ratón.
    punto: Pos2,
    /// Altura, en 3D, a la que se empezó: el trazo sigue por ese plano, para que
    /// los muros recién levantados no estorben.
    altura: f32,
}

pub struct Editor {
    /// Carpeta de `cuadrado.conf`, donde se guardan los laberintos.
    carpeta: PathBuf,
    /// Valores de `cuadrado.conf`, de los que parte cada laberinto.
    por_defecto: Config,
    config: Config,
    tablero: Tablero,
    /// Texto del campo del nombre.
    nombre: String,
    /// Fichero que se está editando; guardar en él no pide confirmación.
    fichero: Option<String>,
    /// Líneas de ese fichero que el editor no maneja, como los enemigos: se conservan.
    otras: Vec<String>,
    modificado: bool,
    estado: String,
    dialogo: Option<Dialogo>,
    trazo: Option<Trazo>,
    cerrar: bool,
    /// Hueco bajo el ratón.
    senalado: Option<(usize, usize)>,
    /// Zona que ocupa la rejilla, o la escena 3D, en la ventana.
    rejilla: Rect,
    camara: Camara,
    /// La cámara se ajusta sola para ver todo el panel, hasta que se mueve a mano.
    encuadrar: bool,
    escena: Escena,
}

fn vacio(config: &Config) -> Tablero {
    Tablero::vacio(config.columnas, config.filas)
}

/// Nombre del fichero, siempre con extensión .txt y sin salir de la carpeta.
fn nombre_fichero(nombre: &str) -> Result<String, String> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err("Escribe un nombre para el laberinto".into());
    }
    if nombre.starts_with('.') || nombre.contains(['/', '\\']) || nombre.contains(char::is_control)
    {
        return Err("El nombre no puede empezar por punto ni llevar barras".into());
    }
    Ok(if nombre.ends_with(".txt") {
        nombre.to_string()
    } else {
        format!("{nombre}.txt")
    })
}

fn color(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

impl Editor {
    pub fn new(carpeta: PathBuf) -> Result<Self, String> {
        let mut config = Config::default();
        config.aplicar_fichero(&leer_fichero(&carpeta)?)?;
        Ok(Self {
            estado: format!(
                "Para editar un laberinto ya creado, pulsa «Abrir». Se guardan en {}",
                carpeta.display()
            ),
            escena: Escena::new(carpeta.clone()),
            carpeta,
            por_defecto: config.clone(),
            tablero: vacio(&config),
            camara: Camara::new(&config),
            encuadrar: true,
            config,
            nombre: String::new(),
            fichero: None,
            otras: Vec::new(),
            modificado: false,
            dialogo: None,
            trazo: None,
            cerrar: false,
            senalado: None,
            rejilla: Rect::ZERO,
        })
    }

    /// Prepara el dibujo en 3D.
    pub fn iniciar(&mut self, gl: &glow::Context) -> Result<(), String> {
        self.escena.iniciar(gl)
    }

    // --- Cambios en el laberinto ---

    fn poner(&mut self, (col, fila): (usize, usize), bloquear: bool) {
        if bloquear && (col, fila) == centro(self.config.columnas, self.config.filas) {
            self.estado = "Ahí empieza el cuadrado: ese hueco tiene que quedar libre".into();
            return;
        }
        let hueco = &mut self.tablero.bloqueados[fila * self.tablero.columnas + col];
        if *hueco != bloquear {
            *hueco = bloquear;
            self.modificado = true;
        }
    }

    /// Cambia los parámetros y conserva los bloques que sigan cabiendo.
    fn configurar(&mut self, config: Config) -> Result<(), String> {
        config.tamano_px()?;
        if config == self.config {
            return Ok(());
        }
        let inicio = centro(config.columnas, config.filas);
        let mut nuevo = vacio(&config);
        for fila in 0..config.filas.min(self.tablero.filas) {
            for col in 0..config.columnas.min(self.tablero.columnas) {
                nuevo.bloqueados[fila * config.columnas + col] =
                    self.tablero.bloqueado((col, fila)) && (col, fila) != inicio;
            }
        }
        let contar = |t: &Tablero| t.bloqueados.iter().filter(|b| **b).count();
        let quitados = contar(&self.tablero) - contar(&nuevo);
        self.estado = match quitados {
            0 => "Configuración aplicada".into(),
            n => format!("Configuración aplicada; bloques quitados porque ya no caben: {n}"),
        };
        let medidas = |c: &Config| (c.columnas, c.filas, c.inclinacion);
        self.encuadrar |= medidas(&config) != medidas(&self.config);
        self.tablero = nuevo;
        self.config = config;
        self.modificado = true;
        Ok(())
    }

    // --- Ficheros ---

    fn pedir_guardar(&mut self) {
        match nombre_fichero(&self.nombre) {
            Err(e) => self.estado = e,
            Ok(f) if self.fichero.as_ref() != Some(&f) && self.carpeta.join(&f).exists() => {
                let texto = format!("Ya existe {f}. ¿Quieres reemplazarlo?");
                self.dialogo = Some(Dialogo::Confirmar(texto, Accion::Guardar(f)));
            }
            Ok(f) => self.ejecutar(Accion::Guardar(f)),
        }
    }

    fn pedir_si_hay_cambios(&mut self, accion: Accion) {
        if self.modificado {
            let texto = "Hay cambios sin guardar. ¿Quieres descartarlos?".to_string();
            self.dialogo = Some(Dialogo::Confirmar(texto, accion));
        } else {
            self.ejecutar(accion);
        }
    }

    fn ejecutar(&mut self, accion: Accion) {
        let resultado = match accion {
            Accion::Guardar(fichero) => self.guardar(fichero),
            Accion::Abrir(fichero) => self.abrir(fichero),
            Accion::Cerrar => {
                self.cerrar = true;
                Ok(())
            }
        };
        if let Err(e) = resultado {
            self.estado = e;
        }
    }

    fn guardar(&mut self, fichero: String) -> Result<(), String> {
        let texto = self.config.escribir_plantilla(&self.tablero, &self.otras);
        std::fs::write(self.carpeta.join(&fichero), texto)
            .map_err(|e| format!("No se puede guardar {fichero}: {e}"))?;
        let inicio = centro(self.config.columnas, self.config.filas);
        self.estado = format!("Guardado. Para jugar: cargo run -- --plantilla \"{fichero}\"");
        match self.tablero.aislados(inicio) {
            0 => {}
            n => {
                self.estado += &format!("\nAviso: huecos libres a los que no se puede llegar: {n}")
            }
        }
        self.nombre = fichero.trim_end_matches(".txt").to_string();
        self.fichero = Some(fichero);
        self.modificado = false;
        Ok(())
    }

    /// Abre al empezar un laberinto de la carpeta, con o sin la extensión .txt.
    pub fn empezar_con(&mut self, nombre: &str) -> Result<(), String> {
        self.abrir(nombre_fichero(nombre)?)
    }

    fn abrir(&mut self, fichero: String) -> Result<(), String> {
        let error = |e: String| format!("No se puede abrir {fichero}: {e}");
        let texto = std::fs::read_to_string(self.carpeta.join(&fichero))
            .map_err(|e| error(e.to_string()))?;
        let mut config = self.por_defecto.clone();
        config.aplicar_plantilla(&texto).map_err(error)?;
        let (columnas, filas) = (config.columnas, config.filas);
        self.tablero = Tablero::con_plantilla(&texto, columnas, filas, centro(columnas, filas))
            .map_err(error)?;
        self.otras = config.otras_lineas(&texto);
        // La vista no forma parte del laberinto: se deja la que se esté usando.
        config.vista = self.config.vista;
        self.config = config;
        self.encuadrar = true;
        self.estado = format!("Abierto {fichero}");
        self.nombre = fichero.trim_end_matches(".txt").to_string();
        self.fichero = Some(fichero);
        self.modificado = false;
        Ok(())
    }

    /// Ficheros .txt de la carpeta, por orden alfabético.
    fn ficheros(&self) -> Vec<String> {
        let mut nombres: Vec<String> = std::fs::read_dir(&self.carpeta)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|n| n.ends_with(".txt"))
            .collect();
        nombres.sort();
        nombres
    }

    // --- Ventana ---

    pub fn mostrar(&mut self, ui: &mut Ui) {
        Panel::top("barra").show(ui, |ui| self.barra(ui));
        Panel::bottom("estado").show(ui, |ui| {
            ui.label(&self.estado);
        });
        match self.config.vista {
            Aspecto::Plano => CentralPanel::default().show(ui, |ui| self.panel(ui)),
            Aspecto::Relieve => CentralPanel::default()
                .frame(Frame::NONE)
                .show(ui, |ui| self.panel_3d(ui)),
        };
        self.mostrar_dialogo(ui);
    }

    fn barra(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Nombre:");
            ui.add(TextEdit::singleline(&mut self.nombre).desired_width(180.0));
            if ui.button("Guardar").clicked() {
                self.pedir_guardar();
            }
            ui.menu_button("Abrir", |ui| {
                let ficheros = self.ficheros();
                if ficheros.is_empty() {
                    ui.label("No hay laberintos guardados");
                }
                for fichero in ficheros {
                    if ui.button(&fichero).clicked() {
                        self.pedir_si_hay_cambios(Accion::Abrir(fichero));
                        ui.close();
                    }
                }
            });
            if ui.button("Configuración").clicked() {
                self.dialogo = Some(Dialogo::Configuracion(Box::new(self.config.clone())));
            }
            let en_3d = self.config.vista == Aspecto::Relieve;
            if ui
                .button(if en_3d { "Ver en 2D" } else { "Ver en 3D" })
                .clicked()
            {
                self.config.vista = if en_3d {
                    Aspecto::Plano
                } else {
                    Aspecto::Relieve
                };
                self.trazo = None;
            }
            if en_3d && ui.button("Encuadrar").clicked() {
                self.encuadrar = true;
            }
            if self.modificado {
                ui.label("(sin guardar)");
            }
        });
        // Las coordenadas se muestran como se escriben en el fichero.
        let hueco = match self.senalado {
            Some((col, fila)) => format!("  Hueco {},{}", col + 1, fila + 1),
            None => String::new(),
        };
        ui.label(format!(
            "Botón izquierdo: poner bloque. Botón derecho: quitarlo. Puedes arrastrar.{hueco}"
        ));
        if self.config.vista == Aspecto::Relieve {
            ui.label("Cámara: gira con el botón central, desplaza con Mayús + central, rueda para acercar.");
        }
        ui.add_space(4.0);
    }

    fn panel_3d(&mut self, ui: &mut Ui) {
        let zona = ui.available_rect_before_wrap();
        self.rejilla = zona;
        let respuesta = ui.allocate_rect(zona, Sense::click_and_drag());
        let total = self.camara.distancia_total(zona, &self.config);
        if self.encuadrar {
            self.camara = Camara::new(&self.config);
            self.camara.distancia = self.camara.distancia_total(zona, &self.config);
        }
        if self.dialogo.is_none() {
            self.mover_camara(ui, &respuesta, total);
            self.raton(ui, respuesta.contains_pointer());
        } else {
            self.trazo = None;
        }
        self.senalado = respuesta
            .hover_pos()
            .and_then(|p| self.senalar(p))
            .map(|(hueco, _)| hueco);
        let (col, fila) = centro(self.config.columnas, self.config.filas);
        let vista = Vista {
            config: &self.config,
            tablero: &self.tablero,
            // Los muros se ponen por huecos enteros.
            divisiones: 1,
            camara: &self.camara,
            cubo: [col as f32, fila as f32],
            altura: 0.0,
            visible: true,
            efecto: None,
            enemigos: &[],
            despejar: false,
            niebla: None,
            antorchas: &[],
            cofres: &[],
            objetos: &[],
            bolas: &[],
            reloj: 0.0,
            fotograma: (0, 0), // quieto y de frente
            senalado: self.senalado,
        };
        self.escena.dibujar(ui, zona, &vista);
    }

    fn mover_camara(&mut self, ui: &Ui, respuesta: &egui::Response, total: f32) {
        let zona = self.rejilla;
        let Some(raton) = respuesta.hover_pos().or(respuesta.interact_pointer_pos()) else {
            return;
        };
        let (rueda, mayusculas) = ui.input(|i| (i.smooth_scroll_delta().y, i.modifiers.shift));
        let mut antes = self.camara.punto_en_plano(zona, raton, 0.0);
        if respuesta.dragged_by(PointerButton::Middle) {
            self.encuadrar = false;
            let arrastre = respuesta.drag_delta();
            if mayusculas {
                antes = self.camara.punto_en_plano(zona, raton - arrastre, 0.0);
            } else {
                self.camara.girar(arrastre, RANGO_INCLINACION);
                return;
            }
        } else if rueda != 0.0 {
            self.encuadrar = false;
            self.camara.acercar(rueda, total);
        } else {
            return;
        }
        // El punto del suelo que estaba bajo el ratón sigue estándolo.
        let despues = self.camara.punto_en_plano(zona, raton, 0.0);
        if let (Some(antes), Some(despues)) = (antes, despues) {
            let limites = [self.config.columnas as f32, self.config.filas as f32];
            for (i, limite) in limites.into_iter().enumerate() {
                let nuevo = self.camara.objetivo[i] + antes[i] - despues[i];
                self.camara.objetivo[i] = nuevo.clamp(0.0, limite);
            }
        }
    }

    /// Hueco que se ve en un punto y altura a la que se toca.
    fn senalar(&self, punto: Pos2) -> Option<((usize, usize), f32)> {
        match self.config.vista {
            Aspecto::Plano => self.hueco_en(punto, 0.0).map(|hueco| (hueco, 0.0)),
            Aspecto::Relieve => {
                self.camara
                    .senalar(self.rejilla, punto, &self.config, &self.tablero)
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui) {
        let (columnas, filas) = (self.config.columnas, self.config.filas);
        // Se ajusta a la ventana; el tamaño real en cm es cosa del juego.
        let zona = ui.available_rect_before_wrap();
        let lado = (zona.width() / columnas as f32).min(zona.height() / filas as f32);
        let tamano = vec2(lado * columnas as f32, lado * filas as f32);
        self.rejilla = Rect::from_center_size(zona.center(), tamano);
        let respuesta = ui.allocate_rect(self.rejilla, Sense::click_and_drag());
        if self.dialogo.is_none() {
            self.raton(ui, respuesta.contains_pointer());
        } else {
            self.trazo = None;
        }

        let pintor = ui.painter_at(self.rejilla.expand(1.0));
        let colores = &self.config.colores;
        let origen = self.rejilla.min;
        let inicio = centro(columnas, filas);
        pintor.rect_filled(self.rejilla, 0.0, color(colores.fondo));
        for fila in 0..filas {
            for col in 0..columnas {
                let relleno = if (col, fila) == inicio {
                    colores.cuadro
                } else if self.tablero.bloqueado((col, fila)) {
                    colores.bloqueados
                } else {
                    continue;
                };
                let esquina = origen + vec2(col as f32, fila as f32) * lado;
                let hueco = Rect::from_min_size(esquina, vec2(lado, lado));
                pintor.rect_filled(hueco, 0.0, color(relleno));
            }
        }
        let linea = (1.0, color(colores.lineas));
        for col in 0..=columnas {
            pintor.vline(origen.x + col as f32 * lado, self.rejilla.y_range(), linea);
        }
        for fila in 0..=filas {
            pintor.hline(self.rejilla.x_range(), origen.y + fila as f32 * lado, linea);
        }
        self.senalado = respuesta.hover_pos().and_then(|p| self.hueco_en(p, 0.0));
    }

    /// Hueco que hay bajo un punto, a cierta altura si es en 3D.
    fn hueco_en(&self, punto: Pos2, altura: f32) -> Option<(usize, usize)> {
        let (columnas, filas) = (self.config.columnas, self.config.filas);
        let punto = match self.config.vista {
            Aspecto::Plano => {
                let lado = self.rejilla.width() / columnas as f32;
                ((punto - self.rejilla.min) / lado).into()
            }
            Aspecto::Relieve => self.camara.punto_en_plano(self.rejilla, punto, altura)?,
        };
        hueco_de(punto, columnas, filas)
    }

    /// Atiende uno a uno los avisos del ratón, para no perder clics rápidos.
    fn raton(&mut self, ui: &Ui, encima: bool) {
        for evento in ui.input(|i| i.events.clone()) {
            match evento {
                egui::Event::PointerButton {
                    pos,
                    button: boton @ (PointerButton::Primary | PointerButton::Secondary),
                    pressed,
                    ..
                } => {
                    let bloquear = boton == PointerButton::Primary;
                    if pressed && encima {
                        let senalado = self.senalar(pos);
                        if let Some((hueco, _)) = senalado {
                            self.poner(hueco, bloquear);
                        }
                        self.trazo = Some(Trazo {
                            bloquear,
                            punto: pos,
                            altura: senalado.map_or(0.0, |(_, altura)| altura),
                        });
                    } else if !pressed && self.trazo.is_some_and(|t| t.bloquear == bloquear) {
                        self.trazo = None;
                    }
                }
                egui::Event::PointerMoved(pos) => {
                    if let Some(trazo) = self.trazo
                        && trazo.punto != pos
                    {
                        self.trazar(trazo, pos);
                        self.trazo = Some(Trazo {
                            punto: pos,
                            ..trazo
                        });
                    }
                }
                _ => {}
            }
        }
    }

    /// Recorre la línea hasta un punto, para no dejar saltos al arrastrar rápido.
    fn trazar(&mut self, trazo: Trazo, hasta: Pos2) {
        // Un paso cada dos puntos de pantalla: menos que cualquier hueco visible.
        let pasos = (trazo.punto.distance(hasta) / 2.0)
            .ceil()
            .clamp(1.0, 4000.0) as usize;
        for paso in 1..=pasos {
            let punto = trazo.punto.lerp(hasta, paso as f32 / pasos as f32);
            if let Some(hueco) = self.hueco_en(punto, trazo.altura) {
                self.poner(hueco, trazo.bloquear);
            }
        }
    }

    fn mostrar_dialogo(&mut self, ui: &mut Ui) {
        let Some(mut dialogo) = self.dialogo.take() else {
            return;
        };
        let (mut aceptar, mut cancelar) = (false, false);
        let modal = Modal::new(Id::unique("dialogo")).show(ui.ctx(), |ui| {
            let boton = match &mut dialogo {
                Dialogo::Configuracion(borrador) => {
                    self.formulario(ui, borrador);
                    "Aplicar"
                }
                Dialogo::Confirmar(texto, accion) => {
                    ui.label(texto.as_str());
                    match accion {
                        Accion::Guardar(_) => "Reemplazar",
                        _ => "Descartar cambios",
                    }
                }
            };
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                aceptar = ui.button(boton).clicked();
                cancelar = ui.button("Cancelar").clicked();
            });
        });
        if aceptar {
            match dialogo {
                Dialogo::Configuracion(borrador) => {
                    if let Err(e) = self.configurar((*borrador).clone()) {
                        self.estado = e;
                        self.dialogo = Some(Dialogo::Configuracion(borrador));
                    }
                }
                Dialogo::Confirmar(_, accion) => self.ejecutar(accion),
            }
        } else if !cancelar && !modal.should_close() {
            self.dialogo = Some(dialogo);
        }
    }

    fn formulario(&self, ui: &mut Ui, c: &mut Config) {
        ui.heading("Configuración del laberinto");
        ui.label("Se guarda con el laberinto y manda sobre cuadrado.conf.");
        ui.add_space(8.0);
        Grid::new("parametros").num_columns(2).show(ui, |ui| {
            for (texto, valor) in [
                ("Huecos horizontales", &mut c.columnas),
                ("Huecos verticales", &mut c.filas),
            ] {
                ui.label(texto);
                ui.add(DragValue::new(valor).range(1..=MAX_HUECOS).speed(0.1));
                ui.end_row();
            }
            for (texto, valor, rango) in [
                ("Tamaño del hueco (cm)", &mut c.cm_por_hueco, RANGO_CM),
                ("Píxeles por cm", &mut c.px_por_cm, RANGO_PX_POR_CM),
                ("Velocidad (huecos/s)", &mut c.velocidad, RANGO_VELOCIDAD),
                (
                    "Altura de los muros (huecos)",
                    &mut c.altura_muros,
                    RANGO_ALTURA,
                ),
                (
                    "Inclinación de la cámara (grados)",
                    &mut c.inclinacion,
                    RANGO_INCLINACION,
                ),
            ] {
                ui.label(texto);
                ui.add(
                    DragValue::new(valor)
                        .range(rango)
                        .speed(0.1)
                        .max_decimals(3),
                );
                ui.end_row();
            }
            for (texto, valor) in [
                ("Color del personaje", &mut c.colores.cuadro),
                ("Color de los bloqueados", &mut c.colores.bloqueados),
                ("Color de fondo", &mut c.colores.fondo),
                ("Color de las líneas", &mut c.colores.lineas),
            ] {
                ui.label(texto);
                let [_, r, g, b] = valor.to_be_bytes();
                let mut rgb = [r, g, b];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    *valor = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
                }
                ui.end_row();
            }
        });
        if ui.button("Volver a los valores de cuadrado.conf").clicked() {
            *c = Config {
                vista: c.vista,
                ..self.por_defecto.clone()
            };
        }
        if let Err(e) = c.tamano_px() {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if ui.input(|i| i.viewport().close_requested()) && self.modificado && !self.cerrar {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.pedir_si_hay_cambios(Accion::Cerrar);
        }
        self.mostrar(ui);
        if self.cerrar {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, RawInput, Shape};

    /// Maneja el editor como lo haría una persona, sin abrir una ventana real.
    struct Prueba {
        ctx: egui::Context,
        editor: Editor,
        textos: Vec<(String, Pos2)>,
    }

    impl Prueba {
        fn new(nombre: &str, conf: &str) -> Self {
            let carpeta =
                std::env::temp_dir().join(format!("laberinto-{}-{nombre}", std::process::id()));
            std::fs::create_dir_all(&carpeta).unwrap();
            std::fs::write(carpeta.join("cuadrado.conf"), conf).unwrap();
            let mut prueba = Self {
                ctx: egui::Context::default(),
                editor: Editor::new(carpeta).unwrap(),
                textos: Vec::new(),
            };
            prueba.pasar(vec![]);
            prueba.pasar(vec![]);
            prueba
        }

        fn pasar(&mut self, events: Vec<Event>) {
            let entrada = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860.0, 930.0))),
                events,
                ..Default::default()
            };
            let mut salida = self.ctx.run_ui(entrada, |ui| self.editor.mostrar(ui));
            salida.textures_delta.clear();
            self.textos.clear();
            for forma in salida.shapes {
                if let Shape::Text(t) = forma.shape {
                    let centro = t.pos + t.galley.rect.center().to_vec2();
                    self.textos.push((t.galley.text().to_string(), centro));
                }
            }
        }

        fn boton(&mut self, pos: Pos2, button: PointerButton, pressed: bool) -> Event {
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }
        }

        fn arrastrar(&mut self, button: PointerButton, puntos: &[Pos2]) {
            self.pasar(vec![Event::PointerMoved(puntos[0])]);
            let e = self.boton(puntos[0], button, true);
            self.pasar(vec![e]);
            for p in puntos {
                self.pasar(vec![Event::PointerMoved(*p)]);
            }
            let e = self.boton(puntos[puntos.len() - 1], button, false);
            self.pasar(vec![e]);
            self.pasar(vec![]);
        }

        /// Pulsa el botón o menú con ese texto (el último, si hay un diálogo encima).
        fn pulsar(&mut self, texto: &str) {
            let encontrado = self.textos.iter().rev().find(|(t, _)| t == texto);
            let pos = encontrado
                .unwrap_or_else(|| panic!("no se ve '{texto}' en {:?}", self.textos))
                .1;
            self.arrastrar(PointerButton::Primary, &[pos]);
            self.pasar(vec![]);
        }

        /// Dónde se ve un hueco: la tapa del muro, si está bloqueado.
        fn hueco(&self, col: usize, fila: usize) -> Pos2 {
            let (e, x, z) = (&self.editor, col as f32 + 0.5, fila as f32 + 0.5);
            if e.config.vista == Aspecto::Relieve {
                let altura = if e.tablero.bloqueado((col, fila)) {
                    e.config.altura_muros as f32
                } else {
                    0.0
                };
                return e.camara.proyectar(e.rejilla, [x, altura, z]);
            }
            let lado = e.rejilla.width() / e.config.columnas as f32;
            e.rejilla.min + vec2(x, z) * lado
        }

        fn bloqueados(&self) -> Vec<(usize, usize)> {
            let t = &self.editor.tablero;
            (0..t.filas * t.columnas)
                .map(|i| (i % t.columnas, i / t.columnas))
                .filter(|p| t.bloqueado(*p))
                .collect()
        }

        fn leer(&self, fichero: &str) -> String {
            std::fs::read_to_string(self.editor.carpeta.join(fichero)).unwrap()
        }
    }

    impl Drop for Prueba {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.editor.carpeta);
        }
    }

    use PointerButton::{Primary as IZQ, Secondary as DER};
    const CONF: &str = "horizontales = 10\nverticales = 8\nvelocidad = 20\nplantilla = x.txt\n";

    #[test]
    fn empieza_en_blanco_con_la_configuracion_por_defecto() {
        let p = Prueba::new("blanco", CONF);
        assert_eq!((p.editor.config.columnas, p.editor.config.filas), (10, 8));
        assert_eq!(p.editor.config.velocidad, 20.0);
        assert!(p.bloqueados().is_empty());
    }

    #[test]
    fn izquierdo_pone_y_derecho_quita() {
        for vista in ["2d", "3d"] {
            let conf = format!("{CONF}vista = {vista}\n");
            let mut p = Prueba::new(&format!("raton-{vista}"), &conf);
            p.arrastrar(IZQ, &[p.hueco(2, 1)]);
            assert_eq!(p.bloqueados(), [(2, 1)]);
            // Un arrastre rápido, con solo dos puntos, no deja saltos.
            p.arrastrar(IZQ, &[p.hueco(0, 3), p.hueco(4, 3)]);
            assert_eq!(p.bloqueados().len(), 6);
            p.arrastrar(DER, &[p.hueco(1, 3), p.hueco(4, 3)]);
            p.arrastrar(DER, &[p.hueco(9, 7)]);
            assert_eq!(p.bloqueados(), [(2, 1), (0, 3)]);
            // El hueco donde empieza el cuadrado no se puede bloquear.
            p.arrastrar(IZQ, &[p.hueco(5, 4)]);
            assert_eq!(p.bloqueados().len(), 2);
        }
    }

    #[test]
    fn un_clic_dentro_de_un_solo_fotograma_no_se_pierde() {
        for vista in ["2d", "3d"] {
            let conf = format!("{CONF}vista = {vista}\n");
            let mut p = Prueba::new(&format!("rapido-{vista}"), &conf);
            let pos = p.hueco(3, 3);
            p.pasar(vec![Event::PointerMoved(pos)]);
            let clic = vec![p.boton(pos, IZQ, true), p.boton(pos, IZQ, false)];
            p.pasar(clic);
            assert_eq!(p.bloqueados(), [(3, 3)]);
        }
    }

    #[test]
    fn guarda_con_nombre_y_vuelve_a_abrir() {
        for vista in ["2d", "3d"] {
            let conf = format!("{CONF}vista = {vista}\n");
            let mut p = Prueba::new(&format!("guardar-{vista}"), &conf);
            p.arrastrar(IZQ, &[p.hueco(0, 0), p.hueco(3, 0)]);
            p.pulsar("Guardar"); // sin nombre
            assert!(p.editor.estado.contains("Escribe un nombre"));
            p.editor.nombre = "mi nivel".into();
            p.pulsar("Guardar");
            assert!(!p.editor.modificado, "{}", p.editor.estado);
            let texto = p.leer("mi nivel.txt");
            assert!(
                texto.contains("velocidad = 20\n") && texto.contains("\n1-4,1\n"),
                "{texto}"
            );

            p.arrastrar(DER, &[p.hueco(0, 0), p.hueco(3, 0)]);
            assert!(p.bloqueados().is_empty());
            p.pulsar("Abrir");
            p.pulsar("mi nivel.txt");
            assert!(p.bloqueados().is_empty(), "antes pide confirmación");
            p.pulsar("Descartar cambios");
            assert_eq!(p.bloqueados().len(), 4);
        }
    }

    #[test]
    fn edita_un_laberinto_sin_perder_lo_demas() {
        let mut p = Prueba::new("editar", CONF);
        let texto = "# De Ana\nhorizontales = 9\nenemigos = 12\ncofres = 3\n1-2,1\n";
        std::fs::write(p.editor.carpeta.join("viejo.txt"), texto).unwrap();
        p.pulsar("Abrir");
        p.pulsar("viejo.txt");
        assert_eq!(p.bloqueados(), [(0, 0), (1, 0)]);
        p.arrastrar(DER, &[p.hueco(0, 0)]);
        p.arrastrar(IZQ, &[p.hueco(4, 6)]);
        // Es el mismo fichero: se guarda sin preguntar.
        p.pulsar("Guardar");
        assert!(!p.editor.modificado, "{}", p.editor.estado);
        let texto = p.leer("viejo.txt");
        for linea in [
            "# De Ana",
            "horizontales = 9",
            "enemigos = 12",
            "cofres = 3",
        ] {
            assert_eq!(texto.lines().filter(|l| *l == linea).count(), 1, "{texto}");
        }
        assert!(texto.ends_with("\n2,1\n5,7\n"), "{texto}");
        assert!(p.editor.empezar_con("viejo").is_ok());
        assert_eq!(p.bloqueados(), [(1, 0), (4, 6)]);
        assert!(p.editor.empezar_con("no existe").is_err());
    }

    #[test]
    fn pregunta_antes_de_reemplazar_otro_fichero() {
        let mut p = Prueba::new("reemplazar", CONF);
        std::fs::write(p.editor.carpeta.join("otro.txt"), "1,1\n").unwrap();
        p.editor.nombre = "otro".into();
        p.pulsar("Guardar");
        p.pulsar("Cancelar");
        assert_eq!(p.leer("otro.txt"), "1,1\n");
        p.pulsar("Guardar");
        p.pulsar("Reemplazar");
        assert!(p.leer("otro.txt").contains("horizontales = 10"));
    }

    #[test]
    fn la_ventana_de_configuracion_cambia_el_laberinto() {
        for vista in ["2d", "3d"] {
            let conf = format!("{CONF}vista = {vista}\n");
            let mut p = Prueba::new(&format!("config-{vista}"), &conf);
            p.arrastrar(IZQ, &[p.hueco(1, 1)]);
            p.arrastrar(IZQ, &[p.hueco(9, 7)]);
            p.pulsar("Configuración");
            // Con la ventana abierta no se dibuja en el panel de detrás.
            p.arrastrar(IZQ, &[p.hueco(0, 0)]);
            assert_eq!(p.bloqueados().len(), 2);
            // Tocar fuera cierra la ventana sin aplicar nada.
            assert!(p.editor.dialogo.is_none());

            p.pulsar("Configuración");
            let Some(Dialogo::Configuracion(borrador)) = &mut p.editor.dialogo else {
                panic!("no se ha abierto la configuración");
            };
            borrador.columnas = 6;
            borrador.colores.fondo = 0xFFFFFF;
            p.pasar(vec![]);
            p.pulsar("Aplicar");
            assert_eq!(p.editor.config.columnas, 6);
            assert_eq!(p.editor.config.colores.fondo, 0xFFFFFF);
            assert_eq!(p.bloqueados(), [(1, 1)]); // el otro ya no cabe
            assert!(p.leer("cuadrado.conf") == conf, "la de defecto no cambia");
        }
    }

    #[test]
    fn en_3d_se_puede_dibujar_con_la_camara_girada() {
        let mut p = Prueba::new("girada", CONF);
        let antes = p.editor.camara.clone();
        let medio = p.editor.rejilla.center();
        p.arrastrar(PointerButton::Middle, &[medio, medio + vec2(130.0, -40.0)]);
        assert!(p.editor.camara.giro != antes.giro);
        assert!(p.bloqueados().is_empty(), "girar no pone bloques");
        // Hacia el fondo, los muros recién puestos no estorban al trazo.
        p.arrastrar(IZQ, &[p.hueco(2, 7), p.hueco(2, 0)]);
        let columna: Vec<_> = (0..8).map(|f| (2, f)).collect();
        assert_eq!(p.bloqueados(), columna);
        p.arrastrar(DER, &[p.hueco(2, 7), p.hueco(2, 0)]);
        assert!(p.bloqueados().is_empty());
    }

    #[test]
    fn la_rueda_acerca_hacia_el_raton_y_encuadrar_vuelve() {
        let mut p = Prueba::new("rueda", CONF);
        let (distancia, pos) = (p.editor.camara.distancia, p.hueco(7, 2));
        p.pasar(vec![Event::PointerMoved(pos)]);
        p.pasar(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }]);
        for _ in 0..30 {
            p.pasar(vec![]);
        }
        assert!(p.editor.camara.distancia < distancia * 0.9);
        assert!(
            p.hueco(7, 2).distance(pos) < 2.0,
            "{:?} {pos:?}",
            p.hueco(7, 2)
        );
        p.pulsar("Encuadrar");
        assert!((p.editor.camara.distancia - distancia).abs() < 0.01);
    }

    #[test]
    fn cambiar_de_vista_no_cambia_el_laberinto() {
        let mut p = Prueba::new("vista", CONF);
        p.arrastrar(IZQ, &[p.hueco(2, 2)]);
        p.pulsar("Ver en 2D");
        assert_eq!(p.editor.config.vista, Aspecto::Plano);
        p.arrastrar(IZQ, &[p.hueco(4, 2)]);
        p.pulsar("Ver en 3D");
        p.pasar(vec![]);
        assert_eq!(p.bloqueados(), [(2, 2), (4, 2)]);
    }

    #[test]
    fn rechaza_nombres_peligrosos() {
        for malo in ["", "  ", "../x", "/tmp/x", ".oculto", "a\\b"] {
            assert!(nombre_fichero(malo).is_err(), "{malo}");
        }
        assert_eq!(nombre_fichero(" a ").unwrap(), "a.txt");
        assert_eq!(
            nombre_fichero("cuadrado.conf").unwrap(),
            "cuadrado.conf.txt"
        );
    }
}
