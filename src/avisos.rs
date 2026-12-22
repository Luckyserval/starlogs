//! Errores y sugerencias que se mandan desde Configuración. Van a un intermediario propio (carpeta
//! `avisos/`), que los pasa a Discord: la dirección del canal no está en la app.

use crate::{enlaces::formulario, plataforma};

const INTERMEDIARIO: &str = match option_env!("STARLOGS_AVISOS") {
    Some(u) => u,
    None => "https://starlogs-avisos.starlogs-app.workers.dev/",
};
pub const CAPTURAS: usize = 3;
/// Letras que caben en la explicación.
pub const LETRAS: usize = 3500;

pub struct Aviso {
    pub sugerencia: bool,
    pub texto: String,
    pub contacto: String,
    /// Imágenes JPEG.
    pub capturas: Vec<Vec<u8>>,
}

/// Lo manda y espera la respuesta: va fuera del hilo de la interfaz.
pub fn mandar(a: &Aviso) -> Result<(), String> {
    let sistema = if cfg!(target_os = "android") { "Android" } else { "Windows" };
    let campos = [
        ("tipo", if a.sugerencia { "sugerencia" } else { "error" }),
        ("texto", &a.texto),
        ("contacto", &a.contacto),
        ("version", crate::actualizar::ACTUAL),
        ("sistema", sistema),
    ];
    let archivos: Vec<_> = a.capturas.iter().map(|c| ("captura", "captura.jpg", &c[..])).collect();
    let (tipo, cuerpo) = formulario(&campos, &archivos);
    match plataforma::enviar(INTERMEDIARIO, &tipo, &cuerpo).as_deref() {
        Some(b"ok") => Ok(()),
        Some(b"limite") => Err(tr!("Se enviaron muchos mensajes seguidos. Espera un minuto y prueba de nuevo.").into()),
        Some(_) => Err(tr!("No se pudo entregar el mensaje. Prueba más tarde.").into()),
        None => Err(tr!("No se pudo enviar. Revisa la conexión a internet.").into()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Contra el intermediario de verdad: compilar con `STARLOGS_AVISOS` y `cargo test -- --ignored intermediario`.
    #[test]
    #[ignore = "usa el intermediario"]
    fn intermediario_recibe_capturas() {
        let img = |n: u32| {
            let rgba = (0..n * n).flat_map(|i| [(i % 251) as u8, (i / n % 256) as u8, 90, 255]).collect();
            crate::modelo::Imagen::desde_rgba(n, n, rgba).unwrap().jpeg().unwrap()
        };
        let capturas = vec![img(200), img(900), img(1920)];
        mandar(&Aviso { sugerencia: true, texto: "Prueba con capturas ñ 🐾".into(), contacto: String::new(), capturas }).unwrap();
    }
}
