use std::{fmt::Write, path::Path};

/// Archivo con los textos en inglés, para la interfaz y para Rust.
const INGLES: &str = "traducciones/en/LC_MESSAGES/warrior-cats-sheet-maker.po";

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_bundled_translations("traducciones")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("error en ui/app.slint");

    tabla_ingles();

    // Icono del .exe: recurso ya generado, así no hace falta windres para compilar.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && Path::new("assets/icono.res").exists() {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}/assets/icono.res");
    }
    println!("cargo:rerun-if-changed=assets/icono.res");
}

/// Convierte los pares `msgid`/`msgstr` del .po en una tabla de Rust. Las secuencias de escape
/// del .po (\n, \", \\) son las mismas de Rust, así que el texto se copia tal cual.
fn tabla_ingles() {
    println!("cargo:rerun-if-changed={INGLES}");
    let po = std::fs::read_to_string(INGLES).expect("falta el archivo de traducción al inglés");
    let mut pares: Vec<(String, String)> = Vec::new();
    let (mut id, mut tr, mut en) = (String::new(), String::new(), None::<bool>);
    let mut cerrar = |id: &mut String, tr: &mut String| {
        if !id.is_empty() {
            pares.push((std::mem::take(id), std::mem::take(tr)));
        }
        id.clear();
        tr.clear();
    };
    for l in po.lines().map(str::trim) {
        let cadena = |l: &str| l.strip_prefix('"').and_then(|l| l.strip_suffix('"')).map(str::to_string);
        if let Some(r) = l.strip_prefix("msgid ") {
            cerrar(&mut id, &mut tr);
            id = cadena(r).expect("msgid mal escrito");
            en = Some(false);
        } else if let Some(r) = l.strip_prefix("msgstr ") {
            tr = cadena(r).expect("msgstr mal escrito");
            en = Some(true);
        } else if let Some(c) = cadena(l) {
            match en {
                Some(false) => id.push_str(&c),
                Some(true) => tr.push_str(&c),
                None => {}
            }
        }
    }
    cerrar(&mut id, &mut tr);
    let mut rs = String::from("/// Pares (castellano, inglés), generados desde el .po.\nstatic INGLES_TABLA: &[(&str, &str)] = &[\n");
    for (es, en) in &pares {
        writeln!(rs, "    (\"{es}\", \"{en}\"),").unwrap();
    }
    rs.push_str("];\n");
    let destino = Path::new(&std::env::var("OUT_DIR").unwrap()).join("ingles.rs");
    std::fs::write(destino, rs).unwrap();
}
