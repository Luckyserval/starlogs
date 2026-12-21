//! Datos de una ficha y su formato de archivo (`.ficha`, JSON con las imágenes incrustadas).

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
    pub raza: String,
    pub stats: Vec<Stat>,
    pub limite: u32,
    pub habilidades: String,
    pub debilidades: String,
    pub gustos: String,
    pub disgustos: String,
    pub altura: String,
    pub peso: String,
    pub apariencia: String,
    pub historia: String,
    pub tema: String,
    pub papel_oscuro: bool,
    /// Colores elegidos a mano, en el orden de `COLORES`; `None` usa el del clan.
    pub colores: [Option<u32>; COLORES.len()],
    /// Escena de la cabecera (id de tema), «imagen», o vacío para la del clan.
    pub banner: String,
    pub banner_imagen: Option<Imagen>,
    /// Qué parte de la imagen se ve (0 a 100) y cuánto se oscurece (0 a 100).
    pub banner_encuadre: f32,
    pub banner_sombra: f32,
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
}

impl Default for Ficha {
    fn default() -> Self {
        let t = String::new;
        Self {
            nombre: t(),
            afiliacion: tr!("Clan del Trueno").into(),
            rango: t(),
            raza: t(),
            stats: ["Fuerza", "Velocidad", "Agilidad", "Sigilo", "Caza", "Combate", "Resistencia", "Inteligencia"]
                .map(|n| Stat { nombre: tr!(n).into(), valor: 1 })
                .into(),
            limite: 24,
            habilidades: t(),
            debilidades: t(),
            gustos: t(),
            disgustos: t(),
            altura: t(),
            peso: t(),
            apariencia: t(),
            historia: t(),
            tema: "trueno".into(),
            papel_oscuro: false,
            colores: [None; COLORES.len()],
            banner: t(),
            banner_imagen: None,
            banner_encuadre: 50.0,
            banner_sombra: 45.0,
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

    /// Cambia una estadística respetando la escala 1–5 y el límite de puntos.
    /// Devuelve `false` si el límite obligó a recortar el valor pedido.
    pub fn poner_stat(&mut self, i: usize, pedido: u8) -> bool {
        let Some(actual) = self.stats.get(i).map(|s| s.valor) else { return true };
        let pedido = pedido.clamp(1, 5);
        let otros = self.puntos() - actual as u32;
        let tope = self.limite.saturating_sub(otros).clamp(1, 5) as u8;
        // Bajar siempre se permite, incluso si ya se estaba por encima del límite.
        let valor = if pedido <= actual { pedido } else { pedido.min(tope.max(actual)) };
        self.stats[i].valor = valor;
        valor == pedido
    }

    pub fn a_json(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }

    pub fn desde_json(datos: &[u8]) -> Result<Self, String> {
        let mut f: Ficha = serde_json::from_slice(datos).map_err(|e| tr!("No es una ficha válida: {}", e))?;
        // El archivo pudo editarse a mano: se sanean los rangos.
        for s in &mut f.stats {
            s.valor = s.valor.clamp(1, 5);
        }
        f.stats.truncate(crate::MAX_STATS);
        f.limite = f.limite.clamp(1, 5 * crate::MAX_STATS as u32);
        f.tam_texto = f.tam_texto.clamp(14, 34);
        f.colores.iter_mut().flatten().for_each(|c| *c &= 0xff_ffff);
        f.banner_encuadre = f.banner_encuadre.clamp(0.0, 100.0);
        f.banner_sombra = f.banner_sombra.clamp(0.0, 100.0);
        f.retrato_zoom = f.retrato_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        f.retrato_x = f.retrato_x.clamp(0.0, 100.0);
        f.retrato_y = f.retrato_y.clamp(0.0, 100.0);
        for s in &mut f.stickers {
            s.ancho = s.ancho.clamp(20.0, 1000.0);
        }
        Ok(f)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn limite_de_puntos() {
        let mut f = Ficha { limite: 10, ..Default::default() }; // 8 stats en 1 => quedan 2
        assert!(!f.poner_stat(0, 5));
        assert_eq!(f.stats[0].valor, 3);
        assert_eq!(f.puntos(), 10);
        f.limite = 5; // por encima del límite: no se puede subir, sí bajar
        assert!(!f.poner_stat(0, 4));
        assert_eq!(f.stats[0].valor, 3);
        assert!(f.poner_stat(0, 1));
        assert_eq!(f.stats[0].valor, 1);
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
        assert!(Ficha::desde_json(b"{}").is_ok());
        assert!(Ficha::desde_json(b"hola").is_err());
    }
}
