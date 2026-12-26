//! Texturas de los muros y del suelo: imágenes que se repiten sin que se noten las juntas.

use image::{ImageReader, RgbaImage, imageops};
use std::io::Cursor;
use std::path::Path;

const PIEDRA: &[u8] = include_bytes!("../assets/muro.jpg");
const TIERRA: &[u8] = include_bytes!("../assets/suelo.jpg");
/// Huecos que ocupa la imagen antes de repetirse.
pub const REPETICION: usize = 4;
/// Cuánto se notan las líneas de la rejilla sobre un suelo con textura, de 0 a 1.
pub const LINEAS: f32 = 0.6;
/// Píxeles que puede medir como mucho cada lado; las mayores se reducen.
const LADO_MAXIMO: u32 = 2048;

/// Con qué se cubren los muros o el suelo.
#[derive(Clone, Debug, PartialEq)]
pub enum Textura {
    Piedra,
    Tierra,
    /// El color liso de `color-bloqueados` o de `color-fondo`.
    Ninguna,
    /// Una imagen .png o .jpg.
    Fichero(String),
}

impl Textura {
    pub fn leer(valor: &str) -> Result<Self, String> {
        let minusculas = valor.to_lowercase();
        match minusculas.as_str() {
            "piedra" => Ok(Self::Piedra),
            "tierra" => Ok(Self::Tierra),
            "ninguna" => Ok(Self::Ninguna),
            v if [".png", ".jpg", ".jpeg"].iter().any(|e| v.ends_with(e)) => {
                Ok(Self::Fichero(valor.into()))
            }
            _ => Err(format!(
                "textura no válida: '{valor}' (usa piedra, tierra, ninguna o un fichero .png o .jpg)"
            )),
        }
    }

    /// Carga la imagen; con el color liso no hay.
    pub fn imagen(&self, carpeta: &Path) -> Result<Option<RgbaImage>, String> {
        let (nombre, bytes) = match self {
            Self::Ninguna => return Ok(None),
            Self::Piedra => ("piedra", PIEDRA.to_vec()),
            Self::Tierra => ("tierra", TIERRA.to_vec()),
            Self::Fichero(f) => {
                let bytes = std::fs::read(carpeta.join(f))
                    .map_err(|e| format!("no se puede leer la textura {f}: {e}"))?;
                (f.as_str(), bytes)
            }
        };
        let imagen = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())
            .and_then(|lector| lector.decode().map_err(|e| e.to_string()))
            .map_err(|e| format!("la textura {nombre} no es una imagen válida: {e}"))?;
        let imagen = imagen.into_rgba8();
        let (ancho, alto) = imagen.dimensions();
        if ancho.max(alto) <= LADO_MAXIMO {
            return Ok(Some(imagen));
        }
        let reducir = |n: u32| n.clamp(1, LADO_MAXIMO);
        Ok(Some(imageops::resize(
            &imagen,
            reducir(ancho),
            reducir(alto),
            imageops::FilterType::Triangle,
        )))
    }

    /// La imagen a la medida de la vista 2D: un píxel suyo por cada uno del panel.
    pub fn imagen_2d(&self, hueco: usize) -> Result<Option<RgbaImage>, String> {
        let lado = (hueco * REPETICION) as u32;
        let imagen = self.imagen(Path::new(""))?;
        Ok(imagen.map(|i| imageops::resize(&i, lado, lado, imageops::FilterType::Triangle)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_repiten_sin_juntas() {
        for textura in [Textura::Piedra, Textura::Tierra] {
            let imagen = textura.imagen(Path::new("")).unwrap().unwrap();
            // Entre un borde y el contrario no hay más salto que entre dos columnas
            // vecinas, y lo mismo entre filas.
            for imagen in [imageops::rotate90(&imagen), imagen] {
                let (ancho, alto) = imagen.dimensions();
                let salto = |a: u32, b: u32| -> u32 {
                    (0..alto)
                        .map(|y| {
                            let (p, q) = (imagen.get_pixel(a, y).0, imagen.get_pixel(b, y).0);
                            (0..3).map(|i| p[i].abs_diff(q[i]) as u32).sum::<u32>()
                        })
                        .sum()
                };
                assert!(salto(ancho - 1, 0) < 3 * salto(ancho / 2, ancho / 2 + 1));
            }
        }
        let en_2d = Textura::Piedra.imagen_2d(18).unwrap().unwrap();
        assert_eq!(en_2d.dimensions(), (72, 72));
    }

    #[test]
    fn se_eligen_por_su_nombre() {
        assert_eq!(Textura::leer("Piedra"), Ok(Textura::Piedra));
        assert_eq!(Textura::leer("tierra"), Ok(Textura::Tierra));
        assert_eq!(
            Textura::leer("Muro.JPG"),
            Ok(Textura::Fichero("Muro.JPG".into()))
        );
        assert!(Textura::leer("madera").is_err());
        assert_eq!(Textura::Ninguna.imagen(Path::new("")), Ok(None));
        let falta = Textura::Fichero("no-existe.png".into());
        assert!(falta.imagen(Path::new("")).is_err());
    }
}
