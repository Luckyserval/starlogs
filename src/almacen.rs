//! Lo que la app recuerda entre sesiones, en `%APPDATA%\Starlogs` (en Android, en
//! la carpeta privada de la app):
//! personajes, stickers importados y ajustes de la ventana.

use crate::modelo::{Ficha, Imagen};
use crate::servidor::{MAX_SERVIDORES, Servidor};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
pub struct Almacen {
    raiz: PathBuf,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub claro: bool,
    /// Tema de la ventana.
    pub tema: String,
    /// Acabado de la ventana: mate, cristal, neutro o contraste.
    pub acabado: String,
    pub ultimo: String,
    /// Al abrir, consultar en GitHub si hay una versión nueva.
    pub buscar_versiones: bool,
    /// Idioma de la app: "es" o "en".
    pub idioma: String,
    /// Recién instalada: falta elegir el idioma en la bienvenida.
    pub elegir_idioma: bool,
    /// Última versión cuyas novedades se mostraron.
    pub novedades: String,
    /// En Inicio, mostrar los últimos personajes y dónde se quedó cada uno.
    pub inicio_recientes: bool,
    /// Última pestaña editada de cada personaje, por su id.
    pub paginas: BTreeMap<String, i32>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { claro: false, tema: "starlogs".into(), acabado: "mate".into(), ultimo: String::new(), buscar_versiones: true, idioma: "es".into(), elegir_idioma: false, novedades: String::new(), inicio_recientes: true, paginas: BTreeMap::new() }
    }
}

/// Datos mínimos de un personaje para la lista; el resto del archivo se saltea al leer.
#[derive(Deserialize)]
#[serde(default)]
pub struct Resumen {
    #[serde(skip)]
    pub id: String,
    pub nombre: String,
    pub rango: String,
    pub afiliacion: String,
    pub tema: String,
    pub mini: Option<Imagen>,
}

impl Default for Resumen {
    fn default() -> Self {
        (&Ficha::default()).into()
    }
}

impl From<&Ficha> for Resumen {
    fn from(f: &Ficha) -> Self {
        Self {
            id: String::new(),
            nombre: f.nombre.clone(),
            rango: f.rango.clone(),
            afiliacion: f.afiliacion.clone(),
            tema: f.tema.clone(),
            mini: f.mini.clone(),
        }
    }
}

/// Escribe a un temporal y renombra: un corte a mitad de camino no arruina el archivo anterior.
pub fn escribir(ruta: &Path, datos: &[u8]) -> io::Result<()> {
    let mut tmp = ruta.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, datos)?;
    fs::rename(&tmp, ruta)
}

/// Identificador único y ordenado por fecha.
pub fn nuevo_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static N: AtomicU32 = AtomicU32::new(0);
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("{ms}-{}", N.fetch_add(1, Relaxed))
}

impl Almacen {
    pub fn new(raiz: PathBuf) -> Self {
        Self { raiz }
    }

    pub fn del_usuario() -> Self {
        let base = crate::plataforma::carpeta_datos();
        let nueva = base.join(crate::CARPETA);
        // Las versiones anteriores se llamaban «Warrior Cats Sheet Maker» y, antes, «Fichas de los
        // Clanes»: se trae lo guardado. Si no se puede mover, se sigue usando donde está.
        if !crate::PRUEBA && !nueva.exists() {
            for vieja in ["WarriorCatsSheetMaker", "FichasClanes"].map(|n| base.join(n)) {
                if vieja.is_dir() {
                    return Self::new(if fs::rename(&vieja, &nueva).is_ok() { nueva } else { vieja });
                }
            }
        }
        Self::new(nueva)
    }

    fn carpeta(&self, nombre: &str) -> io::Result<PathBuf> {
        let d = self.raiz.join(nombre);
        fs::create_dir_all(&d)?;
        Ok(d)
    }

    fn personaje(&self, id: &str) -> io::Result<PathBuf> {
        Ok(self.carpeta("personajes")?.join(format!("{id}.ficha")))
    }

    pub fn ajustes(&self) -> Ajustes {
        fs::read(self.raiz.join("ajustes.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
    }

    pub fn guardar_ajustes(&self, a: &Ajustes) {
        if fs::create_dir_all(&self.raiz).is_ok()
            && let Ok(j) = serde_json::to_vec_pretty(a)
        {
            let _ = escribir(&self.raiz.join("ajustes.json"), &j);
        }
    }

    /// Personajes guardados, del más reciente al más antiguo.
    pub fn personajes(&self) -> Vec<Resumen> {
        let mut v: Vec<(SystemTime, Resumen)> = archivos(&self.raiz.join("personajes"), "ficha")
            .filter_map(|(fecha, ruta)| {
                let mut r: Resumen = serde_json::from_slice(&fs::read(&ruta).ok()?).ok()?;
                r.id = ruta.file_stem()?.to_str()?.to_owned();
                Some((fecha, r))
            })
            .collect();
        v.sort_by_key(|(f, _)| std::cmp::Reverse(*f));
        v.into_iter().map(|(_, r)| r).collect()
    }

    /// El archivo de un personaje tal como está guardado.
    pub fn leer(&self, id: &str) -> io::Result<Vec<u8>> {
        fs::read(self.personaje(id)?)
    }

    pub fn existe(&self, id: &str) -> bool {
        self.personaje(id).is_ok_and(|r| r.exists())
    }

    pub fn cargar(&self, id: &str) -> Result<Ficha, String> {
        let ruta = self.personaje(id).map_err(|e| e.to_string())?;
        Ficha::desde_json(&fs::read(ruta).map_err(|e| e.to_string())?)
    }

    pub fn guardar(&self, id: &str, f: &Ficha) -> Result<(), String> {
        let j = f.a_json()?;
        self.personaje(id).and_then(|r| escribir(&r, &j)).map_err(|e| e.to_string())
    }

    /// Borra el archivo para siempre: la app ya pidió confirmación avisando que no se recupera.
    pub fn borrar(&self, id: &str) -> Result<(), String> {
        self.personaje(id).and_then(fs::remove_file).map_err(|e| e.to_string())
    }

    pub fn servidores(&self) -> Vec<Servidor> {
        let mut v: Vec<Servidor> =
            fs::read(self.raiz.join("servidores.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        v.iter_mut().for_each(Servidor::sanear);
        v
    }

    pub fn guardar_servidores(&self, v: &[Servidor]) -> Result<(), String> {
        let j = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
        fs::create_dir_all(&self.raiz).and_then(|()| escribir(&self.raiz.join("servidores.json"), &j)).map_err(|e| e.to_string())
    }

    /// Suma un servidor que llegó de otro dispositivo. Si ya estaba, no lo toca.
    pub fn conocer_servidor(&self, s: &Servidor) -> Result<(), String> {
        let mut v = self.servidores();
        if s.id.is_empty() || s.nombre.is_empty() || v.len() >= MAX_SERVIDORES || v.iter().any(|o| o.id == s.id) {
            return Ok(());
        }
        v.push(s.clone());
        self.guardar_servidores(&v)
    }

    pub fn stickers(&self) -> Vec<PathBuf> {
        let mut v: Vec<_> = archivos(&self.raiz.join("stickers"), "img").map(|(_, r)| r).collect();
        v.sort();
        v
    }

    pub fn agregar_sticker(&self, i: &Imagen) -> Result<PathBuf, String> {
        let ruta = self.carpeta("stickers").map_err(|e| e.to_string())?.join(format!("{}.img", nuevo_id()));
        escribir(&ruta, i.datos()).map_err(|e| e.to_string())?;
        Ok(ruta)
    }
}

fn archivos(dir: &Path, ext: &'static str) -> impl Iterator<Item = (SystemTime, PathBuf)> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(move |e| {
        let r = e.path();
        (r.extension()? == ext).then(|| (e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), r))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_lista_y_borra() {
        let raiz = std::env::temp_dir().join(format!("fichas-prueba-{}", nuevo_id()));
        let a = Almacen::new(raiz.clone());
        assert!(a.personajes().is_empty());
        let (x, y) = (nuevo_id(), nuevo_id());
        assert_ne!(x, y);
        let img = Imagen::desde_rgba(200, 100, vec![90; 200 * 100 * 4]).unwrap();
        let f = Ficha { nombre: "Estrella Azul".into(), mini: img.miniatura(50), retrato: Some(img), ..Default::default() };
        a.guardar(&x, &f).unwrap();
        a.guardar(&y, &Ficha::default()).unwrap();
        let l = a.personajes();
        let r = l.iter().find(|r| r.id == x).unwrap();
        assert_eq!((l.len(), r.nombre.as_str()), (2, "Estrella Azul"));
        assert_eq!(r.mini.as_ref().unwrap().pix.width(), 50);
        assert!(a.cargar(&x).unwrap().retrato.is_some());
        a.borrar(&x).unwrap();
        assert_eq!(a.personajes().len(), 1);
        assert!(!raiz.join("personajes").join(format!("{x}.ficha")).exists());
        fs::write(raiz.join("personajes").join("roto.ficha"), "nada").unwrap();
        assert_eq!(a.personajes().len(), 1, "un archivo dañado no impide ver el resto");
        fs::remove_dir_all(raiz).unwrap();
    }
}
