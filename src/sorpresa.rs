//! El logo maúlla al tocarlo; con cinco toques seguidos aparece una dedicatoria.

use std::time::{Duration, Instant};

/// Maullido en WAV mono de 16 bits, ya con el volumen bajo.
pub const MAULLIDO: &[u8] = include_bytes!("../assets/sorpresa/maullido.wav");
pub const DIBUJO: &[u8] = include_bytes!("../assets/sorpresa/dibujo.png");
const TOQUES: u32 = 5;
/// Más que esto entre dos toques y la cuenta vuelve a empezar.
const PAUSA: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct Toques {
    seguidos: u32,
    ultimo: Option<Instant>,
}

impl Toques {
    /// Cuenta un toque y dice si toca mostrar la dedicatoria.
    pub fn tocar(&mut self, ahora: Instant) -> bool {
        let sigue = self.ultimo.is_some_and(|u| ahora.duration_since(u) <= PAUSA);
        self.seguidos = if sigue { self.seguidos + 1 } else { 1 };
        self.ultimo = Some(ahora);
        let aparece = self.seguidos == TOQUES;
        if aparece {
            self.ultimo = None;
        }
        aparece
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn aparece_a_los_cinco_toques_seguidos() {
        let (mut t, mut ahora) = (Toques::default(), Instant::now());
        let mut tocar = |ms| {
            ahora += Duration::from_millis(ms);
            t.tocar(ahora)
        };
        assert!((0..4).all(|_| !tocar(200)));
        assert!(!tocar(5000), "una pausa larga reinicia la cuenta");
        assert!((0..3).all(|_| !tocar(200)));
        assert!(tocar(200));
        assert!((0..4).all(|_| !tocar(200)), "después empieza de nuevo");
        assert!(tocar(200));
    }

    #[test]
    fn los_archivos_son_validos() {
        // Android lee el sonido a partir del byte 44, a 44100 Hz.
        assert!(MAULLIDO.starts_with(b"RIFF") && &MAULLIDO[36..40] == b"data");
        assert_eq!(u32::from_le_bytes(MAULLIDO[24..28].try_into().unwrap()), 44100);
        assert!(crate::modelo::Imagen::desde_bytes(DIBUJO).is_ok());
    }
}
