//! Actualización desde la propia app: consulta la última versión publicada en GitHub y, si el
//! usuario acepta, baja el exe nuevo, lo verifica y reemplaza al actual.
//! Sólo se conecta a GitHub y no envía datos del usuario.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/Luckyserval/warrior-cats-sheet-maker/releases/latest";
/// Sólo se aceptan descargas de las versiones publicadas en este repositorio.
const ORIGEN: &str = "https://github.com/Luckyserval/warrior-cats-sheet-maker/releases/download/";
const ARCHIVO: &str = "WarriorCatsSheetMaker.exe";
/// Sin ventana de consola al llamar a curl o certutil.
const SIN_VENTANA: u32 = 0x0800_0000;

#[derive(Clone)]
pub struct Version {
    pub numero: String,
    url: String,
    tam: u64,
    sha256: Option<String>,
}

/// La última versión encontrada, para instalarla si el usuario acepta.
static ULTIMA: Mutex<Option<Version>> = Mutex::new(None);

fn sistema(programa: &str) -> Option<Command> {
    let ruta = Path::new(&std::env::var_os("WINDIR")?).join("System32").join(programa);
    let mut c = Command::new(ruta);
    c.creation_flags(SIN_VENTANA);
    Some(c)
}

/// Consulta la última versión publicada. `None` si no hay conexión o la respuesta no sirve.
pub fn ultima() -> Option<Version> {
    let sal = sistema("curl.exe")?
        .args(["-sf", "-m", "20", "-H", "Accept: application/vnd.github+json", API])
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&sal.stdout).ok()?;
    let numero = v["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_string();
    numeros(&numero)?;
    let a = v["assets"].as_array()?.iter().find(|a| a["name"] == ARCHIVO)?;
    let url = a["browser_download_url"].as_str()?.to_string();
    if !url.starts_with(ORIGEN) {
        return None;
    }
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_lowercase);
    let version = Version { numero, url, tam: a["size"].as_u64()?, sha256 };
    *ULTIMA.lock().ok()? = Some(version.clone());
    Some(version)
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

fn propio() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("No se encontró el programa: {e}"))
}

/// Junto al exe, con otra terminación: «WarriorCatsSheetMaker.exe.nuevo».
fn vecino(exe: &Path, fin: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_owned();
    n.push(fin);
    PathBuf::from(n)
}

fn sha256(ruta: &Path) -> Option<String> {
    let sal = sistema("certutil.exe")?.arg("-hashfile").arg(ruta).arg("SHA256").output().ok()?;
    let texto = String::from_utf8_lossy(&sal.stdout);
    // La segunda línea es la huella (versiones viejas la separan con espacios).
    let h: String = texto.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect();
    (h.len() == 64).then(|| h.to_lowercase())
}

/// Baja la versión encontrada junto al exe actual y comprueba que llegó entera y sin cambios.
pub fn descargar() -> Result<PathBuf, String> {
    let v = ULTIMA.lock().ok().and_then(|u| u.clone()).ok_or("No hay ninguna versión nueva para instalar")?;
    let nuevo = vecino(&propio()?, ".nuevo");
    let _ = std::fs::remove_file(&nuevo);
    let ok = sistema("curl.exe")
        .ok_or("Falta curl en Windows")?
        .args(["-sfL", "-m", "900", "-o"])
        .arg(&nuevo)
        .arg(&v.url)
        .status()
        .map_err(|e| e.to_string())?
        .success();
    let verificar = || -> Result<(), String> {
        if !ok {
            return Err("No se pudo descargar. Revisa la conexión a internet.".into());
        }
        let datos = std::fs::read(&nuevo).map_err(|_| {
            "No se pudo guardar la descarga: la carpeta del programa no permite escribir.".to_string()
        })?;
        let entero = datos.len() as u64 == v.tam && datos.starts_with(b"MZ");
        let igual = match &v.sha256 {
            Some(h) => sha256(&nuevo).as_ref() == Some(h),
            None => true,
        };
        if entero && igual { Ok(()) } else { Err("La descarga llegó dañada. Prueba de nuevo.".into()) }
    };
    verificar().inspect_err(|_| {
        let _ = std::fs::remove_file(&nuevo);
    })?;
    Ok(nuevo)
}

/// Pone el exe descargado en lugar del actual y lo abre. Windows deja renombrar un programa
/// en uso, así que el actual se aparta como «.viejo» y se borra en el próximo arranque.
pub fn instalar(nuevo: &Path) -> Result<(), String> {
    let exe = propio()?;
    let viejo = vecino(&exe, ".viejo");
    let _ = std::fs::remove_file(&viejo);
    let sin_permiso = |e: std::io::Error| format!("No se pudo reemplazar el programa: {e}");
    std::fs::rename(&exe, &viejo).map_err(sin_permiso)?;
    if let Err(e) = std::fs::rename(nuevo, &exe) {
        let _ = std::fs::rename(&viejo, &exe); // se deja todo como estaba
        return Err(sin_permiso(e));
    }
    Command::new(&exe).spawn().map_err(|e| format!("Se actualizó, pero no se pudo abrir: {e}"))?;
    Ok(())
}

/// Borra lo que haya quedado de una actualización anterior.
pub fn limpiar() {
    if let Ok(exe) = propio() {
        for fin in [".viejo", ".nuevo"] {
            let _ = std::fs::remove_file(vecino(&exe, fin));
        }
    }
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
}
