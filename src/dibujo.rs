//! Composición y dibujo de la ficha. Todo se mide en unidades lógicas (ancho = 1000) y se
//! multiplica por `esc`, así la vista previa y la exportación salen idénticas.

pub mod arbol;
mod escena;
pub mod paisaje;
pub mod patron;

pub use escena::NOMBRES as ESCENAS;

use crate::modelo::{Ficha, Imagen, Sticker};
use crate::tema::{self, HUELLA, Tema, mezcla, rgb, trazado};
use crate::texto::{Fuentes, Parrafo};
use tiny_skia::*;

pub const ANCHO: f32 = 1000.0;
const ALTO_MIN: f32 = 1180.0;
const CABECERA: f32 = 240.0;
const MARGEN: f32 = 44.0;
const SEP: f32 = 18.0;
const BANDA: f32 = 40.0;
const PAD: f32 = 18.0;

struct Panel {
    titulo: &'static str,
    caja: [f32; 4],
    extra: Option<String>,
    cuerpo: Vec<(f32, f32, Parrafo, Tinta)>,
    vinetas: Vec<(f32, f32)>,
}

#[derive(Clone, Copy)]
enum Tinta {
    Normal,
    Suave,
    Fuerte,
}

pub struct Disposicion {
    pub alto: f32,
    nombre: Parrafo,
    subtitulo: Parrafo,
    frase: Option<Parrafo>,
    paneles: Vec<Panel>,
    retrato: [f32; 4],
    estrellas: Filas,
}

struct Colores {
    t: Tema,
    papel: u32,
    noche: bool,
    panel: Color,
    tinta: u32,
    suave: u32,
    fuerte: u32,
    /// Texto sobre las bandas de título.
    rotulo: u32,
}

/// Colores del clan con los elegidos a mano encima. Los textos se ajustan para que se lean.
fn colores(f: &Ficha) -> Colores {
    colores_en(f, f.colores[crate::modelo::PAPEL])
}

/// Lo mismo sobre otro papel (`None`: el del clan).
fn colores_en(f: &Ficha, papel: Option<u32>) -> Colores {
    let mut t = *tema::buscar(&f.tema);
    let [medio, oscuro, acento, luna, _, tinta] = f.colores;
    t.medio = medio.unwrap_or(t.medio);
    t.oscuro = oscuro.unwrap_or(t.oscuro);
    t.acento = acento.unwrap_or(t.acento);
    t.luna = luna.unwrap_or(t.luna);
    let noche = papel.map_or(f.papel_oscuro, |p| tema::luz(p) < 0.2);
    let papel = papel.unwrap_or(if noche { mezcla(0x1b1c1f, t.oscuro, 0.45) } else { mezcla(0xf0e2c2, t.medio, 0.05) });
    // `fondo`: cómo se ve el panel, translúcido, sobre el papel.
    let (panel, fondo, normal, suave, fuerte) = if noche {
        let p = Color::from_rgba8(255, 255, 255, 16);
        (p, mezcla(papel, 0xffffff, 0.063), 0xece3cf, 0xb3a98f, mezcla(t.acento, 0xffffff, 0.3))
    } else {
        let p = Color::from_rgba8(255, 251, 238, 165);
        (p, mezcla(papel, 0xfffbee, 0.647), 0x2b2118, 0x75644c, mezcla(t.medio, 0x000000, 0.25))
    };
    Colores {
        t,
        papel,
        noche,
        panel,
        tinta: tinta.unwrap_or_else(|| tema::legible(normal, fondo, 7.0)),
        suave: tema::legible(tinta.map_or(suave, |c| mezcla(c, fondo, 0.3)), fondo, 3.0),
        fuerte: tema::legible(fuerte, fondo, 4.5),
        rotulo: tema::legible(mezcla(0xfdf5e0, t.acento, 0.08), mezcla(t.medio, 0, 0.12), 3.5),
    }
}

/// Los seis colores en uso, en el orden de `modelo::COLORES`.
pub fn paleta(f: &Ficha) -> [u32; 6] {
    let c = colores(f);
    [c.t.medio, c.t.oscuro, c.t.acento, c.t.luna, c.papel, c.tinta]
}

// ───────────────────────── Disposición ─────────────────────────

/// Lista con viñetas: cada renglón es un ítem y lo que va antes de «:» se resalta.
fn lista(p: &mut Panel, fu: &mut Fuentes, texto: &str, fuente: usize, tam: f32) -> f32 {
    let [x, y, w, _] = p.caja;
    let mut cy = y + BANDA + 14.0;
    let inicio = cy;
    for item in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let item = item.trim_start_matches(['-', '•', '*']).trim_start();
        let corte = item.find(':').filter(|&i| i < 48 && i + 1 < item.len()).map_or(0, |i| i + 1);
        let par = fu.componer(&[(&item[..corte], true), (&item[corte..], false)], fuente, tam, w - 2.0 * PAD - 24.0);
        p.vinetas.push((x + PAD + 6.0, cy + par.interlinea() * 0.52));
        let h = par.alto();
        p.cuerpo.push((x + PAD + 24.0, cy, par, Tinta::Normal));
        cy += h + tam * 0.3;
    }
    if cy == inicio {
        let par = fu.componer(&[("—", false)], fuente, tam, w);
        cy += par.alto();
        p.cuerpo.push((x + PAD, inicio, par, Tinta::Suave));
    }
    cy - y + 12.0
}

/// Dónde van las estrellas de las estadísticas.
struct Filas {
    /// (y, valor) de cada fila.
    filas: Vec<(f32, u8)>,
    x: f32,
    /// Lugar que ocupa cada estrella y cuántas hay por fila.
    paso: f32,
    cuantas: u8,
}

/// Recuadro de las estadísticas.
fn panel_stats(f: &Ficha, fu: &mut Fuentes, x: f32, y: f32, ancho: f32) -> (Panel, Filas) {
    let (f_txt, b) = (fu.buscar(&f.fuente_texto), f.tam_texto as f32);
    let fila = (b * 1.62).max(34.0);
    // Con más de cinco estrellas van más juntas, para dejarle lugar al nombre.
    let paso = (260.0 / f.estrellas as f32).min(34.0);
    let ex = x + ancho - PAD - f.estrellas as f32 * paso;
    let caja = [x, y, ancho, BANDA + 22.0 + fila * f.stats.len() as f32];
    let extra = Some(tr!("{} / {} pts", f.puntos(), f.limite));
    let mut p = Panel { titulo: tr!("Estadísticas"), caja, extra, cuerpo: vec![], vinetas: vec![] };
    let mut filas = Vec::new();
    for (i, s) in f.stats.iter().enumerate() {
        let y = y + BANDA + 11.0 + fila * i as f32;
        let nombre = if s.nombre.trim().is_empty() { "—" } else { s.nombre.trim() };
        let par = fu.ajustar(nombre, f_txt, b * 1.06, 12.0, ex - x - PAD - 14.0);
        p.cuerpo.push((x + PAD, y + (fila - par.interlinea()) / 2.0, par, Tinta::Normal));
        filas.push((y + fila / 2.0, s.valor));
    }
    (p, Filas { filas, x: ex, paso, cuantas: f.estrellas })
}

pub fn disponer(f: &Ficha, fu: &mut Fuentes) -> Disposicion {
    let (f_nom, f_txt) = (fu.buscar(&f.fuente_nombre), fu.buscar(&f.fuente_texto));
    let b = f.tam_texto as f32;
    let o = |s: &str| if s.trim().is_empty() { "—".to_string() } else { s.trim().to_string() };
    let nuevo = |titulo: &'static str, caja| Panel { titulo: tr!(titulo), caja, extra: None, cuerpo: vec![], vinetas: vec![] };

    let nom = if f.nombre.trim().is_empty() { tr!("Sin nombre") } else { &f.nombre };
    let nombre = fu.ajustar(nom, f_nom, 66.0, 34.0, 565.0);
    let sub =
        [f.rango.trim(), f.afiliacion.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
    let sub = [sub, f.edad().unwrap_or_default(), f.sexo.trim().chars().take(24).collect()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  |  ");
    let subtitulo = fu.ajustar(&sub, f_txt, 29.0, 18.0, 590.0);
    // La frase icónica, en dos renglones como mucho: se achica hasta que entre.
    let frase = f.cita().map(|t| {
        let mut tam = 24.0;
        loop {
            let par = fu.componer(&[(&t, false)], f_txt, tam, 590.0);
            if par.lineas.len() <= 2 || tam <= 14.0 {
                return par;
            }
            tam -= 1.0;
        }
    });

    let util = ANCHO - 2.0 * MARGEN;
    let (izq, der) = (330.0, util - 330.0 - SEP);
    let x2 = MARGEN + izq + SEP;
    let y0 = CABECERA + 30.0;
    let mut paneles = Vec::new();

    // A la derecha del retrato: afiliación y raza, y debajo las estadísticas.
    let media = (der - SEP) / 2.0;
    let mut alto = 0.0f32;
    for (i, (titulo, grande, chico)) in
        [("Afiliación", o(&f.afiliacion), f.rango.trim()), ("Raza", o(&f.raza), "")].into_iter().enumerate()
    {
        let x = x2 + i as f32 * (media + SEP);
        let mut p = nuevo(titulo, [x, y0, media, 0.0]);
        let par = fu.componer(&[(&grande, true)], f_txt, b * 1.1, media - 2.0 * PAD);
        let mut h = BANDA + 12.0 + par.alto();
        p.cuerpo.push((x + PAD, y0 + BANDA + 10.0, par, Tinta::Fuerte));
        if !chico.is_empty() {
            let par = fu.componer(&[(chico, false)], f_txt, b, media - 2.0 * PAD);
            let alto = par.alto();
            p.cuerpo.push((x + PAD, y0 + h, par, Tinta::Suave));
            h += alto;
        }
        alto = alto.max(h + 12.0);
        paneles.push(p);
    }
    paneles.iter_mut().for_each(|p| p.caja[3] = alto);

    let ye = y0 + alto + SEP;
    let (mut p, estrellas) = panel_stats(f, fu, x2, ye, der);
    // El retrato acompaña el alto de la columna, sin volverse una franja.
    let columna = (alto + SEP + p.caja[3]).max(360.0);
    p.caja[3] = columna - alto - SEP;
    let retrato = [MARGEN, y0, izq, columna];
    paneles.push(p);
    let mut y = y0 + columna + SEP;

    // Listas de a pares, con el mismo alto.
    let mitad = (util - SEP) / 2.0;
    let habilidades = f.lista_habilidades();
    for [(t1, v1), (t2, v2)] in [
        [("Habilidades", &habilidades), ("Debilidades", &f.debilidades)],
        [("Gustos", &f.gustos), ("Disgustos", &f.disgustos)],
    ] {
        let mut p1 = nuevo(t1, [MARGEN, y, mitad, 0.0]);
        let mut p2 = nuevo(t2, [MARGEN + mitad + SEP, y, mitad, 0.0]);
        let h = lista(&mut p1, fu, v1, f_txt, b).max(lista(&mut p2, fu, v2, f_txt, b));
        p1.caja[3] = h;
        p2.caja[3] = h;
        y += h + SEP;
        paneles.extend([p1, p2]);
    }

    // Personalidad: sólo si se escribió, a todo el ancho.
    if !f.personalidad.trim().is_empty() {
        let mut p = nuevo("Personalidad", [MARGEN, y, util, 0.0]);
        let par = fu.componer(&[(f.personalidad.trim(), false)], f_txt, b, util - 2.0 * PAD);
        let h = par.alto();
        p.cuerpo.push((MARGEN + PAD, y + BANDA + 12.0, par, Tinta::Normal));
        p.caja[3] = BANDA + 12.0 + h + 14.0;
        y += p.caja[3] + SEP;
        paneles.push(p);
    }

    // Apariencia: altura y peso destacados, luego la descripción.
    let mut p = nuevo("Apariencia", [MARGEN, y, util, 0.0]);
    let mut cy = y + BANDA + 12.0;
    let mut alto_fila = 0.0f32;
    for (i, (rotulo, v)) in [("Altura: ", &f.altura), ("Peso: ", &f.peso)].into_iter().enumerate() {
        let par = fu.componer(&[(tr!(rotulo), true), (&o(v), false)], f_txt, b * 1.06, mitad - 2.0 * PAD);
        alto_fila = alto_fila.max(par.alto());
        p.cuerpo.push((MARGEN + PAD + i as f32 * (mitad + SEP), cy, par, Tinta::Fuerte));
    }
    cy += alto_fila + 8.0;
    if !f.apariencia.trim().is_empty() {
        let par = fu.componer(&[(f.apariencia.trim(), false)], f_txt, b, util - 2.0 * PAD);
        let h = par.alto();
        p.cuerpo.push((MARGEN + PAD, cy, par, Tinta::Normal));
        cy += h + 8.0;
    }
    p.caja[3] = cy - y + 6.0;

    // Enfermedades: sólo si hay, con su nombre resaltado y sus síntomas.
    if f.enfermedades.iter().any(|e| !e.vacia()) {
        y += p.caja[3] + SEP;
        paneles.push(p);
        p = nuevo("Enfermedades", [MARGEN, y, util, 0.0]);
        let mut cy = y + BANDA + 14.0;
        for e in f.enfermedades.iter().filter(|e| !e.vacia()) {
            let (nombre, sintomas) = e.partes();
            let par = fu.componer(&[(&nombre, true), (&sintomas, false)], f_txt, b, util - 2.0 * PAD - 24.0);
            p.vinetas.push((MARGEN + PAD + 6.0, cy + par.interlinea() * 0.52));
            let h = par.alto();
            p.cuerpo.push((MARGEN + PAD + 24.0, cy, par, Tinta::Normal));
            cy += h + b * 0.3;
        }
        p.caja[3] = cy - y + 12.0;
    }
    // El último recuadro llega hasta el pie de la ficha.
    p.caja[3] = p.caja[3].max(ALTO_MIN - 50.0 - y);
    y += p.caja[3];
    paneles.push(p);

    Disposicion { alto: (y + 50.0).ceil(), nombre, subtitulo, frase, paneles, retrato, estrellas }
}

// ───────────────────────── Pincel ─────────────────────────

/// Atajos de dibujo en unidades lógicas.
struct Pincel<'a, 'p> {
    pm: &'a mut PixmapMut<'p>,
    esc: f32,
}

fn liso(c: Color) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(c);
    p
}
fn alfa(c: u32, a: f32) -> Color {
    let mut c = rgb(c);
    c.set_alpha(a);
    c
}
fn parada(p: f32, c: Color) -> GradientStop {
    GradientStop::new(p, c)
}

impl Pincel<'_, '_> {
    fn t(&self) -> Transform {
        Transform::from_scale(self.esc, self.esc)
    }
    fn rellenar(&mut self, p: &Path, c: Color) {
        self.pm.fill_path(p, &liso(c), FillRule::Winding, self.t(), None);
    }
    fn linea(&mut self, p: &Path, c: Color, width: f32) {
        let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        self.pm.stroke_path(p, &liso(c), &s, self.t(), None);
    }
    /// Figura diseñada en caja 100×100, centrada en `c` con lado `l` y giro en grados.
    fn figura(&mut self, rellenos: &[&str], lineas: &[&str], (x, y): (f32, f32), l: f32, giro: f32, c: Color) {
        let t = self
            .t()
            .pre_translate(x, y)
            .pre_concat(Transform::from_rotate(giro))
            .pre_scale(l / 100.0, l / 100.0)
            .pre_translate(-50.0, -50.0);
        for d in rellenos {
            self.pm.fill_path(&trazado(d), &liso(c), FillRule::Winding, t, None);
        }
        let s = Stroke { width: 8.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        for d in lineas {
            self.pm.stroke_path(&trazado(d), &liso(c), &s, t, None);
        }
    }
    fn degradado(&mut self, p: &Path, a: (f32, f32), b: (f32, f32), paradas: Vec<GradientStop>) {
        if let Some(shader) = LinearGradient::new(a.into(), b.into(), paradas, SpreadMode::Pad, Transform::identity()) {
            let pi = Paint { shader, anti_alias: true, ..Default::default() };
            self.pm.fill_path(p, &pi, FillRule::Winding, self.t(), None);
        }
    }
    fn halo(&mut self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        let paradas = vec![parada(0.0, alfa(c, a)), parada(1.0, alfa(c, 0.0))];
        let o = Point::from_xy(x, y);
        if let Some(shader) = RadialGradient::new(o, 0.0, o, r, paradas, SpreadMode::Pad, Transform::identity()) {
            let pi = Paint { shader, anti_alias: true, ..Default::default() };
            self.pm.fill_path(&circulo(x, y, r), &pi, FillRule::Winding, self.t(), None);
        }
    }
}

fn circulo(x: f32, y: f32, r: f32) -> Path {
    PathBuilder::from_circle(x, y, r).unwrap()
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> Path {
    PathBuilder::from_rect(Rect::from_xywh(x, y, w.max(1.0), h.max(1.0)).unwrap())
}
fn poligono(puntos: &[(f32, f32)]) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(puntos[0].0, puntos[0].1);
    for q in &puntos[1..] {
        p.line_to(q.0, q.1);
    }
    p.close();
    p.finish().unwrap()
}
/// Rectángulo de esquinas cortadas.
fn placa(x: f32, y: f32, w: f32, h: f32, c: f32) -> Path {
    poligono(&[
        (x + c, y),
        (x + w - c, y),
        (x + w, y + c),
        (x + w, y + h - c),
        (x + w - c, y + h),
        (x + c, y + h),
        (x, y + h - c),
        (x, y + c),
    ])
}
fn estrella(x: f32, y: f32, r: f32) -> Path {
    let punta = |i: i32| {
        let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
        let k = if i % 2 == 0 { r } else { r * 0.45 };
        (x + a.cos() * k, y + a.sin() * k)
    };
    poligono(&std::array::from_fn::<_, 10, _>(|i| punta(i as i32)))
}
fn pino(p: &mut PathBuilder, x: f32, base: f32, h: f32) {
    let w = h * 0.23;
    for (a, b, k) in [(0.0, 0.46, 0.55), (0.22, 0.72, 0.8), (0.46, 1.0, 1.0)] {
        p.move_to(x, base - h * (1.0 - a));
        p.line_to(x + w * k, base - h * (1.0 - b));
        p.line_to(x - w * k, base - h * (1.0 - b));
        p.close();
    }
}
/// Pseudoaleatorio determinista en 0..1: el dibujo siempre sale igual.
fn azar(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

// ───────────────────────── Dibujo ─────────────────────────

/// Papel, marco y escena de la cabecera (opaco).
pub fn fondo(pm: &mut PixmapMut, esc: f32, f: &Ficha, d: &Disposicion) {
    let c = colores(f);
    let t = &c.t;
    let h = CABECERA;
    let alto = d.alto;
    let mut p = Pincel { pm, esc };
    match &f.banner_imagen {
        Some(img) if f.escena() == "imagen" => banner(&mut p, img, f, t),
        _ => escena::dibujar(&mut p, f.escena(), t),
    }

    // El papel va después: tapa lo que la escena deje caer por debajo.
    let hoja = rect(0.0, h, ANCHO, alto - h + 1.0);
    p.rellenar(&hoja, rgb(c.papel));
    // Viñeteado suave y huellas en marca de agua.
    let borde = if c.noche { 0x000000 } else { mezcla(c.papel, 0x24130a, 0.6) };
    for (a, b) in [
        ((0.0, 0.0), (150.0, 0.0)),
        ((ANCHO, 0.0), (ANCHO - 150.0, 0.0)),
        ((0.0, alto), (0.0, alto - 220.0)),
    ] {
        p.degradado(&hoja, a, b, vec![parada(0.0, alfa(borde, 0.22)), parada(1.0, alfa(borde, 0.0))]);
    }
    for i in 0..(alto / 130.0) as u32 {
        let x = 90.0 + azar(i * 3) * 820.0;
        let y = h + 70.0 + i as f32 * 130.0;
        if y < alto - 60.0 {
            p.figura(HUELLA, &[], (x, y), 70.0, azar(i * 3 + 1) * 80.0 - 40.0, alfa(c.suave, 0.09));
        }
    }

    // Remate de la cabecera y marco.
    let marco = mezcla(t.medio, 0x000000, 0.3);
    p.rellenar(&rect(0.0, h, ANCHO, 5.0), rgb(t.acento));
    p.rellenar(&rect(0.0, h + 5.0, ANCHO, 3.0), rgb(marco));
    p.linea(&rect(6.0, 6.0, ANCHO - 12.0, alto - 12.0), rgb(marco), 12.0);
    p.linea(&placa(19.0, 19.0, ANCHO - 38.0, alto - 38.0, 22.0), rgb(t.acento), 2.2);
    for (x, y) in [(19.0, 19.0), (ANCHO - 19.0, 19.0), (19.0, alto - 19.0), (ANCHO - 19.0, alto - 19.0)] {
        p.rellenar(&estrella(x, y, 10.0), rgb(t.acento));
    }
}

/// Imagen propia en la cabecera, oscurecida hacia el nombre para que se lea.
fn banner(p: &mut Pincel, img: &Imagen, f: &Ficha, t: &Tema) {
    let (iw, ih) = (img.pix.width() as f32, img.pix.height() as f32);
    let caja = rect(0.0, 0.0, ANCHO, CABECERA);
    p.rellenar(&caja, rgb(t.oscuro)); // por si la imagen tiene transparencia
    let (ex, ey, z) = (f.banner_encuadre / 100.0, f.banner_alto() / 100.0, f.banner_zoom / 100.0);
    // Dónde queda la imagen: escala, esquina y si se repite.
    let (kx, ky, x, y, repetir) = match f.banner_relleno {
        crate::modelo::RELLENO_AJUSTAR => {
            let k = (ANCHO / iw).min(CABECERA / ih) * z;
            (k, k, (ANCHO - iw * k) * ex, (CABECERA - ih * k) * ey, false)
        }
        crate::modelo::RELLENO_ESTIRAR => (ANCHO / iw, CABECERA / ih, 0.0, 0.0, false),
        crate::modelo::RELLENO_MOSAICO => {
            let k = CABECERA / ih * z;
            (k, k, -ex * iw * k, -ey * ih * k, true)
        }
        _ => {
            let k = (ANCHO / iw).max(CABECERA / ih) * z.max(1.0);
            (k, k, (ANCHO - iw * k) * ex, (CABECERA - ih * k) * ey, false)
        }
    };
    let tr = Transform::from_translate(x, y).pre_scale(kx, ky);
    let modo = if repetir { SpreadMode::Repeat } else { SpreadMode::Pad };
    let shader = Pattern::new((*img.pix).as_ref(), modo, FilterQuality::Bilinear, 1.0, tr);
    // Sin repetir, sólo se pinta donde está la imagen (al ajustarla queda el fondo a los lados).
    let zona = if repetir {
        Some(caja.clone())
    } else {
        let (x0, y0) = (x.max(0.0), y.max(0.0));
        let (x1, y1) = ((x + iw * kx).min(ANCHO), (y + ih * ky).min(CABECERA));
        (x1 > x0 && y1 > y0).then(|| rect(x0, y0, x1 - x0, y1 - y0))
    };
    if let Some(zona) = zona {
        let base = p.t();
        p.pm.fill_path(&zona, &Paint { shader, anti_alias: true, ..Default::default() }, FillRule::Winding, base, None);
    }
    let (c, a) = (mezcla(t.oscuro, 0, 0.5), f.banner_sombra / 100.0);
    p.degradado(&caja, (0.0, 0.0), (ANCHO, 0.0), vec![parada(0.35, alfa(c, a)), parada(1.0, alfa(c, a * 0.35))]);
}

/// Miniatura de una escena con los colores de la ficha: sólo la mitad derecha, la más vistosa.
pub fn miniatura_escena(f: &Ficha, id: &str, alto: u32) -> Option<Pixmap> {
    let t = colores(f).t;
    let esc = alto as f32 / CABECERA;
    let mut pm = Pixmap::new((ANCHO * esc) as u32, alto)?;
    let mut m = pm.as_mut();
    let mut p = Pincel { pm: &mut m, esc };
    match &f.banner_imagen {
        Some(img) if id == "imagen" => banner(&mut p, img, f, &t),
        _ => escena::dibujar(&mut p, id, &t),
    }
    let desde = (480.0 * esc) as i32;
    pm.clone_rect(IntRect::from_xywh(desde, 0, pm.width() - desde as u32, alto)?)
}

/// Rueda de color: el ángulo es el tono y la distancia al centro, la saturación.
pub fn rueda(lado: u32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(lado, lado)?;
    let r = lado as f32 / 2.0;
    for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (i as u32 % lado, i as u32 / lado);
        let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
        let d = dx.hypot(dy);
        let mut c = rgb(tema::de_hsv([dy.atan2(dx) / std::f32::consts::TAU, (d / r).min(1.0), 1.0]));
        c.set_alpha((r - d).clamp(0.0, 1.0));
        *px = c.premultiply().to_color_u8();
    }
    Some(pm)
}

/// Silueta de gato sentado mirando a la izquierda.
fn gato(p: &mut Pincel, x: f32, y: f32, k: f32, c: Color) {
    let t = p.t().pre_translate(x, y).pre_scale(k, k);
    for d in [
        "M17 36 C16 24 26 17 37 17 C48 17 53 25 52 33 C51 42 42 46 33 45 C25 45 18 43 17 36 Z",
        "M23 25 L22 4 L37 18 Z",
        "M36 18 L47 3 L51 27 Z",
        "M32 40 C30 54 29 68 30 84 L26 110 L42 112 L46 94 C48 106 54 112 62 112 L82 112 C92 94 86 68 68 54 C58 46 53 40 51 30 Z",
    ] {
        p.pm.fill_path(&trazado(d), &liso(c), FillRule::Winding, t, None);
    }
    let s = Stroke { width: 8.5, line_cap: LineCap::Round, ..Default::default() };
    p.pm.stroke_path(&trazado("M76 107 C102 112 112 92 101 76 C95 66 101 56 109 60"), &liso(c), &s, t, None);
}

/// Textos, paneles y retrato (sobre transparencia o sobre el fondo).
pub fn frente(pm: &mut PixmapMut, esc: f32, f: &Ficha, d: &Disposicion, fu: &mut Fuentes) {
    let c = colores(f);
    let t = &c.t;
    let f_tit = fu.buscar(&f.fuente_titulos);
    // El nombre va claro, salvo que el cielo elegido también lo sea.
    let detras = if f.escena() == "imagen" { 0 } else { mezcla(t.oscuro, t.medio, 0.4) };
    let crema = tema::legible(mezcla(0xfdf5e0, t.acento, 0.08), detras, 4.0);
    let contorno = if tema::luz(crema) > 0.3 { mezcla(t.oscuro, 0, 0.5) } else { mezcla(t.luna, 0xffffff, 0.5) };

    // Medallón con el emblema.
    let mut p = Pincel { pm, esc };
    let (mx, my) = (122.0, 120.0);
    p.halo(mx, my, 105.0, t.acento, 0.35);
    p.rellenar(&circulo(mx, my, 66.0), rgb(mezcla(t.oscuro, 0x000000, 0.2)));
    p.linea(&circulo(mx, my, 66.0), rgb(t.acento), 5.0);
    p.linea(&circulo(mx, my, 57.0), alfa(t.acento, 0.6), 1.5);
    p.figura(t.rellenos, t.lineas, (mx, my), 72.0, 0.0, rgb(mezcla(t.acento, t.luna, 0.45)));

    // Nombre y subtítulo, con sombra para que se lean sobre la escena.
    // Sin rango ni clan, la frase sube a su lugar.
    let sub = if d.subtitulo.lineas.iter().all(|l| l.ancho == 0.0) && d.frase.is_some() { 0.0 } else { d.subtitulo.alto() };
    let total = d.nombre.alto() + sub + d.frase.as_ref().map_or(0.0, |p| p.alto() + 2.0);
    let ny = (CABECERA - total) / 2.0 - 12.0;
    let ys = ny + d.nombre.alto() - 2.0;
    let lema = tema::legible(mezcla(t.acento, 0xffffff, 0.55), detras, 3.5);
    let frase = d.frase.as_ref().map(|p| (p, ys + sub + 2.0, crema));
    for (par, y, col) in [(&d.nombre, ny, crema), (&d.subtitulo, ys, lema)].into_iter().chain(frase) {
        for (dx, dy) in [(0.0, 3.0), (2.0, 1.5), (-2.0, 1.5)] {
            fu.dibujar(pm, esc, par, 212.0 + dx, y + dy, alfa(contorno, 0.6));
        }
        fu.dibujar(pm, esc, par, 212.0, y, rgb(col));
    }

    // La imagen de sólo estadísticas no lleva retrato.
    if d.retrato[2] > 0.0 {
        retrato(pm, esc, f, d.retrato, t);
    }

    for pa in &d.paneles {
        let [x, y, w, h] = pa.caja;
        let m = mezcla(t.medio, 0x000000, 0.12);
        // El degradado se aleja del color del título, nunca se le acerca.
        let extremo = if tema::luz(c.rotulo) > 0.3 { mezcla(m, 0, 0.3) } else { mezcla(m, 0xffffff, 0.3) };
        let mut p = Pincel { pm, esc };
        p.rellenar(&placa(x, y, w, h, 9.0), c.panel);
        let banda = poligono(&[
            (x + 9.0, y),
            (x + w - 9.0, y),
            (x + w, y + 9.0),
            (x + w, y + BANDA),
            (x, y + BANDA),
            (x, y + 9.0),
        ]);
        p.degradado(&banda, (x, 0.0), (x + w, 0.0), vec![parada(0.0, rgb(extremo)), parada(1.0, rgb(m))]);
        p.rellenar(&rect(x, y + BANDA, w, 2.5), rgb(t.acento));
        p.linea(&placa(x, y, w, h, 9.0), rgb(mezcla(m, 0, 0.2)), 2.0);
        p.figura(HUELLA, &[], (x + 24.0, y + BANDA / 2.0), 22.0, 0.0, rgb(mezcla(t.acento, 0xffffff, 0.25)));
        for &v in &pa.vinetas {
            p.figura(HUELLA, &[], v, 15.0, 0.0, rgb(t.acento));
        }
        let tit = fu.ajustar(pa.titulo, f_tit, 26.0, 12.0, w - 60.0);
        fu.dibujar(pm, esc, &tit, x + 43.0, y + (BANDA - tit.alto()) / 2.0 - 1.0, rgb(c.rotulo));
        if let Some(e) = &pa.extra {
            let e = fu.ajustar(e, f_tit, 21.0, 12.0, 200.0);
            let ex = x + w - PAD - e.lineas[0].ancho;
            fu.dibujar(pm, esc, &e, ex, y + (BANDA - e.alto()) / 2.0 - 1.0, rgb(c.rotulo));
        }
        for (x, y, par, tinta) in &pa.cuerpo {
            let col = match tinta {
                Tinta::Normal => c.tinta,
                Tinta::Suave => c.suave,
                Tinta::Fuerte => c.fuerte,
            };
            fu.dibujar(pm, esc, par, *x, *y, rgb(col));
        }
    }

    let mut p = Pincel { pm, esc };
    let e = &d.estrellas;
    for &(y, v) in &e.filas {
        for i in 0..e.cuantas {
            let e = estrella(e.x + (i as f32 + 0.5) * e.paso, y, 14.5 * e.paso / 34.0);
            if i < v {
                p.rellenar(&e, rgb(t.acento));
                p.linea(&e, rgb(mezcla(t.acento, 0, 0.45)), 1.4);
            } else {
                p.linea(&e, alfa(c.suave, 0.55), 1.4);
            }
        }
    }

    let pie = fu.ajustar("Starlogs", 0, 14.0, 10.0, 800.0);
    let x = (ANCHO - pie.lineas[0].ancho) / 2.0;
    fu.dibujar(pm, esc, &pie, x, d.alto - 43.0, rgb(c.suave));
    marca_de_agua(pm, esc, f, fu, (ANCHO, d.alto), c.suave);
    fu.aliviar();
}

/// El nombre del dueño, chico y en la esquina de abajo a la derecha, si se pidió.
/// `(x, y)`: la esquina del papel.
fn marca_de_agua(pm: &mut PixmapMut, esc: f32, f: &Ficha, fu: &mut Fuentes, (x, y): (f32, f32), tinta: u32) {
    let Some(t) = f.marca_de_agua() else { return };
    let par = fu.ajustar(&t, 0, 15.0, 8.0, 230.0);
    let ancho = par.lineas.first().map_or(0.0, |l| l.ancho);
    fu.dibujar(pm, esc, &par, x - 40.0 - ancho, y - 26.0 - par.alto(), rgb(tinta));
}

fn retrato(pm: &mut PixmapMut, esc: f32, f: &Ficha, [x, y, w, h]: [f32; 4], t: &Tema) {
    let marco = placa(x, y, w, h, 16.0);
    let mut p = Pincel { pm, esc };
    p.degradado(&marco, (x, y), (x, y + h), vec![parada(0.0, rgb(t.oscuro)), parada(1.0, rgb(t.medio))]);
    match &f.retrato {
        Some(img) => {
            // Al 100 % llena el marco («cover»); la posición elige qué parte queda a la vista.
            let (iw, ih) = (img.pix.width() as f32, img.pix.height() as f32);
            let k = (w / iw).max(h / ih) * f.retrato_zoom / 100.0;
            let (px, py) = (f.retrato_x / 100.0, f.retrato_y / 100.0);
            let tr = Transform::from_translate(x + (w - iw * k) * px, y + (h - ih * k) * py).pre_scale(k, k);
            let shader = Pattern::new((*img.pix).as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, tr);
            let pi = Paint { shader, anti_alias: true, ..Default::default() };
            let base = p.t();
            p.pm.fill_path(&marco, &pi, FillRule::Winding, base, None);
        }
        None => {
            let centro = (x + w / 2.0, y + h / 2.0);
            p.halo(centro.0, centro.1, 150.0, t.luna, 0.22);
            let mut parte = |d: &[&str], c: u32| p.figura(d, &[], centro, 220.0, 0.0, rgb(c));
            parte(
                &["M18 12 L37 29 C45 26 55 26 63 29 L82 12 C88 32 87 46 85 56 C82 78 66 88 50 88 C34 88 18 78 15 56 C13 46 12 32 18 12 Z"],
                mezcla(t.oscuro, 0, 0.35),
            );
            parte(
                &["M26 53 C32 44 41 46 44 57 C36 61 29 59 26 53 Z", "M74 53 C68 44 59 46 56 57 C64 61 71 59 74 53 Z"],
                t.acento,
            );
            parte(
                &["M35 47 C37 51 37 55 35 59 C33 55 33 51 35 47 Z", "M65 47 C67 51 67 55 65 59 C63 55 63 51 65 47 Z"],
                mezcla(t.oscuro, 0, 0.6),
            );
            parte(&["M46 67 L54 67 L50 72 Z"], mezcla(t.medio, t.acento, 0.4));
        }
    }
    p.linea(&marco, rgb(mezcla(t.medio, 0, 0.35)), 8.0);
    p.linea(&placa(x + 3.0, y + 3.0, w - 6.0, h - 6.0, 14.0), rgb(t.acento), 2.5);
}

/// Emblema del clan en su medallón, para la lista de personajes.
pub fn emblema(id: &str, lado: u32) -> Option<Pixmap> {
    let t = tema::buscar(id);
    let mut pm = Pixmap::new(lado, lado)?;
    let mut p = Pincel { pm: &mut pm.as_mut(), esc: lado as f32 / 100.0 };
    p.rellenar(&circulo(50.0, 50.0, 48.0), rgb(t.oscuro));
    p.linea(&circulo(50.0, 50.0, 46.0), rgb(t.acento), 4.0);
    p.figura(t.rellenos, t.lineas, (50.0, 50.0), 56.0, 0.0, rgb(mezcla(t.acento, t.luna, 0.45)));
    Some(pm)
}

/// Iconos de las pestañas, en blanco: la interfaz los tiñe según el tema.
pub fn iconos(lado: u32) -> Vec<Pixmap> {
    const ICONOS: &[(&[&str], &[&str])] = &[
        // Personajes: lista
        (&[], &["M14 22 L15 22", "M14 50 L15 50", "M14 78 L15 78", "M36 22 L88 22", "M36 50 L88 50", "M36 78 L88 78"]),
        // Identidad: cara de gato
        (&["M18 10 L37 28 C45 25 55 25 63 28 L82 10 C89 32 88 46 86 56 C83 78 66 90 50 90 C34 90 17 78 14 56 C12 46 11 32 18 10 Z"], &[]),
        // Estadísticas: estrella
        (&["M50 4 L64 35 L97 38 L72 60 L80 93 L50 75 L20 93 L28 60 L3 38 L36 35 Z"], &[]),
        // Habilidades: zarpazo
        (
            &[
                "M22 6 C40 38 38 66 12 96 C22 62 24 36 22 6 Z",
                "M50 2 C70 38 68 68 42 100 C52 64 54 36 50 2 Z",
                "M78 6 C96 38 94 66 68 96 C78 62 80 36 78 6 Z",
            ],
            &[],
        ),
        // Gustos: corazón
        (&["M50 90 C18 66 6 48 8 32 C10 12 36 6 50 28 C64 6 90 12 92 32 C94 48 82 66 50 90 Z"], &[]),
        // Apariencia: ojo felino
        (&["M50 26 C61 42 61 58 50 74 C39 58 39 42 50 26 Z"], &["M6 50 C26 16 74 16 94 50 C74 84 26 84 6 50 Z"]),
        // Historia: libro abierto
        (&[], &["M50 26 C38 16 22 16 8 20 L8 80 C22 76 38 76 50 86 C62 76 78 76 92 80 L92 20 C78 16 62 16 50 26 Z", "M50 26 L50 84"]),
        // Imágenes: cuadro
        (&["M20 76 L42 44 L56 62 L66 50 L82 76 Z", "M68 28 C58 28 58 42 68 42 C78 42 78 28 68 28 Z"], &["M8 14 L92 14 L92 86 L8 86 Z"]),
        // Árbol genealógico: tres recuadros unidos
        (
            &["M37 6 L63 6 L63 30 L37 30 Z", "M6 70 L32 70 L32 94 L6 94 Z", "M68 70 L94 70 L94 94 L68 94 Z"],
            &["M50 30 L50 50", "M19 50 L81 50", "M19 50 L19 70", "M81 50 L81 70"],
        ),
        // Línea temporal: línea con tres momentos
        (
            &[
                "M8 50 C8 40 24 40 24 50 C24 60 8 60 8 50 Z",
                "M40 50 C40 40 60 40 60 50 C60 60 40 60 40 50 Z",
                "M76 50 C76 40 92 40 92 50 C92 60 76 60 76 50 Z",
            ],
            &["M4 50 L96 50", "M50 16 L50 30", "M16 70 L16 84", "M84 70 L84 84"],
        ),
        // Estilo: pluma
        (&["M92 6 C52 6 22 34 26 72 C66 78 94 48 92 6 Z"], &["M8 94 L34 64"]),
        // Configuración: controles deslizantes
        (&["M19 22 C19 7.4 41 7.4 41 22 C41 36.6 19 36.6 19 22 Z", "M55 50 C55 35.4 77 35.4 77 50 C77 64.6 55 64.6 55 50 Z", "M29 78 C29 63.4 51 63.4 51 78 C51 92.6 29 92.6 29 78 Z"], &["M8 22 L92 22", "M8 50 L92 50", "M8 78 L92 78"]),
        // Inicio: casa
        (&["M42 92 L42 64 L58 64 L58 92 Z"], &["M6 50 L50 12 L94 50", "M20 42 L20 92 L80 92 L80 42"]),
    ];
    let dibujar = |(r, l): &(&[&str], &[&str])| {
        let mut pm = Pixmap::new(lado, lado)?;
        Pincel { pm: &mut pm.as_mut(), esc: lado as f32 / 100.0 }.figura(r, l, (50.0, 50.0), 92.0, 0.0, Color::WHITE);
        Some(pm)
    };
    ICONOS.iter().filter_map(dibujar).collect()
}

pub fn stickers<'a>(pm: &mut PixmapMut, esc: f32, lista: impl Iterator<Item = &'a Sticker>) {
    for s in lista {
        let (iw, ih) = (s.imagen.pix.width() as f32, s.imagen.pix.height() as f32);
        let k = s.ancho / iw * esc;
        let t = Transform::from_translate(s.x * esc, s.y * esc)
            .pre_concat(Transform::from_rotate(s.giro))
            .pre_scale(k, k)
            .pre_translate(-iw / 2.0, -ih / 2.0);
        let pintura = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
        pm.draw_pixmap(0, 0, (*s.imagen.pix).as_ref(), &pintura, t, None);
    }
}

/// Dibuja la ficha completa en un único lienzo (para exportar).
pub fn completa(f: &Ficha, fu: &mut Fuentes, esc: f32) -> Result<Pixmap, String> {
    let d = disponer(f, fu);
    let alto = (d.alto * esc).round() as u32;
    let mut pm = Pixmap::new((ANCHO * esc) as u32, alto).ok_or_else(|| tr!("La ficha es demasiado grande").to_string())?;
    let mut m = pm.as_mut();
    fondo(&mut m, esc, f, &d);
    stickers(&mut m, esc, f.stickers.iter().filter(|s| s.detras));
    frente(&mut m, esc, f, &d, fu);
    stickers(&mut m, esc, f.stickers.iter().filter(|s| !s.detras));
    Ok(pm)
}

/// Sólo las estadísticas: la cabecera de la ficha, el recuadro con las estrellas y el gráfico.
pub fn estadisticas(f: &Ficha, fu: &mut Fuentes, esc: f32) -> Result<Pixmap, String> {
    const GRAFICO: f32 = 680.0;
    let (panel, estrellas) = panel_stats(f, fu, MARGEN, CABECERA + 30.0, ANCHO - 2.0 * MARGEN);
    let y = panel.caja[1] + panel.caja[3] + 26.0;
    let d = Disposicion { alto: (y + GRAFICO + 60.0).ceil(), paneles: vec![panel], estrellas, retrato: [0.0; 4], ..disponer(f, fu) };
    let error = || tr!("La ficha es demasiado grande").to_string();
    let mut pm = Pixmap::new((ANCHO * esc) as u32, (d.alto * esc).round() as u32).ok_or_else(error)?;
    let mut m = pm.as_mut();
    fondo(&mut m, esc, f, &d);
    frente(&mut m, esc, f, &d, fu);
    let g = grafico(f, fu, (GRAFICO * esc) as u32).ok_or_else(error)?;
    let x = ((m.width() - g.width()) / 2) as i32;
    m.draw_pixmap(x, (y * esc) as i32, g.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
    Ok(pm)
}

/// Todo lo que cambia el dibujo de `fondo`: si no cambió, el fondo anterior sirve tal cual.
struct ClaveFondo {
    ancho_px: u32,
    alto: u32, // bits del alto lógico
    tema: String,
    papel_oscuro: bool,
    colores: [Option<u32>; crate::modelo::COLORES.len()],
    escena: String,
    /// La imagen del banner, si se usa. Se guarda el `Rc` (no la dirección) para que la
    /// imagen anterior no se libere y otra nueva pueda caer en el mismo lugar.
    banner: Option<std::rc::Rc<Pixmap>>,
    encuadre: u32,
    sombra: u32,
    /// Relleno, tamaño y posición vertical de la imagen del banner.
    relleno: (u8, u32, u32),
}

impl ClaveFondo {
    fn de(f: &Ficha, d: &Disposicion, ancho_px: u32) -> Self {
        let banner = match &f.banner_imagen {
            Some(img) if f.escena() == "imagen" => Some(img.pix.clone()),
            _ => None,
        };
        Self {
            ancho_px,
            alto: d.alto.to_bits(),
            tema: f.tema.clone(),
            papel_oscuro: f.papel_oscuro,
            colores: f.colores,
            escena: f.escena().to_string(),
            encuadre: if banner.is_some() { f.banner_encuadre.to_bits() } else { 0 },
            sombra: if banner.is_some() { f.banner_sombra.to_bits() } else { 0 },
            relleno: if banner.is_some() { (f.banner_relleno, f.banner_zoom.to_bits(), f.banner_alto().to_bits()) } else { (0, 0, 0) },
            banner,
        }
    }

    fn igual(&self, o: &Self) -> bool {
        let banner = match (&self.banner, &o.banner) {
            (None, None) => true,
            (Some(a), Some(b)) => std::rc::Rc::ptr_eq(a, b),
            _ => false,
        };
        banner
            && self.ancho_px == o.ancho_px
            && self.alto == o.alto
            && self.tema == o.tema
            && self.papel_oscuro == o.papel_oscuro
            && self.colores == o.colores
            && self.escena == o.escena
            && self.encuadre == o.encuadre
            && self.sombra == o.sombra
            && self.relleno == o.relleno
    }
}

/// Capas ya dibujadas de la vista previa: mover un sticker sólo recompone, no redibuja texto.
pub struct Capas {
    fondo: Pixmap,
    clave: ClaveFondo,
    frente: Pixmap,
    /// Fondo con el frente ya encima: lo que se copia cuando no hay stickers detrás del texto.
    base: Pixmap,
    pub esc: f32,
    pub alto: f32,
    /// Marco del retrato (x, y, ancho, alto) en unidades lógicas.
    pub retrato: [f32; 4],
}

impl Capas {
    /// `antes`: las capas anteriores, para reusar el fondo si no cambió.
    pub fn new(f: &Ficha, fu: &mut Fuentes, ancho_px: u32, antes: Option<Capas>) -> Option<Self> {
        let d = disponer(f, fu);
        let esc = ancho_px as f32 / ANCHO;
        let alto = (d.alto * esc).round() as u32;
        let clave = ClaveFondo::de(f, &d, ancho_px);
        // Lo anterior se suelta antes de reservar lo nuevo, salvo el fondo que se reusa.
        let viejo = antes.and_then(|c| c.clave.igual(&clave).then_some(c.fondo));
        let fondo = match viejo {
            Some(a) if a.width() == ancho_px && a.height() == alto => a,
            _ => {
                let mut a = Pixmap::new(ancho_px, alto)?;
                fondo(&mut a.as_mut(), esc, f, &d);
                a
            }
        };
        let mut b = Pixmap::new(ancho_px, alto)?;
        frente(&mut b.as_mut(), esc, f, &d, fu);
        let mut base = fondo.clone();
        base.draw_pixmap(0, 0, b.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        Some(Self { fondo, clave, frente: b, base, esc, alto: d.alto, retrato: d.retrato })
    }
    pub fn tam(&self) -> (u32, u32) {
        (self.fondo.width(), self.fondo.height())
    }
    /// `destino` debe ser RGBA de exactamente `tam()`.
    pub fn componer(&self, f: &Ficha, destino: &mut [u8]) {
        let (w, h) = self.tam();
        if !f.stickers.iter().any(|s| s.detras) {
            destino.copy_from_slice(self.base.data());
            let Some(mut pm) = PixmapMut::from_bytes(destino, w, h) else { return };
            stickers(&mut pm, self.esc, f.stickers.iter());
            return;
        }
        destino.copy_from_slice(self.fondo.data());
        let Some(mut pm) = PixmapMut::from_bytes(destino, w, h) else { return };
        stickers(&mut pm, self.esc, f.stickers.iter().filter(|s| s.detras));
        pm.draw_pixmap(0, 0, self.frente.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        stickers(&mut pm, self.esc, f.stickers.iter().filter(|s| !s.detras));
    }
}

/// Nota de una estadística: S con todas las estrellas y una letra menos por cada una que falta
/// (A, B, C… hasta I con diez). Sin estrellas no hay nota.
pub fn nota(valor: u8, estrellas: u8) -> &'static str {
    const NOTAS: [&str; crate::servidor::MAX_ESTRELLAS as usize] = ["S", "A", "B", "C", "D", "E", "F", "G", "H", "I"];
    if valor == 0 { "—" } else { NOTAS.get(estrellas.saturating_sub(valor) as usize).unwrap_or(&"I") }
}

/// Gráfico radial de las estadísticas, en un cuadrado de `lado` px con fondo transparente:
/// un disco con los colores del clan, un eje por estadística con su nombre y su nota, y la
/// figura que forman los valores. Se dibuja en unidades lógicas de 1000 × 1000.
pub fn grafico(f: &Ficha, fu: &mut Fuentes, lado: u32) -> Option<Pixmap> {
    use std::f32::consts::{PI, TAU};
    let mut px = Pixmap::new(lado, lado)?;
    let esc = lado as f32 / 1000.0;
    let c = colores(f);
    let t = &c.t;
    let (cx, cy) = (500.0, 500.0);
    let (r_ext, r_int) = (488.0, 262.0);
    // Centro del anillo donde van la nota y el nombre de cada eje, y cuánto se pueden alejar de él.
    let (r_mid, holgura) = ((r_ext - 22.0 + r_int) / 2.0, (r_ext - 22.0 - r_int) / 2.0 - 8.0);
    let n = f.stats.len().max(1);
    let angulo = |i: usize| -PI / 2.0 + TAU * i as f32 / n as f32;
    let punto = |a: f32, r: f32| (cx + a.cos() * r, cy + a.sin() * r);
    let crema = tema::legible(mezcla(0xfdf5e0, t.acento, 0.08), mezcla(t.oscuro, t.medio, 0.4), 4.5);
    let dorado = tema::legible(mezcla(t.acento, t.luna, 0.25), t.oscuro, 4.5);
    let tinta = if c.noche { 0xece3cf } else { 0x2b2118 };

    {
        let mut pm = px.as_mut();
        let mut p = Pincel { pm: &mut pm, esc };
        // Anillo exterior: noche del clan, con borde dorado doble.
        let ext = circulo(cx, cy, r_ext);
        let cielo = vec![parada(0.0, rgb(mezcla(t.oscuro, t.medio, 0.55))), parada(1.0, rgb(mezcla(t.oscuro, 0, 0.25)))];
        p.degradado(&ext, (cx, cy - r_ext), (cx, cy + r_ext), cielo);
        p.halo(cx, cy, r_ext, t.acento, 0.18);
        p.linea(&circulo(cx, cy, r_ext - 4.0), rgb(t.acento), 8.0);
        p.linea(&circulo(cx, cy, r_ext - 20.0), alfa(t.acento, 0.55), 2.0);
        // Huellas entre los ejes, como adorno.
        if n > 1 {
            for i in 0..n {
                let a = angulo(i) + PI / n as f32;
                let (x, y) = punto(a, r_ext - 46.0);
                let giro = a.to_degrees() + 90.0;
                p.figura(HUELLA, &[], (x, y), 28.0, giro, alfa(t.acento, 0.45));
            }
        }
        // Disco interior de papel, con los anillos de cada nota y los ejes.
        p.rellenar(&circulo(cx, cy, r_int), rgb(c.papel));
        p.halo(cx, cy, r_int, t.luna, if c.noche { 0.10 } else { 0.25 });
        for k in 1..f.estrellas {
            p.linea(&circulo(cx, cy, r_int * k as f32 / f.estrellas as f32), alfa(tinta, 0.22), 2.0);
        }
        for i in 0..n {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy);
            let (x, y) = punto(angulo(i), r_int);
            pb.line_to(x, y);
            if let Some(eje) = pb.finish() {
                p.linea(&eje, alfa(tinta, 0.35), 2.5);
            }
        }
        p.linea(&circulo(cx, cy, r_int), rgb(t.acento), 6.0);

        // Figura de los valores.
        let vertices: Vec<_> =
            f.stats.iter().enumerate().map(|(i, s)| punto(angulo(i), r_int * s.valor.min(f.estrellas) as f32 / f.estrellas as f32)).collect();
        if vertices.len() >= 3 {
            let fig = poligono(&vertices);
            p.rellenar(&fig, alfa(mezcla(t.acento, t.medio, 0.15), 0.62));
            p.linea(&fig, rgb(mezcla(t.acento, 0, 0.3)), 5.0);
        } else if vertices.len() == 2 {
            let mut pb = PathBuilder::new();
            pb.move_to(vertices[0].0, vertices[0].1);
            pb.line_to(vertices[1].0, vertices[1].1);
            if let Some(l) = pb.finish() {
                p.linea(&l, rgb(mezcla(t.acento, 0, 0.3)), 8.0);
            }
        }
        for &(x, y) in &vertices {
            p.rellenar(&circulo(x, y, 9.0), rgb(t.luna));
            p.linea(&circulo(x, y, 9.0), rgb(mezcla(t.acento, 0, 0.35)), 3.0);
        }
        p.rellenar(&estrella(cx, cy, 16.0), rgb(t.acento));
    }

    let mut pm = px.as_mut();
    let f_tit = fu.buscar(&f.fuente_titulos);
    let f_txt = fu.buscar(&f.fuente_texto);
    // Escala de notas sobre el primer eje.
    let paso = r_int / f.estrellas as f32;
    let tam = (paso * 0.82).min(24.0);
    for k in 1..=f.estrellas {
        let par = fu.ajustar(nota(k, f.estrellas), f_txt, tam, tam, 100.0);
        let y = cy - paso * k as f32;
        fu.dibujar(&mut pm, esc, &par, cx + 10.0, y - 2.0, alfa(tinta, 0.7));
    }
    // Nota y nombre de cada estadística, uno sobre otro y centrados en el anillo, siempre derechos.
    // El bloque se achica para no salirse del anillo ni pisar al de al lado.
    let vecino = if n == 1 { f32::MAX } else { 2.0 * r_mid * (PI / n as f32).sin() * 0.9 };
    for (i, s) in f.stats.iter().enumerate() {
        let a = angulo(i);
        let (cos, sin) = (a.cos().abs(), a.sin().abs());
        let nota = fu.componer(&[(nota(s.valor, f.estrellas), true)], f_txt, 58.0, f32::MAX);
        let alto_nota = nota.tam * 0.95;
        let nombre = if s.nombre.trim().is_empty() { "—" } else { s.nombre.trim() };
        // Ancho que deja el anillo en la dirección del eje, descontando lo que ocupa el alto.
        let alto = alto_nota + 30.0 * 1.28;
        let radial = if cos < 0.05 { f32::MAX } else { (2.0 * holgura - sin * alto) / cos };
        let max = radial.min(vecino).clamp(60.0, 330.0);
        let par = fu.ajustar(nombre, f_tit, 30.0, 14.0, max);
        let total = alto_nota + par.alto();
        let (x, y) = punto(a, r_mid);
        let top = y - total / 2.0;
        let wn = nota.lineas[0].ancho;
        // La línea base de `dibujar` va a 0.95 del tamaño: se sube lo que sobra arriba de la letra.
        let ny = top - nota.tam * 0.25;
        fu.dibujar(&mut pm, esc, &nota, x - wn / 2.0 + 2.5, ny + 3.0, alfa(0, 0.45));
        fu.dibujar(&mut pm, esc, &nota, x - wn / 2.0, ny, rgb(dorado));
        let w = par.lineas[0].ancho;
        fu.dibujar(&mut pm, esc, &par, x - w / 2.0, top + alto_nota, rgb(crema));
    }
    fu.aliviar();
    Some(px)
}

/// Marco del retrato (x, y, ancho, alto) sin dibujar nada.
pub fn marco_retrato(f: &Ficha, fu: &mut Fuentes) -> [f32; 4] {
    disponer(f, fu).retrato
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El fondo reusado tiene que dar lo mismo que dibujarlo de cero, y rehacerse cuando cambia.
    #[test]
    fn capas_reusan_el_fondo() {
        let mut fu = Fuentes::new();
        let vista = |c: &Capas, f: &Ficha| {
            let (w, h) = c.tam();
            let mut v = vec![0u8; (w * h * 4) as usize];
            c.componer(f, &mut v);
            v
        };
        let mut f = Ficha { nombre: "Uno".into(), ..Default::default() };
        let mut antes = Capas::new(&f, &mut fu, 400, None).unwrap();
        let cambios: [fn(&mut Ficha); 5] = [
            |f| f.nombre = "Dos".into(),
            |f| f.tema = "rio".into(),
            |f| f.colores[4] = Some(0x203040),
            |f| f.apariencia = "Una línea larga que agranda la ficha. ".repeat(40),
            |f| f.enfermedades = vec![crate::modelo::Enfermedad { nombre: "Tos verde".into(), sintomas: "Fiebre. ".repeat(60) }],
        ];
        for cambio in cambios {
            cambio(&mut f);
            let reusada = Capas::new(&f, &mut fu, 400, Some(antes)).unwrap();
            let nueva = Capas::new(&f, &mut fu, 400, None).unwrap();
            assert!(vista(&reusada, &f) == vista(&nueva, &f));
            antes = reusada;
        }
    }

    /// El gráfico se dibuja con cualquier cantidad de estadísticas (y sin nombres).
    /// Con MUESTRAS=carpeta guarda ejemplos para mirarlos.
    #[test]
    fn notas() {
        let todas = |e: u8| (0..=e).rev().map(|v| nota(v, e)).collect::<String>();
        assert_eq!((todas(5), todas(6), todas(10)), ("SABCD—".into(), "SABCDE—".into(), "SABCDEFGHI—".into()));
        assert_eq!(nota(9, 5), "S");
    }

    #[test]
    fn grafico_de_estadisticas() {
        let mut fu = Fuentes::new();
        let nombres = ["Fuerza", "Velocidad", "Agilidad", "Sigilo", "Caza", "Combate", "Resistencia", "Inteligencia"];
        for (n, tema, oscuro) in [(1, "trueno", false), (2, "rio", true), (3, "viento", false), (6, "sombra", true), (8, "trueno", true), (14, "estelar", false)] {
            let stats = (0..n)
                .map(|i| crate::modelo::Stat { nombre: nombres.get(i).copied().unwrap_or("").into(), valor: (i % 5 + 1) as u8 })
                .collect();
            let f = Ficha { stats, tema: tema.into(), papel_oscuro: oscuro, ..Default::default() };
            let pm = grafico(&f, &mut fu, 600).unwrap();
            assert!(pm.pixels().iter().any(|p| p.alpha() > 0));
            // La imagen de sólo estadísticas, también con diez estrellas y con ceros.
            let mut f = f;
            if n > 3 {
                f.estrellas = 10;
                f.stats.iter_mut().enumerate().for_each(|(i, s)| s.valor = (i % 11) as u8);
            }
            let sola = estadisticas(&f, &mut fu, 1.0).unwrap();
            assert!(sola.pixels().iter().all(|p| p.alpha() == 255));
            if let Ok(dir) = std::env::var("MUESTRAS") {
                sola.save_png(std::path::Path::new(&dir).join(format!("estadisticas{n}.png"))).unwrap();
                pm.save_png(std::path::Path::new(&dir).join(format!("grafico{n}.png"))).unwrap();
            }
        }
    }

    /// Genera el icono de la app: MUESTRAS=carpeta cargo test icono
    #[test]
    fn icono() {
        let Some(dir) = std::env::var_os("MUESTRAS") else { return };
        for lado in [256u32, 192, 64, 48, 32, 16] {
            let mut pm = Pixmap::new(lado, lado).unwrap();
            let mut m = pm.as_mut();
            let mut p = Pincel { pm: &mut m, esc: lado as f32 / 100.0 };
            let t = tema::buscar("trueno");
            p.rellenar(&circulo(50.0, 50.0, 48.0), rgb(t.medio));
            p.linea(&circulo(50.0, 50.0, 45.0), rgb(t.acento), 5.0);
            p.figura(HUELLA, &[], (50.0, 50.0), 72.0, 0.0, rgb(t.luna));
            pm.save_png(std::path::Path::new(&dir).join(format!("icono{lado}.png"))).unwrap();
        }
    }
}
