//! Copia de seguridad: todos los personajes y «Mis stickers» en un solo archivo .starlogs, para no
//! perderlos al desinstalar la app o cambiar de dispositivo.
//!
//! Es texto por renglones, así se escribe y se lee de a uno sin cargar todo en memoria:
//! una cabecera JSON, `p <id> <personaje en JSON>`, `s <imagen en base64>` y `v <servidor en JSON>`. Los personajes van del
//! más viejo al más nuevo, para que al recuperarlos queden en el mismo orden.
//!
//! Las reglas de un servidor se comparten con el mismo formato: una cabecera y su renglón `v`. Así
//! también las abre la 0.9.4, como una copia sin personajes.

use crate::almacen::{Almacen, nuevo_id};
use crate::modelo::{Ficha, Imagen};
use crate::servidor::Servidor;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;

pub const EXTENSION: &str = "starlogs";
const MARCA: &str = "copia";
const VERSION: u32 = 1;
/// Tope por renglón (un personaje con sus imágenes), para no quedarse sin memoria.
const MAXIMO: u64 = 256 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Cabecera {
    starlogs: String,
    version: u32,
    personajes: usize,
    stickers: usize,
    /// El archivo es sólo para pasar las reglas de un servidor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reglas: bool,
}

/// Lo que había en el archivo elegido con «Importar».
pub enum Contenido {
    /// Un solo personaje (.warriors), sin interpretar todavía.
    Personaje(Vec<u8>),
    Copia(Recuperado),
    /// Las reglas de un servidor, sin guardar todavía.
    Reglas(Box<Servidor>),
}

#[derive(Debug, Default, PartialEq)]
pub struct Recuperado {
    pub nuevos: usize,
    /// Personajes que ya estaban, idénticos.
    pub repetidos: usize,
    /// Los que la copia decía tener y no se pudieron leer.
    pub perdidos: usize,
}

fn huella(d: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    d.hash(&mut h);
    h.finish()
}

/// Escribe la copia en `ruta` y devuelve cuántos personajes lleva.
pub fn crear(almacen: &Almacen, ruta: &Path) -> Result<usize, String> {
    let ids: Vec<String> = almacen.personajes().into_iter().rev().map(|r| r.id).collect();
    let stickers = almacen.stickers();
    let cabecera = Cabecera { starlogs: MARCA.into(), version: VERSION, personajes: ids.len(), stickers: stickers.len(), reglas: false };
    let hacer = || -> std::io::Result<()> {
        let mut s = BufWriter::new(File::create(ruta)?);
        serde_json::to_writer(&mut s, &cabecera)?;
        s.write_all(b"\n")?;
        for id in &ids {
            let mut d = almacen.leer(id)?;
            // En JSON un salto de línea sólo puede ser un espacio entre valores.
            d.iter_mut().filter(|b| matches!(b, b'\n' | b'\r')).for_each(|b| *b = b' ');
            write!(s, "p {id} ")?;
            s.write_all(&d)?;
            s.write_all(b"\n")?;
        }
        for r in &stickers {
            writeln!(s, "s {}", STANDARD.encode(fs::read(r)?))?;
        }
        // Las versiones anteriores saltean los renglones que no conocen.
        for v in almacen.servidores() {
            writeln!(s, "v {}", serde_json::to_string(&v)?)?;
        }
        s.into_inner().map_err(|e| e.into_error())?.sync_all()
    };
    hacer().map_err(|e| e.to_string())?;
    Ok(ids.len())
}

/// El archivo con las reglas de un servidor.
pub fn reglas(s: &Servidor) -> Result<Vec<u8>, String> {
    let cabecera = Cabecera { starlogs: MARCA.into(), version: VERSION, personajes: 0, stickers: 0, reglas: true };
    let hacer = || -> serde_json::Result<String> { Ok(format!("{}\nv {}\n", serde_json::to_string(&cabecera)?, serde_json::to_string(s)?)) };
    hacer().map(String::into_bytes).map_err(|e| e.to_string())
}

/// Lee el archivo elegido. Si es una copia, agrega lo que falte: nunca cambia ni reemplaza lo que
/// ya está guardado. Tarda: va fuera del hilo de la interfaz.
pub fn abrir(almacen: &Almacen, ruta: &Path) -> Result<Contenido, String> {
    let mut r = BufReader::new(File::open(ruta).map_err(|e| e.to_string())?);
    let mut linea = Vec::new();
    renglon(&mut r, &mut linea)?;
    let cabecera = match serde_json::from_slice::<Cabecera>(&linea) {
        Ok(c) if c.starlogs == MARCA => c,
        _ => {
            // Un personaje suelto: puede venir en varios renglones si se editó a mano.
            r.take(MAXIMO).read_to_end(&mut linea).map_err(|e| e.to_string())?;
            return Ok(Contenido::Personaje(linea));
        }
    };
    if cabecera.version > VERSION {
        return Err(tr!("La copia es de una versión más nueva de Starlogs. Actualiza la app y prueba de nuevo.").into());
    }
    if cabecera.reglas {
        while renglon(&mut r, &mut linea)? {
            if let Some(mut s) = linea.strip_prefix(b"v ").and_then(|d| serde_json::from_slice::<Servidor>(d).ok()) {
                s.sanear();
                if !s.nombre.is_empty() {
                    return Ok(Contenido::Reglas(Box::new(s)));
                }
            }
        }
        return Err(tr!("El archivo no tiene reglas de ningún servidor.").into());
    }
    let mut estan: HashSet<u64> = almacen.personajes().iter().filter_map(|p| Some(huella(&almacen.leer(&p.id).ok()?))).collect();
    let mut imagenes: HashSet<u64> = almacen.stickers().iter().filter_map(|r| Some(huella(&fs::read(r).ok()?))).collect();
    let mut hecho = Recuperado::default();
    while renglon(&mut r, &mut linea)? {
        if let Some(resto) = linea.strip_prefix(b"p ") {
            let Some(n) = resto.iter().position(|b| *b == b' ') else { continue };
            let (id, datos) = (&resto[..n], &resto[n + 1..]);
            if estan.contains(&huella(datos)) {
                hecho.repetidos += 1;
                continue;
            }
            // Un personaje dañado no impide recuperar el resto.
            let Ok(f) = Ficha::desde_json(datos) else { continue };
            let nueva = huella(&f.a_json()?);
            if estan.contains(&nueva) {
                hecho.repetidos += 1;
                continue;
            }
            // El id es el nombre del archivo: sólo se acepta si tiene la forma de los de la app.
            let id = std::str::from_utf8(id)
                .ok()
                .filter(|i| (1..=40).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
                .filter(|i| !almacen.existe(i))
                .map_or_else(nuevo_id, String::from);
            almacen.guardar(&id, &f)?;
            estan.extend([huella(datos), nueva]);
            hecho.nuevos += 1;
        } else if let Some(d) = linea.strip_prefix(b"s ").and_then(|d| STANDARD.decode(d).ok())
            && !imagenes.contains(&huella(&d))
            && let Ok(i) = Imagen::desde_bytes(&d)
        {
            almacen.agregar_sticker(&i)?;
            imagenes.insert(huella(&d));
        } else if let Some(mut v) = linea.strip_prefix(b"v ").and_then(|d| serde_json::from_slice::<Servidor>(d).ok()) {
            v.sanear();
            almacen.conocer_servidor(&v)?;
        }
    }
    hecho.perdidos = cabecera.personajes.saturating_sub(hecho.nuevos + hecho.repetidos);
    Ok(Contenido::Copia(hecho))
}

/// Lee un renglón sin su salto; `false` al llegar al final.
fn renglon(r: &mut impl BufRead, linea: &mut Vec<u8>) -> Result<bool, String> {
    linea.clear();
    let n = r.take(MAXIMO).read_until(b'\n', linea).map_err(|e| e.to_string())?;
    if n as u64 == MAXIMO {
        return Err(tr!("El archivo es demasiado grande.").into());
    }
    while matches!(linea.last(), Some(b'\n' | b'\r')) {
        linea.pop();
    }
    Ok(n > 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn copia(a: &Almacen, r: &Path) -> Recuperado {
        match abrir(a, r).unwrap() {
            Contenido::Copia(c) => c,
            _ => panic!("no se reconoció la copia"),
        }
    }

    #[test]
    fn reglas_de_un_servidor() {
        let raiz = std::env::temp_dir().join(format!("reglas-prueba-{}", nuevo_id()));
        fs::create_dir_all(&raiz).unwrap();
        let (a, r) = (Almacen::new(raiz.join("a")), raiz.join("r.starlogs"));
        let regla = crate::servidor::Regla { clan: "Clan del Río".into(), stat: "Fuerza".into(), minimo: 2, maximo: 7 };
        let s = Servidor { id: "7-1".into(), version: 3, nombre: "Bosque\nñ".into(), estrellas: 10, reglas: vec![regla], ..Default::default() };
        let d = reglas(&s).unwrap();
        fs::write(&r, &d).unwrap();
        assert!(matches!(abrir(&a, &r).unwrap(), Contenido::Reglas(x) if *x == s));
        // La 0.9.4 no conoce la marca y lo lee como una copia: también agrega el servidor.
        fs::write(&r, String::from_utf8(d.clone()).unwrap().replace(",\"reglas\":true}\nv", "}\nv")).unwrap();
        assert_eq!(copia(&a, &r), Recuperado::default());
        assert_eq!(a.servidores(), [s]);
        // Sin reglas que se puedan leer, avisa.
        fs::write(&r, &d[..d.len() / 2]).unwrap();
        assert!(abrir(&a, &r).is_err());
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn guarda_y_recupera_todo() {
        let raiz = std::env::temp_dir().join(format!("copia-prueba-{}", nuevo_id()));
        let (a, b) = (Almacen::new(raiz.join("a")), Almacen::new(raiz.join("b")));
        let img = Imagen::desde_rgba(40, 30, vec![90; 40 * 30 * 4]).unwrap();
        let ids: Vec<String> = (0..3).map(|_| nuevo_id()).collect();
        for (n, id) in ids.iter().enumerate() {
            let f = Ficha { nombre: format!("Gato {n}\nñ"), retrato: Some(img.clone()), ..Default::default() };
            a.guardar(id, &f).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        a.agregar_sticker(&img).unwrap();
        let bosque = Servidor { id: "7-1".into(), nombre: "Bosque\nñ".into(), estrellas: 10, ..Default::default() };
        a.conocer_servidor(&bosque).unwrap();
        a.conocer_servidor(&bosque).unwrap();
        let r = raiz.join("todo.starlogs");
        assert_eq!(crear(&a, &r).unwrap(), 3);

        // En una instalación vacía vuelve todo, igual y en el mismo orden.
        assert_eq!(copia(&b, &r), Recuperado { nuevos: 3, ..Default::default() });
        let orden = |x: &Almacen| x.personajes().into_iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(orden(&b), orden(&a));
        for id in &ids {
            assert_eq!(a.leer(id).unwrap(), b.leer(id).unwrap());
        }
        assert_eq!(fs::read(&b.stickers()[0]).unwrap(), fs::read(&a.stickers()[0]).unwrap());

        assert_eq!(b.servidores(), [bosque]);

        // Otra vez no duplica nada.
        assert_eq!(copia(&b, &r), Recuperado { repetidos: 3, ..Default::default() });
        assert_eq!((b.personajes().len(), b.stickers().len(), b.servidores().len()), (3, 1, 1));

        // Uno que cambió después de la copia se conserva; el de la copia entra aparte, una sola vez.
        b.guardar(&ids[0], &Ficha { nombre: "Cambiado".into(), ..Default::default() }).unwrap();
        assert_eq!(copia(&b, &r), Recuperado { nuevos: 1, repetidos: 2, perdidos: 0 });
        assert_eq!(b.cargar(&ids[0]).unwrap().nombre, "Cambiado");
        assert_eq!(copia(&b, &r).nuevos, 0);

        // Cortada a la mitad: recupera lo que se puede y lo avisa.
        let d = fs::read(&r).unwrap();
        let corte = d.windows(3).enumerate().filter(|(_, v)| *v == b"\np ").nth(2).unwrap().0 + 60;
        let c = Almacen::new(raiz.join("c"));
        fs::write(&r, &d[..corte]).unwrap();
        assert_eq!(copia(&c, &r), Recuperado { nuevos: 2, repetidos: 0, perdidos: 1 });

        // Un id con forma de ruta no escribe fuera de la carpeta.
        let mala = [&br#"{"starlogs":"copia","version":1,"personajes":1,"stickers":0}"#[..], b"\np ../../fuera {}\n"].concat();
        fs::write(&r, mala).unwrap();
        let e = Almacen::new(raiz.join("e"));
        assert_eq!(copia(&e, &r).nuevos, 1);
        assert!(e.personajes()[0].id.bytes().all(|b| b.is_ascii_digit() || b == b'-'));

        // Un personaje suelto se sigue abriendo, y las versiones viejas rechazan una copia.
        fs::write(&r, Ficha::default().a_json().unwrap()).unwrap();
        assert!(matches!(abrir(&b, &r).unwrap(), Contenido::Personaje(d) if Ficha::desde_json(&d).is_ok()));
        assert!(Ficha::desde_json(&d).is_err());
        fs::remove_dir_all(raiz).unwrap();
    }
}
