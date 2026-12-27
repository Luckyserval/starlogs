//! Idioma de la app. Los textos se escriben en castellano y `traducciones/en/.../*.po` tiene el
//! inglés: Slint lo usa para la interfaz (`@tr`) y `build.rs` lo convierte en una tabla para Rust.

use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

include!(concat!(env!("OUT_DIR"), "/ingles.rs"));

static INGLES: AtomicBool = AtomicBool::new(false);

/// Idiomas disponibles, por su código.
pub const IDIOMAS: [&str; 2] = ["es", "en"];

pub fn ingles() -> bool {
    INGLES.load(Ordering::Relaxed)
}

/// Cambia el idioma de los textos de Rust y de la interfaz ya creada.
pub fn poner(codigo: &str) {
    let en = codigo == "en";
    INGLES.store(en, Ordering::Relaxed);
    // "" vuelve a los textos originales, en castellano.
    if let Err(e) = slint::select_bundled_translation(if en { "en" } else { "" }) {
        eprintln!("idioma: {e:?}");
    }
}

/// El texto en el idioma elegido.
pub fn t(es: &'static str) -> &'static str {
    if ingles() { en(es) } else { es }
}

/// El texto en inglés, sea cual sea el idioma elegido.
pub fn en(es: &'static str) -> &'static str {
    static TABLA: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLA.get_or_init(|| INGLES_TABLA.iter().copied().collect()).get(es).copied().unwrap_or(es)
}

#[cfg(test)]
pub fn tiene_ingles(es: &str) -> bool {
    INGLES_TABLA.iter().any(|(e, _)| *e == es)
}

/// Como `t`, cambiando cada `{}` por el valor que le toca.
pub fn tf(es: &'static str, valores: &[&dyn Display]) -> String {
    let mut sal = String::new();
    let mut resto = t(es);
    for v in valores {
        let Some(i) = resto.find("{}") else { break };
        sal.push_str(&resto[..i]);
        sal.push_str(&v.to_string());
        resto = &resto[i + 2..];
    }
    sal.push_str(resto);
    sal
}

/// `tr!("Texto")` o `tr!("Parte {} de {}", a, b)`.
macro_rules! tr {
    ($s:expr) => {
        $crate::idioma::t($s)
    };
    ($s:expr, $($v:expr),+ $(,)?) => {
        $crate::idioma::tf($s, &[$(&$v as &dyn std::fmt::Display),+])
    };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_textos_estan_traducidos_igual() {
        for (es, en) in INGLES_TABLA {
            assert!(!en.is_empty(), "sin traducir: {es}");
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "huecos distintos: {es}");
        }
    }

    /// Busca en el código cada `tr!("…")` y `@tr("…")` y las listas que se traducen enteras.
    #[test]
    fn no_falta_ninguna_traduccion() {
        let tabla: HashMap<&str, &str> = INGLES_TABLA.iter().copied().collect();
        // En el .po los textos van con sus escapes (\n), igual que en el código fuente.
        let fuentes = [
            include_str!("../ui/app.slint"),
            include_str!("lib.rs"),
            include_str!("actualizar.rs"),
            include_str!("copia.rs"),
            include_str!("dibujo.rs"),
            include_str!("enlaces.rs"),
            include_str!("exportar.rs"),
            include_str!("modelo.rs"),
            include_str!("servidor.rs"),
            include_str!("texto.rs"),
            include_str!("plataforma/escritorio.rs"),
            include_str!("plataforma/android.rs"),
        ];
        let mut faltan = Vec::new();
        for f in fuentes {
            for marca in ["tr!(\"", "@tr(\""] {
                for trozo in f.split(marca).skip(1) {
                    let texto = trozo.split('"').next().unwrap().replace("\\n", "\n");
                    if !tabla.contains_key(texto.as_str()) {
                        faltan.push(texto.to_string());
                    }
                }
            }
        }
        let listas = crate::tema::TEMAS.iter().map(|t| t.nombre).chain(crate::tema::RANGOS.iter().copied());
        let listas = listas.chain(crate::tema::RAZAS.iter().copied()).chain(crate::tema::RAZAS_GRANDES.iter().copied());
        let listas = listas.chain([crate::tema::TITULO_GRANDES]).chain(crate::dibujo::ESCENAS.iter().copied());
        let listas = listas.chain(crate::modelo::COLORES).chain(["Imagen propia", crate::plataforma::PEGAR]);
        let ventana = crate::ventana::TEMAS.iter().chain(crate::ventana::ACABADOS).map(|(_, n)| *n);
        let listas = listas.chain(ventana);
        for t in listas {
            if !tabla.contains_key(t) {
                faltan.push(t.to_string());
            }
        }
        assert!(faltan.is_empty(), "sin traducir: {faltan:?}");
    }
}
