//! Datos de una ficha y su formato de archivo (`.ficha`, JSON con las imágenes incrustadas).

use crate::servidor::{ESTRELLAS, MAX_ESTRELLAS, MAX_PUNTOS, Servidor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::rc::Rc;
use tiny_skia::Pixmap;

/// Lado máximo (px) con el que se guarda cualquier imagen. Más resolución no se
/// aprecia en la ficha y sólo gastaría RAM.
const LADO_MAX: u32 = 1400;
/// El banner ocupa todo el ancho, así que admite más detalle.
pub const LADO_BANNER: u32 = 2000;

/// Imagen incrustada: bytes codificados (para guardar) y píxeles listos para dibujar.
#[derive(Clone)]
pub struct Imagen {
    datos: Rc<[u8]>,
    pub pix: Rc<Pixmap>,
}

impl Imagen {
    pub fn desde_bytes(datos: &[u8]) -> Result<Self, String> {
        Self::con_lado(datos, LADO_MAX)
    }

    /// Abre una imagen y la reduce si su lado mayor pasa de `lado`.
    pub fn con_lado(datos: &[u8], lado: u32) -> Result<Self, String> {
        use image::ImageDecoder;
        let err = |e: image::ImageError| tr!("No se pudo leer la imagen: {}", e);
        let lector = image::ImageReader::new(std::io::Cursor::new(datos))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut dec = lector.into_decoder().map_err(err)?;
        let orientacion = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img = image::DynamicImage::from_decoder(dec).map_err(err)?;
        img.apply_orientation(orientacion);

        let grande = img.width().max(img.height()) > lado;
        if grande {
            img = img.resize(lado, lado, image::imageops::FilterType::Triangle);
        }
        let rgba = img.into_rgba8();
        let guardar = if grande || datos.len() > 3_000_000 { codificar(&rgba)? } else { datos.to_vec() };
        Ok(Self { datos: guardar.into(), pix: Rc::new(a_pixmap(rgba)?) })
    }

    pub fn datos(&self) -> &[u8] {
        &self.datos
    }

    /// La imagen en JPEG, sin los datos ocultos que trae una foto (como el lugar donde se sacó).
    pub fn jpeg(&self) -> Result<Vec<u8>, String> {
        let p = &*self.pix;
        let rgb: Vec<u8> = p.data().chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
        let img = image::RgbImage::from_raw(p.width(), p.height(), rgb).ok_or(tr!("Imagen inválida"))?;
        let mut sal = Vec::new();
        img.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sal, 85)).map_err(|e| e.to_string())?;
        Ok(sal)
    }

    /// Copia reducida cuyo lado mayor mide `lado` px.
    pub fn miniatura(&self, lado: u32) -> Option<Self> {
        let p = &*self.pix;
        let img = image::RgbaImage::from_raw(p.width(), p.height(), p.clone().take_demultiplied())?;
        let img = image::DynamicImage::ImageRgba8(img).resize(lado, lado, image::imageops::FilterType::Triangle);
        Self::desde_rgba(img.width(), img.height(), img.into_rgba8().into_raw()).ok()
    }

    pub fn desde_rgba(ancho: u32, alto: u32, rgba: Vec<u8>) -> Result<Self, String> {
        let img = image::RgbaImage::from_raw(ancho, alto, rgba).ok_or_else(|| tr!("Imagen inválida").to_string())?;
        Self::desde_bytes(&codificar(&img)?)
    }
}

/// PNG si hay transparencia, JPEG si no (mucho más liviano para fotos).
fn codificar(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut sal = std::io::Cursor::new(Vec::new());
    if img.pixels().any(|p| p[3] != 255) {
        img.write_to(&mut sal, image::ImageFormat::Png)
    } else {
        let rgb = image::DynamicImage::ImageRgba8(img.clone()).into_rgb8();
        rgb.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sal, 92))
    }
    .map_err(|e| e.to_string())?;
    Ok(sal.into_inner())
}

fn a_pixmap(img: image::RgbaImage) -> Result<Pixmap, String> {
    let (w, h) = img.dimensions();
    let mut d = img.into_raw();
    for p in d.chunks_exact_mut(4) {
        let a = p[3] as u16;
        if a != 255 {
            for c in &mut p[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
    let tam = tiny_skia::IntSize::from_wh(w, h).ok_or_else(|| tr!("Imagen vacía").to_string())?;
    Pixmap::from_vec(d, tam).ok_or_else(|| tr!("Imagen inválida").into())
}

impl Serialize for Imagen {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        b64::serialize(&self.datos, s)
    }
}
impl<'de> Deserialize<'de> for Imagen {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Imagen::con_lado(&b64::deserialize(d)?, LADO_BANNER).map_err(serde::de::Error::custom)
    }
}

mod b64 {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(d: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(d))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        STANDARD.decode(String::deserialize(d)?).map_err(D::Error::custom)
    }
}

/// Imagen libre sobre la ficha. Coordenadas en unidades lógicas (la ficha mide 1000 de ancho).
#[derive(Clone, Serialize, Deserialize)]
pub struct Sticker {
    pub imagen: Imagen,
    /// Centro.
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    #[serde(default)]
    pub giro: f32,
    #[serde(default)]
    pub detras: bool,
}

impl Sticker {
    pub fn alto(&self) -> f32 {
        self.ancho * self.imagen.pix.height() as f32 / self.imagen.pix.width() as f32
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Stat {
    pub nombre: String,
    pub valor: u8,
}

/// Las estadísticas con las que nace un personaje.
pub const STATS: [&str; 10] =
    ["Fuerza", "Velocidad", "Agilidad", "Resistencia", "Combate", "Caza", "Sigilo", "Escalada", "Nado", "Inteligencia"];
/// Y las estrellas que puede tener cada una al empezar.
pub const ESTRELLAS_NUEVO: u8 = 6;

/// Los archivos de antes de la 0.9.4 no traen el dato: tenían cinco.
fn estrellas_de_antes() -> u8 {
    ESTRELLAS
}

/// El lienzo del árbol no tiene bordes: esto es lo que se ve al empezar, en unidades lógicas.
pub const ARBOL_ANCHO: f32 = 1600.0;
pub const ARBOL_ALTO: f32 = 1000.0;
/// Hasta dónde se puede llevar un recuadro, para que los números no se vuelvan absurdos.
pub const ARBOL_LIMITE: f32 = 100_000.0;
/// Recuadro de cada gato del árbol.
pub const CAJA_ANCHO: f32 = 170.0;
pub const CAJA_ALTO: f32 = 214.0;
pub const MAX_FAMILIARES: usize = 60;
pub const MAX_SUCESOS: usize = 300;
pub const MAX_ENFERMEDADES: usize = 40;
/// Lo que entra de la frase icónica en la cabecera, en caracteres.
const MAX_FRASE: usize = 150;

/// Un gato del árbol genealógico. `x` e `y` son el centro de su recuadro.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Familiar {
    pub id: u32,
    pub nombre: String,
    /// Macho o hembra: no hay otras opciones.
    pub macho: bool,
    pub imagen: Option<Imagen>,
    pub x: f32,
    pub y: f32,
    /// Sus dos padres, de cualquier sexo (se llaman así por los archivos de antes).
    pub padre: Option<u32>,
    pub madre: Option<u32>,
    /// Cuáles de los dos son adoptivos.
    pub adoptivos: [bool; 2],
}

impl Familiar {
    pub fn padres(&self) -> [Option<u32>; 2] {
        [self.padre, self.madre]
    }

    pub fn poner_padre(&mut self, lugar: usize, id: Option<u32>) {
        *(if lugar == 0 { &mut self.padre } else { &mut self.madre }) = id;
    }
}

/// Un gato que se quitó del árbol, con lo necesario para devolverlo a como estaba.
pub struct Quitado {
    pub gato: Familiar,
    fila: usize,
    /// Quiénes lo tenían de padre, en cuál de sus dos lugares y si era adoptivo.
    hijos: Vec<(u32, usize, bool)>,
}

impl Default for Familiar {
    fn default() -> Self {
        Self {
            id: 0,
            nombre: String::new(),
            macho: true,
            imagen: None,
            x: ARBOL_ANCHO / 2.0,
            y: ARBOL_ALTO / 2.0,
            padre: None,
            madre: None,
            adoptivos: [false; 2],
        }
    }
}

/// Un momento de la línea temporal.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Suceso {
    /// Cuándo pasó, como lo quiera escribir el usuario («Luna 12», «Estación sin hojas»).
    pub cuando: String,
    pub titulo: String,
    pub texto: String,
}

/// Una enfermedad del personaje, con la explicación de sus síntomas.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Enfermedad {
    pub nombre: String,
    pub sintomas: String,
}

impl Enfermedad {
    /// Recién agregada, sin nada escrito: no sale en la ficha.
    pub fn vacia(&self) -> bool {
        self.nombre.trim().is_empty() && self.sintomas.trim().is_empty()
    }

    /// El nombre como título y lo demás, para la ficha.
    pub fn partes(&self) -> (String, String) {
        let (n, s) = (self.nombre.trim(), self.sintomas.trim());
        match (n.is_empty(), s.is_empty()) {
            (true, _) => (String::new(), s.into()),
            (_, true) => (n.into(), String::new()),
            _ => (format!("{}:", n.trim_end_matches(':')), format!(" {s}")),
        }
    }
}

/// Un lugar válido para el centro de un recuadro: el lienzo no tiene bordes, pero tiene un límite.
pub fn dentro(x: f32, y: f32) -> (f32, f32) {
    let x = if x.is_finite() { x } else { ARBOL_ANCHO / 2.0 };
    let y = if y.is_finite() { y } else { ARBOL_ALTO / 2.0 };
    (x.clamp(-ARBOL_LIMITE, ARBOL_LIMITE), y.clamp(-ARBOL_LIMITE, ARBOL_LIMITE))
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FuentePropia {
    pub nombre: String,
    #[serde(with = "b64")]
    pub datos: Vec<u8>,
}

/// Colores de la ficha que se pueden cambiar.
pub const COLORES: [&str; 6] =
    ["Títulos y marcos", "Cielo y fondos", "Detalles y estrellas", "Luna y brillos", "Papel", "Texto"];
pub const PAPEL: usize = 4;

/// Rellenos de la imagen propia del banner: la llena recortando lo que sobra, entra entera,
/// se estira hasta los bordes o se repite.
pub const RELLENO_CUBRIR: u8 = 0;
pub const RELLENO_AJUSTAR: u8 = 1;
pub const RELLENO_ESTIRAR: u8 = 2;
pub const RELLENO_MOSAICO: u8 = 3;

/// Tamaños que admite cada relleno del banner, en %.
pub fn zoom_banner(relleno: u8) -> (f32, f32) {
    match relleno {
        RELLENO_AJUSTAR => (20.0, 100.0),
        RELLENO_MOSAICO => (10.0, 200.0),
        RELLENO_ESTIRAR => (100.0, 100.0),
        _ => (100.0, 500.0),
    }
}

/// Encuadre inicial del retrato: llena el marco, centrado y con algo más de peso arriba (la cara).
pub const RETRATO_ZOOM: f32 = 100.0;
pub const RETRATO_X: f32 = 50.0;
pub const RETRATO_Y: f32 = 35.0;
pub const ZOOM_MIN: f32 = 30.0;
pub const ZOOM_MAX: f32 = 500.0;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ficha {
    pub nombre: String,
    pub afiliacion: String,
    pub rango: String,
    /// Frase icónica; opcional (los archivos de antes no la tienen). Ver [`Ficha::cita`].
    pub frase: String,
    pub raza: String,
    /// Edad en lunas, como la escriba el usuario, y si sale en la ficha. Ver [`Ficha::edad`].
    pub lunas: String,
    pub ver_lunas: bool,
    /// Macho, hembra, tom, she-cat o lo que se escriba; vacío no sale en la ficha.
    pub sexo: String,
    pub stats: Vec<Stat>,
    pub limite: u32,
    /// Cuántas estrellas puede tener cada estadística, de 5 a 10.
    #[serde(default = "estrellas_de_antes")]
    pub estrellas: u8,
    /// Reglas del servidor para el que se hizo, y si están en vigor (candado cerrado).
    pub servidor: Option<Servidor>,
    pub candado: bool,
    /// Si sale la habilidad que el servidor le da a su clan. Ver [`Ficha::habilidad_clan`].
    pub ver_habilidad_clan: bool,
    pub habilidades: String,
    pub debilidades: String,
    pub gustos: String,
    pub disgustos: String,
    /// Descripción libre del carácter; opcional (los archivos de antes no la tienen).
    pub personalidad: String,
    pub altura: String,
    pub peso: String,
    pub apariencia: String,
    pub enfermedades: Vec<Enfermedad>,
    pub historia: String,
    pub tema: String,
    pub papel_oscuro: bool,
    /// Colores elegidos a mano, en el orden de `COLORES`; `None` usa el del clan.
    pub colores: [Option<u32>; COLORES.len()],
    /// Escena de la cabecera (id de tema), «imagen», o vacío para la del clan.
    pub banner: String,
    pub banner_imagen: Option<Imagen>,
    /// Posición horizontal de la imagen (0 a 100) y cuánto se oscurece (0 a 100).
    pub banner_encuadre: f32,
    pub banner_sombra: f32,
    /// Cómo llena la imagen la cabecera: `RELLENO_CUBRIR`, `_AJUSTAR`, `_ESTIRAR` o `_MOSAICO`.
    pub banner_relleno: u8,
    /// Tamaño de la imagen en % (100 = su tamaño de partida en ese relleno).
    pub banner_zoom: f32,
    /// Posición vertical (0 a 100). Los archivos de antes no la tienen: usaban la horizontal.
    pub banner_y: Option<f32>,
    pub fuente_nombre: String,
    pub fuente_titulos: String,
    pub fuente_texto: String,
    pub tam_texto: u32,
    pub fuentes_propias: Vec<FuentePropia>,
    pub retrato: Option<Imagen>,
    /// Encuadre del retrato: tamaño en % (100 = llena el marco) y posición 0 a 100 en cada eje.
    pub retrato_zoom: f32,
    pub retrato_x: f32,
    pub retrato_y: f32,
    /// Retrato reducido para la lista de personajes.
    pub mini: Option<Imagen>,
    pub stickers: Vec<Sticker>,
    pub arbol: Vec<Familiar>,
    /// Fondo del árbol: su color (`None`, el papel de la ficha) y su patrón (ver `dibujo::patron`).
    pub arbol_color: Option<u32>,
    pub arbol_patron: String,
    pub sucesos: Vec<Suceso>,
    /// Marca de agua opcional de las imágenes: el nombre del dueño del personaje.
    pub marca: bool,
    pub dueno: String,
}

impl Default for Ficha {
    fn default() -> Self {
        let t = String::new;
        Self {
            nombre: t(),
            afiliacion: tr!("Clan del Trueno").into(),
            rango: t(),
            frase: t(),
            raza: t(),
            lunas: t(),
            ver_lunas: true,
            sexo: t(),
            stats: STATS.map(|n| Stat { nombre: tr!(n).into(), valor: 1 }).into(),
            limite: 24,
            estrellas: ESTRELLAS_NUEVO,
            servidor: None,
            candado: true,
            ver_habilidad_clan: true,
            habilidades: t(),
            debilidades: t(),
            gustos: t(),
            disgustos: t(),
            personalidad: t(),
            altura: t(),
            peso: t(),
            apariencia: t(),
            enfermedades: vec![],
            historia: t(),
            tema: "trueno".into(),
            papel_oscuro: false,
            colores: [None; COLORES.len()],
            banner: t(),
            banner_imagen: None,
            banner_encuadre: 50.0,
            banner_sombra: 45.0,
            banner_relleno: RELLENO_CUBRIR,
            banner_zoom: 100.0,
            banner_y: None,
            fuente_nombre: "Metamorphous".into(),
            fuente_titulos: "Almendra".into(),
            fuente_texto: "Crimson Text".into(),
            tam_texto: 21,
            fuentes_propias: vec![],
            retrato: None,
            retrato_zoom: RETRATO_ZOOM,
            retrato_x: RETRATO_X,
            retrato_y: RETRATO_Y,
            mini: None,
            stickers: vec![],
            arbol: vec![],
            arbol_color: None,
            arbol_patron: t(),
            sucesos: vec![],
            marca: false,
            dueno: t(),
        }
    }
}

impl Ficha {
    /// Id de la escena de la cabecera, o «imagen» si se usa la propia.
    pub fn escena(&self) -> &str {
        match self.banner.as_str() {
            "" => &self.tema,
            "imagen" if self.banner_imagen.is_none() => &self.tema,
            b => b,
        }
    }

    pub fn puntos(&self) -> u32 {
        self.stats.iter().map(|s| s.valor as u32).sum()
    }

    /// Cambia una estadística respetando su escala, las reglas del servidor y el límite de puntos.
    /// Devuelve `false` si algo de eso obligó a recortar el valor pedido.
    pub fn poner_stat(&mut self, i: usize, pedido: u8) -> bool {
        let Some(actual) = self.stats.get(i).map(|s| s.valor) else { return true };
        let (minimo, maximo, _) = self.rango_stat(i);
        let otros = self.puntos() - actual as u32;
        let tope = self.limite.saturating_sub(otros).min(maximo as u32) as u8;
        // Bajar siempre se permite, incluso si ya se estaba por encima del límite.
        let valor = if pedido <= actual { pedido.max(minimo) } else { pedido.min(maximo).min(tope.max(actual)) };
        self.stats[i].valor = valor;
        valor == pedido
    }

    pub fn a_json(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }

    pub fn desde_json(datos: &[u8]) -> Result<Self, String> {
        let mut f: Ficha = serde_json::from_slice(datos).map_err(|e| tr!("No es una ficha válida: {}", e))?;
        // El archivo pudo editarse a mano: se sanean los rangos.
        if let Some(s) = &mut f.servidor {
            s.sanear();
        }
        f.estrellas = f.estrellas.clamp(ESTRELLAS, MAX_ESTRELLAS);
        f.stats.truncate(crate::MAX_STATS);
        f.limite = f.limite.clamp(1, MAX_PUNTOS);
        f.aplicar_reglas();
        f.tam_texto = f.tam_texto.clamp(14, 34);
        f.colores.iter_mut().chain([&mut f.arbol_color]).flatten().for_each(|c| *c &= 0xff_ffff);
        f.banner_encuadre = f.banner_encuadre.clamp(0.0, 100.0);
        f.banner_sombra = f.banner_sombra.clamp(0.0, 100.0);
        f.banner_relleno = f.banner_relleno.min(RELLENO_MOSAICO);
        let (z0, z1) = zoom_banner(f.banner_relleno);
        f.banner_zoom = if f.banner_zoom.is_finite() { f.banner_zoom.clamp(z0, z1) } else { 100.0 };
        f.banner_y = f.banner_y.filter(|y| y.is_finite()).map(|y| y.clamp(0.0, 100.0));
        f.retrato_zoom = f.retrato_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        f.retrato_x = f.retrato_x.clamp(0.0, 100.0);
        f.retrato_y = f.retrato_y.clamp(0.0, 100.0);
        for s in &mut f.stickers {
            s.ancho = s.ancho.clamp(20.0, 1000.0);
        }
        f.sanear_arbol();
        f.sucesos.truncate(MAX_SUCESOS);
        f.enfermedades.truncate(MAX_ENFERMEDADES);
        Ok(f)
    }

    /// La frase icónica como se muestra: con guion y entre comillas, que no se repiten si ya se
    /// escribieron. `None` si no hay.
    pub fn cita(&self) -> Option<String> {
        let t = self.frase.split_whitespace().collect::<Vec<_>>().join(" ");
        let t = t.trim_start_matches(['-', '–', '—', ' ']);
        let pares = [('"', '"'), ('“', '”'), ('«', '»')];
        let t = pares.iter().find_map(|(a, b)| t.strip_prefix(*a)?.strip_suffix(*b)).unwrap_or(t).trim();
        let mut corta: String = t.chars().take(MAX_FRASE).collect();
        if corta.len() < t.len() {
            corta = format!("{}…", corta.trim_end());
        }
        (!corta.is_empty()).then(|| format!("- \"{corta}\""))
    }

    /// La edad como se muestra en la ficha («24 Lunas»), o `None` si no hay o se pidió ocultarla.
    pub fn edad(&self) -> Option<String> {
        let t: String = self.lunas.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
        if t.is_empty() || !self.ver_lunas {
            return None;
        }
        let min = t.to_lowercase();
        let completa = min.contains("luna") || min.contains("moon") || !t.ends_with(|c: char| c.is_ascii_digit());
        Some(match t.as_str() {
            _ if completa => t,
            "1" => tr!("1 Luna").into(),
            _ => tr!("{} Lunas", t),
        })
    }

    /// Lo que se escribe en la esquina de las imágenes, si se pidió.
    pub fn marca_de_agua(&self) -> Option<String> {
        let t: String = self.dueno.trim().chars().take(40).collect();
        (self.marca && !t.is_empty()).then_some(t)
    }

    /// Posición vertical de la imagen del banner.
    pub fn banner_alto(&self) -> f32 {
        self.banner_y.unwrap_or(self.banner_encuadre)
    }

    /// Id libre para un gato nuevo del árbol.
    pub fn id_familiar(&self) -> u32 {
        self.arbol.iter().map(|g| g.id + 1).max().unwrap_or(1)
    }

    /// Quita al gato de esa fila; quienes lo tenían de padre lo pierden.
    pub fn quitar_familiar(&mut self, fila: usize) -> Option<Quitado> {
        if fila >= self.arbol.len() {
            return None;
        }
        let gato = self.arbol.remove(fila);
        let id = Some(gato.id);
        let hijo = |g: &Familiar| g.padres().iter().position(|p| *p == id).map(|n| (g.id, n, g.adoptivos[n]));
        let hijos = self.arbol.iter().filter_map(hijo).collect();
        self.sanear_arbol();
        Some(Quitado { gato, fila, hijos })
    }

    /// Devuelve un gato quitado a su lugar, con sus uniones. Las que se rehicieron con otro gato
    /// mientras tanto se respetan. Devuelve su fila, o `None` si el árbol está lleno.
    pub fn devolver_familiar(&mut self, q: Quitado) -> Option<usize> {
        if self.arbol.len() >= MAX_FAMILIARES {
            return None;
        }
        let (id, fila) = (q.gato.id, q.fila.min(self.arbol.len()));
        for g in &mut self.arbol {
            if let Some(&(_, lugar, adoptivo)) = q.hijos.iter().find(|h| h.0 == g.id)
                && g.padres()[lugar].is_none()
            {
                g.poner_padre(lugar, Some(id));
                g.adoptivos[lugar] = adoptivo;
            }
        }
        self.arbol.insert(fila, q.gato);
        self.sanear_arbol();
        self.arbol.iter().position(|g| g.id == id)
    }

    /// Si los dos padres de ese gato son del mismo sexo.
    pub fn padres_iguales(&self, g: &Familiar) -> bool {
        let sexo = |p: Option<u32>| self.arbol.iter().find(|o| Some(o.id) == p).map(|o| o.macho);
        sexo(g.padre).is_some() && sexo(g.padre) == sexo(g.madre)
    }

    /// De dos padres del mismo sexo, al menos uno es adoptivo: si ninguno lo es, pasa a serlo
    /// el de ese lugar.
    pub fn exigir_adoptivo(&mut self, fila: usize, lugar: usize) {
        if self.arbol.get(fila).is_some_and(|g| g.adoptivos == [false; 2] && self.padres_iguales(g)) {
            self.arbol[fila].adoptivos[lugar] = true;
        }
    }

    /// Deja el árbol coherente: ids únicos, recuadros dentro del lienzo, y cada padre
    /// otro gato que exista, sin repetirse, y uno adoptivo si son del mismo sexo. Se llama al abrir y después de cada cambio.
    pub fn sanear_arbol(&mut self) {
        self.arbol.truncate(MAX_FAMILIARES);
        let mut vistos = std::collections::HashSet::new();
        self.arbol.retain(|g| vistos.insert(g.id));
        for g in &mut self.arbol {
            (g.x, g.y) = dentro(g.x, g.y);
            let id = g.id;
            let vale = |p: &u32| *p != id && vistos.contains(p);
            g.padre = g.padre.filter(vale);
            g.madre = g.madre.filter(vale).filter(|p| g.padre != Some(*p));
            for (n, p) in g.padres().iter().enumerate() {
                g.adoptivos[n] &= p.is_some();
            }
        }
        for fila in 0..self.arbol.len() {
            self.exigir_adoptivo(fila, 1);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quitar_y_devolver_deja_el_arbol_igual() {
        let gato = |id, macho, padre, madre| Familiar { id, macho, padre, madre, ..Default::default() };
        let mut f = Ficha {
            arbol: vec![gato(1, true, None, None), gato(2, false, None, None), gato(3, true, Some(1), Some(2)), Familiar { adoptivos: [true, false], ..gato(4, false, Some(3), Some(1)) }],
            ..Default::default()
        };
        let foto = |f: &Ficha| f.arbol.iter().map(|g| (g.id, g.padres(), g.adoptivos)).collect::<Vec<_>>();
        let antes = foto(&f);
        let mut pila = Vec::new();
        for id in [1, 3, 4, 2] {
            let fila = f.arbol.iter().position(|g| g.id == id).unwrap();
            pila.push(f.quitar_familiar(fila).unwrap());
        }
        assert!(f.arbol.is_empty() && f.quitar_familiar(0).is_none());
        while let Some(q) = pila.pop() {
            f.devolver_familiar(q).unwrap();
        }
        assert_eq!(foto(&f), antes);
        // Una unión nueva hecha mientras tanto no se pisa.
        let q = f.quitar_familiar(0).unwrap();
        f.arbol.push(gato(9, true, None, None));
        f.arbol.iter_mut().find(|g| g.id == 3).unwrap().padre = Some(9);
        assert_eq!(f.devolver_familiar(q), Some(0));
        assert_eq!(f.arbol.iter().find(|g| g.id == 3).unwrap().padre, Some(9));
    }

    #[test]
    fn limite_de_puntos() {
        let mut f = Ficha { limite: 12, ..Default::default() }; // 10 stats en 1 => quedan 2
        assert_eq!((f.stats.len(), f.estrellas), (10, 6));
        assert!(!f.poner_stat(0, 5));
        assert_eq!(f.stats[0].valor, 3);
        assert_eq!(f.puntos(), 12);
        f.limite = 5; // por encima del límite: no se puede subir, sí bajar
        assert!(!f.poner_stat(0, 4));
        assert_eq!(f.stats[0].valor, 3);
        assert!(f.poner_stat(0, 0));
        assert_eq!((f.stats[0].valor, f.puntos()), (0, 9));
    }

    #[test]
    fn guardar_y_abrir() {
        let img = Imagen::desde_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128]).unwrap();
        let mut f = Ficha { nombre: "Estrella 🐾 \"Ñandú\"".into(), retrato: Some(img.clone()), ..Default::default() };
        (f.banner, f.banner_imagen, f.colores[2]) = ("imagen".into(), Some(img.clone()), Some(0xabcdef));
        f.stickers.push(Sticker { imagen: img, x: 5.0, y: 6.0, ancho: 100.0, giro: 30.0, detras: true });
        let g = Ficha::desde_json(&f.a_json().unwrap()).unwrap();
        assert_eq!(g.nombre, f.nombre);
        assert_eq!(g.stickers[0].imagen.pix.data(), f.stickers[0].imagen.pix.data());
        assert!(g.escena() == "imagen" && g.banner_imagen.is_some() && g.colores == f.colores);
        assert!(g.retrato.is_some() && g.stickers[0].detras);
        assert_eq!((g.retrato_zoom, g.retrato_x, g.retrato_y), (RETRATO_ZOOM, RETRATO_X, RETRATO_Y));
        // Un archivo editado a mano no puede dejar el encuadre fuera de rango.
        let mut v: serde_json::Value = serde_json::from_slice(&f.a_json().unwrap()).unwrap();
        v["retrato_zoom"] = 9000.into();
        v["retrato_x"] = (-5).into();
        let r = Ficha::desde_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!((r.retrato_zoom, r.retrato_x), (ZOOM_MAX, 0.0));
        // El banner: un archivo de antes usa la posición horizontal también en vertical, y los
        // valores raros vuelven a su rango.
        let mut v: serde_json::Value = serde_json::from_slice(&f.a_json().unwrap()).unwrap();
        v["banner_encuadre"] = 30.into();
        v.as_object_mut().unwrap().remove("banner_y");
        let b = Ficha::desde_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!((b.banner_relleno, b.banner_zoom, b.banner_alto()), (RELLENO_CUBRIR, 100.0, 30.0));
        v["banner_relleno"] = 9.into();
        v["banner_zoom"] = 1.into();
        v["banner_y"] = 400.into();
        let b = Ficha::desde_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!((b.banner_relleno, b.banner_zoom, b.banner_alto()), (RELLENO_MOSAICO, 10.0, 100.0));
        assert!(Ficha::desde_json(b"{}").is_ok());
        assert!(Ficha::desde_json(b"hola").is_err());
    }

    #[test]
    fn enfermedades_se_guardan() {
        let e = |n: &str, s: &str| Enfermedad { nombre: n.into(), sintomas: s.into() };
        let f = Ficha { enfermedades: vec![e("Tos verde", "Fiebre y tos.\nDura una luna."), e(" ", "")], ..Default::default() };
        let g = Ficha::desde_json(&f.a_json().unwrap()).unwrap();
        assert_eq!((g.enfermedades[0].nombre.as_str(), g.enfermedades[0].sintomas.as_str()), ("Tos verde", "Fiebre y tos.\nDura una luna."));
        assert!(!g.enfermedades[0].vacia() && g.enfermedades[1].vacia());
        for (n, s, a, b) in [("Tos:", "Fiebre", "Tos:", " Fiebre"), ("Tos", " ", "Tos", ""), ("", "Fiebre", "", "Fiebre")] {
            assert_eq!(e(n, s).partes(), (a.to_string(), b.to_string()));
        }
        let f = Ficha { enfermedades: vec![e("x", "y"); 500], ..Default::default() };
        assert_eq!(Ficha::desde_json(&f.a_json().unwrap()).unwrap().enfermedades.len(), MAX_ENFERMEDADES);
        // Los archivos de antes no traen el dato.
        assert!(Ficha::desde_json(b"{}").unwrap().enfermedades.is_empty());
    }

    #[test]
    fn arbol_y_sucesos() {
        let img = Imagen::desde_rgba(2, 2, vec![9; 16]).unwrap();
        let gato = |id, macho, padre, madre| Familiar { id, macho, padre, madre, ..Default::default() };
        let mut f = Ficha::default();
        f.arbol = vec![
            Familiar { nombre: "Estrella de Fuego".into(), imagen: Some(img), x: 1e9, y: -5.0, ..gato(1, true, None, None) },
            gato(2, false, None, None),
            // Dos padres del mismo sexo valen; uno que no existe, repetido o él mismo, no.
            gato(3, true, Some(2), Some(77)),
            gato(4, false, Some(1), Some(2)),
            gato(4, true, None, None),
            gato(5, true, Some(5), None),
            Familiar { adoptivos: [false, true], ..gato(6, true, Some(2), Some(4)) },
            Familiar { adoptivos: [true, true], ..gato(7, true, None, Some(3)) },
            Familiar { adoptivos: [true, true], ..gato(8, true, Some(1), Some(1)) },
        ];
        f.sucesos = vec![Suceso { cuando: "Luna 3".into(), titulo: "Aprendiz".into(), texto: "Primera cacería".into() }];
        (f.arbol_color, f.arbol_patron) = (Some(0x102030), "hojas".into());
        (f.marca, f.dueno) = (true, " Ñandú 🐾 ".into());
        let g = Ficha::desde_json(&f.a_json().unwrap()).unwrap();
        assert_eq!((g.arbol_color, g.arbol_patron.as_str()), (Some(0x102030), "hojas"));
        assert_eq!(g.marca_de_agua().as_deref(), Some("Ñandú 🐾"));
        assert!(Ficha { marca: false, ..g.clone() }.marca_de_agua().is_none() && Ficha::default().marca_de_agua().is_none());
        assert_eq!(g.arbol.len(), 8, "el id repetido se descarta");
        assert_eq!(g.arbol[0].nombre, "Estrella de Fuego");
        assert!(g.arbol[0].imagen.is_some());
        // Fuera de los límites vuelve al borde; adentro (aunque sea negativo) se queda donde está.
        assert_eq!((g.arbol[0].x, g.arbol[0].y), (ARBOL_LIMITE, -5.0));
        assert_eq!((g.arbol[2].padre, g.arbol[2].madre), (Some(2), None));
        let suyos = |i: usize| (g.arbol[i].padres(), g.arbol[i].adoptivos);
        assert_eq!(suyos(5), ([Some(2), Some(4)], [false, true]));
        assert_eq!(suyos(6), ([None, Some(3)], [false, true]));
        assert_eq!(suyos(7), ([Some(1), None], [true, false]));
        assert_eq!((g.arbol[3].padre, g.arbol[3].madre), (Some(1), Some(2)));
        assert_eq!(g.arbol[4].padre, None);
        assert_eq!(g.id_familiar(), 9);
        assert_eq!(g.sucesos[0].texto, "Primera cacería");
        // Dos padres del mismo sexo: uno queda adoptivo, el que se pida, o los dos si así estaba.
        let mut s = g.clone();
        s.arbol[5].adoptivos = [false; 2];
        s.exigir_adoptivo(5, 0);
        assert_eq!(s.arbol[5].adoptivos, [true, false]);
        s.arbol[5].adoptivos = [true; 2];
        s.sanear_arbol();
        assert_eq!(s.arbol[5].adoptivos, [true; 2]);
        s.arbol[5].adoptivos = [false; 2];
        s.sanear_arbol();
        assert_eq!(s.arbol[5].adoptivos, [false, true]);
        // Al cambiar el sexo de uno de los padres del 4 pasa lo mismo.
        s.arbol[1].macho = true;
        s.sanear_arbol();
        assert_eq!(s.arbol[3].adoptivos, [false, true]);
        // Un gato de antes, sin adoptivos, conserva a sus padres.
        let mut v: serde_json::Value = serde_json::from_slice(&f.a_json().unwrap()).unwrap();
        v["arbol"][3].as_object_mut().unwrap().remove("adoptivos").unwrap();
        let h = Ficha::desde_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!((h.arbol[3].padres(), h.arbol[3].adoptivos), ([Some(1), Some(2)], [false; 2]));
        // Un archivo de antes, sin árbol ni sucesos, se sigue abriendo.
        let mut v: serde_json::Value = serde_json::from_slice(&f.a_json().unwrap()).unwrap();
        for k in ["arbol", "arbol_color", "arbol_patron"] {
            v.as_object_mut().unwrap().remove(k);
        }
        v.as_object_mut().unwrap().remove("sucesos");
        let h = Ficha::desde_json(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert!(h.arbol.is_empty() && h.sucesos.is_empty() && h.arbol_color.is_none() && h.arbol_patron.is_empty());
    }
}
