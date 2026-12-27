//! Compartir un personaje con un enlace: el archivo .warriors se sube a Litterbox, que lo borra
//! solo a los 3 días, y el enlace lleva a una página que abre la app con ese personaje.

use crate::plataforma;

/// Página que abre la app (web/index.html). El código va después de «#»: no llega al servidor.
const PAGINA: &str = "https://luckyserval.github.io/starlogs/#";
/// La página con el nombre anterior del repositorio: sus enlaces también se aceptan.
const PAGINA_VIEJA: &str = "https://luckyserval.github.io/warrior-cats-sheet-maker/#";
/// Enlace propio de la app, el que abre el botón de la página.
pub const PROPIO: &str = "wcsheet://p/";
const ARCHIVOS: &str = "https://litter.catbox.moe/";
const SUBIR: &str = "https://litterbox.catbox.moe/resources/internals/api.php";
/// Lo mismo que se acepta al importar un archivo en el celular.
const MAXIMO: usize = 64 * 1024 * 1024;

/// El código del personaje que hay en un texto con cualquiera de los tres enlaces. Sólo letras y
/// números: un enlace ajeno no puede llevar a otro sitio.
pub fn codigo(texto: &str) -> Option<String> {
    let resto = [PAGINA, PAGINA_VIEJA, PROPIO, ARCHIVOS].iter().find_map(|p| Some(&texto[texto.find(p)? + p.len()..]))?;
    let c: String = resto.chars().take_while(char::is_ascii_alphanumeric).collect();
    (6..=32).contains(&c.len()).then_some(c)
}

/// El enlace para un código con las reglas de un servidor (ver `Servidor::codigo`).
pub fn de_reglas(codigo: &str) -> String {
    format!("{PAGINA}{codigo}")
}

/// Sube el personaje y devuelve el enlace para compartir. Tarda: va fuera del hilo de la interfaz.
pub fn subir(datos: &[u8]) -> Result<String, String> {
    if datos.len() > MAXIMO {
        return Err(tr!("El personaje pesa demasiado para compartirlo con un enlace.").into());
    }
    let (tipo, cuerpo) = formulario(
        &[("reqtype", "fileupload"), ("time", "72h"), ("fileNameLength", "16")],
        &[("fileToUpload", "personaje.warriors", datos)],
    );
    let r = plataforma::enviar(SUBIR, &tipo, &cuerpo).ok_or(tr!("No se pudo subir. Revisa la conexión a internet."))?;
    let r = String::from_utf8_lossy(&r);
    match codigo(&r).filter(|_| r.trim().starts_with(ARCHIVOS)) {
        Some(c) => Ok(format!("{PAGINA}{c}")),
        None => Err(tr!("Litterbox no aceptó el archivo. Prueba más tarde.").into()),
    }
}

/// Baja el personaje de un código. También va fuera del hilo de la interfaz.
pub fn bajar(codigo: &str) -> Result<Vec<u8>, String> {
    plataforma::leer_url(&format!("{ARCHIVOS}{codigo}.warriors"), MAXIMO)
        .ok_or_else(|| tr!("No se pudo descargar: el enlace venció o no hay conexión a internet.").to_string())
}

/// Formulario multipart con campos de texto (nombre, valor) y archivos (campo, nombre, datos).
pub fn formulario(campos: &[(&str, &str)], archivos: &[(&str, &str, &[u8])]) -> (String, Vec<u8>) {
    let mut corte = format!("wcsheet{}", crate::almacen::nuevo_id());
    let esta = |corte: &str| {
        let en = |d: &[u8]| d.windows(corte.len()).any(|v| v == corte.as_bytes());
        campos.iter().any(|c| en(c.1.as_bytes())) || archivos.iter().any(|a| en(a.2))
    };
    while esta(&corte) {
        corte.push('x');
    }
    let mut c = Vec::with_capacity(archivos.iter().map(|a| a.2.len() + 200).sum::<usize>() + 600);
    for (n, v) in campos {
        c.extend_from_slice(format!("--{corte}\r\nContent-Disposition: form-data; name=\"{n}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    for (campo, nombre, datos) in archivos {
        c.extend_from_slice(
            format!(
                "--{corte}\r\nContent-Disposition: form-data; name=\"{campo}\"; filename=\"{nombre}\"\r\n\
                 Content-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        c.extend_from_slice(datos);
        c.extend_from_slice(b"\r\n");
    }
    c.extend_from_slice(format!("--{corte}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={corte}"), c)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_los_enlaces() {
        let c = Some("0z1f5xqlf0xjavcg".to_string());
        assert_eq!(codigo("https://litter.catbox.moe/0z1f5xqlf0xjavcg.warriors"), c);
        assert_eq!(codigo("wcsheet://p/0z1f5xqlf0xjavcg/"), c);
        assert_eq!(codigo(&format!("mira: {PAGINA}0z1f5xqlf0xjavcg \n")), c);
        assert_eq!(codigo("https://luckyserval.github.io/warrior-cats-sheet-maker/#0z1f5xqlf0xjavcg"), c);
        for malo in ["", "hola", "wcsheet://p/", "wcsheet://p/../../x", "https://otro.com/0z1f5xqlf0xjavcg", "wcsheet://p/abc"] {
            assert_eq!(codigo(malo), None, "{malo}");
        }
        assert_eq!(codigo(&format!("{PROPIO}{}", "a".repeat(200))), None);
    }

    #[test]
    fn el_formulario_lleva_el_archivo_entero() {
        let datos = b"{\"nombre\":\"\xc3\x91and\xc3\xba\"}\r\n--";
        let (tipo, c) = formulario(&[("a", "ñ")], &[("f", "x", datos)]);
        let corte = tipo.split_once("boundary=").unwrap().1;
        assert!(c.windows(datos.len()).any(|v| v == datos));
        assert!(c.ends_with(format!("--{corte}--\r\n").as_bytes()));
    }

    #[test]
    fn el_corte_no_aparece_en_los_datos() {
        let (tipo, c) = formulario(&[("a", "1"), ("b", "2")], &[("f", "x", b"uno"), ("f", "y", b"dos")]);
        let corte = format!("--{}", tipo.split_once("boundary=").unwrap().1);
        assert_eq!(c.windows(corte.len()).filter(|v| *v == corte.as_bytes()).count(), 5);
    }

    /// Ida y vuelta de verdad contra Litterbox: `cargo test -- --ignored litterbox`.
    #[test]
    #[ignore = "usa internet"]
    fn litterbox_ida_y_vuelta() {
        let img = crate::modelo::Imagen::desde_rgba(300, 200, (0..240_000u32).map(|i| (i * 7919 >> 3) as u8 | 1).collect()).unwrap();
        let f = crate::modelo::Ficha { nombre: "Prueba Ñandú 🐾".into(), mini: img.miniatura(88), retrato: Some(img), ..Default::default() };
        let j = f.a_json().unwrap();
        let enlace = subir(&j).unwrap();
        println!("{enlace}  ({} bytes)", j.len());
        let g = bajar(&codigo(&enlace).unwrap()).unwrap();
        assert_eq!(g, j);
        assert!(crate::modelo::Ficha::desde_json(&g).is_ok());
        assert!(bajar("noexiste00000000").is_err());
    }
}
