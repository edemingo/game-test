//! Editor de laberintos para el juego `cuadrado`.

mod editor;

use editor::Editor;
use eframe::egui;
use std::path::{Path, PathBuf};

/// Carpeta del juego: la actual si tiene `cuadrado.conf`; si no, la del proyecto.
fn carpeta_del_juego() -> PathBuf {
    let proyecto = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cuadrado");
    if Path::new(cuadrado::FICHERO_CONF).exists() || !proyecto.is_dir() {
        PathBuf::from(".")
    } else {
        proyecto
    }
}

fn main() {
    let carpeta = carpeta_del_juego();
    let carpeta = carpeta.canonicalize().unwrap_or(carpeta);
    let resultado = Editor::new(carpeta).and_then(|mut editor| {
        // Se puede indicar el laberinto que se quiere editar.
        if let Some(nombre) = std::env::args().nth(1) {
            editor.empezar_con(&nombre)?;
        }
        let ventana = egui::ViewportBuilder::default()
            .with_inner_size([860.0, 930.0])
            .with_min_inner_size([620.0, 480.0]);
        let crear = Box::new(move |cc: &eframe::CreationContext| {
            let mut editor = editor;
            editor.iniciar(cc.gl.as_ref().ok_or("no hay OpenGL")?)?;
            Ok(Box::new(editor) as Box<dyn eframe::App>)
        });
        eframe::run_native("Laberinto", cuadrado::escena::opciones(ventana), crear)
            .map_err(|e| e.to_string())
    });
    if let Err(error) = resultado {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
