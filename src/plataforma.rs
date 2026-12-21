//! Lo que cambia entre Windows y Android: elegir y guardar archivos, portapapeles, carpeta de
//! datos, fuentes del sistema y la descarga de actualizaciones.
//!
//! Elegir archivos es asíncrono en Android (el selector responde más tarde), así que en las dos
//! plataformas el resultado llega a una función `listo`; en Windows se llama enseguida.

#[cfg(target_os = "android")]
mod android;
#[cfg(not(target_os = "android"))]
mod escritorio;

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(not(target_os = "android"))]
pub use escritorio::*;

/// Qué se le pide al usuario que elija.
#[derive(Clone, Copy, PartialEq)]
pub enum Pedido {
    /// Una imagen (retrato o banner).
    Imagen,
    /// Una o varias imágenes para usar como stickers.
    Imagenes,
    Fuente,
    Ficha,
}

impl Pedido {
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn extensiones(self) -> &'static [&'static str] {
        match self {
            Pedido::Imagen | Pedido::Imagenes => &["png", "jpg", "jpeg", "webp", "gif", "bmp"],
            Pedido::Fuente => &["ttf", "otf"],
            Pedido::Ficha => &["warriors", "ficha"],
        }
    }
}

/// Un archivo elegido por el usuario.
pub struct Archivo {
    pub nombre: String,
    pub datos: Vec<u8>,
}
