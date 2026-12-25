//! Aspecto de la ventana: un tema (los colores), un acabado y el modo claro u oscuro.

use crate::almacen::Ajustes;
use crate::dibujo::paisaje::{self, Tonos};
use crate::fiestas;
use crate::tema::{self, contraste, legible, mezcla};
use crate::{App, Tono};
use slint::{Color, ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// Temas de la ventana: el clan del que toma los colores (es lo que se guarda) y su nombre.
/// El primero, el de la app, es el que se usa si no hay otro elegido; él y los de las fiestas tienen
/// colores propios. Los de las fiestas se muestran según `fiestas`.
pub const TEMAS: &[(&str, &str)] = &[
    ("starlogs", "Starlogs"),
    ("trueno", "Bosque"),
    ("rio", "Océano"),
    ("viento", "Arena"),
    ("sombra", "Ciruela"),
    ("estelar", "Medianoche"),
    ("tribu", "Pizarra"),
    ("navidad", "Navidad"),
    ("anionuevo", "Año nuevo"),
];

/// Acabados de la ventana.
pub const ACABADOS: &[(&str, &str)] = &[("mate", "Mate"), ("cristal", "Cristal"), ("neutro", "Neutro"), ("contraste", "Contraste alto")];

/// Los colores del logo: cielo de noche, la órbita índigo y el azul de la estrella.
const STARLOGS: (u32, u32, u32) = (0x141a3a, 0x5c5ccf, 0x45b4f2);
/// Cielo de noche, verde pino y dorado.
const NAVIDAD: (u32, u32, u32) = (0x0e1a36, 0x2f7d68, 0xf2c04a);
/// Medianoche, vino y champaña.
const ANIO_NUEVO: (u32, u32, u32) = (0x10102e, 0x7d3a66, 0xf3cf7a);

/// Fondo oscuro, tinte y acento de un tema de la ventana.
pub fn colores(id: &str) -> (u32, u32, u32) {
    match id {
        "starlogs" => STARLOGS,
        "navidad" => NAVIDAD,
        "anionuevo" => ANIO_NUEVO,
        _ => {
            let t = tema::buscar(id);
            (t.oscuro, t.medio, t.acento)
        }
    }
}

/// Los temas que se pueden elegir, en orden.
fn disponibles() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    TEMAS.iter().filter(|(id, _)| fiestas::disponible(id))
}

/// El tema de esa posición en la lista de Configuración.
pub fn tema(posicion: i32) -> &'static str {
    disponibles().nth(posicion.max(0) as usize).unwrap_or(&TEMAS[0]).0
}

/// La posición de un tema en la lista de Configuración.
pub fn elegido(id: &str) -> i32 {
    disponibles().position(|(i, _)| *i == id).unwrap_or(0) as i32
}

pub fn nombres_de_temas() -> Vec<String> {
    disponibles().map(|(id, n)| if *id == "anionuevo" { format!("{} {}", tr!(*n), fiestas::ANIO) } else { tr!(*n).to_string() }).collect()
}

/// Posición y nombre del tema que ofrecen las novedades de esa versión.
pub fn de_novedades(version: &str) -> Option<(i32, String)> {
    let p = elegido(fiestas::de_novedades(version)?);
    Some((p, nombres_de_temas().swap_remove(p as usize)))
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

/// Fondo de la ventana: el color de base, el de cada mancha y el dibujo del tema encima.
#[derive(Clone, Copy, PartialEq)]
struct Fondo {
    base: u32,
    /// En los acabados sin manchas son iguales a la base.
    manchas: [u32; 4],
    dibujo: Option<Dibujo>,
}

/// El dibujo de un tema: sus colores y cuánto se nota, de 0 a 1.
#[derive(Clone, Copy, PartialEq)]
struct Dibujo {
    id: &'static str,
    tonos: Tonos,
    fuerza: f32,
}

impl Fondo {
    fn liso(base: u32) -> Self {
        Self { base, manchas: [base; 4], dibujo: None }
    }

    /// El del acabado cristal, con manchas sacadas de los colores del tema.
    fn cristal((oscuro, medio, acento): (u32, u32, u32), claro: bool) -> Self {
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
        Self { base, manchas, dibujo: None }
    }

    /// Todos los colores que puede haber detrás de un texto, con el dibujo a la fuerza dada.
    fn detras(&self, tonos: &[u32], fuerza: f32) -> Vec<u32> {
        let lisos = self.manchas.into_iter().chain([self.base]);
        lisos.flat_map(|f| tonos.iter().map(move |t| mezcla(f, *t, fuerza)).chain([f])).collect()
    }

    /// El fondo con las manchas ya difuminadas y el dibujo encima. `esc`: píxeles por unidad.
    fn pintar(&self, w: u32, h: u32, esc: f32) -> SharedPixelBuffer<Rgb8Pixel> {
        let mut buf = self.pintar_manchas(w, h);
        let dibujo = self.dibujo.and_then(|d| Some((paisaje::pintar(d.id, &d.tonos, w, h, esc)?, d.fuerza)));
        if let Some((pm, fuerza)) = dibujo {
            // En 256 avos; el dibujo ya viene multiplicado por su transparencia.
            let f = (fuerza * 256.0) as u32;
            for (p, d) in buf.make_mut_slice().iter_mut().zip(pm.pixels()).filter(|(_, d)| d.alpha() > 0) {
                let resto = 255 * 256 - d.alpha() as u32 * f;
                let v = |p: u8, d: u8| ((p as u32 * resto / 255 + d as u32 * f) >> 8).min(255) as u8;
                *p = Rgb8Pixel { r: v(p.r, d.red()), g: v(p.g, d.green()), b: v(p.b, d.blue()) };
            }
        }
        buf
    }

    /// Las manchas solas. Se calcula en una grilla gruesa y se suaviza,
    /// con un poco de ruido para que no se noten escalones entre los colores.
    fn pintar_manchas(&self, w: u32, h: u32) -> SharedPixelBuffer<Rgb8Pixel> {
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
    /// El fondo elegido, si no es de un solo color, y el que ya está pintado.
    static PAISAJE: Cell<Option<Fondo>> = const { Cell::new(None) };
    static PINTADO: Cell<Option<(Fondo, u32, u32)>> = const { Cell::new(None) };
    static ESPERA: RefCell<Timer> = RefCell::new(Timer::default());
}

/// Pinta el fondo al tamaño de la ventana, o lo suelta si es de un solo color.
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
    app.global::<Tono>().set_paisaje(Image::from_rgb8(p.pintar(tam.width, tam.height, app.window().scale_factor())));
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

/// Un color con su transparencia, de 0 a 255.
type Velo = (u32, u32);

/// Vidrio teñido del color del tema: el de los paneles y el de la pestaña elegida.
fn vidrios(p: &Fondo, (_, medio, acento): (u32, u32, u32), claro: bool) -> (Velo, Velo) {
    if claro {
        ((mezcla(0xffffff, medio, 0.10), 0x78), (mezcla(0xffffff, medio, 0.38), 0xa5))
    } else {
        ((mezcla(p.base, medio, 0.62), 0x60), (mezcla(medio, acento, 0.18), 0x52))
    }
}

/// Texto principal, texto suave y rótulo que se leen en todo el fondo, con lo que haya encima, y
/// la fuerza con la que se puede ver el dibujo.
fn textos(p: &Fondo, tonos: Option<&Tonos>, encima: &[Velo], [texto, suave, rotulo]: [u32; 3], claro: bool) -> ([u32; 3], f32) {
    // El peor lugar: el más oscuro en el modo claro y el más claro en el oscuro.
    let peor = |fuerza: f32| {
        let solos = p.detras(tonos.map_or(&[][..], |t| t), fuerza);
        let vidrio = solos.iter().map(|c| encima.iter().fold(*c, |c, v| mezcla(c, v.0, v.1 as f32 / 255.0)));
        let todos = vidrio.collect::<Vec<_>>().into_iter().chain(solos);
        let orden = |a: &u32, b: &u32| tema::luz(*a).total_cmp(&tema::luz(*b));
        if claro { todos.min_by(orden) } else { todos.max_by(orden) }.unwrap_or(p.base)
    };
    let minimo = if encima.is_empty() { 6.0 } else { 5.2 };
    let mut fuerza = if tonos.is_none() { 0.0 } else if claro { 0.36 } else { 0.34 };
    while fuerza > 0.12 && contraste(texto, peor(fuerza)) < minimo {
        fuerza -= 0.01;
    }
    let peor = peor(fuerza);
    ([legible(texto, peor, minimo), legible(suave, peor, 4.5), legible(rotulo, peor, 4.5)], fuerza)
}

pub fn aplicar(app: &App, a: &Ajustes) {
    let t = app.global::<Tono>();
    let id = tema(elegido(&a.tema));
    let (oscuro, medio, acento) = colores(id);
    let mut tonos = Some(paisaje::tonos(id, (oscuro, medio, acento)));
    let acabado = ACABADOS[indice(ACABADOS, &a.acabado)].0;
    // Neutro: superficies grises, sólo el acento lleva el color del tema.
    let (tinte, oscuro) = if acabado == "neutro" { (0x6f7074, 0x101113) } else { (medio, oscuro) };
    match acabado {
        "neutro" => tonos = tonos.map(|t| t.map(|c| apagar(c, 0.9))),
        // Nada detrás de los textos.
        "contraste" => tonos = None,
        _ => {}
    }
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

    t.set_guirnalda(match id {
        "navidad" => 1,
        "anionuevo" => 2,
        _ => 0,
    });
    let cristal = acabado == "cristal";
    t.set_vidrio(cristal);
    let colores = (oscuro, medio, acento);
    let mut p = if cristal { Fondo::cristal(colores, a.claro) } else { Fondo::liso(fondo) };
    let (panel_v, elegida_v) = vidrios(&p, colores, a.claro);
    let encima: &[Velo] = if cristal { &[panel_v, elegida_v] } else { &[] };
    if cristal || tonos.is_some() {
        let deseados = if cristal { [texto, mezcla(texto, p.base, 0.36), acento] } else { [texto, suave, rotulo] };
        let ([texto, suave, rotulo], fuerza) = textos(&p, tonos.as_ref(), encima, deseados, a.claro);
        t.set_texto(color(texto));
        t.set_suave(color(suave));
        t.set_rotulo(color(rotulo));
        p.dibujo = tonos.map(|tonos| Dibujo { id, tonos, fuerza });
        PAISAJE.set(Some(p));
    } else {
        PAISAJE.set(None);
    }
    t.set_con_paisaje(cristal || tonos.is_some());
    t.set_brillo_a(color(p.manchas[0]));
    t.set_brillo_b(color(p.manchas[2]));
    if cristal {
        // Hasta que esté pintado el fondo, un degradado con los mismos colores.
        t.set_fondo(color(p.base));
        // Lo que se abre encima no es transparente, para que se lea.
        t.set_opaco(color(if a.claro { mezcla(p.base, 0xffffff, 0.6) } else { mezcla(p.base, medio, 0.22) }));
        let vidrio = |(c, alfa): Velo| velado(c, alfa);
        t.set_panel(velado(panel_v.0, if a.claro { 0x96 } else { 0x80 }));
        t.set_lateral(vidrio(panel_v));
        t.set_tarjeta(if a.claro { velado(0xffffff, 0x96) } else { velado(medio, 0x48) });
        t.set_hover(if a.claro { velado(0xffffff, 0xd0) } else { velado(medio, 0x70) });
        t.set_elegida(vidrio(elegida_v));
        t.set_campo(if a.claro { velado(0xffffff, 0x96) } else { velado(mezcla(0, oscuro, 0.5), 0x78) });
        t.set_visor(velado(0, 0));
        t.set_borde(if a.claro { velado(medio, 0x6e) } else { velado(mezcla(medio, 0xffffff, 0.18), 0x87) });
    } else {
        t.set_panel(color(panel));
        // Con dibujo detrás, el costado lo deja entrever.
        t.set_lateral(velado(lateral, if tonos.is_some() { 0xb8 } else { 0xff }));
        t.set_visor(if tonos.is_some() { velado(0, 0) } else { color(visor) });
        t.set_campo(color(campo));
        t.set_tarjeta(color(tarjeta));
        t.set_hover(color(hover));
        t.set_elegida(color(elegida));
        t.set_borde(color(borde));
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
        // Salvo el de la app y los de las fiestas, cada tema es el de un clan que existe.
        assert!(TEMAS[1..].iter().all(|(id, _)| ["navidad", "anionuevo"].contains(id) || tema::buscar(id).id == *id));
        assert_eq!(indice(TEMAS, &Ajustes::default().tema), 0);
    }

    #[test]
    fn los_textos_se_leen_sobre_el_dibujo() {
        for (id, _) in TEMAS {
            for claro in [false, true] {
                let c = colores(id);
                let tonos = paisaje::tonos(id, c);
                let texto = if claro { 0x1b1916 } else { 0xe6e2d9 };
                for cristal in [false, true] {
                    let p = if cristal { Fondo::cristal(c, claro) } else { Fondo::liso(if claro { 0xf2f0ec } else { 0x191c1f }) };
                    let (panel, elegida) = vidrios(&p, c, claro);
                    let encima = if cristal { vec![panel, elegida] } else { vec![] };
                    let ([texto, suave, rotulo], fuerza) = textos(&p, Some(&tonos), &encima, [texto, mezcla(texto, p.base, 0.36), c.2], claro);
                    assert!(fuerza >= 0.11, "{id} {claro}: el dibujo no se ve");
                    for f in p.detras(&tonos, fuerza) {
                        let v = encima.iter().fold(f, |f, v| mezcla(f, v.0, v.1 as f32 / 255.0));
                        for f in [f, v] {
                            assert!(contraste(texto, f) >= 5.1, "{id} {claro} {cristal}: texto");
                            assert!(contraste(suave, f) >= 4.4 && contraste(rotulo, f) >= 4.4, "{id} {claro} {cristal}: suave o rótulo");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn el_fondo_cubre_la_ventana() {
        let mut p = Fondo::cristal(colores("starlogs"), false);
        for (w, h) in [(1, 1), (16, 33), (1257, 821)] {
            let b = p.pintar(w, h, 1.0);
            assert_eq!((b.width(), b.height()), (w, h));
        }
        // De un solo color, sin ruido; el dibujo a toda fuerza tapa con su color.
        p = Fondo::liso(0x102030);
        assert!(p.pintar(40, 40, 1.0).as_slice().iter().all(|p| (p.r, p.g, p.b) == (0x10, 0x20, 0x30)));
        p.dibujo = Some(Dibujo { id: "viento", tonos: [0xffffff; 8], fuerza: 1.0 });
        let b = p.pintar(1240, 820, 1.0);
        assert!(b.as_slice().last().is_some_and(|p| p.r >= 0xfd && p.g >= 0xfd && p.b >= 0xfd));
    }
}
