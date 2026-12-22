//! Árbol genealógico: el lienzo donde se acomodan los recuadros en la app y la imagen que se
//! descarga. Los dos salen de `dibujar`, así lo que se ve es lo que se guarda.

use super::*;
use crate::modelo::{ARBOL_ALTO, ARBOL_ANCHO, CAJA_ALTO, CAJA_ANCHO, Familiar};

use std::collections::{HashMap, HashSet};

/// Franja del título en la imagen descargada.
const FRANJA: f32 = 100.0;
/// Margen alrededor de los recuadros en la imagen descargada.
const AIRE: f32 = 60.0;
/// Lado más largo de la imagen descargada, en px.
const MAX_PX: f32 = 7000.0;
const CORAZON: &str = "M50 90 C18 66 6 48 8 32 C10 12 36 6 50 28 C64 6 90 12 92 32 C94 48 82 66 50 90 Z";
const CARA: &str = "M18 12 L37 29 C45 26 55 26 63 29 L82 12 C88 32 87 46 85 56 C82 78 66 88 50 88 C34 88 18 78 15 56 C13 46 12 32 18 12 Z";

/// La vista de partida del lienzo (que no tiene bordes), para las pruebas.
#[cfg(test)]
pub fn lienzo(f: &Ficha, fu: &mut Fuentes, ancho_px: u32) -> Option<Pixmap> {
    vista(f, fu, [0.0, 0.0, ARBOL_ANCHO, ARBOL_ALTO], ancho_px as f32 / ARBOL_ANCHO, None)
}

/// Lo que sobra alrededor del recuadro suelto (`recuadro`), para la sombra.
pub const BORDE_CAJA: f32 = 12.0;
/// Grosor de las uniones, en unidades del lienzo.
pub const GROSOR: f32 = 5.0;

/// Un recuadro solo, para moverlo con el dedo sin redibujar el árbol: mide
/// `CAJA_ANCHO + 2 * BORDE_CAJA` por `CAJA_ALTO + 2 * BORDE_CAJA` unidades.
pub fn recuadro(f: &Ficha, fu: &mut Fuentes, id: u32, esc: f32) -> Option<Pixmap> {
    let g = f.arbol.iter().find(|g| g.id == id)?;
    let (w, h) = (CAJA_ANCHO + 2.0 * BORDE_CAJA, CAJA_ALTO + 2.0 * BORDE_CAJA);
    let mut px = Pixmap::new((w * esc).round().max(1.0) as u32, (h * esc).round().max(1.0) as u32)?;
    let c = colores(f);
    {
        let mut pm = px.as_mut();
        let mut p = Pincel { pm: &mut pm, esc };
        caja(&mut p, g, BORDE_CAJA, BORDE_CAJA, &c);
    }
    let mut pm = px.as_mut();
    nombre(f, fu, &mut pm, esc, g, BORDE_CAJA + CAJA_ANCHO / 2.0, BORDE_CAJA + CAJA_ALTO, &c);
    fu.aliviar();
    Some(px)
}

/// Las uniones que tocan al gato `id`, como trazado SVG en unidades del lienzo (para la app,
/// mientras se arrastra ese recuadro).
pub fn trazos(f: &Ficha, id: u32) -> String {
    let mut s = String::new();
    for (ids, puntos) in uniones(f).lineas.iter().flat_map(|(ids, tramos)| tramos.iter().map(move |t| (ids, t))) {
        if ids.contains(&id) {
            for (i, (x, y)) in puntos.iter().enumerate() {
                s += &format!("{}{:.1} {:.1} ", if i == 0 { "M" } else { "L" }, x, y);
            }
        }
    }
    s
}

/// Color de las uniones.
pub fn tinta(f: &Ficha) -> u32 {
    let c = colores(f);
    let tinta = mezcla(c.t.medio, 0x000000, if c.noche { 0.0 } else { 0.35 });
    if f.arbol_color.is_some() { tema::legible(tinta, c.papel, 2.5) } else { tinta }
}

/// Los colores de la ficha, sobre el fondo elegido para el árbol.
fn colores(f: &Ficha) -> Colores {
    let mut c = colores_en(f, f.arbol_color.or(f.colores[crate::modelo::PAPEL]));
    if f.arbol_color.is_some() {
        // El título va directo sobre el fondo.
        c.fuerte = tema::legible(c.fuerte, c.papel, 4.5);
    }
    c
}

/// El color del fondo del árbol.
pub fn papel(f: &Ficha) -> u32 {
    colores(f).papel
}

/// Muestra de un patrón con los colores del árbol, para elegirlo.
pub fn muestra(f: &Ficha, patron: &str) -> Option<Pixmap> {
    let (w, h, esc) = (440.0, 210.0, 0.55);
    let mut px = Pixmap::new((w * esc) as u32, (h * esc) as u32)?;
    let mut pm = px.as_mut();
    patron::fondo(&mut Pincel { pm: &mut pm, esc }, &colores(f), patron, [0.0, 0.0, w, h], (0.0, 0.0), false);
    Some(px)
}

/// Texto sobre el papel del árbol vacío.
pub fn texto(f: &Ficha) -> u32 {
    let c = colores(f);
    crate::tema::legible(c.suave, c.papel, 4.5)
}

type Tramo = Vec<(f32, f32)>;

/// Las líneas del árbol, cada una con los gatos que toca y sus tramos (uno solo, o los guiones
/// de una unión adoptiva), y los corazones de las parejas.
struct Uniones {
    lineas: Vec<(Vec<u32>, Vec<Tramo>)>,
    corazones: Vec<([u32; 2], (f32, f32))>,
}

/// Parte una línea en guiones, para las uniones adoptivas.
fn guiones(puntos: &[(f32, f32)]) -> Vec<Tramo> {
    let mut v = vec![];
    for q in puntos.windows(2) {
        let ((ax, ay), (bx, by)) = (q[0], q[1]);
        let largo = (bx - ax).hypot(by - ay);
        if largo < 0.5 {
            continue;
        }
        // Con gatos muy lejos los guiones se alargan, para no hacer miles.
        let n = (largo / 26.0).round().clamp(1.0, 300.0);
        let en = |k: f32| (ax + (bx - ax) * k, ay + (by - ay) * k);
        // Empieza y termina con un guion, así las esquinas quedan cerradas.
        let paso = 1.0 / (n - 0.42);
        v.extend((0..n as u32).map(|i| vec![en(i as f32 * paso), en(((i as f32 + 0.58) * paso).min(1.0))]));
    }
    v
}

fn uniones(f: &Ficha) -> Uniones {
    let por_id: HashMap<u32, &Familiar> = f.arbol.iter().map(|g| (g.id, g)).collect();
    let mut u = Uniones { lineas: vec![], corazones: vec![] };
    let padres = |g: &Familiar| -> Vec<(&Familiar, bool)> {
        g.padres().into_iter().zip(g.adoptivos).filter_map(|(p, a)| Some((*por_id.get(&p?)?, a))).collect()
    };
    // Parejas: los dos padres de un mismo hijo, unidos por una línea.
    let mut parejas = HashSet::new();
    for g in &f.arbol {
        if let [(a, _), (b, _)] = padres(g)[..] {
            parejas.insert((a.id.min(b.id), a.id.max(b.id)));
        }
    }
    let mut parejas: Vec<_> = parejas.into_iter().collect();
    parejas.sort_unstable();
    for &(a, b) in &parejas {
        let (ga, gb) = (por_id[&a], por_id[&b]);
        u.lineas.push((vec![a, b], vec![vec![(ga.x, ga.y), (gb.x, gb.y)]]));
    }
    // Cada hijo cuelga del medio de la línea de sus padres, o del único que tenga. Si sólo uno de
    // los dos es adoptivo cuelga de cada uno por separado, y las dos líneas llegan lado a lado.
    let colgantes = f.arbol.iter().flat_map(|g| match padres(g)[..] {
        [(a, x), (b, y)] if x == y => vec![(g, x, 0.0, vec![a, b])],
        [(a, x), (b, y)] => {
            let k = if a.x <= b.x { -24.0 } else { 24.0 };
            vec![(g, x, k, vec![a]), (g, y, -k, vec![b])]
        }
        [(a, x)] => vec![(g, x, 0.0, vec![a])],
        _ => vec![],
    });
    for (g, adoptivo, lado, padres) in colgantes {
        let (sx, sy, abajo) = match padres[..] {
            [a, b] => ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, a.y.max(b.y) + CAJA_ALTO / 2.0),
            [a] => (a.x, a.y + CAJA_ALTO / 2.0, a.y + CAJA_ALTO / 2.0),
            _ => continue,
        };
        let arriba = g.y - CAJA_ALTO / 2.0;
        let barra = if arriba > abajo { (abajo + arriba) / 2.0 } else { (sy + arriba) / 2.0 };
        let barra = if adoptivo { barra + 20.0 } else { barra };
        let mut ids: Vec<u32> = padres.iter().map(|p| p.id).collect();
        ids.push(g.id);
        let puntos = vec![(sx, sy), (sx, barra), (g.x + lado, barra), (g.x + lado, arriba)];
        u.lineas.push((ids, if adoptivo { guiones(&puntos) } else { vec![puntos] }));
    }
    for &(a, b) in &parejas {
        let (ga, gb) = (por_id[&a], por_id[&b]);
        u.corazones.push(([a, b], ((ga.x + gb.x) / 2.0, (ga.y + gb.y) / 2.0)));
    }
    u
}

/// El nombre de un gato al pie de su recuadro; (x, abajo): centro y borde de abajo del recuadro.
fn nombre(f: &Ficha, fu: &mut Fuentes, pm: &mut tiny_skia::PixmapMut, esc: f32, g: &Familiar, x: f32, abajo: f32, c: &Colores) {
    let crema = tema::legible(mezcla(0xfdf5e0, c.t.acento, 0.08), mezcla(c.t.oscuro, c.t.medio, 0.5), 4.5);
    let n = g.nombre.trim();
    let n = if n.is_empty() { "—" } else { n };
    let par = fu.ajustar(n, fu.buscar(&f.fuente_titulos), 25.0, 13.0, CAJA_ANCHO - 16.0);
    let ancho = par.lineas.first().map_or(0.0, |l| l.ancho);
    let y = abajo - 46.0;
    fu.dibujar(pm, esc, &par, x - ancho / 2.0, y + (38.0 - par.alto()) / 2.0, rgb(crema));
}

/// Sólo el trozo `ventana` del lienzo (en unidades del lienzo), a `esc` píxeles por unidad:
/// con la cámara cerca no hace falta dibujar todo el árbol a ese tamaño.
/// `sin`: un gato que no se dibuja, ni sus uniones (el que se está arrastrando).
pub fn vista(f: &Ficha, fu: &mut Fuentes, ventana: [f32; 4], esc: f32, sin: Option<u32>) -> Option<Pixmap> {
    dibujar(f, fu, ventana, None, None, esc, sin)
}

/// Lo que ocupan los recuadros: `[x0, y0, x1, y1]`, o `None` si no hay gatos.
fn ocupado(f: &Ficha) -> Option<[f32; 4]> {
    let mut r: Option<[f32; 4]> = None;
    for g in &f.arbol {
        let (a, b, c, d) = (g.x - CAJA_ANCHO / 2.0, g.y - CAJA_ALTO / 2.0, g.x + CAJA_ANCHO / 2.0, g.y + CAJA_ALTO / 2.0);
        r = Some(match r {
            None => [a, b, c, d],
            Some([x0, y0, x1, y1]) => [x0.min(a), y0.min(b), x1.max(c), y1.max(d)],
        });
    }
    r
}

/// Lo que hay que mirar para ver a todos los gatos, con un margen: `[x, y, ancho, alto]`.
/// Sin gatos, la vista de partida.
pub fn encuadre(f: &Ficha) -> [f32; 4] {
    let Some([x0, y0, x1, y1]) = ocupado(f) else { return [0.0, 0.0, ARBOL_ANCHO, ARBOL_ALTO] };
    // Sin acercarse tanto que un gato solo llene la pantalla.
    let (w, h) = ((x1 - x0 + 160.0).max(1200.0), (y1 - y0 + 160.0).max(750.0));
    [(x0 + x1 - w) / 2.0, (y0 + y1 - h) / 2.0, w, h]
}

/// Sólo lo que ocupan los recuadros, con un margen y el título arriba, para descargar.
pub fn imagen(f: &Ficha, fu: &mut Fuentes, titulo: &str) -> Option<Pixmap> {
    let [x0, y0, x1, y1] = ocupado(f)?;
    // Lo bastante ancho para que entre el título.
    let ancho = (x1 - x0 + 2.0 * AIRE).max(620.0);
    let x0 = (x0 + x1) / 2.0 - ancho / 2.0;
    // La franja del título va encima de la región de los recuadros.
    let hoja = [x0, y0 - AIRE - FRANJA, ancho, y1 - y0 + 2.0 * AIRE + FRANJA];
    let esc = (2.0f32).min(MAX_PX / ancho.max(hoja[3]));
    dibujar(f, fu, hoja, Some(hoja), Some(titulo), esc, None)
}

/// Dibuja la región `[x, y, ancho, alto]` del lienzo; con `titulo`, deja arriba una franja con él.
/// `ventana`: el trozo del lienzo que sale en la imagen; `hoja`: dónde está el papel con su marco
/// (la imagen descargada). Sin hoja, el papel sigue sin fin. En unidades del lienzo.
fn dibujar(
    f: &Ficha,
    fu: &mut Fuentes,
    [vx, vy, vw, vh]: [f32; 4],
    hoja: Option<[f32; 4]>,
    titulo: Option<&str>,
    esc: f32,
    sin: Option<u32>,
) -> Option<Pixmap> {
    let franja = if titulo.is_some() { FRANJA } else { 0.0 };
    let mut px = Pixmap::new((vw * esc).round().max(1.0) as u32, (vh * esc).round().max(1.0) as u32)?;
    let c = colores(f);
    let t = c.t;
    // De coordenadas del lienzo a las de esta imagen; (ox, oy) es la esquina del papel.
    let en = |x: f32, y: f32| (x - vx, y - vy);
    let marco = mezcla(t.medio, 0x000000, 0.3);
    let tinta = rgb(tinta(f));
    let fuera = |ids: &[u32]| sin.is_some_and(|s| ids.contains(&s));
    let gatos: Vec<&Familiar> = f.arbol.iter().filter(|g| Some(g.id) != sin).collect();

    {
        let mut pm = px.as_mut();
        let mut p = Pincel { pm: &mut pm, esc };
        let papel = hoja.unwrap_or([vx, vy, vw, vh]);
        patron::fondo(&mut p, &c, &f.arbol_patron, papel, (vx, vy), hoja.is_some());
        // La imagen descargada: viñeteado, marco y la raya bajo el título.
        if let Some([hx, hy, w, h]) = hoja {
            let (ox, oy) = en(hx, hy);
            let papel = rect(ox, oy, w, h);
            p.halo(ox + w / 2.0, oy + h / 2.0, w.max(h) * 0.6, t.luna, if c.noche { 0.08 } else { 0.2 });
            let borde = if c.noche { 0x000000 } else { mezcla(c.papel, 0x24130a, 0.6) };
            for ((ax, ay), (bx, by)) in [((0.0, 0.0), (140.0, 0.0)), ((w, 0.0), (w - 140.0, 0.0)), ((0.0, h), (0.0, h - 180.0)), ((0.0, 0.0), (0.0, 140.0))] {
                p.degradado(&papel, (ox + ax, oy + ay), (ox + bx, oy + by), vec![parada(0.0, alfa(borde, 0.2)), parada(1.0, alfa(borde, 0.0))]);
            }
            p.linea(&rect(ox + 6.0, oy + 6.0, w - 12.0, h - 12.0), rgb(marco), 12.0);
            p.linea(&placa(ox + 19.0, oy + 19.0, w - 38.0, h - 38.0, 22.0), rgb(t.acento), 2.2);
            for (x, y) in [(19.0, 19.0), (w - 19.0, 19.0), (19.0, h - 19.0), (w - 19.0, h - 19.0)] {
                p.rellenar(&estrella(ox + x, oy + y, 10.0), rgb(t.acento));
            }
            if titulo.is_some() {
                p.rellenar(&rect(ox + 40.0, oy + franja - 14.0, w - 80.0, 2.5), alfa(t.acento, 0.8));
            }
        }

        let u = uniones(f);
        for (ids, tramos) in &u.lineas {
            if !fuera(ids) {
                for puntos in tramos {
                    p.linea(&segmentos(&puntos.iter().map(|&(x, y)| en(x, y)).collect::<Vec<_>>()), tinta, GROSOR);
                }
            }
        }
        for (ids, (x, y)) in &u.corazones {
            if !fuera(ids) {
                let (x, y) = en(*x, *y);
                p.rellenar(&circulo(x, y, 19.0), rgb(c.papel));
                p.figura(&[CORAZON], &[], (x, y), 30.0, 0.0, rgb(t.acento));
            }
        }
    }

    // Cada recuadro con su nombre: si uno tapa a otro, tapa también su nombre.
    let mut pm = px.as_mut();
    for g in &gatos {
        let (x, y) = en(g.x - CAJA_ANCHO / 2.0, g.y - CAJA_ALTO / 2.0);
        caja(&mut Pincel { pm: &mut pm, esc }, g, x, y, &c);
        let (x, abajo) = en(g.x, g.y + CAJA_ALTO / 2.0);
        nombre(f, fu, &mut pm, esc, g, x, abajo, &c);
    }
    if let (Some(titulo), Some([hx, hy, w, h])) = (titulo, hoja) {
        let (ox, oy) = en(hx, hy);
        let par = fu.ajustar(titulo, fu.buscar(&f.fuente_nombre), 46.0, 22.0, w - 100.0);
        let ancho = par.lineas.first().map_or(0.0, |l| l.ancho);
        fu.dibujar(&mut pm, esc, &par, ox + (w - ancho) / 2.0, oy + (franja - par.alto()) / 2.0 + 4.0, rgb(c.fuerte));
        marca_de_agua(&mut pm, esc, f, fu, (ox + w, oy + h), texto(f));
    }
    fu.aliviar();
    Some(px)
}

fn segmentos(puntos: &[(f32, f32)]) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(puntos[0].0, puntos[0].1);
    for q in &puntos[1..] {
        pb.line_to(q.0, q.1);
    }
    pb.finish().unwrap_or_else(|| rect(puntos[0].0, puntos[0].1, 1.0, 1.0))
}

/// Recuadro de un gato: imagen, nombre (lo escribe `dibujar`) y su sexo en la esquina.
fn caja(p: &mut Pincel, g: &Familiar, x: f32, y: f32, c: &Colores) {
    let t = &c.t;
    let (w, h) = (CAJA_ANCHO, CAJA_ALTO);
    p.rellenar(&placa(x + 4.0, y + 7.0, w, h, 14.0), alfa(0x000000, 0.25));
    let marco = placa(x, y, w, h, 14.0);
    let fondo = vec![parada(0.0, rgb(mezcla(t.oscuro, t.medio, 0.25))), parada(1.0, rgb(mezcla(t.oscuro, 0x000000, 0.2)))];
    p.degradado(&marco, (x, y), (x, y + h), fondo);

    let (fx, fy, fl) = (x + 10.0, y + 10.0, w - 20.0);
    let foto = placa(fx, fy, fl, fl, 10.0);
    match &g.imagen {
        Some(img) => {
            // Llena el cuadro; si sobra alto, se queda con la parte de arriba (la cara).
            let (iw, ih) = (img.pix.width() as f32, img.pix.height() as f32);
            let k = (fl / iw).max(fl / ih);
            let tr = Transform::from_translate(fx + (fl - iw * k) / 2.0, fy + (fl - ih * k) * 0.35).pre_scale(k, k);
            let shader = Pattern::new((*img.pix).as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, tr);
            let pi = Paint { shader, anti_alias: true, ..Default::default() };
            let base = p.t();
            p.pm.fill_path(&foto, &pi, FillRule::Winding, base, None);
        }
        None => {
            p.degradado(&foto, (fx, fy), (fx, fy + fl), vec![parada(0.0, rgb(t.medio)), parada(1.0, rgb(t.oscuro))]);
            let centro = (fx + fl / 2.0, fy + fl / 2.0 + 4.0);
            p.halo(centro.0, centro.1, fl * 0.55, t.luna, 0.2);
            p.figura(&[CARA], &[], centro, fl * 0.8, 0.0, rgb(mezcla(t.oscuro, 0x000000, 0.35)));
        }
    }
    p.linea(&foto, rgb(t.acento), 2.5);
    p.linea(&marco, rgb(mezcla(t.medio, 0x000000, 0.35)), 5.0);
    p.linea(&placa(x + 3.5, y + 3.5, w - 7.0, h - 7.0, 12.0), rgb(t.acento), 2.0);

    // Sexo: ♂ o ♀ dibujados (los caracteres no están en todas las fuentes).
    let (bx, by) = (x + w - 24.0, y + 24.0);
    p.rellenar(&circulo(bx, by, 18.0), rgb(t.oscuro));
    p.linea(&circulo(bx, by, 18.0), rgb(t.acento), 2.5);
    let tinta = rgb(mezcla(t.luna, 0xffffff, 0.3));
    if g.macho {
        let (cx, cy) = (bx - 3.0, by + 3.0);
        p.linea(&circulo(cx, cy, 6.5), tinta, 2.6);
        p.linea(&segmentos(&[(cx + 4.6, cy - 4.6), (bx + 9.0, by - 9.0)]), tinta, 2.6);
        p.linea(&segmentos(&[(bx + 2.0, by - 9.0), (bx + 9.0, by - 9.0), (bx + 9.0, by - 2.0)]), tinta, 2.6);
    } else {
        let (cx, cy) = (bx, by - 4.0);
        p.linea(&circulo(cx, cy, 6.5), tinta, 2.6);
        p.linea(&segmentos(&[(cx, cy + 6.5), (cx, by + 12.0)]), tinta, 2.6);
        p.linea(&segmentos(&[(cx - 5.0, by + 7.0), (cx + 5.0, by + 7.0)]), tinta, 2.6);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Imagen;

    fn familia() -> Ficha {
        let gato = |id, macho, x, y, padre, madre| Familiar { id, macho, x, y, padre, madre, nombre: format!("Gato {id}"), ..Default::default() };
        let mut f = Ficha::default();
        f.arbol = vec![
            gato(1, true, 500.0, 200.0, None, None),
            gato(2, false, 800.0, 200.0, None, None),
            gato(3, true, 650.0, 600.0, Some(1), Some(2)),
            Familiar { imagen: Imagen::desde_rgba(3, 5, vec![200; 60]).ok(), ..gato(4, false, 1000.0, 600.0, None, Some(2)) },
        ];
        f
    }

    #[test]
    fn el_texto_del_arbol_vacio_se_lee() {
        for t in crate::tema::TEMAS {
            for papel_oscuro in [false, true] {
                let f = Ficha { tema: t.id.into(), papel_oscuro, ..Default::default() };
                assert!(crate::tema::contraste(texto(&f), colores(&f).papel) >= 4.5, "{} {papel_oscuro}", t.id);
            }
            // Con un fondo elegido a mano, también las líneas y el título.
            for fondo in [0x000000, 0xffffff, 0x808080, 0xff0000, 0x2f6b3c, 0xf5c542, 0x1a2a6c] {
                let f = Ficha { tema: t.id.into(), arbol_color: Some(fondo), ..Default::default() };
                let c = colores(&f);
                assert!(c.papel == fondo && tema::contraste(texto(&f), fondo) >= 4.5, "{} {fondo:06x}", t.id);
                assert!(tema::contraste(tinta(&f), fondo) >= 2.5 && tema::contraste(c.fuerte, fondo) >= 4.5, "{} {fondo:06x}", t.id);
            }
        }
    }

    #[test]
    fn patrones_y_color_del_fondo() {
        let mut fu = Fuentes::new();
        let mut vistos = vec![];
        for (id, _) in patron::TODOS {
            let f = Ficha { arbol_patron: id.into(), ..Default::default() };
            let todo = vista(&f, &mut fu, [-400.0, -300.0, 800.0, 600.0], 1.0, None).unwrap();
            // Un trozo dibujado aparte calza con el resto.
            let trozo = vista(&f, &mut fu, [-100.0, 50.0, 300.0, 200.0], 1.0, None).unwrap();
            let igual = todo.clone_rect(IntRect::from_xywh(300, 350, 300, 200).unwrap()).unwrap();
            let lejos = trozo.data().iter().zip(igual.data()).filter(|(a, b)| a.abs_diff(**b) > 12).count();
            // Las huellas de siempre pueden quedar cortadas en la orilla de un trozo.
            assert!(id.is_empty() || lejos < 200, "{id}: {lejos}");
            vistos.push(todo.data().to_vec());
            assert!(muestra(&f, id).is_some());
        }
        for i in 1..vistos.len() {
            assert!(!vistos[..i].contains(&vistos[i]), "{}", patron::TODOS[i].0);
        }
        let mut f = Ficha { arbol_color: Some(0x204060), arbol_patron: "liso".into(), ..familia() };
        let px = vista(&f, &mut fu, [-900.0, -900.0, 50.0, 50.0], 1.0, None).unwrap();
        assert!(px.pixels().iter().all(|p| (p.red(), p.green(), p.blue()) == (0x20, 0x40, 0x60)));
        // La ficha sigue con su papel, y un patrón que esta versión no conoce no rompe nada.
        assert_ne!(super::super::colores(&f).papel, 0x204060);
        // Con MUESTRAS=carpeta guarda la imagen descargada con cada patrón, para mirarla.
        if let Some(dir) = std::env::var_os("MUESTRAS") {
            for ((id, _), color) in patron::TODOS.iter().zip([None, Some(0x141b3c), None, Some(0xdfe8d2), Some(0xf7dfe6), Some(0x2a1f45), Some(0x17171d), Some(0x9fc3dd), None]) {
                (f.arbol_patron, f.arbol_color) = ((*id).into(), color);
                let ruta = std::path::Path::new(&dir).join(format!("arbol-{id}.png"));
                imagen(&f, &mut fu, "Familia de Estrella").unwrap().save_png(ruta).unwrap();
            }
            f.arbol_color = Some(0x204060);
        }
        f.arbol_patron = "otro".into();
        assert!(imagen(&f, &mut fu, "Familia").is_some());
    }

    #[test]
    fn padres_del_mismo_sexo_y_adoptivos() {
        let mut f = familia();
        // El 3, de dos machos, uno adoptivo; el 7, de dos hembras adoptivas.
        f.arbol[1].macho = true;
        f.arbol[2].adoptivos = [false, true];
        for (id, x) in [(5, 1200.0), (6, 1500.0)] {
            f.arbol.push(Familiar { id, macho: false, x, y: 200.0, nombre: format!("Gato {id}"), ..Default::default() });
        }
        f.arbol.push(Familiar { id: 7, x: 1350.0, y: 600.0, padre: Some(6), madre: Some(5), adoptivos: [true; 2], nombre: "Gato 7".into(), ..Default::default() });
        f.sanear_arbol();
        let u = uniones(&f);
        assert_eq!(u.corazones.iter().map(|c| c.0).collect::<Vec<_>>(), [[1, 2], [5, 6]]);
        // Del padre baja una línea entera y del adoptivo una de guiones, que llegan a lugares distintos.
        let suyas: Vec<_> = u.lineas.iter().filter(|(ids, _)| ids.contains(&3)).collect();
        assert_eq!(suyas.len(), 2);
        assert!(suyas[0].1.len() == 1 && suyas[1].1.len() > 10);
        let llega = |i: usize| *suyas[i].1.last().unwrap().last().unwrap();
        assert_eq!(llega(0), (626.0, 600.0 - CAJA_ALTO / 2.0));
        assert!((llega(1).0 - 674.0).abs() < 0.1 && (llega(1).1 - llega(0).1).abs() < 0.1);
        // Con los dos adoptivos baja una sola, de guiones, desde el medio de la pareja.
        let suyas: Vec<_> = u.lineas.iter().filter(|(ids, _)| ids.contains(&7)).collect();
        assert!(suyas.len() == 1 && suyas[0].1.len() > 5 && suyas[0].1[0][0] == (1350.0, 200.0));
        // La misma pareja, puesta al revés en otro hijo, sigue siendo una sola.
        (f.arbol[3].padre, f.arbol[3].madre) = (Some(5), Some(6));
        assert_eq!(uniones(&f).corazones.len(), 2);
        // Muy lejos no se hacen miles de guiones.
        assert!(guiones(&[(0.0, 0.0), (2e5, 0.0)]).len() <= 300);
        let sin = imagen(&f, &mut Fuentes::new(), "Familia adoptiva").unwrap();
        (f.marca, f.dueno) = (true, "Dueña de Prueba".into());
        let i = imagen(&f, &mut Fuentes::new(), "Familia adoptiva").unwrap();
        // La marca de agua sólo cambia la esquina de abajo a la derecha.
        let (w, h) = (i.width(), i.height());
        let otros: Vec<_> = (0..w * h).filter(|n| i.pixels()[*n as usize] != sin.pixels()[*n as usize]).map(|n| (n % w, n / w)).collect();
        assert!(!otros.is_empty() && otros.iter().all(|(x, y)| *x > w - 560 && *y > h - 110));
        if let Some(dir) = std::env::var_os("MUESTRAS") {
            i.save_png(std::path::Path::new(&dir).join("arbol-padres.png")).unwrap();
        }
    }

    #[test]
    fn dibuja_el_lienzo_y_la_imagen() {
        let mut fu = Fuentes::new();
        let f = familia();
        let l = lienzo(&f, &mut fu, 800).unwrap();
        assert_eq!((l.width(), l.height()), (800, 500));
        let i = imagen(&f, &mut fu, "Árbol genealógico").unwrap();
        // 650 de ancho entre recuadros más los márgenes, a doble resolución.
        assert_eq!(i.width(), ((1000.0 + CAJA_ANCHO / 2.0 - 500.0 + CAJA_ANCHO / 2.0 + 2.0 * AIRE) * 2.0f32).round() as u32);
        // El centro del recuadro 3 (en la imagen) no es papel liso: está dibujado.
        let papel = i.pixel(30, 30).unwrap();
        let x = ((650.0 - (500.0 - CAJA_ANCHO / 2.0 - AIRE)) * 2.0) as u32;
        let y = ((600.0 - (200.0 - CAJA_ALTO / 2.0 - AIRE) + FRANJA) * 2.0) as u32;
        assert_ne!(i.pixel(x, y).unwrap(), papel);
        assert!(imagen(&Ficha::default(), &mut fu, "x").is_none());
    }

    #[test]
    fn la_vista_es_un_trozo_del_lienzo() {
        let mut fu = Fuentes::new();
        let f = familia();
        let l = lienzo(&f, &mut fu, 800).unwrap();
        // Un trozo que corta recuadros, líneas y el corazón, y sigue más allá de la vista de partida.
        let v = vista(&f, &mut fu, [600.0, 150.0, 1100.0, 600.0], 0.5, None).unwrap();
        assert_eq!((v.width(), v.height()), (550, 300));
        let mut distintos = 0;
        for y in (0..300).step_by(3) {
            for x in (0..550).step_by(3) {
                let a = v.pixel(x, y).unwrap();
                match l.pixel(300 + x, 75 + y).filter(|_| 300 + x < l.width()) {
                    Some(b) => {
                        let d = [a.red().abs_diff(b.red()), a.green().abs_diff(b.green()), a.blue().abs_diff(b.blue())];
                        distintos += (d.into_iter().max().unwrap() > 3) as u32;
                    }
                    // El papel no se termina.
                    None => assert_eq!(a.alpha(), 255),
                }
            }
        }
        assert!(distintos < 20, "{distintos} píxeles distintos");
    }

    #[test]
    fn el_recuadro_suelto_calza_con_el_lienzo() {
        let mut fu = Fuentes::new();
        let f = familia();
        // El gato 3 suelto, dibujado aparte, es igual a su lugar en el lienzo entero.
        let l = lienzo(&f, &mut fu, 1600).unwrap();
        let r = recuadro(&f, &mut fu, 3, 1.0).unwrap();
        assert_eq!((r.width(), r.height()), ((CAJA_ANCHO + 2.0 * BORDE_CAJA) as u32, (CAJA_ALTO + 2.0 * BORDE_CAJA) as u32));
        let (x0, y0) = ((650.0 - CAJA_ANCHO / 2.0 - BORDE_CAJA) as u32, (600.0 - CAJA_ALTO / 2.0 - BORDE_CAJA) as u32);
        for (x, y) in [(40, 40), (100, 120), (90, 200), (150, 40)] {
            let (a, b) = (r.pixel(x, y).unwrap(), l.pixel(x0 + x, y0 + y).unwrap());
            assert!(a.red().abs_diff(b.red()) < 4 && a.green().abs_diff(b.green()) < 4, "({x}, {y})");
        }
        // Sin él, ese lugar queda en papel; sus uniones también se van, pero no las de otros.
        let v = vista(&f, &mut fu, [0.0, 0.0, ARBOL_ANCHO, ARBOL_ALTO], 1.0, Some(3)).unwrap();
        assert_ne!(v.pixel(650, 600).unwrap(), l.pixel(650, 600).unwrap());
        assert!(recuadro(&f, &mut fu, 99, 1.0).is_none());
        // El 3 toca la línea de la pareja 1-2 sólo por su colgante; el 4 cuelga sólo de la madre.
        let t = trazos(&f, 3);
        assert_eq!(t.matches('M').count(), 1);
        assert_eq!(trazos(&f, 2).matches('M').count(), 3);
        assert!(trazos(&f, 99).is_empty());
    }

    #[test]
    fn el_encuadre_abarca_a_todos() {
        let mut f = familia();
        let [x, y, w, h] = encuadre(&f);
        for g in &f.arbol {
            assert!(g.x - CAJA_ANCHO / 2.0 >= x && g.x + CAJA_ANCHO / 2.0 <= x + w && g.y - CAJA_ALTO / 2.0 >= y && g.y + CAJA_ALTO / 2.0 <= y + h);
        }
        // Un gato lejos, en negativo: el encuadre lo sigue, y la imagen se recorta a los gatos.
        f.arbol[0].x = -3000.0;
        let [x, _, w, _] = encuadre(&f);
        assert!(x < -3000.0 - CAJA_ANCHO / 2.0 && x + w > 1000.0);
        let mut fu = Fuentes::new();
        let i = imagen(&f, &mut fu, "x").unwrap();
        let ancho = (1000.0 + CAJA_ANCHO / 2.0) - (-3000.0 - CAJA_ANCHO / 2.0) + 2.0 * AIRE;
        assert_eq!(i.width(), (ancho * (MAX_PX / ancho).min(2.0)).round() as u32);
        assert_eq!(encuadre(&Ficha::default()), [0.0, 0.0, ARBOL_ANCHO, ARBOL_ALTO]);
    }

    #[test]
    fn un_arbol_enorme_no_pasa_del_maximo() {
        let mut fu = Fuentes::new();
        let mut f = familia();
        f.arbol[0].x = 0.0;
        f.arbol[3].x = 1e6; // fuera del lienzo: igual no se dispara la imagen
        let i = imagen(&f, &mut fu, "x").unwrap();
        assert!(i.width() as f32 <= MAX_PX + 1.0 && i.height() as f32 <= MAX_PX + 1.0);
    }
}
