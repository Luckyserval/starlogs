//! Windows: diálogos de archivo nativos, portapapeles con imágenes y actualización del exe.

use super::{Archivo, Pedido};
use crate::App;
use crate::modelo::Imagen;
use slint::ComponentHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const MOVIL: bool = false;
/// Cómo se pega lo copiado, para los avisos.
pub const PEGAR: &str = "pégala con Ctrl+V";
/// Nombre del archivo de cada versión publicada en GitHub.
pub const PAQUETE: &str = "WarriorCatsSheetMaker.exe";
/// En Windows se pregunta antes de bajar la actualización.
pub const AUTO_INSTALAR: bool = false;
/// Sin ventana de consola al llamar a curl o certutil.
const SIN_VENTANA: u32 = 0x0800_0000;

/// En Windows se guarda al cerrar la ventana; no hace falta avisar de nada más.
pub fn al_pausar(_f: impl Fn() + 'static) {}

/// Abre el panel de emojis de Windows (Win + punto) sobre el campo que tiene el foco.
pub fn panel_emojis() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    }
    const WIN: u8 = 0x5B;
    const PUNTO: u8 = 0xBE;
    const SOLTAR: u32 = 2;
    // Un momento después, para que el campo ya tenga el foco.
    slint::Timer::single_shot(std::time::Duration::from_millis(80), || unsafe {
        keybd_event(WIN, 0, 0, 0);
        keybd_event(PUNTO, 0, 0, 0);
        keybd_event(PUNTO, 0, SOLTAR, 0);
        keybd_event(WIN, 0, SOLTAR, 0);
    });
}

/// Abre un enlace en el navegador predeterminado.
pub fn abrir_enlace(url: &str) -> Result<(), String> {
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .creation_flags(SIN_VENTANA)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// `%APPDATA%`, donde la app guarda sus datos.
pub fn carpeta_datos() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into()))
}

/// Fuentes del sistema para los caracteres que la elegida no tiene, en orden de preferencia.
pub fn fuentes_sistema() -> Vec<PathBuf> {
    let Some(raiz) = std::env::var_os("WINDIR") else { return vec![] };
    let dir = Path::new(&raiz).join("Fonts");
    ["seguiemj.ttf", "segoeui.ttf", "seguisym.ttf", "msyh.ttc", "msgothic.ttc"].iter().map(|f| dir.join(f)).collect()
}

fn dialogo(app: &App) -> rfd::FileDialog {
    rfd::FileDialog::new().set_parent(&app.window().window_handle())
}

/// Pide uno o varios archivos; `listo` no se llama si el usuario cancela.
pub fn elegir(app: &App, p: Pedido, listo: impl FnOnce(Vec<Archivo>) + 'static) {
    let nombre = match p {
        Pedido::Imagen | Pedido::Imagenes => tr!("Imágenes"),
        Pedido::Fuente => tr!("Tipografías"),
        Pedido::Ficha => tr!("Personaje"),
    };
    let d = dialogo(app).add_filter(nombre, p.extensiones());
    let rutas = if p == Pedido::Imagenes { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() };
    if rutas.is_empty() {
        return;
    }
    let archivos = rutas
        .into_iter()
        .filter_map(|r| {
            let nombre = r.file_name()?.to_string_lossy().into_owned();
            Some(Archivo { nombre, datos: std::fs::read(&r).ok()? })
        })
        .collect();
    listo(archivos);
}

/// Pide dónde guardar y guarda lo que da `datos` (se genera recién después de elegir).
/// `None` si el usuario cancela; si no, el aviso para mostrar.
pub fn guardar(
    app: &App,
    nombre: &str,
    ext: &str,
    datos: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Option<Result<String, String>> {
    let ruta = dialogo(app).add_filter(ext.to_uppercase(), &[ext]).set_file_name(nombre).save_file()?;
    Some(datos().and_then(|d| {
        std::fs::write(&ruta, &d)
            .map(|_| tr!("Guardada en {} ({} MB)", ruta.display(), format!("{:.1}", d.len() as f64 / 1e6)))
            .map_err(|e| e.to_string())
    }))
}

pub fn copiar_texto(t: &str) -> Result<(), String> {
    arboard::Clipboard::new().and_then(|mut c| c.set_text(t)).map_err(|e| e.to_string())
}

/// Copia la ficha al portapapeles para pegarla en Discord.
pub fn compartir_imagen(pm: tiny_skia::Pixmap, _nombre: &str) -> Result<String, String> {
    let (width, height) = (pm.width() as usize, pm.height() as usize);
    // La ficha es opaca: los bytes premultiplicados ya son RGBA normales.
    let img = arboard::ImageData { width, height, bytes: pm.take().into() };
    arboard::Clipboard::new().and_then(|mut c| c.set_image(img)).map_err(|e| e.to_string())?;
    Ok(tr!("Imagen copiada: pégala en Discord con Ctrl+V").into())
}

pub fn pegar_imagen() -> Result<Imagen, String> {
    let i = arboard::Clipboard::new().and_then(|mut p| p.get_image()).map_err(|_| tr!("No hay ninguna imagen copiada").to_string())?;
    Imagen::desde_rgba(i.width as u32, i.height as u32, i.bytes.into_owned())
}

// ───────────── Actualización ─────────────

fn sistema(programa: &str) -> Option<Command> {
    let ruta = Path::new(&std::env::var_os("WINDIR")?).join("System32").join(programa);
    let mut c = Command::new(ruta);
    c.creation_flags(SIN_VENTANA);
    Some(c)
}

/// Contenido de una dirección https, o `None` si no hay conexión.
pub fn leer_url(url: &str) -> Option<Vec<u8>> {
    let sal = sistema("curl.exe")?
        .args(["-sf", "-m", "20", "-H", "Accept: application/vnd.github+json", url])
        .output()
        .ok()?;
    sal.status.success().then_some(sal.stdout)
}

/// Baja `url` a `destino`.
pub fn bajar(url: &str, destino: &Path) -> bool {
    sistema("curl.exe")
        .and_then(|mut c| c.args(["-sfL", "-m", "900", "-o"]).arg(destino).arg(url).status().ok())
        .is_some_and(|s| s.success())
}

/// Huella SHA-256 en hexadecimal (minúsculas).
pub fn sha256(ruta: &Path) -> Option<String> {
    let sal = sistema("certutil.exe")?.arg("-hashfile").arg(ruta).arg("SHA256").output().ok()?;
    let texto = String::from_utf8_lossy(&sal.stdout);
    // La segunda línea es la huella (versiones viejas la separan con espacios).
    let h: String = texto.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect();
    (h.len() == 64).then(|| h.to_lowercase())
}

/// ¿El archivo bajado es un programa de Windows?
pub fn paquete_valido(datos: &[u8]) -> bool {
    datos.starts_with(b"MZ")
}

fn propio() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| tr!("No se encontró el programa: {}", e))
}

/// Junto al exe, con otra terminación: «WarriorCatsSheetMaker.exe.nuevo».
fn vecino(exe: &Path, fin: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_owned();
    n.push(fin);
    PathBuf::from(n)
}

/// Dónde se baja la versión nueva: junto al exe actual.
pub fn destino_descarga() -> Result<PathBuf, String> {
    Ok(vecino(&propio()?, ".nuevo"))
}

/// Pone el exe descargado en lugar del actual y lo abre. Windows deja renombrar un programa
/// en uso, así que el actual se aparta como «.viejo» y se borra en el próximo arranque.
/// Devuelve `true`: la app tiene que cerrarse.
pub fn instalar(nuevo: &Path) -> Result<bool, String> {
    let exe = propio()?;
    let viejo = vecino(&exe, ".viejo");
    let _ = std::fs::remove_file(&viejo);
    let sin_permiso = |e: std::io::Error| tr!("No se pudo reemplazar el programa: {}", e);
    std::fs::rename(&exe, &viejo).map_err(sin_permiso)?;
    if let Err(e) = std::fs::rename(nuevo, &exe) {
        let _ = std::fs::rename(&viejo, &exe); // se deja todo como estaba
        return Err(sin_permiso(e));
    }
    Command::new(&exe).spawn().map_err(|e| tr!("Se actualizó, pero no se pudo abrir: {}", e))?;
    Ok(true)
}

/// Borra lo que haya quedado de una actualización anterior.
pub fn limpiar() {
    if let Ok(exe) = propio() {
        for fin in [".viejo", ".nuevo"] {
            let _ = std::fs::remove_file(vecino(&exe, fin));
        }
    }
}
