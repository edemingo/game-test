//! Golpes y poderes: cuánto duran y qué se ve en cada momento.

use minifb::Key;
use std::time::{Duration, Instant};

const GOLPE: f32 = 0.4;
const CARGA: f32 = 0.7;
const DESCARGA: f32 = 0.6;
/// Huecos a los que llegan, como mucho, un golpe y la onda del poder.
const ALCANCE_GOLPE: f32 = 1.0;
const ALCANCE_PODER: f32 = 4.0;
/// Tiempo para que otro golpe siga la combinación.
const COMBINACION: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Punos,
    Patada,
    Poder,
}

impl Tipo {
    /// Huecos a los que llega como mucho.
    pub fn alcance_maximo(self) -> f32 {
        match self {
            Tipo::Punos | Tipo::Patada => ALCANCE_GOLPE,
            Tipo::Poder => ALCANCE_PODER,
        }
    }
}

/// Lo que se está haciendo, y los segundos que lleva.
#[derive(Clone, Copy, Debug)]
pub struct Accion {
    pub tipo: Tipo,
    /// Huecos a los que llega de verdad: los muros lo paran y no les afecta.
    pub alcance: f32,
    segundos: f32,
}

/// La onda del poder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onda {
    /// Huecos que se ha alejado del personaje.
    pub distancia: f32,
    pub fotograma: (usize, usize),
    /// Octavos de vuelta, en contra del reloj, que hay que girar el dibujo.
    pub octavos: i8,
    pub escala: f32,
}

impl Accion {
    pub fn new(tipo: Tipo, alcance: f32) -> Self {
        Self {
            tipo,
            alcance: alcance.min(tipo.alcance_maximo()),
            segundos: 0.0,
        }
    }

    /// Deja pasar el tiempo. Devuelve si ya ha terminado.
    pub fn pasar(&mut self, segundos: f32) -> bool {
        self.segundos += segundos;
        let duracion = match self.tipo {
            Tipo::Poder => CARGA + DESCARGA,
            _ => GOLPE,
        };
        self.segundos >= duracion
    }

    /// Parte recorrida de la descarga, de 0 a 1, si ya ha empezado.
    fn descarga(&self) -> Option<f32> {
        let parte = (self.segundos - CARGA) / DESCARGA;
        (matches!(self.tipo, Tipo::Poder) && parte >= 0.0).then_some(parte.min(1.0))
    }

    /// Fila y columna del fotograma del personaje.
    pub fn fotograma(&self, mirada: Key) -> (usize, usize) {
        // Solo hay dibujos de lado: de frente y de espaldas se usa el derecho.
        let lado = if mirada == Key::Left { 5 } else { 0 };
        let fase = |parte: f32| ((parte * 5.0) as usize).min(4);
        let (fila, columna) = match (self.tipo, self.descarga()) {
            (Tipo::Punos, _) => (4, fase(self.segundos / GOLPE)),
            (Tipo::Patada, _) => (5, fase(self.segundos / GOLPE)),
            (Tipo::Poder, None) => (6, fase(self.segundos / CARGA)),
            (Tipo::Poder, Some(parte)) => (7, (parte > 0.75) as usize),
        };
        (fila, lado + columna)
    }

    /// Si el golpe va por la mitad, que es cuando llega a su destino.
    pub fn a_medias(&self) -> bool {
        self.segundos >= GOLPE / 2.0
    }

    /// Huecos que ya ha avanzado el ataque, si ha empezado a hacer daño.
    pub fn llega(&self) -> Option<f32> {
        match self.tipo {
            Tipo::Punos | Tipo::Patada => self.a_medias().then_some(self.alcance),
            // Junto a un muro, el dibujo de la onda sale un poco más que ella.
            Tipo::Poder => Some(self.onda(Key::Right)?.distancia.min(self.alcance)),
        }
    }

    /// La onda, mientras dura la descarga.
    pub fn onda(&self, mirada: Key) -> Option<Onda> {
        let parte = self.descarga()?;
        let fase = ((parte * 3.0) as usize).min(2);
        let (lado, octavos) = match mirada {
            Key::Left => (5, 0),
            Key::Home => (5, -1),
            Key::End => (5, 1),
            Key::PageUp => (0, 1),
            Key::PageDown => (0, -1),
            Key::Up => (0, 2),
            Key::Down => (0, -2),
            _ => (0, 0),
        };
        // Junto a un muro, estalla sin llegar a entrar en él.
        let fin = self.alcance.max(0.45);
        Some(Onda {
            distancia: 0.45 + (fin - 0.45) * parte,
            fotograma: (7, lado + 2 + fase),
            octavos,
            escala: 0.9 + 0.5 * parte,
        })
    }

    /// Huecos que se adelanta el cuerpo al golpear.
    pub fn impulso(&self) -> f32 {
        match self.tipo {
            Tipo::Poder => 0.0,
            // Contra un muro golpea sin adelantarse.
            _ if self.alcance < 0.5 => 0.0,
            _ => {
                0.16 * (self.segundos / GOLPE * std::f32::consts::PI)
                    .sin()
                    .max(0.0)
            }
        }
    }
}

/// Lleva la cuenta de los golpes seguidos: puños, patada, puños...
#[derive(Default)]
pub struct Combinacion(Option<(Tipo, Instant)>);

impl Combinacion {
    pub fn golpe(&mut self, ahora: Instant) -> Tipo {
        let tipo = match self.0 {
            Some((Tipo::Punos, antes)) if ahora < antes + COMBINACION => Tipo::Patada,
            _ => Tipo::Punos,
        };
        self.0 = Some((tipo, ahora));
        tipo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_poder_carga_descarga_y_avanza_hasta_el_muro() {
        let mut accion = Accion::new(Tipo::Poder, 3.0);
        let (mut filas, mut lejos) = (Vec::new(), 0.0f32);
        loop {
            filas.push(accion.fotograma(Key::Left).0);
            assert!((5..10).contains(&accion.fotograma(Key::Left).1));
            if let Some(onda) = accion.onda(Key::Left) {
                assert_eq!(filas.last(), Some(&7), "la onda sale al descargar");
                assert!(onda.distancia >= lejos && (7..10).contains(&onda.fotograma.1));
                lejos = onda.distancia;
            }
            if accion.pasar(0.02) {
                break;
            }
        }
        filas.dedup();
        assert_eq!(filas, [6, 7]);
        assert!((2.7..=3.0).contains(&lejos), "{lejos}");
        // Con un muro delante no lo atraviesa.
        let mut pegado = Accion::new(Tipo::Poder, 0.0);
        pegado.pasar(CARGA + DESCARGA * 0.9);
        assert!(pegado.onda(Key::Up).unwrap().distancia < 0.5);
    }

    #[test]
    fn el_golpe_llega_a_un_hueco_y_el_poder_a_cuatro() {
        for (tipo, maximo) in [(Tipo::Punos, 1.0), (Tipo::Patada, 1.0), (Tipo::Poder, 4.0)] {
            assert_eq!(Accion::new(tipo, 9.0).alcance, maximo);
            assert_eq!(Accion::new(tipo, 0.0).alcance, 0.0);
        }
    }

    #[test]
    fn los_golpes_seguidos_alternan() {
        let (t0, mut c) = (Instant::now(), Combinacion::default());
        let ms = |n| t0 + Duration::from_millis(n);
        assert_eq!(c.golpe(ms(0)), Tipo::Punos);
        assert_eq!(c.golpe(ms(500)), Tipo::Patada);
        assert_eq!(c.golpe(ms(1000)), Tipo::Punos);
        assert_eq!(c.golpe(ms(9000)), Tipo::Punos); // ha pasado demasiado tiempo
    }
}
