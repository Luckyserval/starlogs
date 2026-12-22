//! Actualización desde la propia app: consulta la última versión publicada en GitHub y baja
//! el archivo de esta plataforma (exe o APK), comprobando que llegó entero y sin cambios.
//! Sólo se conecta a GitHub y no envía datos del usuario.

use crate::plataforma;
use std::path::PathBuf;
use std::sync::Mutex;

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
/// Nombres del repositorio, el nuevo primero: así la app sigue encontrando las versiones antes y
/// después de que el repositorio pase a llamarse como la app.
const REPOSITORIOS: &[&str] = &["starlogs", "warrior-cats-sheet-maker"];

fn api(repo: &str) -> String {
    format!("https://api.github.com/repos/Luckyserval/{repo}/releases/latest")
}

/// Sólo se aceptan descargas de las versiones publicadas en estos repositorios.
fn origen_valido(url: &str) -> bool {
    REPOSITORIOS.iter().any(|r| url.starts_with(&format!("https://github.com/Luckyserval/{r}/releases/download/")))
}

#[derive(Clone)]
pub struct Version {
    pub numero: String,
    url: String,
    tam: u64,
    sha256: Option<String>,
}

/// La última versión encontrada, para instalarla si corresponde.
static ULTIMA: Mutex<Option<Version>> = Mutex::new(None);

/// Consulta la última versión publicada. `None` si no hay conexión, si la respuesta no sirve
/// o si esa versión no trae el archivo de esta plataforma.
pub fn ultima() -> Option<Version> {
    let version = REPOSITORIOS.iter().find_map(|r| {
        let v: serde_json::Value = serde_json::from_slice(&plataforma::leer_url(&api(r), 4 * 1024 * 1024)?).ok()?;
        plataforma::PAQUETES.iter().find_map(|p| leer_version(&v, p))
    })?;
    *ULTIMA.lock().ok()? = Some(version.clone());
    Some(version)
}

fn leer_version(v: &serde_json::Value, paquete: &str) -> Option<Version> {
    let numero = v["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_string();
    numeros(&numero)?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == paquete)?;
    let url = a["browser_download_url"].as_str()?.to_string();
    if !origen_valido(&url) {
        return None;
    }
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_lowercase);
    Some(Version { numero, url, tam: a["size"].as_u64()?, sha256 })
}

fn numeros(v: &str) -> Option<Vec<u32>> {
    let n: Option<Vec<u32>> = v.split('.').map(|p| p.parse().ok()).collect();
    n.filter(|n| !n.is_empty())
}

/// `otra` es posterior a `actual` (compara número por número: 0.10.0 > 0.9.0).
pub fn es_mas_nueva(otra: &str, actual: &str) -> bool {
    match (numeros(otra), numeros(actual)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Baja la versión encontrada y comprueba que llegó entera y sin cambios.
pub fn descargar() -> Result<PathBuf, String> {
    let v = ULTIMA.lock().ok().and_then(|u| u.clone()).ok_or_else(|| tr!("No hay ninguna versión nueva para instalar").to_string())?;
    let nuevo = plataforma::destino_descarga()?;
    let _ = std::fs::remove_file(&nuevo);
    let ok = plataforma::bajar(&v.url, &nuevo);
    let verificar = || -> Result<(), String> {
        if !ok {
            return Err(tr!("No se pudo descargar. Revisa la conexión a internet.").into());
        }
        let datos = std::fs::read(&nuevo).map_err(|_| {
            tr!("No se pudo guardar la descarga: la carpeta del programa no permite escribir.").to_string()
        })?;
        let entero = datos.len() as u64 == v.tam && plataforma::paquete_valido(&datos);
        let igual = match &v.sha256 {
            Some(h) => plataforma::sha256(&nuevo).as_ref() == Some(h),
            None => true,
        };
        if entero && igual { Ok(()) } else { Err(tr!("La descarga llegó dañada. Prueba de nuevo.").into()) }
    };
    verificar().inspect_err(|_| {
        let _ = std::fs::remove_file(&nuevo);
    })?;
    Ok(nuevo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("0.3.0", "0.2.0"));
        assert!(es_mas_nueva("0.10.0", "0.9.5"));
        assert!(es_mas_nueva("1.0", "0.9.9"));
        assert!(!es_mas_nueva("0.2.0", "0.2.0"));
        assert!(!es_mas_nueva("0.1.9", "0.2.0"));
        assert!(!es_mas_nueva("basura", "0.2.0"));
    }

    #[test]
    fn elige_el_archivo_de_la_plataforma() {
        let base = "https://github.com/Luckyserval/warrior-cats-sheet-maker/releases/download/v0.4.0/";
        let v = serde_json::json!({
            "tag_name": "v0.4.0",
            "assets": [
                { "name": "WarriorCatsSheetMaker.exe", "size": 10, "digest": "sha256:AB", "browser_download_url": format!("{base}WarriorCatsSheetMaker.exe") },
                { "name": "WarriorCatsSheetMaker.apk", "size": 20, "browser_download_url": format!("{base}WarriorCatsSheetMaker.apk") },
                { "name": "otro.apk", "size": 5, "browser_download_url": "https://ejemplo.com/otro.apk" }
            ]
        });
        let exe = leer_version(&v, "WarriorCatsSheetMaker.exe").unwrap();
        assert_eq!((exe.numero.as_str(), exe.tam, exe.sha256.as_deref()), ("0.4.0", 10, Some("ab")));
        let apk = leer_version(&v, "WarriorCatsSheetMaker.apk").unwrap();
        assert_eq!((apk.tam, apk.sha256), (20, None));
        // Una versión sin el archivo de esta plataforma no se ofrece, y otro origen tampoco sirve.
        assert!(leer_version(&serde_json::json!({ "tag_name": "v0.4.0", "assets": [] }), "WarriorCatsSheetMaker.apk").is_none());
        assert!(leer_version(&v, "otro.apk").is_none());
        // Con el repositorio ya renombrado también vale.
        let nuevo = serde_json::json!({ "tag_name": "v0.8.0", "assets": [
            { "name": "Starlogs.apk", "size": 30, "browser_download_url": "https://github.com/Luckyserval/starlogs/releases/download/v0.8.0/Starlogs.apk" }
        ]});
        assert_eq!(leer_version(&nuevo, "Starlogs.apk").unwrap().tam, 30);
        assert!(!origen_valido("https://github.com/OtraPersona/starlogs/releases/download/v1/Starlogs.apk"));
    }
}
