//! Motor de texto mínimo: shaping con rustybuzz, corte de líneas y dibujo con tiny-skia.
//! Los emojis usan la fuente a color del sistema, mapeada en memoria sólo si hace falta.

use rustybuzz::ttf_parser::{self, GlyphId, OutlineBuilder, RgbaColor, colr};
use std::collections::HashMap;
use tiny_skia::*;

macro_rules! incluidas {
    ($($nombre:literal => $archivo:literal),* $(,)?) => {
        &[$(($nombre, include_bytes!(concat!("../assets/fonts/", $archivo)) as &[u8])),*]
    };
}

const INCLUIDAS: &[(&str, &[u8])] = incluidas![
    "Crimson Text" => "CrimsonText-Regular.ttf",
    "Metamorphous" => "Metamorphous-Regular.ttf",
    "Almendra" => "Almendra-Regular.ttf",
    "MedievalSharp" => "MedievalSharp.ttf",
    "Uncial Antiqua" => "UncialAntiqua-Regular.ttf",
    "IM Fell English" => "IMFeENrm28P.ttf",
    "Fondamento" => "Fondamento-Regular.ttf",
    "New Rocker" => "NewRocker-Regular.ttf",
    "Pirata One" => "PirataOne-Regular.ttf",
    "Kalam (manuscrita)" => "Kalam-Regular.ttf",
    "Caveat Brush (pincel)" => "CaveatBrush-Regular.ttf",
    "Alegreya Sans" => "AlegreyaSans-Regular.ttf",
];


struct Fuente {
    nombre: String,
    datos: &'static [u8],
    cara: Option<rustybuzz::Face<'static>>,
}

impl Fuente {
    fn cara(&mut self) -> &rustybuzz::Face<'static> {
        self.cara.get_or_insert_with(|| rustybuzz::Face::from_slice(self.datos, 0).expect("fuente validada al cargar"))
    }
}

pub struct Fuentes {
    lista: Vec<Fuente>,
    /// Respaldo para caracteres que la fuente elegida no tiene, en orden.
    rutas_sistema: Vec<std::path::PathBuf>,
    /// Índice en `lista` de cada fuente del sistema: None = sin intentar, Some(None) = no existe.
    sistema: Vec<Option<Option<usize>>>,
    trazos: HashMap<(usize, u16), Option<Path>>,
    /// Emojis en mapa de bits (CBDT, los de Android), ya decodificados.
    mapas: HashMap<(usize, u16), Option<(Pixmap, MapaBits)>>,
    /// Letras ya rasterizadas: se dibujan una vez y después sólo se copian.
    letras: HashMap<ClaveLetra, Option<Letra>>,
}

/// Fuente, glifo, tamaño en píxeles (bits del f32), negrita y posición dentro del píxel en
/// cuartos, para que las letras queden donde caerían igual sin el caché.
type ClaveLetra = (usize, u16, u32, bool, u8, u8);

/// Cobertura (0-255) de una letra y dónde queda su esquina respecto del píxel de origen.
struct Letra {
    mascara: Mask,
    x: i32,
    y: i32,
}

/// Cuartos de píxel: la parte entera y el cuarto (0-3) más cercano.
fn cuartos(v: f32) -> (i32, u8) {
    let q = (v * 4.0).round() as i64;
    (q.div_euclid(4) as i32, q.rem_euclid(4) as u8)
}

/// a·b/255 redondeado.
fn por(a: u32, b: u32) -> u32 {
    let x = a * b + 128;
    (x + (x >> 8)) >> 8
}

/// Pinta `color` a través de la máscara, con la esquina en (x, y), sobre píxeles premultiplicados.
fn estampar(pm: &mut PixmapMut, m: &Mask, x: i32, y: i32, color: PremultipliedColorU8) {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let (mw, mh) = (m.width() as i32, m.height() as i32);
    let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + mw).min(w), (y + mh).min(h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let [r, g, b, a] = [color.red(), color.green(), color.blue(), color.alpha()].map(u32::from);
    let datos = pm.data_mut();
    let cob = m.data();
    for py in y0..y1 {
        let fila = ((py - y) * mw) as usize;
        let destino = (py * w) as usize * 4;
        for px in x0..x1 {
            let c = cob[fila + (px - x) as usize] as u32;
            if c == 0 {
                continue;
            }
            let sa = por(a, c);
            let i = destino + px as usize * 4;
            let d = &mut datos[i..i + 4];
            let resto = 255 - sa;
            d[0] = (por(r, c) + por(d[0] as u32, resto)) as u8;
            d[1] = (por(g, c) + por(d[1] as u32, resto)) as u8;
            d[2] = (por(b, c) + por(d[2] as u32, resto)) as u8;
            d[3] = (sa + por(d[3] as u32, resto)) as u8;
        }
    }
}

/// Ubicación de un emoji en mapa de bits respecto de su origen, en píxeles de `ppem`.
#[derive(Clone, Copy)]
struct MapaBits {
    x: f32,
    y: f32,
    ppem: f32,
}

#[derive(Clone)]
struct Glifo {
    fuente: usize,
    id: u16,
    x: f32,
    dy: f32,
    negrita: bool,
}

#[derive(Clone, Default)]
pub struct Linea {
    glifos: Vec<Glifo>,
    pub ancho: f32,
}

pub struct Parrafo {
    pub lineas: Vec<Linea>,
    pub tam: f32,
}

impl Parrafo {
    pub fn interlinea(&self) -> f32 {
        self.tam * 1.28
    }
    pub fn alto(&self) -> f32 {
        self.lineas.len() as f32 * self.interlinea()
    }
}

/// Caracteres que se pegan al anterior (combinantes, variantes, tonos de piel, uniones).
fn extiende(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36F | 0x200D | 0xFE00..=0xFE0F | 0x20E3 | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F)
}

impl Fuentes {
    pub fn new() -> Self {
        let lista = INCLUIDAS
            .iter()
            .map(|(n, d)| Fuente { nombre: (*n).into(), datos: d, cara: None })
            .collect();
        let rutas_sistema = crate::plataforma::fuentes_sistema();
        let sistema = vec![None; rutas_sistema.len()];
        Self { lista, rutas_sistema, sistema, trazos: HashMap::new(), mapas: HashMap::new(), letras: HashMap::new() }
    }

    /// Agrega una fuente del usuario. Vive hasta cerrar la app (se cargan muy pocas).
    pub fn agregar(&mut self, nombre: &str, datos: &[u8]) -> Result<(), String> {
        if self.lista.iter().any(|f| f.nombre == nombre) {
            return Ok(());
        }
        if rustybuzz::Face::from_slice(datos, 0).is_none() {
            return Err(tr!("El archivo no es una tipografía TTF/OTF válida").into());
        }
        let datos: &'static [u8] = Box::leak(datos.to_vec().into_boxed_slice());
        self.lista.push(Fuente { nombre: nombre.into(), datos, cara: None });
        Ok(())
    }

    pub fn nombres(&self) -> Vec<String> {
        let de_sistema: Vec<usize> = self.sistema.iter().filter_map(|s| s.flatten()).collect();
        self.lista
            .iter()
            .enumerate()
            .filter(|(i, _)| !de_sistema.contains(i))
            .map(|(_, f)| f.nombre.clone())
            .collect()
    }

    pub fn buscar(&self, nombre: &str) -> usize {
        self.lista.iter().position(|f| f.nombre == nombre).unwrap_or(0)
    }

    fn de_sistema(&mut self, n: usize) -> Option<usize> {
        if let Some(r) = self.sistema[n] {
            return r;
        }
        let r = (|| {
            let ruta = &self.rutas_sistema[n];
            let arch = std::fs::File::open(ruta).ok()?;
            // SAFETY: fuente del sistema, de sólo lectura y no modificada mientras corre la app.
            let mapa = Box::leak(Box::new(unsafe { memmap2::Mmap::map(&arch) }.ok()?));
            rustybuzz::Face::from_slice(mapa, 0)?;
            self.lista.push(Fuente { nombre: ruta.to_string_lossy().into_owned(), datos: mapa, cara: None });
            Some(self.lista.len() - 1)
        })();
        self.sistema[n] = Some(r);
        r
    }

    fn fuente_para(&mut self, c: char, pref: usize) -> usize {
        if c.is_whitespace() || self.lista[pref].cara().glyph_index(c).is_some() {
            return pref;
        }
        if self.lista[0].cara().glyph_index(c).is_some() {
            return 0;
        }
        for n in 0..self.rutas_sistema.len() {
            if let Some(i) = self.de_sistema(n)
                && self.lista[i].cara().glyph_index(c).is_some()
            {
                return i;
            }
        }
        pref
    }

    /// Da forma a un fragmento sin saltos; las posiciones quedan relativas a x = 0.
    fn formar(&mut self, texto: &str, pref: usize, tam: f32, negrita: bool) -> Linea {
        let mut lin = Linea::default();
        let mut tramos: Vec<(usize, String)> = Vec::new();
        for c in texto.chars() {
            let unido = tramos.last().is_some_and(|(_, t)| t.ends_with('\u{200D}'));
            if let Some((_, t)) = tramos.last_mut()
                && (unido || extiende(c))
            {
                t.push(c);
                continue;
            }
            let f = self.fuente_para(c, pref);
            match tramos.last_mut() {
                Some((g, t)) if *g == f => t.push(c),
                _ => tramos.push((f, c.into())),
            }
        }
        for (f, t) in tramos {
            let cara = self.lista[f].cara();
            let k = tam / cara.units_per_em() as f32;
            let mut buf = rustybuzz::UnicodeBuffer::new();
            buf.push_str(&t);
            buf.guess_segment_properties();
            let sal = rustybuzz::shape(cara, &[], buf);
            for (i, p) in sal.glyph_infos().iter().zip(sal.glyph_positions()) {
                lin.glifos.push(Glifo {
                    fuente: f,
                    id: i.glyph_id as u16,
                    x: lin.ancho + p.x_offset as f32 * k,
                    dy: -p.y_offset as f32 * k,
                    negrita,
                });
                lin.ancho += p.x_advance as f32 * k;
            }
        }
        lin
    }

    /// Compone tramos `(texto, negrita)` en líneas de hasta `max` de ancho.
    pub fn componer(&mut self, tramos: &[(&str, bool)], fuente: usize, tam: f32, max: f32) -> Parrafo {
        let mut lineas = vec![Linea::default()];
        let mut espacio = 0.0f32;
        let ancho_esp = self.formar(" ", fuente, tam, false).ancho;
        for &(texto, negrita) in tramos {
            let mut resto = texto;
            while let Some(c) = resto.chars().next() {
                if c == '\n' {
                    lineas.push(Linea::default());
                    espacio = 0.0;
                    resto = &resto[1..];
                    continue;
                }
                if c.is_whitespace() {
                    espacio += if c == '\t' { 4.0 * ancho_esp } else { ancho_esp };
                    resto = &resto[c.len_utf8()..];
                    continue;
                }
                let fin = resto.find(char::is_whitespace).unwrap_or(resto.len());
                let palabra = &resto[..fin];
                resto = &resto[fin..];
                let mut forma = self.formar(palabra, fuente, tam, negrita);
                let usado = lineas.last().unwrap().ancho;
                if usado > 0.0 && usado + espacio + forma.ancho > max {
                    lineas.push(Linea::default());
                    espacio = 0.0;
                }
                // Palabra más ancha que la caja: se parte por grupos de caracteres.
                if forma.ancho > max {
                    let mut trozo = String::new();
                    let mut cs = palabra.chars().peekable();
                    while let Some(c) = cs.next() {
                        let mut grupo = String::from(c);
                        while let Some(&s) = cs.peek()
                            && (extiende(s) || grupo.ends_with('\u{200D}'))
                        {
                            grupo.push(s);
                            cs.next();
                        }
                        let prueba = self.formar(&format!("{trozo}{grupo}"), fuente, tam, negrita);
                        if prueba.ancho > max && !trozo.is_empty() {
                            *lineas.last_mut().unwrap() = self.formar(&trozo, fuente, tam, negrita);
                            lineas.push(Linea::default());
                            trozo = grupo;
                        } else {
                            trozo.push_str(&grupo);
                        }
                    }
                    forma = self.formar(&trozo, fuente, tam, negrita);
                }
                let l = lineas.last_mut().unwrap();
                let x0 = l.ancho + espacio;
                l.glifos.extend(forma.glifos.into_iter().map(|g| Glifo { x: g.x + x0, ..g }));
                l.ancho = x0 + forma.ancho;
                espacio = 0.0;
            }
        }
        Parrafo { lineas, tam }
    }

    /// Una sola línea, reduciendo el tamaño (hasta `min`) para que entre en `max`.
    pub fn ajustar(&mut self, texto: &str, fuente: usize, tam: f32, min: f32, max: f32) -> Parrafo {
        let limpio = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        let p = self.componer(&[(&limpio, false)], fuente, tam, f32::MAX);
        let w = p.lineas[0].ancho;
        if w <= max {
            return p;
        }
        self.componer(&[(&limpio, false)], fuente, (tam * max / w * 0.995).max(min), max)
    }

    /// Emoji en mapa de bits (PNG dentro de la fuente), para fuentes sin contornos ni COLR.
    fn mapa(&mut self, f: usize, id: u16) -> Option<&(Pixmap, MapaBits)> {
        if !self.mapas.contains_key(&(f, id)) {
            let cara = self.lista[f].cara();
            let m = cara.glyph_raster_image(GlyphId(id), u16::MAX).and_then(|r| {
                if r.format != ttf_parser::RasterImageFormat::PNG {
                    return None;
                }
                let img = image::load_from_memory_with_format(r.data, image::ImageFormat::Png).ok()?.into_rgba8();
                let (w, h) = img.dimensions();
                let mut px = img.into_raw();
                for p in px.chunks_exact_mut(4) {
                    let a = p[3] as u16;
                    for c in &mut p[..3] {
                        *c = ((*c as u16 * a + 127) / 255) as u8;
                    }
                }
                let pm = Pixmap::from_vec(px, IntSize::from_wh(w, h)?)?;
                // `y` es el borde inferior respecto de la línea base, hacia arriba.
                let ubic = MapaBits { x: r.x as f32, y: r.y as f32 + h as f32, ppem: r.pixels_per_em.max(1) as f32 };
                Some((pm, ubic))
            });
            self.mapas.insert((f, id), m);
        }
        self.mapas[&(f, id)].as_ref()
    }

    fn trazo(&mut self, f: usize, id: u16) -> Option<&Path> {
        if !self.trazos.contains_key(&(f, id)) {
            let mut t = Trazador(PathBuilder::new());
            self.lista[f].cara().outline_glyph(GlyphId(id), &mut t);
            self.trazos.insert((f, id), t.0.finish());
        }
        self.trazos[&(f, id)].as_ref()
    }

    /// Dibuja el párrafo con esquina superior izquierda en (x, y), en unidades lógicas.
    pub fn dibujar(&mut self, pm: &mut PixmapMut, esc: f32, p: &Parrafo, x: f32, y: f32, color: Color) {
        let pintura_color = color.premultiply().to_color_u8();
        for (n, l) in p.lineas.iter().enumerate() {
            let base = y + n as f32 * p.interlinea() + p.tam * 0.95;
            for g in &l.glifos {
                let (gx, gy) = ((x + g.x) * esc, (base + g.dy) * esc);
                let cara = self.lista[g.fuente].cara();
                let k = p.tam * esc / cara.units_per_em() as f32;
                if cara.is_color_glyph(GlyphId(g.id)) {
                    if let Some(e) = glifo_color(cara, g.id, p.tam * esc) {
                        let m = e.width() as f32 / 2.0;
                        let (ox, oy) = ((gx - m * 0.5).round() as i32, (gy - m * 1.4).round() as i32);
                        pm.draw_pixmap(ox, oy, e.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                    }
                    continue;
                }
                if self.trazo(g.fuente, g.id).is_none() {
                    if let Some((img, m)) = self.mapa(g.fuente, g.id) {
                        let s = p.tam * esc / m.ppem;
                        let tm = Transform::from_row(s, 0.0, 0.0, s, gx + m.x * s, gy - m.y * s);
                        let pp = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
                        pm.draw_pixmap(0, 0, img.as_ref(), &pp, tm, None);
                    }
                    continue;
                }
                let (ix, qx) = cuartos(gx);
                let (iy, qy) = cuartos(gy);
                let clave = (g.fuente, g.id, (p.tam * esc).to_bits(), g.negrita, qx, qy);
                if !self.letras.contains_key(&clave) {
                    let (qx, qy) = (qx as f32 / 4.0, qy as f32 / 4.0);
                    let negrita = g.negrita.then(|| 0.035 * p.tam * esc);
                    let letra = self.trazo(g.fuente, g.id).and_then(|tr| rasterizar(tr, k, qx, qy, negrita));
                    self.letras.insert(clave, letra);
                }
                if let Some(l) = &self.letras[&clave] {
                    estampar(pm, &l.mascara, ix + l.x, iy + l.y, pintura_color);
                }
            }
        }
    }

    /// Emoji suelto como imagen cuadrada transparente de `lado` px.
    pub fn emoji(&mut self, texto: &str, lado: u32) -> Option<Pixmap> {
        let p = self.componer(&[(texto, false)], 0, lado as f32 * 0.72, f32::MAX);
        // Glifo 0: ninguna fuente lo tiene y saldría un cuadrito vacío.
        if p.lineas.iter().flat_map(|l| &l.glifos).any(|g| g.id == 0) {
            return None;
        }
        let mut pm = Pixmap::new(lado, lado)?;
        let x = (lado as f32 - p.lineas[0].ancho) / 2.0;
        self.dibujar(&mut pm.as_mut(), 1.0, &p, x, lado as f32 * 0.08, Color::BLACK);
        Some(pm)
    }

    /// Libera la caché de contornos entre dibujos si creció demasiado.
    pub fn aliviar(&mut self) {
        if self.trazos.len() > 400 {
            self.trazos = HashMap::new();
        }
        if self.mapas.len() > 64 {
            self.mapas = HashMap::new();
        }
        if self.letras.len() > 4000 {
            self.letras = HashMap::new();
        }
    }
}

/// Rasteriza el contorno de una letra (en unidades de la fuente, `k` píxeles por unidad) con su
/// origen en (qx, qy) dentro del píxel. Con `negrita`, además el trazo de ese grosor.
fn rasterizar(tr: &Path, k: f32, qx: f32, qy: f32, negrita: Option<f32>) -> Option<Letra> {
    let tp = tr.clone().transform(Transform::from_row(k, 0.0, 0.0, -k, qx, qy))?;
    let borde = negrita.map_or(0.0, |w| w / 2.0) + 2.0;
    let b = tp.bounds();
    let (x, y) = ((b.left() - borde).floor() as i32, (b.top() - borde).floor() as i32);
    let (w, h) = ((b.right() + borde).ceil() as i32 - x, (b.bottom() + borde).ceil() as i32 - y);
    let tp = tp.transform(Transform::from_translate(-x as f32, -y as f32))?;
    let mut mascara = Mask::new(w.max(1) as u32, h.max(1) as u32)?;
    mascara.fill_path(&tp, FillRule::Winding, true, Transform::identity());
    if let Some(w) = negrita {
        if let Some(contorno) = tp.stroke(&Stroke { width: w, ..Default::default() }, 1.0) {
            mascara.fill_path(&contorno, FillRule::Winding, true, Transform::identity());
        }
    }
    Some(Letra { mascara, x, y })
}

struct Trazador(PathBuilder);
impl OutlineBuilder for Trazador {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}

/// Pintor de glifos COLR v0/v1.
struct Pintor<'f> {
    cara: &'f rustybuzz::Face<'static>,
    capas: Vec<(Pixmap, BlendMode)>,
    transf: Vec<Transform>,
    recortes: Vec<Mask>,
    trazo: Option<Path>,
}

/// Lienzo de 2×tam de lado; el origen del glifo queda en (0.5·tam, 1.4·tam).
fn glifo_color(cara: &rustybuzz::Face<'static>, id: u16, tam: f32) -> Option<Pixmap> {
    let lado = (tam * 2.0).ceil().max(2.0) as u32;
    let k = tam / cara.units_per_em() as f32;
    let m = lado as f32 / 2.0;
    let mut p = Pintor {
        cara,
        capas: vec![(Pixmap::new(lado, lado)?, BlendMode::SourceOver)],
        transf: vec![Transform::from_row(k, 0.0, 0.0, -k, m * 0.5, m * 1.4)],
        recortes: vec![],
        trazo: None,
    };
    cara.paint_color_glyph(GlyphId(id), 0, RgbaColor::new(0, 0, 0, 255), &mut p)?;
    Some(p.capas.swap_remove(0).0)
}

impl Pintor<'_> {
    fn t(&self) -> Transform {
        *self.transf.last().unwrap()
    }
    fn recortar(&mut self, camino: &Path) {
        let lado = self.capas[0].0.width();
        let mascara = match self.recortes.last() {
            Some(m) => {
                let mut m = m.clone();
                m.intersect_path(camino, FillRule::Winding, true, Transform::identity());
                m
            }
            None => {
                let mut m = Mask::new(lado, lado).unwrap();
                m.fill_path(camino, FillRule::Winding, true, Transform::identity());
                m
            }
        };
        self.recortes.push(mascara);
    }
}

fn paradas<'a>(it: impl Iterator<Item = colr::ColorStop> + 'a) -> Vec<GradientStop> {
    it.map(|s| GradientStop::new(s.stop_offset, color(s.color))).collect()
}
fn color(c: RgbaColor) -> Color {
    Color::from_rgba8(c.red, c.green, c.blue, c.alpha)
}
fn extension(e: colr::GradientExtend) -> SpreadMode {
    match e {
        colr::GradientExtend::Pad => SpreadMode::Pad,
        colr::GradientExtend::Repeat => SpreadMode::Repeat,
        colr::GradientExtend::Reflect => SpreadMode::Reflect,
    }
}

impl<'a> colr::Painter<'a> for Pintor<'_> {
    fn outline_glyph(&mut self, id: GlyphId) {
        let mut t = Trazador(PathBuilder::new());
        self.cara.outline_glyph(id, &mut t);
        self.trazo = t.0.finish().and_then(|p| p.transform(self.t()));
    }
    fn paint(&mut self, pintura: colr::Paint<'a>) {
        let Some(camino) = self.trazo.as_ref() else { return };
        let t = self.t();
        let sombreado = match pintura {
            colr::Paint::Solid(c) => Some(Shader::SolidColor(color(c))),
            colr::Paint::LinearGradient(g) => {
                // COLRv1: el eje real es p0→p1 proyectado sobre la perpendicular a p0→p2.
                let (dx, dy) = (g.x1 - g.x0, g.y1 - g.y0);
                let (px, py) = (-(g.y2 - g.y0), g.x2 - g.x0);
                let n = px * px + py * py;
                let f = if n > 0.0 { (dx * px + dy * py) / n } else { 0.0 };
                let fin = if n > 0.0 { Point::from_xy(g.x0 + px * f, g.y0 + py * f) } else { Point::from_xy(g.x1, g.y1) };
                LinearGradient::new(Point::from_xy(g.x0, g.y0), fin, paradas(g.stops(0, &[])), extension(g.extend), t)
            }
            colr::Paint::RadialGradient(g) => RadialGradient::new(
                Point::from_xy(g.x0, g.y0),
                g.r0,
                Point::from_xy(g.x1, g.y1),
                g.r1,
                paradas(g.stops(0, &[])),
                extension(g.extend),
                t,
            ),
            colr::Paint::SweepGradient(g) => paradas(g.stops(0, &[])).pop().map(|_| {
                let c = g.stops(0, &[]).next().unwrap().color;
                Shader::SolidColor(color(c))
            }),
        };
        let Some(shader) = sombreado else { return };
        let p = Paint { shader, anti_alias: true, ..Default::default() };
        let capa = &mut self.capas.last_mut().unwrap().0;
        capa.fill_path(camino, &p, FillRule::Winding, Transform::identity(), self.recortes.last());
    }
    fn push_clip(&mut self) {
        if let Some(c) = self.trazo.clone() {
            self.recortar(&c);
        } else {
            let lado = self.capas[0].0.width();
            self.recortes.push(Mask::new(lado, lado).unwrap());
        }
    }
    fn push_clip_box(&mut self, b: colr::ClipBox) {
        let r = Rect::from_ltrb(b.x_min, b.y_min, b.x_max, b.y_max).map(PathBuilder::from_rect);
        match r.and_then(|p| p.transform(self.t())) {
            Some(p) => self.recortar(&p),
            None => {
                let lado = self.capas[0].0.width();
                self.recortes.push(Mask::new(lado, lado).unwrap());
            }
        }
    }
    fn pop_clip(&mut self) {
        self.recortes.pop();
    }
    fn push_layer(&mut self, modo: colr::CompositeMode) {
        use colr::CompositeMode as C;
        let m = match modo {
            C::Clear => BlendMode::Clear,
            C::Source => BlendMode::Source,
            C::Destination => BlendMode::Destination,
            C::DestinationOver => BlendMode::DestinationOver,
            C::SourceIn => BlendMode::SourceIn,
            C::DestinationIn => BlendMode::DestinationIn,
            C::SourceOut => BlendMode::SourceOut,
            C::DestinationOut => BlendMode::DestinationOut,
            C::SourceAtop => BlendMode::SourceAtop,
            C::DestinationAtop => BlendMode::DestinationAtop,
            C::Xor => BlendMode::Xor,
            C::Plus => BlendMode::Plus,
            C::Screen => BlendMode::Screen,
            C::Overlay => BlendMode::Overlay,
            C::Darken => BlendMode::Darken,
            C::Lighten => BlendMode::Lighten,
            C::ColorDodge => BlendMode::ColorDodge,
            C::ColorBurn => BlendMode::ColorBurn,
            C::HardLight => BlendMode::HardLight,
            C::SoftLight => BlendMode::SoftLight,
            C::Difference => BlendMode::Difference,
            C::Exclusion => BlendMode::Exclusion,
            C::Multiply => BlendMode::Multiply,
            C::Hue => BlendMode::Hue,
            C::Saturation => BlendMode::Saturation,
            C::Color => BlendMode::Color,
            C::Luminosity => BlendMode::Luminosity,
            _ => BlendMode::SourceOver,
        };
        let lado = self.capas[0].0.width();
        self.capas.push((Pixmap::new(lado, lado).unwrap(), m));
    }
    fn pop_layer(&mut self) {
        if self.capas.len() < 2 {
            return;
        }
        let (capa, blend_mode) = self.capas.pop().unwrap();
        let p = PixmapPaint { blend_mode, ..Default::default() };
        self.capas.last_mut().unwrap().0.draw_pixmap(0, 0, capa.as_ref(), &p, Transform::identity(), None);
    }
    fn push_transform(&mut self, t: ttf_parser::Transform) {
        let t = Transform::from_row(t.a, t.b, t.c, t.d, t.e, t.f);
        self.transf.push(self.t().pre_concat(t));
    }
    fn pop_transform(&mut self) {
        if self.transf.len() > 1 {
            self.transf.pop();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corta_lineas_sin_pasarse() {
        let mut f = Fuentes::new();
        let largo = "a".repeat(300);
        let t = format!("El gato 🐾 corre por el bosque\n\n{largo} fin");
        let p = f.componer(&[(&t, false)], 1, 20.0, 200.0);
        assert!(p.lineas.len() > 8);
        assert!(p.lineas.iter().all(|l| l.ancho <= 200.5));
    }

    #[test]
    fn todas_las_fuentes_tienen_castellano() {
        for (n, d) in INCLUIDAS {
            let c = rustybuzz::Face::from_slice(d, 0).unwrap();
            for l in "áéíóúüñÁÉÍÓÚÑ¿¡".chars() {
                assert!(c.glyph_index(l).is_some(), "{n} no tiene {l}");
            }
        }
    }
}
