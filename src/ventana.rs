//! Aspecto de la ventana: un tema (los colores), un acabado y el modo claro u oscuro.

use crate::almacen::Ajustes;
use crate::tema::{self, contraste, legible, mezcla};
use crate::{App, Tono};
use slint::{Color, ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::time::Duration;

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

/// Lleva un color hacia el gris de su misma claridad: `cuanto` de 0 (igual) a 1 (gris).
fn apagar(c: u32, cuanto: f32) -> u32 {
    let [r, g, b] = [16, 8, 0].map(|s| (c >> s & 255) as f32);
    mezcla(c, (0.299 * r + 0.587 * g + 0.114 * b).round() as u32 * 0x01_0101, cuanto)
}

/// Tinte, fondo oscuro y acento del acabado mate.
fn sobrio(tinte: u32, oscuro: u32, acento: u32, claro: bool) -> (u32, u32, u32) {
    (apagar(tinte, if claro { 0.45 } else { 0.62 }), apagar(oscuro, 0.45), apagar(acento, if claro { 0.30 } else { 0.38 }))
}

/// Dónde va cada mancha del fondo de vidrio (de 0 a 1) y cuánto se extiende.
const LUGARES: [(f32, f32, f32); 4] = [(0.10, 0.06, 0.36), (0.92, 0.20, 0.38), (0.72, 0.98, 0.36), (0.14, 0.94, 0.32)];

/// Fondo del acabado cristal: el color de base y el de cada mancha, sacados del tema.
#[derive(Clone, Copy, PartialEq)]
struct Paisaje {
    base: u32,
    manchas: [u32; 4],
}

impl Paisaje {
    fn new((oscuro, medio, acento): (u32, u32, u32), claro: bool) -> Self {
        let girar = |c: u32, cuanto: f32| {
            let [h, s, v] = tema::a_hsv(c);
            tema::de_hsv([(h + cuanto).rem_euclid(1.0), s, v])
        };
        let base = if claro { mezcla(0xf6f8fc, medio, 0.08) } else { mezcla(0x05060a, oscuro, 0.40) };
        let k = if claro { 0.34 } else { 0.36 };
        let manchas = [acento, girar(medio, 0.06), girar(acento, -0.07), girar(medio, 0.16)].map(|c| {
            let m = mezcla(base, c, k);
            // De noche ninguna mancha brilla tanto como para quitarle color a los títulos.
            (0..20).map(|i| mezcla(m, base, i as f32 / 20.0)).find(|&m| claro || tema::luz(m) <= 0.032).unwrap_or(base)
        });
        Self { base, manchas }
    }

    /// El fondo con las manchas ya difuminadas. Se calcula en una grilla gruesa y se suaviza,
    /// con un poco de ruido para que no se noten escalones entre los colores.
    fn pintar(&self, w: u32, h: u32) -> SharedPixelBuffer<Rgb8Pixel> {
        const PASO: u32 = 16;
        let canales = |c: u32| [16, 8, 0].map(|s| (c >> s & 255) as f32);
        let (gw, gh) = (w.div_ceil(PASO) + 1, h.div_ceil(PASO) + 1);
        let diagonal = (w as f32).hypot(h as f32);
        let grilla: Vec<[f32; 3]> = (0..gw * gh)
            .map(|i| {
                let (x, y) = ((i % gw * PASO) as f32, (i / gw * PASO) as f32);
                LUGARES.iter().zip(self.manchas).fold(canales(self.base), |c, (&(mx, my, r), mancha)| {
                    let d = (x - mx * w as f32).hypot(y - my * h as f32) / (r * diagonal);
                    let (t, m) = ((-d * d * 2.2).exp(), canales(mancha));
                    std::array::from_fn(|i| c[i] + (m[i] - c[i]) * t)
                })
            })
            .collect();
        let mut buf = SharedPixelBuffer::<Rgb8Pixel>::new(w, h);
        let mut azar = 0x9e37_79b9_u32;
        for (y, fila) in buf.make_mut_slice().chunks_exact_mut(w as usize).enumerate() {
            let (gy, fy) = (y / PASO as usize * gw as usize, (y % PASO as usize) as f32 / PASO as f32);
            // La fila de la grilla que toca a esta altura.
            let g: Vec<[f32; 3]> = (0..gw as usize)
                .map(|i| {
                    let (a, b) = (grilla[gy + i], grilla[gy + gw as usize + i]);
                    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * fy)
                })
                .collect();
            for (x, p) in fila.iter_mut().enumerate() {
                let (i, fx) = (x / PASO as usize, (x % PASO as usize) as f32 / PASO as f32);
                azar ^= azar << 13;
                azar ^= azar >> 17;
                azar ^= azar << 5;
                let ruido = (azar >> 24) as f32 / 256.0;
                let v = |k: usize| (g[i][k] + (g[i + 1][k] - g[i][k]) * fx + ruido) as u8;
                *p = Rgb8Pixel { r: v(0), g: v(1), b: v(2) };
            }
        }
        buf
    }
}

thread_local! {
    /// El fondo elegido, si el acabado es cristal, y el que ya está pintado.
    static PAISAJE: Cell<Option<Paisaje>> = const { Cell::new(None) };
    static PINTADO: Cell<Option<(Paisaje, u32, u32)>> = const { Cell::new(None) };
    static ESPERA: RefCell<Timer> = RefCell::new(Timer::default());
}

/// Pinta el fondo del acabado cristal al tamaño de la ventana, o lo suelta si no se usa.
fn pintar_paisaje(app: &App) {
    let tam = app.window().size();
    let Some(p) = PAISAJE.get() else {
        if PINTADO.take().is_some() {
            app.global::<Tono>().set_paisaje(Image::default());
        }
        return;
    };
    let nuevo = (p, tam.width, tam.height);
    if tam.width == 0 || tam.height == 0 || PINTADO.get() == Some(nuevo) {
        return;
    }
    PINTADO.set(Some(nuevo));
    app.global::<Tono>().set_paisaje(Image::from_rgb8(p.pintar(tam.width, tam.height)));
}

/// Vuelve a pintar el fondo cuando la ventana termina de cambiar de tamaño.
pub fn conectar(app: &App) {
    let w = app.as_weak();
    app.global::<Tono>().on_pintar_paisaje(move || {
        let w = w.clone();
        ESPERA.with_borrow(|t| {
            t.start(TimerMode::SingleShot, Duration::from_millis(60), move || {
                if let Some(app) = w.upgrade() {
                    pintar_paisaje(&app);
                }
            });
        });
    });
}

/// Blanco sobre `fondo` con transparencia `alfa`: cómo se ve un vidrio encima.
fn sobre(fondo: u32, alfa: u32) -> u32 {
    mezcla(fondo, 0xffffff, alfa as f32 / 255.0)
}

/// Texto principal, texto suave y rótulo que se leen en todo el fondo, con vidrio encima o sin él.
fn textos_vidrio(p: &Paisaje, texto: u32, acento: u32, claro: bool) -> [u32; 3] {
    let todos = p.manchas.into_iter().chain([p.base]);
    // El peor lugar: el más oscuro en el modo claro; en el oscuro, el más claro bajo el vidrio.
    let peor = if claro {
        todos.min_by(|a, b| tema::luz(*a).total_cmp(&tema::luz(*b)))
    } else {
        todos.map(|c| sobre(c, VIDRIO_A)).max_by(|a, b| tema::luz(*a).total_cmp(&tema::luz(*b)))
    }
    .unwrap_or(p.base);
    [legible(texto, peor, 7.0), legible(mezcla(texto, peor, 0.30), peor, 4.5), legible(acento, peor, 4.5)]
}

/// Transparencia del vidrio en el modo oscuro, arriba y abajo de cada tarjeta.
const VIDRIO_A: u32 = 0x20;
const VIDRIO_B: u32 = 0x10;

pub fn aplicar(app: &App, a: &Ajustes) {
    let t = app.global::<Tono>();
    let (oscuro, medio, acento) = colores(TEMAS[indice(TEMAS, &a.tema)].0);
    let acabado = ACABADOS[indice(ACABADOS, &a.acabado)].0;
    // Neutro: superficies grises, sólo el acento lleva el color del tema.
    let (tinte, oscuro) = if acabado == "neutro" { (0x6f7074, 0x101113) } else { (medio, oscuro) };
    // Mate: los mismos colores, apagados, para que descansen la vista.
    let mate = acabado == "mate";
    let (tinte, oscuro, acento) = if mate { sobrio(tinte, oscuro, acento, a.claro) } else { (tinte, oscuro, acento) };
    let fuerte = acabado == "contraste";

    // Cuánto tinte lleva cada superficie, del fondo a los bordes.
    let (base, texto, mut k) = if a.claro {
        let texto = if fuerte { 0x000000 } else { mezcla(0x1b1916, tinte, 0.12) };
        (0xfbf9f4, texto, [0.14, 0.06, 0.20, 0.0, 0.10, 0.28, 0.34, 0.50, 0.26])
    } else {
        let texto = if fuerte { 0xffffff } else { mezcla(0xf3eddf, tinte, 0.05) };
        (mezcla(0x0a0b0c, oscuro, 0.55), texto, [0.08, 0.20, 0.14, 0.02, 0.30, 0.46, 0.55, 0.75, 0.0])
    };
    let (base, texto) = match (mate, a.claro) {
        (true, true) => {
            k = [0.08, 0.02, 0.13, 0.0, 0.03, 0.18, 0.24, 0.36, 0.16];
            (0xfaf8f4, texto)
        }
        (true, false) => {
            k = [0.05, 0.12, 0.08, 0.0, 0.17, 0.28, 0.34, 0.46, 0.0];
            (mezcla(0x131416, oscuro, 0.5), mezcla(0xe6e2d9, tinte, 0.05))
        }
        _ => (base, texto),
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

    let cristal = acabado == "cristal";
    t.set_vidrio(cristal);
    let nada = velado(0, 0);
    if cristal {
        let p = Paisaje::new((oscuro, medio, acento), a.claro);
        PAISAJE.set(Some(p));
        let [texto, suave, rotulo] = textos_vidrio(&p, texto, acento, a.claro);
        t.set_texto(color(texto));
        t.set_suave(color(suave));
        t.set_rotulo(color(rotulo));
        // Hasta que esté pintado el fondo, un degradado con los mismos colores.
        t.set_fondo(color(p.base));
        t.set_brillo_a(color(p.manchas[0]));
        t.set_brillo_b(color(p.manchas[2]));
        // Lo que se abre encima no es transparente, para que se lea.
        t.set_opaco(color(if a.claro { mezcla(p.base, 0xffffff, 0.6) } else { mezcla(p.base, p.manchas[0], 0.35) }));
        let blanco = |oscuro: u32, claro: u32| velado(0xffffff, if a.claro { claro } else { oscuro });
        t.set_panel_a(blanco(VIDRIO_A, 0xa8));
        t.set_panel_b(blanco(VIDRIO_B, 0x68));
        t.set_lateral_a(blanco(VIDRIO_A, 0xa8));
        t.set_tarjeta_a(blanco(VIDRIO_A, 0xb8));
        t.set_tarjeta_b(blanco(VIDRIO_B, 0x70));
        t.set_elegida_a(blanco(0x3c, 0xf0));
        t.set_elegida_b(blanco(0x1c, 0xb0));
        t.set_hover(blanco(0x30, 0xd8));
        t.set_campo(if a.claro { velado(0xffffff, 0xb0) } else { velado(0x000000, 0x4c) });
        t.set_visor(nada);
        t.set_borde(if a.claro { velado(mezcla(p.base, texto, 0.55), 0x58) } else { velado(0xffffff, 0x3a) });
        t.set_reflejo(blanco(0x78, 0xff));
        t.set_sombra(velado(if a.claro { mezcla(texto, medio, 0.3) } else { 0 }, if a.claro { 0x22 } else { 0x40 }));
        // El botón principal brilla hacia el lado que no le quita contraste a su texto.
        let oscuro_encima = contraste(acento, 0x17130a) >= contraste(acento, 0xffffff);
        t.set_principal_a(color(if oscuro_encima { mezcla(acento, 0xffffff, 0.42) } else { acento }));
        t.set_principal_b(color(if oscuro_encima { acento } else { mezcla(acento, 0, 0.22) }));
    } else {
        PAISAJE.set(None);
        t.set_brillo_a(color(fondo));
        t.set_brillo_b(color(fondo));
        t.set_panel_a(color(panel));
        t.set_panel_b(color(panel));
        t.set_lateral_a(color(lateral));
        t.set_visor(color(visor));
        t.set_campo(color(campo));
        t.set_tarjeta_a(color(tarjeta));
        t.set_tarjeta_b(color(tarjeta));
        t.set_hover(color(hover));
        t.set_elegida_a(color(elegida));
        t.set_elegida_b(color(elegida));
        t.set_borde(color(borde));
        t.set_reflejo(nada);
        t.set_sombra(nada);
    }
    pintar_paisaje(app);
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

    #[test]
    fn el_vidrio_se_lee_en_todos_los_temas() {
        for (id, _) in TEMAS {
            for claro in [false, true] {
                let c = colores(id);
                let p = Paisaje::new(c, claro);
                let [texto, suave, rotulo] = textos_vidrio(&p, if claro { 0x1b1916 } else { 0xf3eddf }, c.2, claro);
                let alfas = if claro { [0, 0x70, 0xb8] } else { [0, VIDRIO_B, VIDRIO_A] };
                for f in p.manchas.into_iter().chain([p.base]).flat_map(|m| alfas.map(|a| sobre(m, a))) {
                    assert!(contraste(texto, f) >= 6.9, "{id} {claro}: texto");
                    assert!(contraste(suave, f) >= 4.4 && contraste(rotulo, f) >= 4.4, "{id} {claro}: suave o rótulo");
                }
            }
        }
    }

    #[test]
    fn el_fondo_de_vidrio_cubre_la_ventana() {
        let p = Paisaje::new(colores("starlogs"), false);
        for (w, h) in [(1, 1), (16, 33), (1257, 821)] {
            let b = p.pintar(w, h);
            assert_eq!((b.width(), b.height()), (w, h));
        }
    }
}
