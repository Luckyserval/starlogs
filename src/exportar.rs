//! Exportación a PNG, PDF y texto con formato de Discord.

use crate::dibujo;
use crate::modelo::Ficha;
use crate::texto::Fuentes;

/// Máximo de caracteres por mensaje en Discord sin Nitro.
pub const LIMITE_DISCORD: usize = 2000;
/// Peso máximo de la imagen de la ficha, para poder mandarla por Discord (19 MB, con margen).
const PESO_DISCORD: usize = 19_000_000;

/// Dibuja y compacta RGBA→RGB en el mismo buffer para no duplicar memoria.
fn rgb(f: &Ficha, fu: &mut Fuentes, esc: f32) -> Result<(Vec<u8>, u32, u32), String> {
    Ok(a_rgb(dibujo::completa(f, fu, esc)?))
}

/// La imagen tiene que ser opaca: así los bytes premultiplicados ya son RGB normales.
fn a_rgb(pm: tiny_skia::Pixmap) -> (Vec<u8>, u32, u32) {
    let (w, h) = (pm.width(), pm.height());
    let mut d = pm.take();
    let n = w as usize * h as usize;
    for i in 0..n {
        d.copy_within(i * 4..i * 4 + 3, i * 3);
    }
    d.truncate(n * 3);
    (d, w, h)
}

/// PNG de una imagen opaca ya dibujada (el árbol genealógico).
pub fn png_de(pm: tiny_skia::Pixmap) -> Result<Vec<u8>, String> {
    use image::{ExtendedColorType::Rgb8, ImageEncoder, codecs::png::*};
    let (d, w, h) = a_rgb(pm);
    let mut sal = Vec::new();
    PngEncoder::new_with_quality(&mut sal, CompressionType::Default, FilterType::Adaptive)
        .write_image(&d, w, h, Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(sal)
}

/// PNG a doble resolución (2000 px de ancho); si pesa demasiado, baja la escala lo justo, sin
/// pasar de 1000 px de ancho para que el texto siempre se lea.
pub fn png(f: &Ficha, fu: &mut Fuentes) -> Result<Vec<u8>, String> {
    use image::{ExtendedColorType::Rgb8, ImageEncoder, codecs::png::*};
    let mut sal = Vec::new();
    for esc in [2.0, 1.8, 1.6, 1.4, 1.2, 1.0] {
        let (d, w, h) = rgb(f, fu, esc)?;
        sal.clear();
        PngEncoder::new_with_quality(&mut sal, CompressionType::Default, FilterType::Adaptive)
            .write_image(&d, w, h, Rgb8)
            .map_err(|e| e.to_string())?;
        if sal.len() <= PESO_DISCORD {
            break;
        }
    }
    Ok(sal)
}

/// PDF de una página con ancho A4; el alto acompaña al de la ficha.
pub fn pdf(f: &Ficha, fu: &mut Fuentes) -> Result<Vec<u8>, String> {
    let (d, w, h) = rgb(f, fu, 2.0)?;
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 93)
        .encode(&d, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    drop(d);
    let (pw, ph) = (595.28, 595.28 * h as f64 / w as f64);
    let contenido = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /F Do Q");
    let titulo: String = std::iter::once(0xFEFFu16).chain(f.nombre.encode_utf16()).map(|u| format!("{u:04X}")).collect();

    let mut sal = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut pos = Vec::new();
    let mut objeto = |sal: &mut Vec<u8>, dic: String, flujo: Option<&[u8]>| {
        pos.push(sal.len());
        sal.extend(format!("{} 0 obj\n{dic}\n", pos.len()).bytes());
        if let Some(b) = flujo {
            sal.extend(b"stream\n");
            sal.extend(b);
            sal.extend(b"\nendstream\n");
        }
        sal.extend(b"endobj\n");
    };
    let pagina = format!(
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Resources<</XObject<</F 4 0 R>>>>/Contents 5 0 R>>"
    );
    let imagen = format!(
        "<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>",
        jpg.len()
    );
    objeto(&mut sal, "<</Type/Catalog/Pages 2 0 R>>".into(), None);
    objeto(&mut sal, "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(), None);
    objeto(&mut sal, pagina, None);
    objeto(&mut sal, imagen, Some(&jpg));
    objeto(&mut sal, format!("<</Length {}>>", contenido.len()), Some(contenido.as_bytes()));
    objeto(&mut sal, format!("<</Title<{titulo}>>>"), None);
    let xref = sal.len();
    let n = pos.len() + 1;
    sal.extend(format!("xref\n0 {n}\n0000000000 65535 f \n").bytes());
    for p in &pos {
        sal.extend(format!("{p:010} 00000 n \n").bytes());
    }
    sal.extend(format!("trailer\n<</Size {n}/Root 1 0 R/Info 6 0 R>>\nstartxref\n{xref}\n%%EOF\n").bytes());
    Ok(sal)
}

// ───────────────────────── Texto para Discord ─────────────────────────

/// Se cuenta en UTF-16, la medida más estricta: un emoji suele valer 2.
pub fn largo(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Prefijo más largo que entra en `max` unidades UTF-16, sin partir caracteres.
fn prefijo(s: &str, max: usize) -> &str {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        n += c.len_utf16();
        if n > max {
            return &s[..i];
        }
    }
    s
}

fn armar(f: &Ficha) -> String {
    let mut t = String::new();
    let nombre = if f.nombre.trim().is_empty() { tr!("Sin nombre") } else { f.nombre.trim() };
    t += &format!("# 🐾 {nombre}\n");
    for (r, v) in [("Afiliación", &f.afiliacion), ("Rango", &f.rango), ("Raza", &f.raza)] {
        if !v.trim().is_empty() {
            t += &format!("**{}:** {}\n", tr!(r), v.trim());
        }
    }
    if let Some(e) = f.edad() {
        t += &format!("**{}:** {e}\n", tr!("Edad"));
    }
    if !f.sexo.trim().is_empty() {
        t += &format!("**{}:** {}\n", tr!("Sexo"), f.sexo.trim());
    }
    if let Some(c) = f.cita() {
        t += &format!("*{c}*\n");
    }
    if !f.stats.is_empty() {
        t += &format!("## {}\n", tr!("Estadísticas ({}/{})", f.puntos(), f.limite));
        for s in &f.stats {
            let (v, total) = (s.valor as usize, f.estrellas.max(s.valor) as usize);
            let nombre = if s.nombre.trim().is_empty() { "—" } else { s.nombre.trim() };
            t += &format!("{}{} **{nombre}**\n", "★".repeat(v), "☆".repeat(total - v));
        }
    }
    let habilidades = f.lista_habilidades();
    for (r, v) in [("Habilidades", &habilidades), ("Debilidades", &f.debilidades), ("Gustos", &f.gustos), ("Disgustos", &f.disgustos)] {
        let mut items = v.lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
        if items.peek().is_some() {
            t += &format!("## {}\n", tr!(r));
            for i in items {
                t += &format!("- {}\n", i.trim_start_matches(['-', '•']).trim_start());
            }
        }
    }
    if !f.personalidad.trim().is_empty() {
        t += &format!("## {}\n{}\n", tr!("Personalidad"), f.personalidad.trim());
    }
    let medidas: Vec<String> = [("Altura", &f.altura), ("Peso", &f.peso)]
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(r, v)| format!("**{}:** {}", tr!(r), v.trim()))
        .collect();
    if !medidas.is_empty() || !f.apariencia.trim().is_empty() {
        t += &format!("## {}\n", tr!("Apariencia"));
        if !medidas.is_empty() {
            t += &format!("{}\n", medidas.join(" · "));
        }
        if !f.apariencia.trim().is_empty() {
            t += &format!("{}\n", f.apariencia.trim());
        }
    }
    let mut males = f.enfermedades.iter().filter(|e| !e.vacia()).peekable();
    if males.peek().is_some() {
        t += &format!("## {}\n", tr!("Enfermedades"));
        for e in males {
            let (nombre, sintomas) = e.partes();
            t += &if nombre.is_empty() { format!("- {sintomas}\n") } else { format!("- **{nombre}**{sintomas}\n") };
        }
    }
    t.trim_end().to_string()
}

/// Ficha en mensajes listos para pegar, cada uno dentro del límite; con `un_mensaje` se
/// recorta el final. La historia va aparte: ver [`historia`].
pub fn discord(f: &Ficha, un_mensaje: bool) -> Vec<String> {
    let t = armar(f);
    if !un_mensaje || largo(&t) <= LIMITE_DISCORD {
        return partir(&t);
    }
    vec![format!("{}…", prefijo(&t, LIMITE_DISCORD - 1).trim_end())]
}

/// Historia dividida en mensajes para pegar uno tras otro en un hilo. Vacía si no hay texto.
pub fn historia(f: &Ficha) -> Vec<String> {
    partir(f.historia.trim())
}

/// Parte por renglones; si uno solo no entra, por espacios; y en último caso por caracteres.
fn partir(texto: &str) -> Vec<String> {
    let mut partes = Vec::new();
    let mut act = String::new();
    for linea in texto.split_inclusive('\n') {
        // Un título no debe quedar colgado al final de un mensaje.
        let reserva = if linea.starts_with("## ") { 120 } else { 0 };
        if !act.is_empty() && largo(&act) + largo(linea.trim_end()) + reserva > LIMITE_DISCORD {
            let libre = LIMITE_DISCORD.saturating_sub(largo(&act));
            // Los párrafos largos aprovechan el espacio que queda; el resto pasa entero.
            if reserva > 0 || libre < 200 || largo(linea) < 400 {
                partes.push(std::mem::take(&mut act));
            }
        }
        let mut resto = linea;
        while largo(&act) + largo(resto.trim_end()) > LIMITE_DISCORD {
            let p = prefijo(resto, LIMITE_DISCORD - largo(&act));
            let corte = p.rfind(char::is_whitespace).filter(|&i| i > 0).unwrap_or(p.len());
            act.push_str(&resto[..corte]);
            partes.push(std::mem::take(&mut act));
            resto = resto[corte..].trim_start_matches(' ');
        }
        act.push_str(resto);
    }
    partes.push(act);
    partes.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::*;

    fn ejemplo() -> Ficha {
        let mut f = Ficha {
            nombre: "Garra de Ámbar".into(),
            rango: "Guerrera".into(),
            frase: "El bosque recuerda a quien lo escucha.".into(),
            raza: "Bosque de Noruega".into(),
            lunas: "24".into(),
            sexo: "Hembra".into(),
            habilidades: "Salto del trueno: cae sobre su presa desde las ramas altas sin hacer ruido.\nRastreo: sigue un olor aun después de la lluvia.\nNado torpe 🐟".into(),
            debilidades: "Agua profunda: entra en pánico.\nOído izquierdo dañado".into(),
            gustos: "Las siestas al sol ☀️\nCompartir lenguas\nEl olor a tierra mojada 🍃".into(),
            disgustos: "Los perros\nMojarse las patas 🌊\nQue la traten de cachorra".into(),
            personalidad: "Tranquila y observadora, pero feroz cuando alguien amenaza a su clan. Le cuesta pedir ayuda.".into(),
            altura: "32 cm".into(),
            peso: "5,4 kg".into(),
            apariencia: "Gata atigrada de pelaje dorado y espeso, ojos verdes y una cicatriz en la oreja izquierda.".into(),
            historia: "Nació durante la peor estación sin hojas que recuerdan los veteranos. Su madre la escondió bajo las raíces de un roble.\nDe aprendiz desobedeció a su mentor para salvar a un cachorro del río, y desde entonces carga con la culpa y el orgullo por partes iguales. 🐾".into(),
            limite: 26,
            ..Default::default()
        };
        for (i, v) in [3, 5, 4, 4, 3, 2, 3, 2].into_iter().enumerate() {
            f.poner_stat(i, v);
        }
        f
    }

    #[test]
    fn lunas_opcionales() {
        let edad = |t: &str| Ficha { lunas: t.into(), ..Default::default() }.edad();
        for (t, e) in [("24", "24 Lunas"), (" 1 ", "1 Luna"), ("casi 12", "casi 12 Lunas"), ("30 Lunas", "30 Lunas"), ("veterano", "veterano")] {
            assert_eq!(edad(t).as_deref(), Some(e), "{t}");
        }
        assert!(edad("  ").is_none());
        let mut f = ejemplo();
        assert!(discord(&f, false)[0].contains("**Edad:** 24 Lunas\n**Sexo:** Hembra\n"));
        assert!(!discord(&Ficha { sexo: " ".into(), ..Default::default() }, false)[0].contains("Sexo"));
        f.ver_lunas = false;
        assert!(f.edad().is_none() && !discord(&f, false)[0].contains("Edad"));
        // Los archivos de antes no traen el dato.
        let vieja: Ficha = serde_json::from_str("{}").unwrap();
        assert!(vieja.ver_lunas && vieja.edad().is_none());
    }

    #[test]
    fn frase_con_guion_y_comillas() {
        let cita = |t: &str| Ficha { frase: t.into(), ..Default::default() }.cita();
        for t in ["Soy el bosque.", "- Soy el bosque.", "\"Soy el bosque.\"", "— «Soy el bosque.»", " -\"Soy  el\nbosque.\" "] {
            assert_eq!(cita(t).as_deref(), Some("- \"Soy el bosque.\""), "{t}");
        }
        assert!(["", "  ", "-", "\"\""].into_iter().all(|t| cita(t).is_none()));
        assert_eq!(cita(&"ñ".repeat(400)).unwrap().chars().count(), 155);
        assert!(discord(&ejemplo(), false)[0].contains("*- \"El bosque recuerda a quien lo escucha.\"*"));
    }

    #[test]
    fn enfermedades_en_discord() {
        let mut f = ejemplo();
        assert!(!discord(&f, false).concat().contains("Enfermedades"));
        f.enfermedades = [("Tos verde", "Fiebre y tos."), ("Ceguera", ""), (" ", "")].map(|(n, s)| Enfermedad { nombre: n.into(), sintomas: s.into() }).into();
        assert!(discord(&f, false).concat().ends_with("## Enfermedades\n- **Tos verde:** Fiebre y tos.\n- **Ceguera**"));
    }

    #[test]
    fn discord_respeta_el_limite() {
        let mut f = ejemplo();
        assert_eq!(discord(&f, false).len(), 1);
        for relleno in ["palabra 🐱 ", "🐾", "línea corta\n", "x"] {
            f.historia = relleno.repeat(3000);
            let h = historia(&f);
            assert!(h.len() > 1 && h.iter().all(|m| !m.is_empty() && largo(m) <= LIMITE_DISCORD), "{relleno}");
            let sin_espacios = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(sin_espacios(&h.concat()), sin_espacios(&f.historia), "se perdió historia");
            assert!(!discord(&f, false).concat().contains("Historia"));

            f.apariencia = relleno.repeat(3000);
            let p = discord(&f, false);
            assert!(p.len() > 1);
            assert!(p.iter().all(|m| !m.is_empty() && largo(m) <= LIMITE_DISCORD), "{relleno}");
            let junto: String = p.concat().split_whitespace().collect();
            let orig: String = armar(&f).split_whitespace().collect();
            assert_eq!(junto, orig, "se perdió texto");
            let u = discord(&f, true);
            assert!(u.len() == 1 && largo(&u[0]) <= LIMITE_DISCORD && u[0].ends_with('…'));
        }
        f.habilidades = "Garra: golpe\n".repeat(400);
        assert!(largo(&discord(&f, true)[0]) <= LIMITE_DISCORD);
    }

    /// Con la variable MUESTRAS=carpeta además guarda imágenes de todos los temas para revisarlas.
    #[test]
    fn exporta() {
        let mut fu = Fuentes::new();
        let mut f = ejemplo();
        let p = png(&f, &mut fu).unwrap();
        assert!(p.len() < PESO_DISCORD);
        let img = image::load_from_memory(&p).unwrap();
        assert!(img.width() == 2000 && img.height() >= 2360);
        let alto = img.height();
        f.historia = "La historia no va en la imagen. ".repeat(500);
        let otra = image::load_from_memory(&png(&f, &mut fu).unwrap()).unwrap();
        assert!(otra.height() == alto && otra == img);
        let vacia = image::load_from_memory(&png(&Ficha::default(), &mut fu).unwrap()).unwrap();
        assert_eq!((vacia.width(), vacia.height()), (2000, 2360));
        let d = pdf(&f, &mut fu).unwrap();
        assert!(d.starts_with(b"%PDF-1.4") && d.ends_with(b"%%EOF\n"));
        if let Some(dir) = std::env::var_os("MUESTRAS") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::write(dir.join("claro.png"), &p).unwrap();
            std::fs::write(dir.join("claro.pdf"), &d).unwrap();
            f.historia = "Nació durante la peor estación sin hojas.".into();
            std::fs::write(dir.join("ejemplo.ficha"), f.a_json().unwrap()).unwrap();
            dibujo::rueda(180).unwrap().save_png(dir.join("rueda.png")).unwrap();
            for t in crate::tema::TEMAS {
                f.tema = t.id.into();
                f.afiliacion = t.nombre.into();
                f.papel_oscuro = !f.papel_oscuro;
                f.colores = Default::default();
                f.banner = String::new();
                let e = fu.emoji("🐿️", 300).unwrap();
                let img = Imagen::desde_rgba(300, 300, e.take_demultiplied()).unwrap();
                f.stickers = vec![Sticker { imagen: img, x: 900.0, y: 1100.0, ancho: 130.0, giro: 15.0, detras: false }];
                dibujo::completa(&f, &mut fu, 0.7).unwrap().save_png(dir.join(format!("{}.png", t.id))).unwrap();
            }
            // Colores elegidos a mano, aparte de los de cada clan.
            f.colores = [0xf2c4d8, 0xffe3ef, 0x3a7bd5, 0xffffff, 0xdff3e3, 0x223366].map(Some);
            dibujo::completa(&f, &mut fu, 0.7).unwrap().save_png(dir.join("colores-propios.png")).unwrap();
            f.colores = Default::default();
            // Banner con imagen propia, aparte de los de cada clan.
            (f.banner, f.banner_imagen) = ("imagen".into(), Some(Imagen::desde_bytes(include_bytes!("../assets/icono.png")).unwrap()));
            dibujo::completa(&f, &mut fu, 0.7).unwrap().save_png(dir.join("imagen-propia.png")).unwrap();
        }
    }
}
