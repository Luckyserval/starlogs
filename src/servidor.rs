//! Servidores: una base de reglas para crear personajes (estrellas, puntos, habilidades, y mínimos
//! y máximos de cada estadística según el clan). El personaje lleva una copia de las reglas, así
//! también valen en otro dispositivo; el candado de la ficha las pone y las quita.

use crate::modelo::{ESTRELLAS_NUEVO, Ficha};
use crate::{idioma, tema};
use base64::{Engine, alphabet::Alphabet, engine::{GeneralPurpose, general_purpose::NO_PAD}};
use serde::{Deserialize, Serialize};
use std::io::Read;

/// Entre cuántas estrellas por estadística se puede elegir.
pub const ESTRELLAS: u8 = 5;
pub const MAX_ESTRELLAS: u8 = 10;
pub const MAX_PUNTOS: u32 = MAX_ESTRELLAS as u32 * crate::MAX_STATS as u32;
pub const MAX_HABILIDADES: u32 = 50;
pub const MAX_SERVIDORES: usize = 50;
pub const MAX_REGLAS: usize = 100;
pub const MAX_DONES: usize = 40;
const MAX_NOMBRE: usize = 60;
/// Largo de una habilidad de clan, en caracteres.
const MAX_DON: usize = 400;

/// Entre qué valores va una estadística para los gatos de un clan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Regla {
    /// Vacío: todos los clanes.
    pub clan: String,
    pub stat: String,
    pub minimo: u8,
    pub maximo: u8,
}

impl Default for Regla {
    fn default() -> Self {
        Self { clan: String::new(), stat: String::new(), minimo: 0, maximo: ESTRELLAS }
    }
}

/// La habilidad que reciben los gatos de un clan, como la escribió quien armó el servidor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Don {
    /// Vacío: todos los clanes.
    pub clan: String,
    pub texto: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Servidor {
    pub id: String,
    /// Sube con cada cambio: así se sabe si las reglas que lleva un personaje quedaron viejas.
    pub version: u32,
    pub nombre: String,
    pub estrellas: u8,
    pub puntos: u32,
    /// Cuántas habilidades puede tener un personaje (también 0), si se limitan.
    pub limitar_habilidades: bool,
    pub habilidades: u32,
    pub reglas: Vec<Regla>,
    #[serde(rename = "habilidades_clan")]
    pub dones: Vec<Don>,
}

impl Default for Servidor {
    fn default() -> Self {
        Self { id: String::new(), version: 1, nombre: String::new(), estrellas: ESTRELLAS_NUEVO, puntos: 24, limitar_habilidades: false, habilidades: 5, reglas: vec![], dones: vec![] }
    }
}

/// Comienzo del código con las reglas de un servidor; el número es la versión del formato.
const CODIGO: &str = "SL1";
/// Base64 sin signos que un chat convierta en negrita o cursiva, ni que corten un enlace.
const LETRAS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-+";
/// Lo más que puede ocupar un servidor con todo lleno, con margen.
const MAX_CODIGO: usize = 256 * 1024;

/// Lo que va en el código, sin los nombres de los campos para que sea corto.
type Compacto = (String, u32, String, u8, u32, bool, u32, Vec<(String, String, u8, u8)>, Vec<(String, String)>);

fn base64() -> GeneralPurpose {
    GeneralPurpose::new(&Alphabet::new(LETRAS).expect("64 signos distintos"), NO_PAD)
}

impl Servidor {
    /// Todas las reglas en un código para copiar y pegar: no pasa por internet ni vence. Termina
    /// siempre en «Z», así se nota si se copió a medias.
    pub fn codigo(&self) -> String {
        let s = self.clone();
        let reglas = s.reglas.into_iter().map(|r| (r.clan, r.stat, r.minimo, r.maximo)).collect();
        let dones = s.dones.into_iter().map(|d| (d.clan, d.texto)).collect();
        let c: Compacto = (s.id, s.version, s.nombre, s.estrellas, s.puntos, s.limitar_habilidades, s.habilidades, reglas, dones);
        let json = serde_json::to_vec(&c).unwrap_or_default();
        let mut chico = Vec::new();
        // Leer y escribir en memoria no falla.
        let _ = flate2::read::DeflateEncoder::new(&json[..], flate2::Compression::best()).read_to_end(&mut chico);
        format!("{CODIGO}{}Z", base64().encode(chico))
    }

    /// Las reglas del código que haya en un texto (solo, en un enlace o en medio de un mensaje).
    /// `None` si no hay ninguno; error si está incompleto.
    pub fn de_codigo(texto: &str) -> Option<Result<Servidor, String>> {
        let sirve = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '+';
        let c = texto.split(|c| !sirve(c)).find_map(|p| p.strip_prefix(CODIGO))?;
        let leer = || {
            let chico = base64().decode(c.strip_suffix('Z')?).ok()?;
            let mut json = Vec::new();
            flate2::read::DeflateDecoder::new(&chico[..]).take(MAX_CODIGO as u64).read_to_end(&mut json).ok()?;
            let (id, version, nombre, estrellas, puntos, limitar_habilidades, habilidades, reglas, dones): Compacto = serde_json::from_slice(&json).ok()?;
            let reglas = reglas.into_iter().map(|(clan, stat, minimo, maximo)| Regla { clan, stat, minimo, maximo }).collect();
            let dones = dones.into_iter().map(|(clan, texto)| Don { clan, texto }).collect();
            let mut s = Servidor { id, version, nombre, estrellas, puntos, limitar_habilidades, habilidades, reglas, dones };
            s.sanear();
            (!s.nombre.is_empty()).then_some(s)
        };
        Some(leer().ok_or_else(|| tr!("El enlace está incompleto. Cópialo otra vez, entero.").into()))
    }
}

/// Para comparar clanes y estadísticas sin que importen las mayúsculas ni el idioma de la app.
fn clave(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let conocidos = tema::TEMAS.iter().map(|t| t.nombre).chain(crate::modelo::STATS);
    conocidos.into_iter().find(|es| idioma::en(es).to_lowercase() == s).map_or(s, str::to_lowercase)
}

impl Servidor {
    /// Los datos pueden venir de un archivo ajeno o editado a mano.
    pub fn sanear(&mut self) {
        let corto = |s: &mut String| *s = s.trim().chars().take(MAX_NOMBRE).collect();
        corto(&mut self.id);
        corto(&mut self.nombre);
        self.estrellas = self.estrellas.clamp(ESTRELLAS, MAX_ESTRELLAS);
        self.puntos = self.puntos.clamp(1, MAX_PUNTOS);
        self.habilidades = self.habilidades.min(MAX_HABILIDADES);
        self.reglas.truncate(MAX_REGLAS);
        for r in &mut self.reglas {
            corto(&mut r.clan);
            corto(&mut r.stat);
            r.maximo = r.maximo.min(self.estrellas);
            r.minimo = r.minimo.min(r.maximo);
        }
        self.dones.truncate(MAX_DONES);
        for d in &mut self.dones {
            corto(&mut d.clan);
            // En la ficha cada habilidad es un renglón.
            let t = d.texto.split_whitespace().collect::<Vec<_>>().join(" ");
            d.texto = t.chars().take(MAX_DON).collect();
        }
        self.dones.retain(|d| !d.texto.is_empty());
    }

    /// La habilidad de los gatos de ese clan. La suya le gana a la de todos, y entre iguales vale la última.
    pub fn don(&self, clan: &str) -> Option<&str> {
        let clan = clave(clan);
        let de = |c: &str| self.dones.iter().rev().find(|d| clave(&d.clan) == c);
        de(&clan).or_else(|| de("")).map(|d| d.texto.as_str())
    }

    /// Mínimo y máximo de una estadística para ese clan, si hay una regla. La del clan le gana a la
    /// de todos, y entre iguales vale la última.
    pub fn rango(&self, clan: &str, stat: &str) -> Option<(u8, u8)> {
        let (clan, stat) = (clave(clan), clave(stat));
        let de = |c: &str| self.reglas.iter().rev().find(|r| clave(&r.clan) == c && clave(&r.stat) == stat);
        de(&clan).or_else(|| de("")).map(|r| (r.minimo, r.maximo))
    }
}

/// Qué pasó con las reglas que llegaron en un archivo.
#[derive(Debug, PartialEq)]
pub enum Llegada {
    Nuevo,
    Actualizado,
    /// Ya estaba igual.
    Repetido,
    /// Ya estaba y con otras reglas, que no son más viejas: no se toca.
    Distinto,
    /// No entran más servidores.
    Lleno,
}

/// Suma a la lista un servidor que llegó en un archivo, o le pone sus reglas si son más nuevas.
pub fn recibir(v: &mut Vec<Servidor>, s: &Servidor) -> Llegada {
    let lleno = v.len() >= MAX_SERVIDORES;
    match v.iter_mut().find(|o| o.id == s.id) {
        Some(o) if *o == *s => Llegada::Repetido,
        Some(o) if s.version > o.version => {
            *o = s.clone();
            Llegada::Actualizado
        }
        Some(_) => Llegada::Distinto,
        None if lleno => Llegada::Lleno,
        None => {
            v.push(s.clone());
            Llegada::Nuevo
        }
    }
}

/// Cuántas habilidades hay escritas: una por renglón.
pub fn contar(habilidades: &str) -> u32 {
    habilidades.lines().filter(|l| !l.trim().is_empty()).count() as u32
}

impl Ficha {
    /// Las reglas en vigor: las del servidor, con el candado cerrado.
    pub fn reglas(&self) -> Option<&Servidor> {
        self.servidor.as_ref().filter(|_| self.candado)
    }

    /// Entre qué valores va esa estadística y si lo decide una regla del servidor.
    pub fn rango_stat(&self, i: usize) -> (u8, u8, bool) {
        let regla = self.reglas().zip(self.stats.get(i)).and_then(|(s, st)| s.rango(&self.afiliacion, &st.nombre));
        match regla {
            Some((a, b)) => (a, b, true),
            None => (0, self.estrellas, false),
        }
    }

    /// Cuántas habilidades se pueden escribir, si hay un límite en vigor.
    pub fn tope_habilidades(&self) -> Option<u32> {
        self.reglas().filter(|s| s.limitar_habilidades).map(|s| s.habilidades)
    }

    /// La habilidad que le da su clan en el servidor. Con el candado abierto se puede ocultar.
    pub fn habilidad_clan(&self) -> Option<&str> {
        self.servidor.as_ref().filter(|_| self.candado || self.ver_habilidad_clan)?.don(&self.afiliacion)
    }

    /// Las habilidades como salen en la ficha: la del clan primero y después las escritas.
    pub fn lista_habilidades(&self) -> String {
        self.habilidad_clan().into_iter().chain([self.habilidades.as_str()]).collect::<Vec<_>>().join("\n")
    }

    /// Ajusta la ficha a las reglas en vigor. Devuelve si cambió alguna estadística.
    pub fn aplicar_reglas(&mut self) -> bool {
        if let Some((e, p)) = self.reglas().map(|s| (s.estrellas, s.puntos)) {
            (self.estrellas, self.limite) = (e, p);
        }
        let mut cambio = false;
        for i in 0..self.stats.len() {
            let (a, b, _) = self.rango_stat(i);
            let v = &mut self.stats[i].valor;
            let nuevo = (*v).clamp(a, b);
            cambio |= nuevo != *v;
            *v = nuevo;
        }
        cambio
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn regla(clan: &str, stat: &str, minimo: u8, maximo: u8) -> Regla {
        Regla { clan: clan.into(), stat: stat.into(), minimo, maximo }
    }

    #[test]
    fn recibir_reglas() {
        let s = |id: &str, version, puntos| Servidor { id: id.into(), nombre: "B".into(), version, puntos, ..Default::default() };
        let mut v = vec![];
        for (llega, da) in [
            (s("1", 1, 20), Llegada::Nuevo),
            (s("1", 1, 20), Llegada::Repetido),
            (s("1", 3, 30), Llegada::Actualizado),
            (s("1", 3, 31), Llegada::Distinto),
            (s("1", 2, 20), Llegada::Distinto),
            (s("2", 1, 20), Llegada::Nuevo),
        ] {
            assert_eq!(recibir(&mut v, &llega), da);
        }
        assert_eq!((v.len(), v[0].puntos), (2, 30));
        v = (0..MAX_SERVIDORES).map(|i| s(&i.to_string(), 1, 20)).collect();
        assert_eq!(recibir(&mut v, &s("x", 1, 20)), Llegada::Lleno);
    }

    #[test]
    fn reglas_por_clan_y_candado() {
        let s = Servidor {
            estrellas: 10,
            puntos: 40,
            limitar_habilidades: true,
            habilidades: 2,
            reglas: vec![regla("", "Fuerza", 2, 6), regla("Clan del Trueno", "Fuerza", 4, 8), regla("Clan del Río", "velocidad ", 1, 3)],
            ..Default::default()
        };
        let mut f = Ficha { afiliacion: "clan del trueno".into(), servidor: Some(s), ..Default::default() };
        assert!(f.aplicar_reglas());
        assert_eq!((f.estrellas, f.limite, f.stats[0].valor), (10, 40, 4));
        assert_eq!((f.rango_stat(0), f.rango_stat(1)), ((4, 8, true), (0, 10, false)));
        assert!(!f.poner_stat(0, 10) && f.stats[0].valor == 8);
        assert!(!f.poner_stat(0, 1) && f.stats[0].valor == 4);
        assert!(f.poner_stat(1, 10));
        // Otro clan: rige la regla general y la suya.
        f.afiliacion = "Clan del Río".into();
        assert!(f.aplicar_reglas());
        assert_eq!((f.rango_stat(0), f.stats[1].valor), ((2, 6, true), 3));
        assert_eq!(f.tope_habilidades(), Some(2));
        // Con el candado abierto no hay más límite que las estrellas.
        f.candado = false;
        assert!(f.poner_stat(1, 9) && f.poner_stat(0, 0));
        assert_eq!((f.rango_stat(0), f.tope_habilidades()), ((0, 10, false), None));
        f.candado = true;
        assert!(f.aplicar_reglas() && !f.aplicar_reglas());
        assert_eq!((f.stats[0].valor, f.stats[1].valor), (2, 3));
    }

    #[test]
    fn codigo_de_reglas() {
        let regla = |clan: &str, stat: &str| Regla { clan: clan.into(), stat: stat.into(), minimo: 2, maximo: 7 };
        let mut s = Servidor { id: "1798398598600-0".into(), version: 3, nombre: "Bosque Ñandú 🐾".into(), estrellas: 10, limitar_habilidades: true, ..Default::default() };
        s.reglas = vec![regla("Clan del Trueno", "Fuerza"), regla("", "Nado")];
        s.dones = vec![Don { clan: "Clan del Río".into(), texto: "Buceo: aguanta \"mucho\" bajo el agua".into() }];
        let c = s.codigo();
        println!("{} letras: {c}", c.len());
        assert!(c.len() < 300);
        for t in [c.clone(), format!("  {c}\n"), crate::enlaces::de_reglas(&c), format!("wcsheet://p/{c}/"), format!("mira: {}.", crate::enlaces::de_reglas(&c))] {
            assert_eq!(Servidor::de_codigo(&t), Some(Ok(s.clone())), "{t}");
        }
        // Copiado a medias o con una letra cambiada no entra cualquier cosa.
        for n in 3..c.len() {
            assert!(Servidor::de_codigo(&c[..n]).unwrap().is_err(), "{n}");
        }
        for t in ["", "hola", "SL", "https://luckyserval.github.io/starlogs/#0z1f5xqlf0xjavcg"] {
            assert_eq!(Servidor::de_codigo(t), None);
        }
        // Con todo lleno también va y vuelve.
        s.reglas = (0..MAX_REGLAS).map(|i| regla(&format!("Clan {i} {}", "x".repeat(50)), &format!("Stat {i}"))).collect();
        s.dones = (0..MAX_DONES).map(|i| Don { clan: format!("Clan {i}"), texto: format!("{i}{}", "🐾".repeat(MAX_DON - 3)) }).collect();
        assert_eq!(Servidor::de_codigo(&s.codigo()), Some(Ok(s)));
    }

    #[test]
    fn habilidad_de_clan() {
        let don = |clan: &str, texto: &str| Don { clan: clan.into(), texto: texto.into() };
        let mut s = Servidor { dones: vec![don("Clan del Trueno", " Salto:\n alto "), don("", "Valor"), don("Clan del Río", "  ")], ..Default::default() };
        s.sanear();
        assert_eq!(s.dones, [don("Clan del Trueno", "Salto: alto"), don("", "Valor")]);
        assert_eq!((s.don(idioma::en("Clan del Trueno")), s.don("Clan del Río")), (Some("Salto: alto"), Some("Valor")));
        s.limitar_habilidades = true;
        s.habilidades = 1;
        let mut f = Ficha { afiliacion: "clan del trueno".into(), habilidades: "Rastreo".into(), servidor: Some(s), ..Default::default() };
        assert_eq!(f.lista_habilidades(), "Salto: alto\nRastreo");
        // Con el candado cerrado no se puede ocultar.
        f.ver_habilidad_clan = false;
        assert!(f.habilidad_clan().is_some());
        f.candado = false;
        assert_eq!(f.lista_habilidades(), "Rastreo");
        let g = Ficha::desde_json(&f.a_json().unwrap()).unwrap();
        assert!(!g.ver_habilidad_clan && g.servidor.unwrap().dones.len() == 2);
        // Las reglas de la 0.9.4 no traen habilidades de clan.
        assert!(serde_json::from_str::<Servidor>("{}").unwrap().dones.is_empty());
        assert!(Ficha::desde_json(b"{}").unwrap().ver_habilidad_clan);
    }

    #[test]
    fn reglas_en_otro_idioma() {
        let s = Servidor { reglas: vec![regla("Clan del Trueno", "Fuerza", 2, 4)], ..Default::default() };
        assert_eq!(s.rango(idioma::en("Clan del Trueno"), idioma::en("Fuerza")), Some((2, 4)));
        assert_eq!(s.rango("Clan inventado", "Fuerza"), None);
    }

    #[test]
    fn viaja_con_el_personaje_y_se_sanea() {
        let s = Servidor { id: "1-0".into(), nombre: "Bosque".into(), estrellas: 200, puntos: 0, habilidades: 9000, reglas: vec![regla("", "Caza", 9, 3)], ..Default::default() };
        let f = Ficha { servidor: Some(s), estrellas: 0, ..Default::default() };
        let g = Ficha::desde_json(&f.a_json().unwrap()).unwrap();
        let s = g.servidor.as_ref().unwrap();
        assert_eq!((s.estrellas, s.puntos, s.habilidades, g.estrellas), (10, 1, MAX_HABILIDADES, 10));
        assert_eq!(s.reglas[0], regla("", "Caza", 3, 3));
        // Los archivos de antes: cinco estrellas y sin servidor.
        let v = Ficha::desde_json(br#"{"stats":[{"nombre":"Caza","valor":9}]}"#).unwrap();
        assert_eq!((v.estrellas, v.stats[0].valor, v.servidor.is_none()), (5, 5, true));
        assert_eq!(contar("Uno\n\n  \nDos: x\n"), 2);
    }
}
