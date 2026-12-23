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
/// Nombres del exe en las versiones publicadas: el nuevo y el de siempre.
pub const PAQUETES: &[&str] = &["Starlogs.exe", "WarriorCatsSheetMaker.exe"];
/// Sin ventana de consola al llamar a curl o certutil.
const SIN_VENTANA: u32 = 0x0800_0000;

/// En Windows se guarda al cerrar la ventana; no hace falta avisar de nada más.
pub fn al_pausar(_f: impl Fn() + 'static) {}

/// En la computadora la app puede quedar abierta días: se repite cada tanto.
pub fn al_volver(f: impl Fn() + 'static) {
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(31 * 60), f);
    std::mem::forget(t); // dura lo que dura la app
}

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

/// Reproduce un WAV sin esperar a que termine; si ya sonaba otro, lo reemplaza.
pub fn sonar(wav: &'static [u8]) {
    #[link(name = "winmm", kind = "raw-dylib")]
    unsafe extern "system" {
        fn PlaySoundW(sonido: *const u8, modulo: *mut std::ffi::c_void, opciones: u32) -> i32;
    }
    const ASYNC: u32 = 1;
    const SIN_AVISO: u32 = 2;
    const EN_MEMORIA: u32 = 4;
    // SAFETY: `wav` es estático, así que sigue ahí mientras suena.
    unsafe { PlaySoundW(wav.as_ptr(), std::ptr::null_mut(), ASYNC | SIN_AVISO | EN_MEMORIA) };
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

/// Pide un personaje suelto o una copia con todos; `listo` no se llama si el usuario cancela.
pub fn elegir_ficha(app: &App, listo: impl FnOnce(Result<PathBuf, String>) + 'static) {
    let d = dialogo(app).add_filter(tr!("Personaje"), &["warriors", crate::copia::EXTENSION, "ficha"]);
    if let Some(r) = d.pick_file() {
        listo(Ok(r));
    }
}

/// El archivo elegido es del usuario: no hay nada que limpiar.
pub fn soltar_ficha(_ruta: &Path) {}

/// Dónde guardar la copia de seguridad, o `None` si el usuario cancela.
pub fn destino_copia(app: &App, nombre: &str) -> Option<Result<PathBuf, String>> {
    let ext = crate::copia::EXTENSION;
    dialogo(app).add_filter(ext.to_uppercase(), &[ext]).set_file_name(nombre).save_file().map(Ok)
}

/// Pone la copia ya terminada en su lugar; hasta aquí no se tocó la que hubiera antes.
pub fn entregar_copia(hecha: &Path, destino: &Path) -> Result<String, String> {
    std::fs::rename(hecha, destino).map(|_| destino.display().to_string()).map_err(|e| e.to_string())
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

pub fn leer_texto() -> Option<String> {
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()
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

// ───────────── Enlaces de personajes ─────────────

/// Funciones de Windows para registrar el enlace y para avisar a la ventana que ya está abierta.
mod win {
    pub const REG_SZ: u32 = 1;
    pub const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    pub const MODIFICAR: u32 = 2;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegSetKeyValueW(k: isize, sub: *const u16, nombre: *const u16, tipo: u32, datos: *const u16, bytes: u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn CreateEventW(seg: *const u8, manual: i32, inicial: i32, nombre: *const u16) -> isize;
        pub fn OpenEventW(acceso: u32, hereda: i32, nombre: *const u16) -> isize;
        pub fn SetEvent(h: isize) -> i32;
        pub fn CloseHandle(h: isize) -> i32;
        pub fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn FindWindowW(clase: *const u16, titulo: *const u16) -> isize;
        pub fn IsIconic(h: isize) -> i32;
        pub fn ShowWindow(h: isize, modo: i32) -> i32;
        pub fn SetForegroundWindow(h: isize) -> i32;
    }
    pub fn ancho(t: &str) -> Vec<u16> {
        t.encode_utf16().chain([0]).collect()
    }
}

/// Nombre del aviso con el que una segunda copia de la app despierta a la que ya está abierta.
fn aviso_enlace() -> Vec<u16> {
    win::ancho(&format!("Local\\{}-enlace", crate::CARPETA))
}

/// Archivo por el que se le pasa el enlace.
fn buzon() -> PathBuf {
    carpeta_datos().join(crate::CARPETA).join("enlace.txt")
}

/// El enlace con el que Windows abrió la app, si fue por uno.
pub fn enlace_inicial() -> Option<String> {
    let a = std::env::args_os().nth(1)?.into_string().ok()?;
    a.starts_with(crate::enlaces::PROPIO).then_some(a)
}

/// Le pasa el enlace a la app si ya está abierta y trae su ventana al frente.
pub fn pasar_enlace(enlace: &str) -> bool {
    // SAFETY: textos terminados en cero y un manejador que se cierra acá mismo.
    unsafe {
        let h = win::OpenEventW(win::MODIFICAR, 0, aviso_enlace().as_ptr());
        if h == 0 {
            return false;
        }
        let ruta = buzon();
        // La carpeta puede faltar si todavía no se guardó nada.
        let _ = ruta.parent().map(std::fs::create_dir_all);
        let ok = std::fs::write(ruta, enlace).is_ok() && win::SetEvent(h) != 0;
        win::CloseHandle(h);
        let v = win::FindWindowW(std::ptr::null(), win::ancho(crate::TITULO).as_ptr());
        if ok && v != 0 {
            if win::IsIconic(v) != 0 {
                win::ShowWindow(v, 9); // SW_RESTORE
            }
            win::SetForegroundWindow(v);
        }
        ok
    }
}

/// Registra los enlaces `wcsheet:` para este usuario y espera los que lleguen con la app abierta.
pub fn al_abrir_enlace(f: impl Fn(String) + 'static) {
    thread_local! {
        static AL_ABRIR: std::cell::RefCell<Option<Box<dyn Fn(String)>>> = const { std::cell::RefCell::new(None) };
    }
    AL_ABRIR.set(Some(Box::new(f)));
    if let Ok(exe) = propio() {
        let poner = |sub: &str, nombre: &str, valor: &str| {
            let (s, n, v) = (win::ancho(&format!("Software\\Classes\\{sub}")), win::ancho(nombre), win::ancho(valor));
            // SAFETY: textos terminados en cero; el tamaño va en bytes.
            unsafe { win::RegSetKeyValueW(win::HKCU, s.as_ptr(), n.as_ptr(), win::REG_SZ, v.as_ptr(), v.len() as u32 * 2) };
        };
        poner("wcsheet", "", crate::TITULO);
        poner("wcsheet", "URL Protocol", "");
        poner("wcsheet\\DefaultIcon", "", &format!("\"{}\",0", exe.display()));
        poner("wcsheet\\shell\\open\\command", "", &format!("\"{}\" \"%1\"", exe.display()));
    }
    std::thread::spawn(|| {
        // SAFETY: el manejador vive lo que vive la app.
        let h = unsafe { win::CreateEventW(std::ptr::null(), 0, 0, aviso_enlace().as_ptr()) };
        while h != 0 && unsafe { win::WaitForSingleObject(h, u32::MAX) } == 0 {
            let Ok(e) = std::fs::read_to_string(buzon()) else { continue };
            let _ = std::fs::remove_file(buzon());
            let _ = slint::invoke_from_event_loop(move || {
                AL_ABRIR.with_borrow(|f| {
                    if let Some(f) = f {
                        f(e);
                    }
                })
            });
        }
    });
}

// ───────────── Actualización ─────────────

fn sistema(programa: &str) -> Option<Command> {
    let ruta = Path::new(&std::env::var_os("WINDIR")?).join("System32").join(programa);
    let mut c = Command::new(ruta);
    c.creation_flags(SIN_VENTANA);
    Some(c)
}

/// Contenido de una dirección https de hasta `maximo` bytes, o `None` si no se pudo bajar.
pub fn leer_url(url: &str, maximo: usize) -> Option<Vec<u8>> {
    let sal = sistema("curl.exe")?
        .args(["-sfL", "--connect-timeout", "20", "-m", if maximo > 4 << 20 { "300" } else { "20" }])
        .args(["--max-filesize", &maximo.to_string(), "-H", "Accept: application/vnd.github+json", url])
        .output()
        .ok()?;
    (sal.status.success() && sal.stdout.len() <= maximo).then_some(sal.stdout)
}

/// Envía `cuerpo` por POST y devuelve la respuesta, o `None` si falló.
pub fn enviar(url: &str, tipo: &str, cuerpo: &[u8]) -> Option<Vec<u8>> {
    let ruta = std::env::temp_dir().join(format!("wcsheet-{}-{}.tmp", std::process::id(), crate::almacen::nuevo_id()));
    std::fs::write(&ruta, cuerpo).ok()?;
    // curl lee el archivo por la entrada estándar: así la ruta puede tener cualquier carácter.
    let sal = std::fs::File::open(&ruta).ok().and_then(|f| {
        sistema("curl.exe")?
            .args(["-sf", "--connect-timeout", "20", "-m", "600", "-H", &format!("Content-Type: {tipo}"), "--data-binary", "@-", url])
            .stdin(f)
            .output()
            .ok()
    });
    let _ = std::fs::remove_file(&ruta);
    sal.filter(|s| s.status.success()).map(|s| s.stdout)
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

/// Junto al exe, con otra terminación: «Starlogs.exe.nuevo».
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
