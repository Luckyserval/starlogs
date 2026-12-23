//! Android: la actividad `Principal` (Java, en android/java) hace lo que Rust no puede hacer
//! solo: abrir el selector de archivos, guardar en Descargas, compartir, el portapapeles y
//! descargar e instalar actualizaciones. Rust la llama por JNI.

use super::{Archivo, Pedido};
use crate::App;
use crate::modelo::Imagen;
use jni::objects::{JByteArray, JObject, JObjectArray, JString, JValue};
use jni::{JNIEnv, JavaVM};
use slint::android::AndroidApp;
use slint::android::android_activity::{MainEvent, PollEvent};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const MOVIL: bool = true;
pub const PEGAR: &str = "mantén pulsado y elige «Pegar»";
/// Nombres del archivo de Android en las versiones publicadas: el nuevo y el de siempre.
pub const PAQUETES: &[&str] = &["Starlogs.apk", "WarriorCatsSheetMaker.apk"];

static APP: OnceLock<AndroidApp> = OnceLock::new();

thread_local! {
    /// Quién espera los archivos que el usuario está eligiendo.
    static ESPERA: RefCell<Option<Box<dyn FnOnce(Vec<Archivo>)>>> = RefCell::new(None);
    /// Qué hacer cuando la app pasa a segundo plano (guardar).
    static AL_PAUSAR: RefCell<Option<Box<dyn Fn()>>> = RefCell::new(None);
    /// Qué hacer cuando se vuelve a la app (buscar una versión nueva).
    static AL_VOLVER: RefCell<Option<Box<dyn Fn()>>> = RefCell::new(None);
    /// Qué hacer con un enlace que llega con la app abierta.
    static AL_ABRIR: RefCell<Option<Box<dyn Fn(String)>>> = RefCell::new(None);
}

/// Punto de entrada en Android.
#[unsafe(no_mangle)]
pub fn android_main(app: AndroidApp) {
    let _ = APP.set(app.clone());
    let r = slint::android::init_with_event_listener(app, |e| {
        // Android puede cerrar la app en cualquier momento después de pasarla a segundo plano.
        if let PollEvent::Main(MainEvent::Pause | MainEvent::Stop | MainEvent::SaveState { .. } | MainEvent::Destroy) = e {
            AL_PAUSAR.with_borrow(|f| {
                if let Some(f) = f {
                    f();
                }
            });
        }
        if let PollEvent::Main(MainEvent::Resume { .. }) = e {
            AL_VOLVER.with_borrow(|f| {
                if let Some(f) = f {
                    f();
                }
            });
        }
    });
    if r.is_ok() {
        let _ = crate::ejecutar();
    }
    // La próxima vez que se abra, empieza desde cero en un proceso nuevo.
    std::process::exit(0);
}

/// Registra qué hacer cuando la app pasa a segundo plano.
/// En Android basta con el foco en el campo: el teclado trae su propia pestaña de emojis.
pub fn panel_emojis() {}

pub fn al_pausar(f: impl Fn() + 'static) {
    AL_PAUSAR.set(Some(Box::new(f)));
}

/// Registra qué hacer cuando se vuelve a la app sin que se haya cerrado.
pub fn al_volver(f: impl Fn() + 'static) {
    AL_VOLVER.set(Some(Box::new(f)));
}

/// Llama a la actividad desde cualquier hilo.
fn java<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
    let app = APP.get().ok_or("La app todavía no arrancó")?;
    // SAFETY: punteros válidos mientras vive la actividad; no se libera ni la VM ni la referencia.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let actividad = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let r = f(&mut env, &actividad);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    r.map_err(|e| e.to_string())
}

/// Texto devuelto por un método de Java (`null` → `None`).
fn texto(env: &mut JNIEnv, o: JObject) -> jni::errors::Result<Option<String>> {
    if o.is_null() {
        return Ok(None);
    }
    let s = JString::from(o);
    Ok(Some(env.get_string(&s)?.into()))
}

fn llamar_texto(metodo: &str, firma: &str, args: &[&str]) -> Result<Option<String>, String> {
    java(|env, act| {
        let js = args.iter().map(|a| env.new_string(a)).collect::<Result<Vec<_>, _>>()?;
        let vs: Vec<JValue> = js.iter().map(JValue::from).collect();
        let o = env.call_method(act, metodo, firma, &vs)?.l()?;
        texto(env, o)
    })
}

/// Reproduce un WAV sin esperar a que termine; si ya sonaba otro, lo reemplaza.
pub fn sonar(wav: &'static [u8]) {
    let _ = java(|env, act| {
        let d = env.byte_array_from_slice(wav)?;
        env.call_method(act, "sonar", "([B)V", &[JValue::from(&d)])?;
        Ok(())
    });
}

pub fn carpeta_datos() -> PathBuf {
    APP.get().and_then(|a| a.internal_data_path()).unwrap_or_else(|| PathBuf::from("."))
}

/// Carpeta de archivos para compartir; la sirve el proveedor `Archivos` de la app.
fn carpeta_compartir() -> Result<PathBuf, String> {
    static CARPETA: OnceLock<PathBuf> = OnceLock::new();
    if let Some(c) = CARPETA.get() {
        return Ok(c.clone());
    }
    let c = llamar_texto("carpetaCompartir", "()Ljava/lang/String;", &[])?.ok_or("Sin carpeta para compartir")?;
    Ok(CARPETA.get_or_init(|| PathBuf::from(c)).clone())
}

pub fn fuentes_sistema() -> Vec<PathBuf> {
    [
        "NotoColorEmoji.ttf",
        "NotoColorEmojiFlags.ttf",
        "Roboto-Regular.ttf",
        "NotoSansSymbols-Regular-Subsetted.ttf",
        "NotoSansSymbols-Regular-Subsetted2.ttf",
        "NotoSansCJK-Regular.ttc",
        "DroidSansFallback.ttf",
    ]
    .iter()
    .map(|f| Path::new("/system/fonts").join(f))
    .collect()
}

/// Abre el selector de archivos de Android; `listo` se llama cuando el usuario elige.
pub fn elegir(_app: &App, p: Pedido, listo: impl FnOnce(Vec<Archivo>) + 'static) {
    ESPERA.set(Some(Box::new(listo)));
    let mime = if matches!(p, Pedido::Imagen | Pedido::Imagenes) { "image/*" } else { "*/*" };
    let r = java(|env, act| {
        let m = env.new_string(mime)?;
        env.call_method(act, "elegir", "(Ljava/lang/String;Z)V", &[JValue::from(&m), JValue::Bool((p == Pedido::Imagenes).into())])?;
        Ok(())
    });
    if r.is_err() {
        ESPERA.set(None);
    }
}

/// Respuesta del selector (desde un hilo de Java). Sin archivos si el usuario canceló.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_luckyserval_wcsheetmaker_Principal_alElegir<'l>(
    mut env: JNIEnv<'l>,
    _actividad: JObject<'l>,
    datos: JObjectArray<'l>,
    nombres: JObjectArray<'l>,
) {
    let mut leer = || -> jni::errors::Result<Vec<Archivo>> {
        let n = env.get_array_length(&datos)?;
        let mut v = Vec::new();
        for i in 0..n {
            let d = JByteArray::from(env.get_object_array_element(&datos, i)?);
            let nombre = env.get_object_array_element(&nombres, i)?;
            let nombre = texto(&mut env, nombre)?.unwrap_or_default();
            v.push(Archivo { nombre, datos: env.convert_byte_array(&d)? });
        }
        Ok(v)
    };
    let archivos = leer().unwrap_or_default();
    let _ = slint::invoke_from_event_loop(move || {
        let Some(listo) = ESPERA.take() else { return };
        if !archivos.is_empty() {
            listo(archivos);
        }
    });
}

type EsperaFicha = Box<dyn FnOnce(Result<PathBuf, String>)>;

thread_local! {
    /// Qué hacer con el personaje o la copia que se elija.
    static ESPERA_FICHA: std::cell::Cell<Option<EsperaFicha>> = const { std::cell::Cell::new(None) };
}

/// Pide un personaje suelto o una copia con todos. Una copia puede ser grande: Java la pasa a un
/// archivo temporal en vez de cargarla en memoria.
pub fn elegir_ficha(_app: &App, listo: impl FnOnce(Result<PathBuf, String>) + 'static) {
    ESPERA_FICHA.set(Some(Box::new(listo)));
    if java(|env, act| env.call_method(act, "elegirFicha", "()V", &[]).map(|_| ())).is_err() {
        ESPERA_FICHA.set(None);
    }
}

/// Respuesta del selector (desde un hilo de Java): la ruta, `null` si se canceló, o «!» si falló.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_luckyserval_wcsheetmaker_Principal_alElegirFicha<'l>(
    mut env: JNIEnv<'l>,
    _actividad: JObject<'l>,
    ruta: JObject<'l>,
) {
    let ruta = texto(&mut env, ruta).ok().flatten();
    let _ = slint::invoke_from_event_loop(move || {
        let (Some(listo), Some(r)) = (ESPERA_FICHA.take(), ruta) else { return };
        listo(match r.strip_prefix('!') {
            Some(_) => Err(tr!("No se pudo leer el archivo.").into()),
            None => Ok(PathBuf::from(r)),
        });
    });
}

/// Borra el temporal de `elegir_ficha`.
pub fn soltar_ficha(ruta: &Path) {
    let _ = std::fs::remove_file(ruta);
}

/// La copia se arma en la carpeta temporal y después pasa a Descargas.
pub fn destino_copia(_app: &App, nombre: &str) -> Option<Result<PathBuf, String>> {
    Some(carpeta_compartir().map(|c| c.with_file_name(nombre)))
}

/// Pasa la copia ya terminada a Descargas/Starlogs, donde sigue aunque se desinstale la app.
pub fn entregar_copia(hecha: &Path, destino: &Path) -> Result<String, String> {
    let nombre = destino.file_name().unwrap_or_default().to_string_lossy();
    let r = llamar_texto(
        "guardarArchivo",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        &[&nombre, mime(crate::copia::EXTENSION), &hecha.to_string_lossy()],
    )?;
    match r {
        Some(s) if s.starts_with('!') => Err(s[1..].to_string()),
        Some(s) => Ok(s),
        None => Err(tr!("No se pudo guardar").into()),
    }
}

/// Guarda en Descargas/Starlogs. Devuelve el aviso para mostrar.
pub fn guardar(
    _app: &App,
    nombre: &str,
    ext: &str,
    datos: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Option<Result<String, String>> {
    let datos = match datos() {
        Ok(d) => d,
        Err(e) => return Some(Err(e)),
    };
    let datos = &datos[..];
    let r = java(|env, act| {
        let (n, m) = (env.new_string(nombre)?, env.new_string(mime(ext))?);
        let d = env.byte_array_from_slice(datos)?;
        let o = env
            .call_method(
                act,
                "guardarDescarga",
                "(Ljava/lang/String;Ljava/lang/String;[B)Ljava/lang/String;",
                &[JValue::from(&n), JValue::from(&m), JValue::from(&d)],
            )?
            .l()?;
        texto(env, o)
    });
    Some(match r {
        Ok(Some(s)) if s.starts_with('!') => Err(s[1..].to_string()),
        Ok(Some(ruta)) => Ok(tr!("Guardada en {} ({} MB)", ruta, format!("{:.1}", datos.len() as f64 / 1e6))),
        Ok(None) => Err(tr!("No se pudo guardar").into()),
        Err(e) => Err(e),
    })
}

pub fn copiar_texto(t: &str) -> Result<(), String> {
    llamar_texto("copiarTexto", "(Ljava/lang/String;)Ljava/lang/String;", &[t]).map(|_| ())
}

pub fn leer_texto() -> Option<String> {
    llamar_texto("leerTexto", "()Ljava/lang/String;", &[]).ok().flatten()
}

// ───────────── Enlaces de personajes ─────────────

/// El enlace con el que se abrió la app (se entrega una sola vez).
pub fn enlace_inicial() -> Option<String> {
    llamar_texto("tomarEnlace", "()Ljava/lang/String;", &[]).ok().flatten()
}

/// Android no abre la app dos veces: los enlaces nuevos llegan a `alLlegarEnlace`.
pub fn pasar_enlace(_enlace: &str) -> bool {
    false
}

pub fn al_abrir_enlace(f: impl Fn(String) + 'static) {
    AL_ABRIR.set(Some(Box::new(f)));
}

/// Llegó un enlace con la app abierta.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_luckyserval_wcsheetmaker_Principal_alLlegarEnlace(_env: JNIEnv, _actividad: JObject) {
    let _ = slint::invoke_from_event_loop(|| {
        AL_ABRIR.with_borrow(|f| {
            if let Some(f) = f
                && let Some(e) = enlace_inicial()
            {
                f(e);
            }
        })
    });
}

/// Abre un enlace con la app que lo maneje (Discord o el navegador).
pub fn abrir_enlace(url: &str) -> Result<(), String> {
    match llamar_texto("abrirEnlace", "(Ljava/lang/String;)Ljava/lang/String;", &[url])?.as_deref() {
        Some("") | None => Ok(()),
        Some(m) => Err(m.to_string()),
    }
}

/// Abre el menú «Compartir» de Android con la ficha en PNG (Discord, WhatsApp…).
pub fn compartir_imagen(pm: tiny_skia::Pixmap, nombre: &str) -> Result<String, String> {
    let png = pm.encode_png().map_err(|e| e.to_string())?;
    let ruta = carpeta_compartir()?.join(nombre);
    std::fs::write(&ruta, png).map_err(|e| e.to_string())?;
    llamar_texto(
        "compartir",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        &[&ruta.to_string_lossy(), mime("png")],
    )?;
    Ok(tr!("Elige Discord (u otra app) para enviar la ficha").into())
}

pub fn pegar_imagen() -> Result<Imagen, String> {
    Err(tr!("En el celular usa «Importar» para elegir la imagen").into())
}

// ───────────── Actualización ─────────────

/// Contenido de una dirección https de hasta `maximo` bytes, o `None` si no se pudo bajar.
pub fn leer_url(url: &str, maximo: usize) -> Option<Vec<u8>> {
    java(|env, act| {
        let u = env.new_string(url)?;
        let o = env.call_method(act, "leerUrl", "(Ljava/lang/String;I)[B", &[JValue::from(&u), JValue::Int(maximo as i32)])?.l()?;
        if o.is_null() {
            return Ok(None);
        }
        Ok(Some(env.convert_byte_array(JByteArray::from(o))?))
    })
    .ok()
    .flatten()
}

/// Envía `cuerpo` por POST y devuelve la respuesta, o `None` si falló.
pub fn enviar(url: &str, tipo: &str, cuerpo: &[u8]) -> Option<Vec<u8>> {
    java(|env, act| {
        let (u, t) = (env.new_string(url)?, env.new_string(tipo)?);
        let c = env.byte_array_from_slice(cuerpo)?;
        let o = env
            .call_method(
                act,
                "enviar",
                "(Ljava/lang/String;Ljava/lang/String;[B)[B",
                &[JValue::from(&u), JValue::from(&t), JValue::from(&c)],
            )?
            .l()?;
        if o.is_null() {
            return Ok(None);
        }
        Ok(Some(env.convert_byte_array(JByteArray::from(o))?))
    })
    .ok()
    .flatten()
}

pub fn bajar(url: &str, destino: &Path) -> bool {
    java(|env, act| {
        let (u, d) = (env.new_string(url)?, env.new_string(destino.to_string_lossy())?);
        env.call_method(act, "bajar", "(Ljava/lang/String;Ljava/lang/String;)Z", &[JValue::from(&u), JValue::from(&d)])?.z()
    })
    .unwrap_or(false)
}

pub fn sha256(ruta: &Path) -> Option<String> {
    llamar_texto("sha256", "(Ljava/lang/String;)Ljava/lang/String;", &[&ruta.to_string_lossy()]).ok().flatten()
}

/// ¿El archivo bajado es un APK (un zip)?
pub fn paquete_valido(datos: &[u8]) -> bool {
    datos.starts_with(b"PK")
}

pub fn destino_descarga() -> Result<PathBuf, String> {
    Ok(carpeta_compartir()?.join("actualizacion.apk"))
}

/// Abre el instalador de Android con el APK bajado. La app sigue abierta: Android la cierra
/// al instalar. Devuelve `false`: no hay que cerrar nada.
pub fn instalar(nuevo: &Path) -> Result<bool, String> {
    match llamar_texto("instalar", "(Ljava/lang/String;)Ljava/lang/String;", &[&nuevo.to_string_lossy()])?.as_deref() {
        Some("") | None => Ok(false),
        Some("permiso") => Err(tr!(
            "Android pide permiso: activa «Permitir de esta fuente» para Starlogs y vuelve a tocar «Actualizar ahora»"
        )
        .into()),
        Some(m) => Err(tr!("No se pudo abrir el instalador: {}", m)),
    }
}

pub fn limpiar() {
    if let Ok(r) = destino_descarga() {
        let _ = std::fs::remove_file(r);
    }
}

/// Tipo MIME para guardar o compartir.
fn mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "pdf" => "application/pdf",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}
