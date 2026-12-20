//! Aspecto de la ventana: un tema por clan, en modo claro u oscuro.

use crate::almacen::Ajustes;
use crate::tema::{self, contraste, legible, mezcla};
use crate::{App, Tono};
use slint::{Color, ComponentHandle};

/// Temas de la ventana (ids de `tema::TEMAS`).
pub const TEMAS: &[&str] = &["trueno", "rio", "viento", "sombra", "estelar", "tribu"];

fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | rgb)
}

pub fn aplicar(app: &App, a: &Ajustes) {
    let t = app.global::<Tono>();
    let clan = tema::buscar(&a.tema);
    let (tinte, acento) = (clan.medio, clan.acento);

    // Cuánto tinte lleva cada superficie, del fondo a los bordes.
    let (base, texto, k) = if a.claro {
        (0xfbf9f4, mezcla(0x1b1916, tinte, 0.12), [0.14, 0.06, 0.20, 0.0, 0.10, 0.28, 0.34, 0.50, 0.26])
    } else {
        (mezcla(0x0a0b0c, clan.oscuro, 0.55), mezcla(0xf3eddf, tinte, 0.05), [0.08, 0.20, 0.14, 0.02, 0.30, 0.46, 0.55, 0.75, 0.0])
    };
    let [fondo, panel, lateral, campo, tarjeta, hover, elegida, borde, visor] = k.map(|k| mezcla(base, tinte, k));

    t.set_claro(a.claro);
    t.set_fondo(color(fondo));
    t.set_panel(color(panel));
    t.set_lateral(color(lateral));
    t.set_visor(color(visor));
    t.set_campo(color(campo));
    t.set_tarjeta(color(tarjeta));
    t.set_hover(color(hover));
    t.set_elegida(color(elegida));
    t.set_borde(color(borde));
    t.set_texto(color(texto));
    t.set_suave(color(legible(mezcla(texto, fondo, 0.36), tarjeta, 4.5)));
    t.set_acento(color(acento));
    t.set_rotulo(color(legible(acento, tarjeta, 4.5)));
    t.set_sobre_acento(color(if contraste(acento, 0x17130a) >= contraste(acento, 0xffffff) { 0x17130a } else { 0xffffff }));
    t.set_error(color(if a.claro { 0xa8261c } else { 0xff9a86 }));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acentos_legibles_en_todos_los_temas() {
        for t in TEMAS.iter().map(|id| tema::buscar(id)) {
            for base in [0xfbf9f4, 0x0b0c0d] {
                let f = mezcla(base, t.medio, 0.3);
                assert!(contraste(legible(t.acento, f, 4.5), f) >= 4.5);
            }
        }
        assert!(TEMAS.iter().all(|id| tema::buscar(id).id == *id));
    }
}
