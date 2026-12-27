//! Compartir un personaje con un enlace: el archivo .warriors se sube a un servicio propio (carpeta
//! `enlaces/`), que lo borra solo a los 3 días, y el enlace lleva a una página que abre la app con
//! ese personaje.

use crate::plataforma;

/// Página que abre la app (web/index.html). El código va después de «#»: no llega al servidor.
const PAGINA: &str = "https://luckyserval.github.io/starlogs/#";
/// La página con el nombre anterior del repositorio: sus enlaces también se aceptan.
const PAGINA_VIEJA: &str = "https://luckyserval.github.io/warrior-cats-sheet-maker/#";
/// Enlace propio de la app, el que abre el botón de la página.
pub const PROPIO: &str = "wcsheet://p/";
const SERVICIO: &str = "https://starlogs-enlaces.starlogs-app.workers.dev/";
/// Largo de los códigos del servicio.
const LARGO: usize = 10;
/// Donde los subían las versiones anteriores a la 0.9.7: sus enlaces, con códigos más largos, también se abren.
const ANTES: &str = "https://litter.catbox.moe/";
/// Lo más que acepta el servicio.
const MAXIMO: usize = 24 * 1024 * 1024;
/// Lo más que podía pesar uno de los de antes.
const MAXIMO_ANTES: usize = 64 * 1024 * 1024;

/// El código del personaje que hay en un texto con cualquiera de sus enlaces. Sólo letras y
/// números: un enlace ajeno no puede llevar a otro sitio.
pub fn codigo(texto: &str) -> Option<String> {
    let resto = [PAGINA, PAGINA_VIEJA, PROPIO, ANTES].iter().find_map(|p| Some(&texto[texto.find(p)? + p.len()..]))?;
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
    let r = plataforma::enviar(SERVICIO, "application/octet-stream", datos).ok_or(tr!("No se pudo subir. Revisa la conexión a internet."))?;
    match std::str::from_utf8(&r).unwrap_or_default() {
        "limite" => Err(tr!("Se crearon muchos enlaces seguidos. Espera un minuto y prueba de nuevo.").into()),
        c if c.len() == LARGO && c.bytes().all(|b| b.is_ascii_alphanumeric()) => Ok(format!("{PAGINA}{c}")),
        _ => Err(tr!("No se pudo crear el enlace. Prueba más tarde o usa «Exportar».").into()),
    }
}

/// Baja el personaje de un código. También va fuera del hilo de la interfaz.
pub fn bajar(codigo: &str) -> Result<Vec<u8>, String> {
    let (url, maximo) =
        if codigo.len() == LARGO { (format!("{SERVICIO}{codigo}"), MAXIMO) } else { (format!("{ANTES}{codigo}.warriors"), MAXIMO_ANTES) };
    plataforma::leer_url(&url, maximo)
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
        assert_eq!(codigo(&format!("{PAGINA}n8s00fkf9a")).unwrap().len(), LARGO);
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

    /// Ida y vuelta de verdad contra el servicio: `cargo test -- --ignored ida_y_vuelta`.
    #[test]
    #[ignore = "usa internet"]
    fn enlace_ida_y_vuelta() {
        let img = crate::modelo::Imagen::desde_rgba(300, 200, (0..240_000u32).map(|i| (i * 7919 >> 3) as u8 | 1).collect()).unwrap();
        let f = crate::modelo::Ficha { nombre: "Prueba Ñandú 🐾".into(), mini: img.miniatura(88), retrato: Some(img), ..Default::default() };
        let j = f.a_json().unwrap();
        let enlace = subir(&j).unwrap();
        println!("{enlace}  ({} bytes)", j.len());
        let g = bajar(&codigo(&enlace).unwrap()).unwrap();
        assert_eq!(g, j);
        assert!(crate::modelo::Ficha::desde_json(&g).is_ok());
        assert!(bajar("noexiste00").is_err());
    }
}
