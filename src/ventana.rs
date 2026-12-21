//! Aspecto de la ventana: un tema (los colores), un acabado y el modo claro u oscuro.

use crate::almacen::Ajustes;
use crate::tema::{self, contraste, legible, mezcla};
use crate::{App, Tono};
use slint::{Color, ComponentHandle};

/// Temas de la ventana: el clan del que toma los colores (es lo que se guarda) y su nombre.
/// El primero, el de la app, tiene colores propios y es el que se usa si no hay otro elegido.
pub const TEMAS: &[(&str, &str)] = &[
    ("starlogs", "Starlogs"),
    ("trueno", "Bosque"),
    ("rio", "Océano"),
    ("viento", "Arena"),
    ("sombra", "Ciruela"),
    ("estelar", "Medianoche"),
    ("tribu", "Pizarra"),
];

/// Acabados de la ventana.
pub const ACABADOS: &[(&str, &str)] = &[("mate", "Mate"), ("cristal", "Cristal"), ("neutro", "Neutro"), ("contraste", "Contraste alto")];

/// Los colores del logo: cielo de noche, la órbita índigo y el azul de la estrella.
const STARLOGS: (u32, u32, u32) = (0x141a3a, 0x5c5ccf, 0x45b4f2);

/// Fondo oscuro, tinte y acento de un tema de la ventana.
pub fn colores(id: &str) -> (u32, u32, u32) {
    if id == "starlogs" {
        return STARLOGS;
    }
    let t = tema::buscar(id);
    (t.oscuro, t.medio, t.acento)
}

pub fn indice(lista: &[(&str, &str)], id: &str) -> usize {
    lista.iter().position(|(i, _)| *i == id).unwrap_or(0)
}

fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | rgb)
}

/// Color con transparencia: `alfa` de 0 a 255.
fn velado(rgb: u32, alfa: u32) -> Color {
    Color::from_argb_encoded(alfa << 24 | rgb)
}

pub fn aplicar(app: &App, a: &Ajustes) {
    let t = app.global::<Tono>();
    let (oscuro, medio, acento) = colores(TEMAS[indice(TEMAS, &a.tema)].0);
    let acabado = ACABADOS[indice(ACABADOS, &a.acabado)].0;
    // Neutro: superficies grises, sólo el acento lleva el color del tema.
    let (tinte, oscuro) = if acabado == "neutro" { (0x6f7074, 0x101113) } else { (medio, oscuro) };
    let fuerte = acabado == "contraste";

    // Cuánto tinte lleva cada superficie, del fondo a los bordes.
    let (base, texto, mut k) = if a.claro {
        let texto = if fuerte { 0x000000 } else { mezcla(0x1b1916, tinte, 0.12) };
        (0xfbf9f4, texto, [0.14, 0.06, 0.20, 0.0, 0.10, 0.28, 0.34, 0.50, 0.26])
    } else {
        let texto = if fuerte { 0xffffff } else { mezcla(0xf3eddf, tinte, 0.05) };
        (mezcla(0x0a0b0c, oscuro, 0.55), texto, [0.08, 0.20, 0.14, 0.02, 0.30, 0.46, 0.55, 0.75, 0.0])
    };
    let base = if fuerte { if a.claro { 0xffffff } else { 0x050505 } } else { base };
    if fuerte {
        // Superficies casi sin tinte y bordes bien marcados.
        k = k.map(|v| v * 0.5);
    }
    let [fondo, panel, lateral, campo, tarjeta, hover, elegida, borde, visor] = k.map(|k| mezcla(base, tinte, k));
    let borde = if fuerte { mezcla(base, texto, 0.65) } else { borde };
    let suave = legible(mezcla(texto, fondo, if fuerte { 0.2 } else { 0.36 }), tarjeta, if fuerte { 7.0 } else { 4.5 });
    let rotulo = legible(acento, tarjeta, if fuerte { 7.0 } else { 4.5 });

    t.set_claro(a.claro);
    t.set_fondo(color(fondo));
    t.set_opaco(color(tarjeta));
    t.set_texto(color(texto));
    t.set_suave(color(suave));
    t.set_acento(color(acento));
    t.set_rotulo(color(rotulo));
    t.set_sobre_acento(color(if contraste(acento, 0x17130a) >= contraste(acento, 0xffffff) { 0x17130a } else { 0xffffff }));
    t.set_error(color(match (a.claro, fuerte) {
        (true, true) => 0x8a1a12,
        (true, false) => 0xa8261c,
        (false, true) => 0xffb3a6,
        (false, false) => 0xff9a86,
    }));

    if acabado == "cristal" {
        // Superficies translúcidas sobre un fondo degradado con un brillo del acento.
        let brillo = if a.claro { 0xffffff } else { mezcla(base, 0xffffff, 0.16) };
        let vidrio = |c: u32, alfa: u32| velado(mezcla(c, brillo, 0.35), alfa);
        t.set_brillo_a(color(mezcla(fondo, acento, if a.claro { 0.35 } else { 0.42 })));
        t.set_brillo_b(color(mezcla(fondo, tinte, if a.claro { 0.55 } else { 0.85 })));
        t.set_panel(vidrio(panel, 0x73));
        t.set_lateral(vidrio(lateral, 0x59));
        t.set_visor(vidrio(visor, 0x33));
        t.set_campo(vidrio(campo, 0x8c));
        t.set_tarjeta(vidrio(tarjeta, 0x6b));
        t.set_hover(vidrio(hover, 0xa6));
        t.set_elegida(vidrio(elegida, 0xa6));
        t.set_borde(velado(if a.claro { 0x000000 } else { 0xffffff }, if a.claro { 0x33 } else { 0x47 }));
    } else {
        t.set_brillo_a(color(fondo));
        t.set_brillo_b(color(fondo));
        t.set_panel(color(panel));
        t.set_lateral(color(lateral));
        t.set_visor(color(visor));
        t.set_campo(color(campo));
        t.set_tarjeta(color(tarjeta));
        t.set_hover(color(hover));
        t.set_elegida(color(elegida));
        t.set_borde(color(borde));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acentos_legibles_en_todos_los_temas() {
        for (_, medio, acento) in TEMAS.iter().map(|(id, _)| colores(id)) {
            for base in [0xfbf9f4, 0x0b0c0d] {
                let f = mezcla(base, medio, 0.3);
                assert!(contraste(legible(acento, f, 4.5), f) >= 4.5);
            }
        }
        // Salvo el de la app, cada tema es el de un clan que existe.
        assert!(TEMAS[1..].iter().all(|(id, _)| tema::buscar(id).id == *id));
        assert_eq!(indice(TEMAS, &Ajustes::default().tema), 0);
    }
}
