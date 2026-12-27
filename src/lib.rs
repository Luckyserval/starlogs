//! Starlogs - tu bitácora de rol: fichas, familia e historia de tus personajes de rol de Warrior Cats.
//!
//! La interfaz (Slint, render por software) sólo se redibuja cuando algo cambia; la ficha la
//! dibuja `dibujo` y se muestra como una imagen, la misma que luego se exporta.

#[macro_use]
mod idioma;
mod actualizar;
mod almacen;
mod avisos;
mod dibujo;
mod enlaces;
mod copia;
mod exportar;
mod fiestas;
mod modelo;
mod novedades;
mod plataforma;
mod servidor;
mod sorpresa;
mod tema;
mod texto;
mod ventana;

#[cfg(target_os = "android")]
pub use plataforma::android_main;

use almacen::{Ajustes, Almacen, Resumen};
use dibujo::{Capas, patron::TODOS as PATRONES};
use plataforma::Pedido;
use servidor::{Don, ESTRELLAS, Llegada, MAX_ESTRELLAS, Regla, Servidor};
use modelo::{COLORES, Enfermedad, Familiar, Ficha, FuentePropia, Imagen, PAPEL, Stat, Sticker, Suceso};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    time::{Duration, Instant},
};
use texto::Fuentes;

slint::include_modules!();

/// Versión de prueba (`--features prueba`): convive con la normal sin tocar sus datos.
const PRUEBA: bool = cfg!(feature = "prueba");
/// Título de la ventana; también sirve para encontrarla cuando llega un enlace con la app abierta.
const TITULO: &str = if PRUEBA { "Starlogs (prueba)" } else { "Starlogs - tu bitácora de rol" };
/// Carpeta de datos de la app.
const CARPETA: &str = if PRUEBA { "Starlogs-prueba" } else { "Starlogs" };

pub const MAX_STATS: usize = 14;
const PAG_STATS: i32 = 2;
/// Contacto del autor, en Configuración.
const DISCORD_USUARIO: &str = "luckyserval";
const DISCORD_SERVIDOR: &str = "https://discord.gg/p47XUvuVHE";
const PAG_ARBOL: i32 = 8;
/// Índice de la rueda de color para el fondo del árbol: va después de los colores de la ficha.
const COLOR_ARBOL: usize = COLORES.len();
const PAG_ESTILO: i32 = 10;
const EMOJIS: &[&str] = &[
    "🐾", "🐱", "🐈", "🦋", "🍃", "🌿", "🍂", "🌲", "☘️", "🍀", "🌻", "🌸", "🍄", "🌙", "🌕", "⭐", "✨", "☀️", "⚡", "🔥",
    "🌊", "❄️", "🧊", "🌧️", "🌨️", "⛈️", "🌩️", "🩸", "💀", "🐭", "🐦", "🐟", "🐿️", "🐇", "🦅", "🕷️", "🦂", "🦴", "🪶", "🪽",
    "❤️", "💔", "👑", "⚔️", "🎀",
];

/// Algo que se confirma antes de hacerlo.
enum Pendiente {
    /// Id del personaje.
    Personaje(String),
    /// Fila de la estadística.
    Stat(usize),
    /// Subir un personaje (el archivo .warriors) para compartirlo con un enlace.
    Subir(Vec<u8>),
    /// Agregar el servidor que llegó por un enlace.
    Reglas(Box<Servidor>),
    /// Guardar el personaje que llegó por un enlace.
    Importar(Box<Ficha>),
    /// Gato del árbol genealógico, por su fila.
    Familiar(usize),
    /// Suceso de la línea temporal, por su fila.
    Suceso(usize),
    /// Enfermedad de la página Apariencia, por su fila.
    Enfermedad(usize),
    /// Servidor de «Añadir servidor», por su id.
    Servidor(String),
    /// Bajar e instalar la versión nueva que se encontró al abrir.
    Actualizar,
}

struct Estado {
    ficha: Ficha,
    fuentes: Fuentes,
    capas: Option<Capas>,
    ancho_px: u32,
    /// Personaje abierto; su archivo se crea recién con el primer cambio.
    id: String,
    sucia: bool,
    /// Lo que espera la respuesta del diálogo de confirmación.
    pendiente: Option<Pendiente>,
    almacen: Almacen,
    ajustes: Ajustes,
    servidores: Vec<Servidor>,
    /// El servidor que se está creando o cambiando, y sus reglas en la ventana.
    borrador: Servidor,
    reglas: Rc<VecModel<ReglaFila>>,
    dones: Rc<VecModel<DonFila>>,
    mis_stickers: Vec<PathBuf>,
    /// Índice en EMOJIS de cada emoji que se muestra.
    emojis: Vec<usize>,
    miniaturas: Rc<VecModel<slint::Image>>,
    /// Capturas del reporte que se está escribiendo, en JPEG, y sus miniaturas.
    capturas: Vec<Vec<u8>>,
    capturas_mini: Rc<VecModel<slint::Image>>,
    personajes: Rc<VecModel<PersonajeFila>>,
    stickers: Rc<VecModel<StickerFila>>,
    stats: Rc<VecModel<StatFila>>,
    colores: Rc<VecModel<ColorFila>>,
    banners: Rc<VecModel<BannerFila>>,
    partes: Rc<VecModel<ParteFila>>,
    familia: Rc<VecModel<FamiliarFila>>,
    sucesos: Rc<VecModel<SucesoFila>>,
    /// Nombre de cada enfermedad, para la lista de Apariencia.
    enfermedades: Rc<VecModel<SharedString>>,
    /// Lo que muestra la cámara del árbol: trozo del lienzo `[x, y, ancho, alto]` y px reales por unidad.
    camara: Option<([f32; 4], f32)>,
    /// Lo que tiene dibujado la imagen del árbol; `None` si hay que volver a dibujarla.
    arbol_hecho: Option<([f32; 4], f32)>,
    patrones: Rc<VecModel<BannerFila>>,
    /// Con qué se dibujaron las muestras de los patrones: papel, colores del clan y patrón elegido.
    patrones_de: Option<([u32; 3], String)>,
    /// Id del gato que se arrastra: el árbol se dibuja sin él y su recuadro va suelto encima.
    arrastre: Option<u32>,
    /// Id de cada opción de las dos listas de padres del gato elegido.
    padres: [Vec<Option<u32>>; 2],
    /// Gatos quitados del árbol, para devolverlos con Ctrl+Z (el último, al final).
    quitados: Vec<modelo::Quitado>,
    /// Ids de los personajes, del último que se tocó al más viejo.
    recientes: Vec<String>,
    /// Última pestaña de edición del personaje abierto.
    pagina: i32,
    /// Con el asistente abierto: el personaje al que se vuelve si no se escribió nada.
    antes: Option<String>,
}

struct Ctx {
    app: slint::Weak<App>,
    e: RefCell<Estado>,
    /// El próximo dibujo de la ficha, si ya hay uno pedido.
    dibujar: Timer,
    /// Cuánto tardó el último dibujo y cuándo terminó.
    costo: Cell<Duration>,
    fin: Cell<Instant>,
    /// Guarda el personaje cuando se deja de editar.
    guardado: Timer,
    /// Espera a que la ventana termine de cambiar de tamaño.
    vista: Timer,
    /// El próximo dibujo del árbol, mientras se arrastra un recuadro.
    arbol: Timer,
}

type C = Rc<Ctx>;

thread_local! {
    /// Para volver al contexto desde lo que termina en otro hilo.
    static CTX: RefCell<std::rc::Weak<Ctx>> = const { RefCell::new(std::rc::Weak::new()) };
}

fn fila(s: &Sticker) -> StickerFila {
    StickerFila { x: s.x, y: s.y, ancho: s.ancho, alto: s.alto() }
}

fn fila_familiar(g: &Familiar, tema: &str) -> FamiliarFila {
    let imagen = match &g.imagen {
        Some(i) => i.miniatura(80).map(|m| a_slint(&m.pix)),
        None => dibujo::emblema(tema, 80).map(|p| a_slint(&p)),
    };
    FamiliarFila { x: g.x, y: g.y, nombre: nombre_o_nada(&g.nombre).into(), macho: g.macho, imagen: imagen.unwrap_or_default() }
}

fn fila_suceso(s: &Suceso) -> SucesoFila {
    SucesoFila { cuando: s.cuando.trim().into(), titulo: s.titulo.trim().into() }
}

fn nombre_o_nada(n: &str) -> String {
    let n = n.trim();
    if n.is_empty() { tr!("Sin nombre").into() } else { n.into() }
}

/// Un lugar libre para un recuadro nuevo, lo más cerca posible de `(cx, cy)` (lo que se está mirando).
fn lugar_libre(arbol: &[Familiar], (cx, cy): (f32, f32)) -> (f32, f32) {
    use modelo::{CAJA_ALTO, CAJA_ANCHO};
    let mut lugares: Vec<(f32, f32)> =
        (-5..=5).flat_map(|fila| (-7..=7).map(move |col| (col as f32 * 197.0, fila as f32 * 247.0))).collect();
    lugares.sort_by(|a, b| (a.0.abs() + a.1.abs() * 1.4).total_cmp(&(b.0.abs() + b.1.abs() * 1.4)));
    let libre = |&(x, y): &(f32, f32)| {
        arbol.iter().all(|g| (g.x - x).abs() >= CAJA_ANCHO + 10.0 || (g.y - y).abs() >= CAJA_ALTO + 10.0)
    };
    let (x, y) = lugares.into_iter().map(|(x, y)| (cx + x, cy + y)).find(libre).unwrap_or_else(|| {
        let n = arbol.len() as f32;
        (cx + (n % 6.0) * 26.0, cy + (n % 6.0) * 26.0)
    });
    modelo::dentro(x, y)
}

fn color(c: u32) -> slint::Color {
    slint::Color::from_argb_encoded(0xff00_0000 | c)
}

fn a_slint(p: &tiny_skia::Pixmap) -> slint::Image {
    slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(p.data(), p.width(), p.height()))
}

fn fila_personaje(r: &Resumen, actual: &str) -> PersonajeFila {
    let detalle = [r.rango.trim(), r.afiliacion.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let imagen = match &r.mini {
        Some(m) => a_slint(&m.pix),
        None => dibujo::emblema(&r.tema, 88).map(|p| a_slint(&p)).unwrap_or_default(),
    };
    PersonajeFila {
        id: (&r.id).into(),
        nombre: if r.nombre.trim().is_empty() { tr!("Sin nombre").into() } else { r.nombre.trim().into() },
        detalle: detalle.join(" · ").into(),
        imagen,
        actual: r.id == actual,
    }
}

fn filas_stats(f: &Ficha) -> Vec<StatFila> {
    let fila = |(i, s): (usize, &Stat)| {
        let (minimo, maximo, fija) = f.rango_stat(i);
        StatFila { nombre: (&s.nombre).into(), valor: s.valor as i32, minimo: minimo as i32, maximo: maximo as i32, fija }
    };
    f.stats.iter().enumerate().map(fila).collect()
}

fn fila_regla(r: &Regla) -> ReglaFila {
    let clan = if r.clan.is_empty() { tr!("Todos los clanes").into() } else { (&r.clan).into() };
    ReglaFila { clan, stat: (&r.stat).into(), minimo: r.minimo as i32, maximo: r.maximo as i32 }
}

fn fila_don(d: &Don) -> DonFila {
    let clan = if d.clan.is_empty() { tr!("Todos los clanes").into() } else { (&d.clan).into() };
    DonFila { clan, texto: (&d.texto).into() }
}

/// Resumen de las reglas de un servidor, para la lista.
fn detalle_servidor(s: &Servidor) -> String {
    let mut v = vec![tr!("{} estrellas", s.estrellas), tr!("{} puntos", s.puntos)];
    if s.limitar_habilidades {
        v.push(tr!("Habilidades: {}", s.habilidades));
    }
    if !s.reglas.is_empty() {
        v.push(tr!("Reglas: {}", s.reglas.len()));
    }
    if !s.dones.is_empty() {
        v.push(tr!("Habilidades de clan: {}", s.dones.len()));
    }
    v.join(" · ")
}

/// Páginas de la ventana que edita Rust. De `IDENTIDAD` a `ESTILO` son las del personaje.
const PAG_PERSONAJES: i32 = 0;
const PAG_IDENTIDAD: i32 = 1;
const PAG_INICIO: i32 = 12;
/// Cuántos personajes muestra Inicio, sin contar el abierto.
const RECIENTES: usize = 6;

impl Ctx {
    fn app(&self) -> App {
        self.app.unwrap()
    }

    fn pedir_confirmacion(&self, cosa: Pendiente, titulo: &str, texto: &str) {
        let boton = match cosa {
            Pendiente::Personaje(_) | Pendiente::Stat(_) | Pendiente::Suceso(_) | Pendiente::Enfermedad(_) | Pendiente::Servidor(_) => tr!("Borrar"),
            Pendiente::Familiar(_) => tr!("Quitar"),
            Pendiente::Subir(_) => tr!("Crear enlace"),
            Pendiente::Importar(_) | Pendiente::Reglas(_) => tr!("Importar"),
            Pendiente::Actualizar => tr!("Descargar e instalar"),
        };
        self.e.borrow_mut().pendiente = Some(cosa);
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_confirmar_titulo(titulo.into());
        d.set_confirmar_texto(texto.into());
        d.set_confirmar_boton(boton.into());
        d.set_ver_confirmar(true);
    }

    fn aviso(&self, r: Result<String, String>) {
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_aviso_error(r.is_err());
        d.set_aviso(r.unwrap_or_else(|e| e).into());
    }

    /// Pasa los campos de la interfaz al modelo.
    fn leer(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let f = &mut self.e.borrow_mut().ficha;
        f.nombre = d.get_nombre().into();
        f.afiliacion = d.get_afiliacion().into();
        f.rango = d.get_rango().into();
        f.frase = d.get_frase().into();
        f.raza = d.get_raza().into();
        f.lunas = d.get_lunas().into();
        f.ver_lunas = d.get_ver_lunas();
        f.sexo = d.get_sexo().into();
        f.habilidades = d.get_habilidades().into();
        f.debilidades = d.get_debilidades().into();
        f.gustos = d.get_gustos().into();
        f.disgustos = d.get_disgustos().into();
        f.personalidad = d.get_personalidad().into();
        f.altura = d.get_altura().into();
        f.peso = d.get_peso().into();
        f.apariencia = d.get_apariencia().into();
        f.historia = d.get_historia().into();
        if f.papel_oscuro != d.get_papel_oscuro() {
            f.papel_oscuro = !f.papel_oscuro;
            f.colores[PAPEL] = None; // si no, el interruptor no tendría efecto
        }
        f.banner_encuadre = d.get_banner_encuadre().clamp(0.0, 100.0);
        f.banner_sombra = d.get_banner_sombra();
        f.banner_y = Some(d.get_banner_y().clamp(0.0, 100.0));
        let (z0, z1) = modelo::zoom_banner(f.banner_relleno);
        f.banner_zoom = d.get_banner_zoom().clamp(z0, z1);
        f.retrato_zoom = d.get_retrato_zoom().clamp(modelo::ZOOM_MIN, modelo::ZOOM_MAX);
        f.retrato_x = d.get_retrato_x().clamp(0.0, 100.0);
        f.retrato_y = d.get_retrato_y().clamp(0.0, 100.0);
        f.fuente_nombre = d.get_fuente_nombre().into();
        f.fuente_titulos = d.get_fuente_titulos().into();
        f.fuente_texto = d.get_fuente_texto().into();
        f.tam_texto = d.get_tam_texto().clamp(14, 34) as u32;
        f.marca = d.get_marca();
        f.dueno = d.get_dueno().into();
    }

    /// Pasa el modelo completo a la interfaz (al abrir o crear).
    fn mostrar(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        {
            let mut e = self.e.borrow_mut();
            let Estado { ficha: f, fuentes, .. } = &mut *e;
            for p in &f.fuentes_propias {
                let _ = fuentes.agregar(&p.nombre, &p.datos);
            }
            d.set_nombre((&f.nombre).into());
            d.set_afiliacion((&f.afiliacion).into());
            d.set_rango((&f.rango).into());
            d.set_frase((&f.frase).into());
            d.set_raza((&f.raza).into());
            d.set_lunas((&f.lunas).into());
            d.set_ver_lunas(f.ver_lunas);
            d.set_sexo((&f.sexo).into());
            d.set_habilidades((&f.habilidades).into());
            d.set_debilidades((&f.debilidades).into());
            d.set_gustos((&f.gustos).into());
            d.set_disgustos((&f.disgustos).into());
            d.set_personalidad((&f.personalidad).into());
            d.set_altura((&f.altura).into());
            d.set_peso((&f.peso).into());
            d.set_apariencia((&f.apariencia).into());
            d.set_historia((&f.historia).into());
            d.set_papel_oscuro(f.papel_oscuro);
            d.set_banner_encuadre(f.banner_encuadre);
            d.set_banner_sombra(f.banner_sombra);
            d.set_banner_y(f.banner_alto());
            d.set_banner_zoom(f.banner_zoom);
            d.set_banner_relleno(f.banner_relleno as i32);
            d.set_fuente_nombre((&f.fuente_nombre).into());
            d.set_fuente_titulos((&f.fuente_titulos).into());
            d.set_fuente_texto((&f.fuente_texto).into());
            d.set_tam_texto(f.tam_texto as i32);
            d.set_marca(f.marca);
            d.set_dueno((&f.dueno).into());
            d.set_tiene_retrato(f.retrato.is_some());
        }
        self.mostrar_retrato();
        self.mostrar_fuentes();
        self.mostrar_tema();
        self.mostrar_stats();
        self.mostrar_servidor();
        self.mostrar_stickers(-1);
        self.mostrar_partes();
        self.mostrar_familia(-1);
        self.mostrar_sucesos(-1);
        self.mostrar_enfermedades(-1);
        self.e.borrow_mut().arrastre = None;
        d.set_arrastrando(-1);
        d.set_arbol_trazos(SharedString::new());
        // Cada personaje abre su árbol con todos los gatos a la vista (casi exacto: el tamaño
        // de la pantalla lo sabe la interfaz; «Encuadrar» lo deja justo).
        let [x, y, w, h] = dibujo::arbol::encuadre(&self.e.borrow().ficha);
        d.set_camara_zoom((modelo::ARBOL_ANCHO / w).min(modelo::ARBOL_ALTO / h).clamp(0.1, 6.0));
        d.set_camara_x(x + w / 2.0);
        d.set_camara_y(y + h / 2.0);
        self.e.borrow_mut().arbol_hecho = None;
        self.redibujar();
    }

    /// Si el personaje abierto ya tiene su archivo (uno nuevo no lo tiene hasta que se escribe algo).
    fn esta_guardado(&self) -> bool {
        let e = self.e.borrow();
        e.personajes.iter().any(|p| p.id == e.id)
    }

    /// Lleva a Inicio el personaje abierto, dónde se dejó y los demás, del más reciente al más viejo.
    fn mostrar_inicio(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_continua(self.esta_guardado());
        let e = self.e.borrow();
        let yo = fila_personaje(&Resumen { id: e.id.clone(), ..(&e.ficha).into() }, &e.id);
        let foto = match &e.ficha.retrato {
            Some(r) => r.miniatura(420).map(|m| a_slint(&m.pix)),
            None => dibujo::emblema(&e.ficha.tema, 300).map(|p| a_slint(&p)),
        };
        d.set_inicio_foto(foto.unwrap_or_default());
        d.set_inicio_nombre(yo.nombre);
        d.set_inicio_detalle(yo.detalle);
        d.set_inicio_pagina(e.pagina);
        let otros = e.recientes.iter().filter(|id| **id != e.id).filter_map(|id| e.personajes.iter().find(|p| p.id == id.as_str()));
        d.set_recientes(ModelRc::new(VecModel::from(otros.take(RECIENTES).collect::<Vec<_>>())));
    }

    /// Quita un gato del árbol; queda anotado para devolverlo con Ctrl+Z.
    fn quitar_familiar(self: &C, fila: usize) {
        let nombre = {
            let mut e = self.e.borrow_mut();
            let Some(q) = e.ficha.quitar_familiar(fila) else { return };
            let nombre = nombre_o_nada(&q.gato.nombre);
            e.quitados.push(q);
            e.arrastre = None;
            nombre
        };
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_arrastrando(-1);
        d.set_arbol_trazos(SharedString::new());
        self.cambio_arbol(-1);
        if !plataforma::MOVIL {
            self.aviso(Ok(tr!("{} ya no está en el árbol. Ctrl+Z lo devuelve.", nombre)));
        }
    }

    /// Recuadros del árbol y el gato elegido.
    fn mostrar_familia(&self, elegido: i32) {
        let e = self.e.borrow();
        let filas: Vec<_> = e.ficha.arbol.iter().map(|g| fila_familiar(g, &e.ficha.tema)).collect();
        // Fila por fila: vaciar la lista achica la página un instante y la hace saltar.
        for (n, fila) in filas.iter().enumerate() {
            if n < e.familia.row_count() {
                e.familia.set_row_data(n, fila.clone());
            } else {
                e.familia.push(fila.clone());
            }
        }
        while e.familia.row_count() > filas.len() {
            e.familia.remove(e.familia.row_count() - 1);
        }
        drop(e);
        self.mostrar_encuadre();
        self.mostrar_familiar(elegido);
    }

    /// Lo que hay que mirar para ver a todos los gatos (para la vista previa y «Encuadrar»).
    fn mostrar_encuadre(&self) {
        let [x, y, w, h] = dibujo::arbol::encuadre(&self.e.borrow().ficha);
        let app = self.app();
        let d = app.global::<Datos>();
        (d.set_encuadre_x(x), d.set_encuadre_y(y), d.set_encuadre_w(w), d.set_encuadre_h(h));
    }

    /// Lleva a la página del árbol los datos del gato elegido; -1 para ninguno.
    fn mostrar_familiar(&self, i: i32) {
        let app = self.app();
        let d = app.global::<Datos>();
        let mut e = self.e.borrow_mut();
        let Some(g) = e.ficha.arbol.get(i.max(0) as usize).filter(|_| i >= 0).cloned() else {
            d.set_familiar(-1);
            return;
        };
        // Cada lista empieza con «Ninguno» y sigue con los gatos que no están ya en la otra.
        let suyos = g.padres();
        let listas = [0, 1].map(|lugar| -> (Vec<Option<u32>>, Vec<SharedString>) {
            let otros = e.ficha.arbol.iter().filter(|o| o.id != g.id && (suyos[lugar] == Some(o.id) || !suyos.contains(&Some(o.id))));
            std::iter::once((None, tr!("Ninguno").into()))
                .chain(otros.map(|o| (Some(o.id), nombre_o_nada(&o.nombre).into())))
                .unzip()
        });
        let nombre = |lugar: usize| {
            let (ids, nombres) = &listas[lugar];
            nombres[ids.iter().position(|o| *o == suyos[lugar]).unwrap_or(0)].clone()
        };
        d.set_padre_1(nombre(0));
        d.set_padre_2(nombre(1));
        d.set_con_padre_1(suyos[0].is_some());
        d.set_con_padre_2(suyos[1].is_some());
        d.set_padres_iguales(e.ficha.padres_iguales(&g));
        d.set_adoptivo_1(g.adoptivos[0]);
        d.set_adoptivo_2(g.adoptivos[1]);
        let nombres: Vec<ModelRc<SharedString>> = listas.iter().map(|l| ModelRc::new(VecModel::from(l.1.clone()))).collect();
        d.set_padres(ModelRc::new(VecModel::from(nombres)));
        e.padres = listas.map(|l| l.0);
        drop(e);
        d.set_familiar_nombre((&g.nombre).into());
        d.set_familiar_macho(g.macho);
        d.set_familiar_con_imagen(g.imagen.is_some());
        d.set_familiar(i);
    }

    /// Dibuja lo que ve la cámara del árbol (con un margen, para poder moverla sin redibujar
    /// a cada paso), salvo que la imagen que ya hay alcance.
    fn dibujar_arbol(&self) {
        self.mostrar_patrones();
        let hecho = {
            let mut e = self.e.borrow_mut();
            let Estado { ficha, fuentes, camara, arbol_hecho, arrastre, .. } = &mut *e;
            let Some(([x, y, w, h], esc)) = *camara else { return };
            // El papel no tiene bordes: se dibuja todo lo visible.
            let (x0, y0, x1, y1) = (x, y, x + w, y + h);
            let alcanza = |&([hx, hy, hw, hh], he): &([f32; 4], f32)| {
                hx <= x0 + 0.5 && hy <= y0 + 0.5 && hx + hw >= x1 - 0.5 && hy + hh >= y1 - 0.5 && he >= esc * 0.85 && he <= esc * 1.25
            };
            if arbol_hecho.as_ref().is_some_and(alcanza) {
                return;
            }
            let r = if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
                // Medio cuadro de margen a cada lado.
                let (mx, my) = (w * 0.5, h * 0.5);
                let (rx, ry, rw, rh) = (x0 - mx, y0 - my, w + 2.0 * mx, h + 2.0 * my);
                // Muy de cerca, mejor un poco menos nítido que una imagen enorme.
                let tope = (6.0e6 / (rw * rh)).sqrt().min(4096.0 / rw.max(rh));
                dibujo::arbol::vista(ficha, fuentes, [rx, ry, rw, rh], esc.min(tope), *arrastre).map(|p| (p, [rx, ry, rw, rh]))
            } else {
                None
            };
            *arbol_hecho = Some((r.as_ref().map_or([x, y, w, h], |r| r.1), esc));
            r
        };
        let app = self.app();
        let d = app.global::<Datos>();
        match hecho {
            Some((pm, [x, y, w, h])) => {
                d.set_arbol_vista(a_slint(&pm));
                d.set_arbol_texto(color(dibujo::arbol::texto(&self.e.borrow().ficha)));
                (d.set_arbol_x(x), d.set_arbol_y(y), d.set_arbol_w(w), d.set_arbol_h(h));
            }
            None => d.set_arbol_vista(Default::default()),
        }
    }

    /// Como `pedir_dibujo`, para el árbol: mientras se arrastra, sin encadenar un dibujo tras otro.
    fn pedir_arbol(self: &C) {
        self.e.borrow_mut().arbol_hecho = None;
        self.programar_arbol();
    }

    fn programar_arbol(self: &C) {
        if !self.arbol.running() {
            let c = self.clone();
            self.arbol.start(TimerMode::SingleShot, Duration::from_millis(16), move || c.dibujar_arbol());
        }
    }

    /// Cambio en el árbol: se guarda y se vuelve a dibujar.
    fn cambio_arbol(self: &C, elegido: i32) {
        self.e.borrow_mut().ficha.sanear_arbol();
        self.mostrar_familia(elegido);
        self.marcar();
        self.pedir_arbol();
    }

    fn agregar_familiar(self: &C, mut g: Familiar) {
        let centro = {
            let app = self.app();
            let d = app.global::<Datos>();
            (d.get_camara_x(), d.get_camara_y())
        };
        // Los ids de los quitados no se repiten: podrían volver.
        let usado = self.e.borrow().quitados.iter().map(|q| q.gato.id + 1).max().unwrap_or(1);
        let n = {
            let f = &mut self.e.borrow_mut().ficha;
            if f.arbol.len() >= modelo::MAX_FAMILIARES {
                None
            } else {
                g.id = f.id_familiar().max(usado);
                (g.x, g.y) = lugar_libre(&f.arbol, centro);
                f.arbol.push(g);
                Some(f.arbol.len() as i32 - 1)
            }
        };
        match n {
            Some(n) => {
                self.cambio_arbol(n);
                self.aviso(Ok(tr!("Arrastra el recuadro para ubicarlo y elige si es macho o hembra").into()));
            }
            None => self.aviso(Err(tr!("El árbol admite hasta {} gatos", modelo::MAX_FAMILIARES))),
        }
    }

    fn mostrar_sucesos(&self, elegido: i32) {
        let e = self.e.borrow();
        e.sucesos.set_vec(e.ficha.sucesos.iter().map(fila_suceso).collect::<Vec<_>>());
        drop(e);
        self.mostrar_suceso(elegido);
    }

    /// Abre un suceso de la línea temporal para escribirlo; -1 los cierra.
    fn mostrar_suceso(&self, i: i32) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        match e.ficha.sucesos.get(i.max(0) as usize).filter(|_| i >= 0) {
            Some(s) => {
                d.set_suceso_cuando((&s.cuando).into());
                d.set_suceso_titulo((&s.titulo).into());
                d.set_suceso_texto((&s.texto).into());
                d.set_suceso(i);
            }
            None => d.set_suceso(-1),
        }
    }

    /// La lista de enfermedades y la que está abierta para escribirla; -1 las cierra.
    fn mostrar_enfermedades(&self, elegida: i32) {
        let e = self.e.borrow();
        e.enfermedades.set_vec(e.ficha.enfermedades.iter().map(|x| x.nombre.trim().into()).collect::<Vec<SharedString>>());
        drop(e);
        self.mostrar_enfermedad(elegida);
    }

    fn mostrar_enfermedad(&self, i: i32) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        match e.ficha.enfermedades.get(i.max(0) as usize).filter(|_| i >= 0) {
            Some(x) => {
                d.set_enfermedad_nombre((&x.nombre).into());
                d.set_enfermedad_sintomas((&x.sintomas).into());
                d.set_enfermedad(i);
            }
            None => d.set_enfermedad(-1),
        }
    }

    fn mostrar_fuentes(&self) {
        let nombres: Vec<SharedString> = self.e.borrow().fuentes.nombres().iter().map(Into::into).collect();
        self.app().global::<Datos>().set_fuentes(ModelRc::new(VecModel::from(nombres)));
    }

    fn mostrar_tema(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        d.set_tema(tr!(tema::buscar(&e.ficha.tema).nombre).into());
        drop(e);
        self.mostrar_color();
    }

    /// Muestras de los seis colores.
    fn mostrar_colores(&self) {
        let e = self.e.borrow();
        let filas = dibujo::paleta(&e.ficha).into_iter().zip(COLORES).zip(e.ficha.colores).map(|((c, nombre), propio)| {
            ColorFila { nombre: tr!(nombre).into(), valor: color(c), propio: propio.is_some() }
        });
        let (filas, m) = (filas.collect::<Vec<_>>(), e.colores.clone());
        drop(e);
        // Fila por fila: rehacer la lista cortaría el arrastre en curso.
        if m.row_count() == filas.len() {
            for (i, f) in filas.into_iter().enumerate() {
                if m.row_data(i).as_ref() != Some(&f) {
                    m.set_row_data(i, f);
                }
            }
        } else {
            m.set_vec(filas);
        }
    }

    /// Lleva la rueda, el brillo y el código al color elegido.
    fn mostrar_color(&self) {
        self.mostrar_colores();
        let app = self.app();
        let d = app.global::<Datos>();
        let c = match self.color_elegido() {
            COLOR_ARBOL => dibujo::arbol::papel(&self.e.borrow().ficha),
            i => dibujo::paleta(&self.e.borrow().ficha)[i],
        };
        let [h, s, v] = tema::a_hsv(c);
        d.set_color_tono(h);
        d.set_color_saturacion(s);
        d.set_color_brillo(v * 100.0);
        d.set_color_hex(format!("#{c:06X}").into());
    }

    fn color_elegido(&self) -> usize {
        (self.app().global::<Datos>().get_color_elegido().max(0) as usize).min(COLOR_ARBOL)
    }

    /// Aplica un color a la ficha. Mientras se arrastra, la vista se actualiza cada poco.
    fn pintar(self: &C, valor: Option<u32>) {
        let i = self.color_elegido();
        if i == COLOR_ARBOL {
            self.e.borrow_mut().ficha.arbol_color = valor;
            self.marcar();
            return self.pedir_arbol();
        }
        self.e.borrow_mut().ficha.colores[i] = valor;
        self.mostrar_colores();
        self.marcar();
        self.pedir_dibujo();
    }

    /// Dibuja los cambios lo antes posible, sin encadenar un dibujo tras otro: entre uno y el
    /// siguiente deja libre al menos lo que tardó el anterior, así escribir o arrastrar sigue
    /// respondiendo. Lo que cambie mientras tanto entra en el dibujo que ya está pedido.
    fn pedir_dibujo(self: &C) {
        if self.dibujar.running() {
            return;
        }
        let libre = self.costo.get().max(Duration::from_millis(16));
        let espera = libre.saturating_sub(self.fin.get().elapsed());
        let c = self.clone();
        self.dibujar.start(TimerMode::SingleShot, espera, move || c.redibujar());
    }

    /// Muestras de los patrones del árbol; sólo se rehacen si cambió algo de lo que muestran.
    fn mostrar_patrones(&self) {
        let mut e = self.e.borrow_mut();
        let f = &e.ficha;
        let [medio, _, acento, ..] = dibujo::paleta(f);
        let de = ([dibujo::arbol::papel(f), medio, acento], f.arbol_patron.clone());
        if e.patrones_de.as_ref() == Some(&de) {
            return;
        }
        let filas = PATRONES.map(|(id, nombre)| BannerFila {
            nombre: tr!(nombre).into(),
            vista: dibujo::arbol::muestra(f, id).map(|p| a_slint(&p)).unwrap_or_default(),
            elegido: f.arbol_patron == id,
            del_clan: false,
        });
        let (m, propio) = (e.patrones.clone(), f.arbol_color.is_some());
        e.patrones_de = Some(de);
        drop(e);
        self.app().global::<Datos>().set_arbol_color_propio(propio);
        if m.row_count() == filas.len() {
            filas.into_iter().enumerate().for_each(|(i, f)| m.set_row_data(i, f));
        } else {
            m.set_vec(filas.to_vec());
        }
    }

    fn mostrar_banners(&self) {
        let e = self.e.borrow();
        let f = &e.ficha;
        let ids = tema::TEMAS.iter().map(|t| t.id).zip(dibujo::ESCENAS.iter().copied()).chain([("imagen", "Imagen propia")]);
        let filas = ids.map(|(id, nombre)| BannerFila {
            nombre: tr!(nombre).into(),
            vista: (id != "imagen" || f.banner_imagen.is_some())
                .then(|| dibujo::miniatura_escena(f, id, 84))
                .flatten()
                .map(|p| a_slint(&p))
                .unwrap_or_default(),
            elegido: f.escena() == id,
            del_clan: f.tema == id,
        });
        let (filas, m) = (filas.collect::<Vec<_>>(), e.banners.clone());
        let propia = f.escena() == "imagen";
        // La imagen entera, para elegir qué parte se ve.
        let vista = f.banner_imagen.as_ref().filter(|_| propia).and_then(|i| i.miniatura(640)).map(|m| a_slint(&m.pix));
        drop(e);
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_banner_propio(propia);
        d.set_banner_vista(vista.unwrap_or_default());
        if !propia {
            d.set_recortando_banner(false);
        }
        if m.row_count() == filas.len() {
            filas.into_iter().enumerate().for_each(|(i, f)| m.set_row_data(i, f));
        } else {
            m.set_vec(filas);
        }
    }

    fn cargar_banner(self: &C) {
        self.pedir_imagen(modelo::LADO_BANNER, |c, i| {
            {
                let f = &mut c.e.borrow_mut().ficha;
                (f.banner, f.banner_imagen) = ("imagen".into(), Some(i));
                // Imagen nueva: llena la cabecera, centrada.
                (f.banner_relleno, f.banner_zoom, f.banner_encuadre, f.banner_y) = (modelo::RELLENO_CUBRIR, 100.0, 50.0, Some(50.0));
            }
            c.mostrar_encuadre_banner();
            c.cambio();
        });
    }

    /// Relleno, tamaño y posición del banner propio, desde la ficha.
    fn mostrar_encuadre_banner(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        let f = &e.ficha;
        d.set_banner_encuadre(f.banner_encuadre);
        d.set_banner_y(f.banner_alto());
        d.set_banner_zoom(f.banner_zoom);
        d.set_banner_relleno(f.banner_relleno as i32);
    }

    /// Encuadre e imagen del recortador del retrato.
    fn mostrar_retrato(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        let f = &e.ficha;
        d.set_retrato_zoom(f.retrato_zoom);
        d.set_retrato_x(f.retrato_x);
        d.set_retrato_y(f.retrato_y);
        let vista = f.retrato.as_ref().and_then(|i| i.miniatura(420)).map(|m| a_slint(&m.pix));
        d.set_retrato_vista(vista.unwrap_or_default());
    }

    fn mostrar_stats(&self) {
        let filas = filas_stats(&self.e.borrow().ficha);
        // Lista nueva y no `set_vec`: así se rehacen las filas y ninguna conserva lo escrito en otra.
        let m = Rc::new(VecModel::from(filas));
        self.e.borrow_mut().stats = m.clone();
        self.app().global::<Datos>().set_stats(m.into());
        self.mostrar_puntos();
    }

    /// Divide la historia en mensajes; al cambiar el texto se borran las marcas de «copiada».
    fn mostrar_partes(&self) {
        let e = self.e.borrow();
        let filas: Vec<_> = exportar::historia(&e.ficha)
            .iter()
            .map(|p| ParteFila {
                inicio: p.chars().take(60).map(|c| if c == '\n' { ' ' } else { c }).collect::<String>().into(),
                largo: exportar::largo(p) as i32,
                copiada: false,
            })
            .collect();
        // Fila por fila: vaciar la lista achica la página un instante y la hace saltar.
        for (n, fila) in filas.iter().enumerate() {
            if n < e.partes.row_count() {
                e.partes.set_row_data(n, fila.clone());
            } else {
                e.partes.push(fila.clone());
            }
        }
        while e.partes.row_count() > filas.len() {
            e.partes.remove(e.partes.row_count() - 1);
        }
    }

    fn mostrar_puntos(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        d.set_puntos(e.ficha.puntos() as i32);
        d.set_limite(e.ficha.limite as i32);
        d.set_estrellas(e.ficha.estrellas as i32);
    }

    /// Estadísticas, servidor y candado del personaje abierto, después de un cambio de reglas. Las
    /// filas se actualizan sin rehacerlas: puede ser mientras se escribe en una.
    fn mostrar_reglas(&self) {
        let filas = filas_stats(&self.e.borrow().ficha);
        let stats = self.e.borrow().stats.clone();
        for (n, f) in filas.into_iter().enumerate() {
            if stats.row_data(n).is_some_and(|v| v != f) {
                stats.set_row_data(n, f);
            }
        }
        self.mostrar_puntos();
        self.mostrar_servidor();
    }

    /// Los servidores que puede elegir el personaje abierto: los guardados y, si no está entre
    /// ellos, el que trae.
    fn opciones_servidor(&self) -> Vec<Servidor> {
        let e = self.e.borrow();
        let mut v = e.servidores.clone();
        if let Some(s) = &e.ficha.servidor
            && !v.iter().any(|o| o.id == s.id)
        {
            v.push(s.clone());
        }
        v
    }

    fn mostrar_servidor(&self) {
        self.mostrar_don();
        let opciones = self.opciones_servidor();
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        let nombres = std::iter::once(tr!("Sin servidor").into()).chain(opciones.iter().map(|s| SharedString::from(&s.nombre)));
        d.set_servidor_opciones(ModelRc::new(VecModel::from(nombres.collect::<Vec<_>>())));
        d.set_con_servidor(e.ficha.servidor.is_some());
        d.set_servidor_nombre(e.ficha.servidor.as_ref().map_or(tr!("Sin servidor").into(), |s| (&s.nombre).into()));
        d.set_candado(e.ficha.candado);
        d.set_habilidades_tope(e.ficha.servidor.as_ref().map_or(-1, |s| if s.limitar_habilidades { s.habilidades as i32 } else { -1 }));
        d.set_habilidades_total(servidor::contar(&e.ficha.habilidades) as i32);
        let filas = e.servidores.iter().map(|s| ServidorFila { id: (&s.id).into(), nombre: (&s.nombre).into(), detalle: detalle_servidor(s).into() });
        d.set_servidores(ModelRc::new(VecModel::from(filas.collect::<Vec<_>>())));
    }

    /// Aplica las reglas en vigor al personaje abierto y muestra cómo quedó.
    fn aplicar_reglas(self: &C) {
        let cambio = self.e.borrow_mut().ficha.aplicar_reglas();
        self.mostrar_reglas();
        self.cambio();
        let e = self.e.borrow();
        let aviso = match e.ficha.reglas() {
            Some(s) if cambio => tr!("Se ajustaron estadísticas a las reglas de {}", s.nombre),
            _ => String::new(),
        };
        drop(e);
        self.aviso(Ok(aviso));
    }

    /// Si el servidor del personaje abierto cambió desde que se guardó, trae sus reglas nuevas.
    fn refrescar_servidor(&self) {
        let mut e = self.e.borrow_mut();
        let Estado { ficha, servidores, .. } = &mut *e;
        if let Some(s) = &mut ficha.servidor
            && let Some(nuevo) = servidores.iter().find(|o| o.id == s.id && o.version > s.version)
        {
            *s = nuevo.clone();
            ficha.aplicar_reglas();
        }
    }

    /// Guarda las reglas de un servidor en un archivo, para pasárselo a otros.
    fn exportar_reglas(&self, id: &str) {
        let Some(s) = self.e.borrow().servidores.iter().find(|s| s.id == id).cloned() else { return };
        let limpio: String = s.nombre.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).collect();
        let nombre = format!("{}.{}", tr!("Reglas de {}", limpio.trim().trim_end_matches('.')), copia::EXTENSION);
        let destino = match plataforma::destino_copia(&self.app(), &nombre) {
            None => return,
            Some(r) => r,
        };
        let r = destino.and_then(|destino| {
            let mut hecha = destino.clone().into_os_string();
            hecha.push(".tmp");
            let hecha = PathBuf::from(hecha);
            let r = copia::reglas(&s)
                .and_then(|d| std::fs::write(&hecha, d).map_err(|e| e.to_string()))
                .and_then(|()| plataforma::entregar_copia(&hecha, &destino));
            let _ = std::fs::remove_file(&hecha);
            r
        });
        self.aviso(match r {
            Ok(donde) => Ok(tr!("Reglas guardadas en {}. Quien las reciba las agrega con «Importar».", donde)),
            Err(e) => Err(tr!("No se pudo exportar: {}", e)),
        });
    }

    /// Abre la ventana con el enlace y el archivo de las reglas de un servidor.
    fn compartir_reglas(&self, id: &str) {
        let (nombre, codigo) = match self.e.borrow().servidores.iter().find(|s| s.id == id) {
            Some(s) => (s.nombre.clone(), s.codigo()),
            None => return,
        };
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_reglas_id(id.into());
        d.set_reglas_nombre(nombre.into());
        d.set_reglas_enlace(enlaces::de_reglas(&codigo).into());
        d.set_reglas_aviso("".into());
        d.set_ver_reglas(1);
    }

    /// Agrega el servidor del código o el enlace que se pegó.
    fn importar_reglas(self: &C, texto: &str) {
        let r = Servidor::de_codigo(texto).unwrap_or_else(|| Err(tr!("Ahí no hay ningún enlace con reglas de servidor.").into()));
        let app = self.app();
        let d = app.global::<Datos>();
        match r {
            Ok(s) => {
                d.set_ver_reglas(0);
                self.recibir_reglas(s);
            }
            Err(m) => d.set_reglas_aviso(m.into()),
        }
    }

    /// Las reglas de un servidor que llegaron en un archivo o en un código.
    fn recibir_reglas(self: &C, mut s: Servidor) {
        if s.id.is_empty() {
            s.id = almacen::nuevo_id();
        }
        let mut v = self.e.borrow().servidores.clone();
        let llegada = servidor::recibir(&mut v, &s);
        let nuevas = matches!(llegada, Llegada::Nuevo | Llegada::Actualizado);
        if nuevas && !self.guardar_servidores(v) {
            return;
        }
        // El personaje abierto puede ser de ese servidor.
        let antes = self.e.borrow().ficha.servidor.as_ref().map(|a| (a.id.clone(), a.version));
        self.refrescar_servidor();
        let cambio = antes != self.e.borrow().ficha.servidor.as_ref().map(|a| (a.id.clone(), a.version));
        if cambio {
            self.mostrar_reglas();
            self.cambio();
        } else {
            self.mostrar_servidor();
        }
        let app = self.app();
        app.global::<Datos>().set_servidores_abierto(true);
        app.set_pagina(PAG_PERSONAJES);
        self.aviso(match llegada {
            Llegada::Nuevo => Ok(tr!("Servidor agregado: {}", s.nombre)),
            Llegada::Actualizado => Ok(tr!("Reglas actualizadas: {}", s.nombre)),
            Llegada::Repetido => Ok(tr!("Ya tenías las reglas de {}", s.nombre)),
            Llegada::Distinto => Err(tr!("Ya tienes {} con otras reglas. Para usar las que recibiste, bórralo de la lista e impórtalas otra vez.", s.nombre)),
            Llegada::Lleno => Err(tr!("El máximo es de {} servidores", servidor::MAX_SERVIDORES)),
        });
    }

    /// Un personaje que llegó de otro dispositivo trae su servidor: queda en la lista.
    fn conocer_servidor(&self, f: &Ficha) {
        let Some(s) = &f.servidor else { return };
        let mut e = self.e.borrow_mut();
        if e.almacen.conocer_servidor(s).is_ok() {
            e.servidores = e.almacen.servidores();
        }
    }

    /// Lo mismo con el archivo que se abrió con la app.
    fn conocer_servidor_abierto(&self, recibido: bool) {
        if recibido {
            let f = self.e.borrow().ficha.clone();
            self.conocer_servidor(&f);
        }
    }

    /// Guarda la lista de servidores; si no se puede, la deja como estaba.
    fn guardar_servidores(&self, v: Vec<Servidor>) -> bool {
        let r = self.e.borrow().almacen.guardar_servidores(&v);
        match r {
            Ok(()) => {
                self.e.borrow_mut().servidores = v;
                true
            }
            Err(m) => {
                self.aviso(Err(tr!("No se pudo guardar el servidor: {}", m)));
                false
            }
        }
    }

    /// Abre la ventana para crear un servidor o cambiar uno.
    fn editar_servidor(&self, s: Servidor) {
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_borrador_nuevo(s.id.is_empty());
        d.set_borrador_nombre((&s.nombre).into());
        d.set_borrador_error("".into());
        let todos = std::iter::once(tr!("Todos los clanes")).chain(tema::TEMAS.iter().map(|t| tr!(t.nombre)));
        d.set_regla_clanes(lista(todos));
        // Las estadísticas de siempre y las propias del personaje abierto.
        let mut stats: Vec<SharedString> = modelo::STATS.iter().map(|n| tr!(*n).into()).collect();
        for t in self.e.borrow().ficha.stats.iter().map(|t| SharedString::from(t.nombre.trim())) {
            if !t.is_empty() && !stats.contains(&t) {
                stats.push(t);
            }
        }
        d.set_regla_stats(ModelRc::new(VecModel::from(stats)));
        self.e.borrow().reglas.set_vec(s.reglas.iter().map(fila_regla).collect::<Vec<_>>());
        self.e.borrow().dones.set_vec(s.dones.iter().map(fila_don).collect::<Vec<_>>());
        self.e.borrow_mut().borrador = s;
        self.mostrar_borrador();
        d.set_ver_servidor(true);
    }

    fn mostrar_borrador(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        d.set_borrador_estrellas(e.borrador.estrellas as i32);
        d.set_borrador_puntos(e.borrador.puntos as i32);
        d.set_borrador_limitar(e.borrador.limitar_habilidades);
        d.set_borrador_habilidades(e.borrador.habilidades as i32);
        for (n, r) in e.borrador.reglas.iter().map(fila_regla).enumerate() {
            if e.reglas.row_data(n).is_some_and(|v| v != r) {
                e.reglas.set_row_data(n, r);
            }
        }
    }

    fn guardar_borrador(self: &C) {
        let app = self.app();
        let d = app.global::<Datos>();
        let mut s = self.e.borrow().borrador.clone();
        s.nombre = d.get_borrador_nombre().into();
        s.limitar_habilidades = d.get_borrador_limitar();
        s.reglas.retain(|r| !r.stat.trim().is_empty());
        s.sanear();
        if s.nombre.is_empty() {
            return d.set_borrador_error(tr!("Ponle un nombre al servidor").into());
        }
        let mut v = self.e.borrow().servidores.clone();
        // El personaje abierto puede traer reglas más nuevas que las de la lista.
        let abierto = self.e.borrow().ficha.servidor.as_ref().filter(|a| a.id == s.id).map_or(0, |a| a.version);
        s.version = s.version.max(abierto).saturating_add(1);
        if s.id.is_empty() {
            s.id = almacen::nuevo_id();
            v.push(s.clone());
        } else if let Some(o) = v.iter_mut().find(|o| o.id == s.id) {
            *o = s.clone();
        }
        if !self.guardar_servidores(v) {
            return d.set_borrador_error(d.get_aviso());
        }
        d.set_ver_servidor(false);
        let suyo = self.e.borrow().ficha.servidor.as_ref().is_some_and(|a| a.id == s.id);
        if suyo {
            self.refrescar_servidor();
            self.mostrar_reglas();
            self.cambio();
        } else {
            self.mostrar_servidor();
        }
        self.aviso(Ok(tr!("Servidor guardado: {}", s.nombre)));
    }

    /// Con el candado cerrado no se pueden sumar habilidades por encima del límite: si lo escrito o
    /// pegado lo pasa, el campo vuelve a como estaba.
    fn cuidar_habilidades(&self) -> bool {
        let app = self.app();
        let d = app.global::<Datos>();
        let texto = d.get_habilidades();
        let n = servidor::contar(&texto);
        let e = self.e.borrow();
        if let Some(tope) = e.ficha.tope_habilidades()
            && n > tope
            && n > servidor::contar(&e.ficha.habilidades)
        {
            d.set_habilidades((&e.ficha.habilidades).into());
            return false;
        }
        d.set_habilidades_total(n as i32);
        true
    }

    /// La habilidad que el servidor le da al clan del gato.
    fn mostrar_don(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        let don = e.ficha.servidor.as_ref().and_then(|s| s.don(&e.ficha.afiliacion));
        d.set_habilidad_clan(don.unwrap_or_default().into());
        d.set_ver_habilidad_clan(e.ficha.candado || e.ficha.ver_habilidad_clan);
    }

    fn mostrar_stickers(&self, elegido: i32) {
        let e = self.e.borrow();
        e.stickers.set_vec(e.ficha.stickers.iter().map(fila).collect::<Vec<_>>());
        drop(e);
        self.seleccionar(elegido);
    }

    fn seleccionar(&self, i: i32) {
        let app = self.app();
        let d = app.global::<Datos>();
        if let Some(s) = self.e.borrow().ficha.stickers.get(i as usize) {
            d.set_giro(s.giro);
            d.set_tam_sticker(s.ancho);
            d.set_detras(s.detras);
            d.set_elegido(i);
        } else {
            d.set_elegido(-1);
        }
    }

    /// Redibuja las capas y la vista previa.
    fn redibujar(&self) {
        let inicio = Instant::now();
        // Sin ancho todavía no se ve la ficha. En el celular tampoco se ve mientras se edita:
        // se dibuja al abrir «Ver ficha» (la vista lo pide al aparecer), así escribir no carga
        // al teléfono. Las miniaturas de Estilo tienen que seguir al día igual.
        let app = self.app();
        let oculta = app.global::<Datos>().get_movil() && !app.get_ver_ficha() && !app.global::<Datos>().get_ver_previa();
        let (hay_vista, marco) = {
            let mut e = self.e.borrow_mut();
            let Estado { ficha, fuentes, capas, ancho_px, .. } = &mut *e;
            if oculta {
                // El recorte del retrato necesita la forma del marco aunque no se dibuje.
                (false, Some(dibujo::marco_retrato(ficha, fuentes)))
            } else if *ancho_px != 0 {
                let antes = capas.take();
                *capas = Capas::new(ficha, fuentes, *ancho_px, antes);
                (true, None)
            } else {
                (false, None)
            }
        };
        if let Some([.., w, h]) = marco {
            app.global::<Datos>().set_retrato_marco(w / h);
        }
        if hay_vista {
            self.recomponer();
            if let Some(c) = &self.e.borrow().capas {
                let [.., w, h] = c.retrato;
                self.app().global::<Datos>().set_retrato_marco(w / h);
            }
        }
        if self.app().get_pagina() == PAG_STATS {
            self.mostrar_grafico();
        }
        // El árbol usa los colores y las tipografías de la ficha.
        if self.app().get_pagina() == PAG_ARBOL {
            self.e.borrow_mut().arbol_hecho = None;
            self.dibujar_arbol();
        }
        // Las miniaturas sólo hacen falta con la pestaña Estilo abierta.
        if self.app().get_pagina() == PAG_ESTILO {
            self.mostrar_banners();
            self.mostrar_colores();
        }
        self.costo.set(inicio.elapsed());
        self.fin.set(Instant::now());
    }

    /// Gráfico radial de las estadísticas, para la pestaña Estadísticas.
    fn mostrar_grafico(&self) {
        let img = {
            let mut e = self.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            dibujo::grafico(ficha, fuentes, 880)
        };
        self.app().global::<Datos>().set_grafico(img.map(|p| a_slint(&p)).unwrap_or_default());
    }

    /// Sólo vuelve a apilar capas y stickers: es lo que corre al arrastrar.
    fn recomponer(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        let Some(c) = &e.capas else { return };
        let (w, h) = c.tam();
        let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
        c.componer(&e.ficha, buf.make_mut_bytes());
        d.set_vista(slint::Image::from_rgba8_premultiplied(buf));
        d.set_vista_alto(c.alto);
    }

    fn marcar(self: &C) {
        self.e.borrow_mut().sucia = true;
        let c = self.clone();
        self.guardado.start(TimerMode::SingleShot, Duration::from_secs(2), move || {
            c.guardar();
        });
    }

    fn cambio(self: &C) {
        let cabe = self.cuidar_habilidades();
        let clan = self.e.borrow().ficha.afiliacion.clone();
        self.leer();
        self.mostrar_don();
        self.marcar();
        self.pedir_dibujo();
        // Las reglas del servidor dependen del clan.
        let otro = {
            let f = &self.e.borrow().ficha;
            f.afiliacion != clan && f.reglas().is_some()
        };
        if otro {
            self.e.borrow_mut().ficha.aplicar_reglas();
            self.mostrar_reglas();
        }
        if !cabe && let Some(n) = self.e.borrow().ficha.tope_habilidades() {
            self.aviso(Err(tr!("El servidor permite {} habilidades como máximo. Abre el candado para pasarte.", n)));
        }
    }

    /// Guarda el personaje abierto si tiene cambios. Devuelve `false` si no se pudo.
    fn guardar(&self) -> bool {
        let mut e = self.e.borrow_mut();
        if !e.sucia {
            return true;
        }
        if let Err(m) = e.almacen.guardar(&e.id, &e.ficha) {
            drop(e);
            self.aviso(Err(tr!("No se pudo guardar el personaje: {}", m)));
            return false;
        }
        e.sucia = false;
        e.ajustes.ultimo = e.id.clone();
        let (id, pagina) = (e.id.clone(), e.pagina);
        e.recientes.retain(|r| *r != id);
        e.recientes.insert(0, id.clone());
        e.ajustes.paginas.insert(id, pagina);
        e.almacen.guardar_ajustes(&e.ajustes);
        let fila = fila_personaje(&Resumen { id: e.id.clone(), ..(&e.ficha).into() }, &e.id);
        let (m, id) = (e.personajes.clone(), e.id.clone());
        drop(e);
        match m.iter().position(|p| p.id == id) {
            Some(i) => m.set_row_data(i, fila),
            None => m.insert(0, fila),
        }
        self.aviso(Ok(tr!("Guardado").into()));
        true
    }

    /// Cambia de personaje, guardando antes el actual. Si eso falla, no cambia nada.
    fn abrir(&self, id: String, ficha: Ficha, sucia: bool) {
        if !self.guardar() {
            return;
        }
        self.app().global::<Datos>().set_editar_stats(false);
        {
            let mut e = self.e.borrow_mut();
            e.id = id;
            e.ficha = ficha;
            e.sucia = sucia;
            e.quitados.clear();
            e.pagina = e.ajustes.paginas.get(&e.id).copied().unwrap_or(PAG_IDENTIDAD).clamp(PAG_IDENTIDAD, PAG_ESTILO);
            if !sucia {
                e.ajustes.ultimo = e.id.clone();
                e.almacen.guardar_ajustes(&e.ajustes);
            }
        }
        self.refrescar_servidor();
        self.guardar();
        let (m, id) = (self.e.borrow().personajes.clone(), self.e.borrow().id.clone());
        for i in 0..m.row_count() {
            if let Some(p) = m.row_data(i)
                && p.actual != (p.id == id)
            {
                m.set_row_data(i, PersonajeFila { actual: p.id == id, ..p });
            }
        }
        self.mostrar();
    }

    fn abrir_guardado(&self, id: &str) {
        if id == self.e.borrow().id {
            return;
        }
        let r = self.e.borrow().almacen.cargar(id);
        match r {
            Ok(f) => {
                self.aviso(Ok(String::new()));
                self.abrir(id.into(), f, false);
            }
            Err(m) => self.aviso(Err(tr!("No se pudo abrir: {}", m))),
        }
    }

    /// Pide una imagen; `listo` la recibe ya reducida para que su lado mayor no pase de `lado`.
    fn pedir_imagen(self: &C, lado: u32, listo: impl FnOnce(&C, Imagen) + 'static) {
        let c = self.clone();
        plataforma::elegir(&self.app(), Pedido::Imagen, move |archivos| {
            let Some(a) = archivos.into_iter().next() else { return };
            match Imagen::con_lado(&a.datos, lado) {
                Ok(i) => listo(&c, i),
                Err(m) => c.aviso(Err(m)),
            }
        });
    }

    /// Suma una imagen a «Mis stickers» para volver a usarla en cualquier personaje.
    fn recordar_sticker(&self, i: &Imagen) {
        let r = self.e.borrow().almacen.agregar_sticker(i);
        match r {
            Ok(ruta) => {
                let mut e = self.e.borrow_mut();
                e.mis_stickers.push(ruta);
                e.miniaturas.push(i.miniatura(96).map(|m| a_slint(&m.pix)).unwrap_or_default());
            }
            Err(m) => self.aviso(Err(tr!("No se pudo guardar el sticker: {}", m))),
        }
    }

    fn agregar_sticker(self: &C, imagen: Imagen, ancho: f32) {
        let y = self.app().global::<Datos>().get_centro_y();
        let n = {
            let mut e = self.e.borrow_mut();
            let alto = e.capas.as_ref().map_or(1180.0, |c| c.alto);
            let paso = (e.ficha.stickers.len() % 8) as f32 * 26.0;
            // Las imágenes muy altas se achican para que entren en la ficha.
            let prop = imagen.pix.height() as f32 / imagen.pix.width() as f32;
            let ancho = ancho.min(alto * 0.5 / prop).max(30.0);
            e.ficha.stickers.push(Sticker { imagen, x: 440.0 + paso, y: (y + paso).min(alto), ancho, giro: 0.0, detras: false });
            e.ficha.stickers.len() as i32 - 1
        };
        self.mostrar_stickers(n);
        self.recomponer();
        self.marcar();
        self.aviso(Ok(tr!("Arrastra la imagen en la ficha para ubicarla").into()));
    }

    /// Nombre de archivo sugerido, sin caracteres que Windows prohíbe.
    fn nombre_archivo(&self, ext: &str) -> String {
        let e = self.e.borrow();
        let n: String =
            e.ficha.nombre.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).take(80).collect();
        let n = n.trim().trim_end_matches('.');
        format!("{}.{ext}", if n.is_empty() { "ficha" } else { n })
    }

    fn importar_ficha(self: &C) {
        if self.app().global::<Datos>().get_copia_ocupada() {
            return;
        }
        let c = self.clone();
        plataforma::elegir_ficha(&self.app(), move |ruta| {
            let ruta = match ruta {
                Ok(r) => r,
                Err(e) => return c.aviso(Err(tr!("No se pudo importar: {}", e))),
            };
            // Lo que se esté escribiendo se guarda antes, para comparar con la copia.
            c.leer();
            if !c.guardar() {
                return plataforma::soltar_ficha(&ruta);
            }
            c.app().global::<Datos>().set_copia_ocupada(true);
            c.aviso(Ok(tr!("Leyendo el archivo…").into()));
            let almacen = c.e.borrow().almacen.clone();
            std::thread::spawn(move || {
                let r = copia::abrir(&almacen, &ruta);
                plataforma::soltar_ficha(&ruta);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(c) = CTX.with_borrow(|c| c.upgrade()) else { return };
                    c.app().global::<Datos>().set_copia_ocupada(false);
                    match r {
                        Ok(copia::Contenido::Personaje(d)) => match Ficha::desde_json(&d) {
                            Ok(f) => {
                                c.aviso(Ok(String::new()));
                                c.conocer_servidor(&f);
                                c.abrir(almacen::nuevo_id(), f, true);
                            }
                            Err(e) => c.aviso(Err(tr!("No se pudo importar: {}", e))),
                        },
                        Ok(copia::Contenido::Copia(r)) => c.recuperado(r),
                        Ok(copia::Contenido::Reglas(s)) => c.recibir_reglas(*s),
                        Err(e) => {
                            // Pudo cortarse a la mitad: se muestra lo que sí entró.
                            c.releer();
                            c.aviso(Err(tr!("No se pudo importar: {}", e)));
                        }
                    }
                });
            });
        });
    }

    /// Vuelve a leer del disco la lista de personajes y «Mis stickers».
    fn releer(&self) {
        let mut e = self.e.borrow_mut();
        let guardados = e.almacen.personajes();
        e.recientes = guardados.iter().map(|r| r.id.clone()).collect();
        e.mis_stickers = e.almacen.stickers();
        e.servidores = e.almacen.servidores();
        let filas: Vec<_> = guardados.iter().map(|r| fila_personaje(r, &e.id)).collect();
        let minis: Vec<_> = e.mis_stickers.iter().map(|r| mini_sticker(r)).collect();
        let (personajes, miniaturas) = (e.personajes.clone(), e.miniaturas.clone());
        drop(e);
        personajes.set_vec(filas);
        miniaturas.set_vec(minis);
        self.mostrar_servidor();
    }

    /// Muestra lo que se recuperó de una copia de seguridad.
    fn recuperado(&self, r: copia::Recuperado) {
        self.releer();
        // Recién instalada, la app tiene abierta una ficha vacía: se abre el último personaje.
        let primero = self.e.borrow().personajes.row_data(0);
        let vacia = !self.esta_guardado() && !self.e.borrow().sucia;
        if vacia && let Some(p) = primero {
            self.abrir_guardado(&p.id);
        }
        self.mostrar_inicio();
        self.app().set_pagina(PAG_PERSONAJES);
        self.aviso(if r.perdidos > 0 {
            Err(tr!("La copia está dañada o incompleta. Personajes recuperados: {}. No se pudieron leer: {}", r.nuevos, r.perdidos))
        } else if r.repetidos > 0 {
            Ok(tr!("Personajes recuperados: {}. Ya los tenías: {}", r.nuevos, r.repetidos))
        } else {
            Ok(tr!("Personajes recuperados: {}", r.nuevos))
        });
    }

    /// Guarda todos los personajes y «Mis stickers» en un solo archivo.
    fn exportar_todos(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        if d.get_copia_ocupada() {
            return;
        }
        self.leer();
        if !self.guardar() {
            return;
        }
        if self.e.borrow().personajes.row_count() == 0 {
            return self.aviso(Err(tr!("Todavía no tienes personajes guardados.").into()));
        }
        let nombre = format!("{}.{}", tr!("Starlogs - todos mis personajes"), copia::EXTENSION);
        let destino = match plataforma::destino_copia(&app, &nombre) {
            None => return,
            Some(Ok(r)) => r,
            Some(Err(e)) => return self.aviso(Err(tr!("No se pudo exportar: {}", e))),
        };
        d.set_copia_ocupada(true);
        self.aviso(Ok(tr!("Guardando todos los personajes…").into()));
        let almacen = self.e.borrow().almacen.clone();
        std::thread::spawn(move || {
            let mut hecha = destino.clone().into_os_string();
            hecha.push(".tmp");
            let hecha = PathBuf::from(hecha);
            let r = copia::crear(&almacen, &hecha).and_then(|n| Ok((n, plataforma::entregar_copia(&hecha, &destino)?)));
            let _ = std::fs::remove_file(&hecha);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(c) = CTX.with_borrow(|c| c.upgrade()) else { return };
                c.app().global::<Datos>().set_copia_ocupada(false);
                c.aviso(match r {
                    Ok((n, donde)) => Ok(tr!("Personajes guardados: {}. Están en {}", n, donde)),
                    Err(e) => Err(tr!("No se pudo exportar: {}", e)),
                });
            });
        });
    }

    /// Avisa qué implica compartir con un enlace antes de subir nada.
    fn compartir_enlace(&self) {
        self.leer();
        let (nombre, datos) = {
            let f = &self.e.borrow().ficha;
            (f.nombre.trim().to_string(), f.a_json())
        };
        let datos = match datos {
            Ok(d) => d,
            Err(e) => return self.aviso(Err(e)),
        };
        let nombre = if nombre.is_empty() { tr!("este personaje").into() } else { nombre };
        let texto = tr!("Se subirá una copia de {} a Litterbox, un servicio público de otra gente. Cualquiera con el enlace podrá verla durante 3 días y no se puede borrar antes.", nombre);
        self.pedir_confirmacion(Pendiente::Subir(datos), tr!("Compartir con un enlace"), &texto);
    }

    /// Sube en segundo plano lo que se confirmó y copia el enlace.
    fn subir_enlace(&self, datos: Vec<u8>) {
        let app = self.app();
        let d = app.global::<Datos>();
        d.set_enlace_ocupado(true);
        self.aviso(Ok(tr!("Subiendo el personaje…").into()));
        let w = app.as_weak();
        std::thread::spawn(move || {
            let r = enlaces::subir(&datos);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = w.upgrade() else { return };
                let d = app.global::<Datos>();
                d.set_enlace_ocupado(false);
                let r = r.and_then(|e| plataforma::copiar_texto(&e).map(|_| tr!("Enlace copiado: dura 3 días. {}", e)));
                d.set_aviso_error(r.is_err());
                d.set_aviso(r.unwrap_or_else(|e| e).into());
            });
        });
    }

    /// Suma capturas al reporte, hasta el máximo.
    fn adjuntar_captura(self: &C) {
        let c = self.clone();
        plataforma::elegir(&self.app(), Pedido::Imagenes, move |archivos| {
            let app = c.app();
            let d = app.global::<Datos>();
            d.set_reporte_error("".into());
            for a in archivos {
                if c.e.borrow().capturas.len() >= avisos::CAPTURAS {
                    d.set_reporte_error(tr!("Caben {} capturas como máximo.", avisos::CAPTURAS).into());
                    break;
                }
                match Imagen::con_lado(&a.datos, 1920).and_then(|i| Ok((i.jpeg()?, i))) {
                    Ok((jpeg, i)) => {
                        let mut e = c.e.borrow_mut();
                        e.capturas.push(jpeg);
                        e.capturas_mini.push(i.miniatura(160).map(|m| a_slint(&m.pix)).unwrap_or_default());
                    }
                    Err(m) => d.set_reporte_error(m.into()),
                }
            }
        });
    }

    /// Manda el reporte en segundo plano. Si falla, lo escrito sigue en la ventana.
    fn enviar_reporte(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let texto = d.get_reporte_texto().trim().to_string();
        if d.get_reporte_enviando() || texto.is_empty() || texto.chars().count() > avisos::LETRAS {
            return;
        }
        let aviso = avisos::Aviso {
            sugerencia: d.get_reporte_sugerencia(),
            texto,
            contacto: d.get_reporte_contacto().trim().to_string(),
            capturas: self.e.borrow().capturas.clone(),
        };
        d.set_reporte_enviando(true);
        d.set_reporte_error("".into());
        std::thread::spawn(move || {
            let r = avisos::mandar(&aviso);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(c) = CTX.with_borrow(|c| c.upgrade()) else { return };
                let app = c.app();
                let d = app.global::<Datos>();
                d.set_reporte_enviando(false);
                match r {
                    Ok(()) => {
                        d.set_ver_reporte(false);
                        d.set_reporte_texto("".into());
                        let mut e = c.e.borrow_mut();
                        e.capturas.clear();
                        e.capturas_mini.set_vec(Vec::new());
                        drop(e);
                        c.aviso(Ok(tr!("¡Enviado! Gracias por ayudar a mejorar Starlogs.").into()));
                    }
                    Err(m) => {
                        // Si cerró la ventana mientras se enviaba, se entera por el aviso de arriba.
                        if !d.get_ver_reporte() {
                            c.aviso(Err(m.clone()));
                        }
                        d.set_reporte_error(m.into());
                    }
                }
            });
        });
    }

    /// Baja el personaje de un enlace y, al llegar, pregunta si se importa. Las reglas de un
    /// servidor ya vienen en el enlace.
    fn abrir_enlace(&self, texto: &str) {
        match Servidor::de_codigo(texto) {
            Some(Ok(s)) => {
                let texto = tr!("¿Importar las reglas de «{}»? El servidor se agrega a tu lista, en «Añadir servidor».", s.nombre);
                return self.pedir_confirmacion(Pendiente::Reglas(Box::new(s)), tr!("Reglas recibidas"), &texto);
            }
            Some(Err(m)) => return self.aviso(Err(m)),
            None => {}
        }
        let Some(codigo) = enlaces::codigo(texto) else {
            return self.aviso(Err(tr!("No hay ningún enlace de Starlogs copiado.").into()));
        };
        let app = self.app();
        let d = app.global::<Datos>();
        if d.get_enlace_ocupado() {
            return self.aviso(Err(tr!("Espera a que termine el enlace anterior y prueba de nuevo.").into()));
        }
        d.set_enlace_ocupado(true);
        self.aviso(Ok(tr!("Descargando el personaje…").into()));
        std::thread::spawn(move || {
            let r = enlaces::bajar(&codigo);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(c) = CTX.with_borrow(|c| c.upgrade()) else { return };
                c.app().global::<Datos>().set_enlace_ocupado(false);
                match r.and_then(|d| Ficha::desde_json(&d)) {
                    Ok(f) => {
                        c.aviso(Ok(String::new()));
                        let nombre: String = f.nombre.trim().chars().take(60).collect();
                        let nombre = if nombre.is_empty() { tr!("Sin nombre").into() } else { nombre };
                        let texto = tr!("¿Importar a {}? Se agrega a tus personajes como uno nuevo; los que ya tienes no cambian.", nombre);
                        c.pedir_confirmacion(Pendiente::Importar(Box::new(f)), tr!("Personaje recibido"), &texto);
                    }
                    Err(e) => c.aviso(Err(e)),
                }
            });
        });
    }

    fn exportar(&self, ext: &str, hacer: fn(&Ficha, &mut Fuentes) -> Result<Vec<u8>, String>) {
        self.leer();
        let nombre = self.nombre_archivo(ext);
        let datos = || {
            let mut e = self.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            hacer(ficha, fuentes)
        };
        if let Some(r) = plataforma::guardar(&self.app(), &nombre, ext, datos) {
            self.aviso(r.map_err(|e| format!("No se pudo exportar: {e}")));
        }
    }

    /// En Windows la copia al portapapeles; en Android abre «Compartir».
    fn copiar_imagen(&self) {
        self.leer();
        let nombre = self.nombre_archivo("png");
        let r = {
            let mut e = self.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            dibujo::completa(ficha, fuentes, 1.5)
        };
        self.aviso(r.and_then(|pm| plataforma::compartir_imagen(pm, &nombre)));
    }

    fn partes_discord(&self) -> Vec<String> {
        exportar::discord(&self.e.borrow().ficha, self.app().global::<Datos>().get_un_mensaje())
    }

    fn discord(&self) {
        self.leer();
        let app = self.app();
        let d = app.global::<Datos>();
        let p = self.partes_discord();
        let i = (d.get_parte().max(0) as usize).min(p.len() - 1);
        d.set_parte(i as i32);
        d.set_partes(p.len() as i32);
        d.set_largo_discord(exportar::largo(&p[i]) as i32);
        d.set_texto_discord((&p[i]).into());
        d.set_ver_discord(true);
    }
}

// Horas en segundos y del sistema: el reloj de `Instant` se detiene mientras el celular duerme.
/// Cuándo se consultó por última vez.
static CONSULTADO: AtomicU64 = AtomicU64::new(0);
/// Hay una consulta en marcha.
static CONSULTANDO: AtomicBool = AtomicBool::new(false);
/// Consultas seguidas sin respuesta.
static FALLOS: AtomicU32 = AtomicU32::new(0);
/// Cuándo se abrió la app o se volvió a ella después de un rato.
static ENTRADA: AtomicU64 = AtomicU64::new(0);
/// Desde cuándo está en segundo plano; 0 si está a la vista.
static FUERA: AtomicU64 = AtomicU64::new(0);
/// Entre consulta y consulta. GitHub admite 60 por hora y por conexión.
const ESPERA_CONSULTA: u64 = 5 * 60;
/// Sin respuesta se reintenta pronto, cada vez más espaciado: 20 s, 40 s, 80 s…
const ESPERA_FALLO: u64 = 20;
/// Lo que dura una «entrada»: recién ahí se interrumpe con la pregunta; después, sólo el aviso.
const RECIEN: u64 = 2 * 60;

/// Miniatura de una imagen de «Mis stickers».
fn mini_sticker(ruta: &std::path::Path) -> slint::Image {
    let i = std::fs::read(ruta).ok().and_then(|d| Imagen::desde_bytes(&d).ok()?.miniatura(96));
    i.map(|m| a_slint(&m.pix)).unwrap_or_default()
}

fn ahora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// ¿Ya pasó el tiempo de espera? Si el reloj se atrasó, también se consulta.
fn toca_consultar(ultima: u64, ahora: u64, fallos: u32) -> bool {
    let espera = if fallos == 0 { ESPERA_CONSULTA } else { (ESPERA_FALLO << (fallos - 1).min(8)).min(ESPERA_CONSULTA) };
    ahora < ultima || ahora - ultima >= espera
}

fn recien_entrada() -> bool {
    ahora().saturating_sub(ENTRADA.load(Ordering::Relaxed)) <= RECIEN
}

thread_local! {
    /// La última versión que se avisó: «Más tarde» vale hasta que salga otra o se reabra la app.
    static AVISADA: RefCell<String> = const { RefCell::new(String::new()) };
    /// La última versión por la que se preguntó si se instala.
    static PREGUNTADA: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Consulta la última versión en segundo plano. Con el botón (`a_mano`) también dice si ya está
/// al día o si no se pudo consultar. Sola, avisa una vez por versión: recién abierta o al volver
/// a la app pregunta si se instala; si no, sólo muestra el aviso de abajo, sin interrumpir.
fn buscar_version(app: &App, a_mano: bool) {
    if PRUEBA {
        let d = app.global::<Datos>();
        d.set_aviso_error(false);
        return d.set_aviso(tr!("Esta es una versión de prueba: no se actualiza sola.").into());
    }
    let w = app.as_weak();
    if a_mano {
        let d = app.global::<Datos>();
        d.set_aviso_error(false);
        d.set_aviso(tr!("Buscando actualizaciones…").into());
    }
    CONSULTANDO.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        let ultima = actualizar::ultima().map(|v| v.numero);
        CONSULTADO.store(ahora(), Ordering::Relaxed);
        if ultima.is_some() {
            FALLOS.store(0, Ordering::Relaxed);
        } else {
            FALLOS.fetch_add(1, Ordering::Relaxed);
        }
        CONSULTANDO.store(false, Ordering::Relaxed);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = w.upgrade() else { return };
            let d = app.global::<Datos>();
            match ultima {
                Some(v) if actualizar::es_mas_nueva(&v, actualizar::ACTUAL) => {
                    let repetida = AVISADA.replace(v.clone()) == v;
                    if a_mano {
                        d.set_aviso("".into());
                    } else if d.get_actualizando() || (repetida && d.get_version_nueva().is_empty()) {
                        return; // ya se está bajando, o se eligió «Más tarde»
                    }
                    d.set_version_nueva(v.as_str().into());
                    // También queda el aviso de abajo, para hacerlo más tarde.
                    if !a_mano && recien_entrada() && PREGUNTADA.with_borrow(|p| *p != v) {
                        d.invoke_ofrecer_version();
                    }
                }
                Some(_) if a_mano => d.set_aviso(tr!("Ya tienes la última versión ({}).", actualizar::ACTUAL).into()),
                None if a_mano => {
                    d.set_aviso_error(true);
                    d.set_aviso(tr!("No se pudo consultar GitHub. Revisa la conexión a internet.").into());
                }
                _ => {}
            }
        });
    });
}

/// Conecta un callback de `Datos` con el contexto.
macro_rules! al {
    ($d:ident, $c:ident, $m:ident, $f:expr) => {{
        let $c = $c.clone();
        $d.$m($f);
    }};
}

fn conectar(c: &C) {
    let app = c.app();
    let d = app.global::<Datos>();
    al!(d, c, on_cambio, move || c.cambio());
    // La historia no se dibuja en la ficha: sólo hay que volver a dividirla.
    al!(d, c, on_cambio_historia, move || {
        c.leer();
        c.mostrar_partes();
        c.marcar();
    });
    al!(d, c, on_copiar_historia, move |i| {
        let i = i as usize;
        let e = c.e.borrow();
        let p = exportar::historia(&e.ficha);
        let (Some(t), Some(fila), m) = (p.get(i), e.partes.row_data(i), e.partes.clone()) else { return };
        drop(e);
        let r = plataforma::copiar_texto(t);
        if r.is_ok() {
            m.set_row_data(i, ParteFila { copiada: true, ..fila });
        }
        c.aviso(r.map(|_| tr!("Parte {} de {} copiada: {} en el hilo", i + 1, p.len(), tr!(plataforma::PEGAR))));
    });
    al!(d, c, on_elegir_tema, move |i| {
        if let Some(t) = tema::TEMAS.get(i as usize) {
            c.e.borrow_mut().ficha.tema = t.id.into();
            c.mostrar_tema();
            c.cambio();
            if c.e.borrow().ficha.colores.iter().any(Option::is_some) {
                c.aviso(Ok(tr!("Se conservan tus colores propios; en Estilo puedes volver a los del clan").into()));
            }
        }
    });

    al!(d, c, on_ver_estilo, move || {
        // La rueda pudo quedar en el fondo del árbol.
        if c.color_elegido() == COLOR_ARBOL {
            c.app().global::<Datos>().set_color_elegido(0);
            c.mostrar_color();
        }
        c.mostrar_banners();
    });
    al!(d, c, on_elegir_patron, move |i| {
        let Some((id, _)) = PATRONES.get(i as usize) else { return };
        c.e.borrow_mut().ficha.arbol_patron = (*id).into();
        c.marcar();
        c.pedir_arbol();
    });
    al!(d, c, on_elegir_banner, move |i| {
        match tema::TEMAS.get(i as usize) {
            Some(t) => {
                let f = &mut c.e.borrow_mut().ficha;
                // Vacío: sigue al clan si después se cambia.
                f.banner = if t.id == f.tema { String::new() } else { t.id.into() };
            }
            None if c.e.borrow().ficha.banner_imagen.is_none() => return c.cargar_banner(),
            None => c.e.borrow_mut().ficha.banner = "imagen".into(),
        }
        c.cambio();
    });
    al!(d, c, on_cargar_banner, move || c.cargar_banner());
    // Otro relleno empieza desde su tamaño de partida y centrado.
    al!(d, c, on_relleno_banner, move |n| {
        {
            let f = &mut c.e.borrow_mut().ficha;
            f.banner_relleno = (n.max(0) as u8).min(modelo::RELLENO_MOSAICO);
            (f.banner_zoom, f.banner_encuadre, f.banner_y) = (100.0, 50.0, Some(50.0));
        }
        c.mostrar_encuadre_banner();
        c.cambio();
    });
    al!(d, c, on_centrar_banner, move || {
        {
            let f = &mut c.e.borrow_mut().ficha;
            (f.banner_zoom, f.banner_encuadre, f.banner_y) = (100.0, 50.0, Some(50.0));
        }
        c.mostrar_encuadre_banner();
        c.cambio();
    });
    al!(d, c, on_quitar_banner, move || {
        {
            let f = &mut c.e.borrow_mut().ficha;
            (f.banner, f.banner_imagen) = (String::new(), None);
        }
        c.cambio();
    });
    al!(d, c, on_elegir_color, move |i| {
        c.app().global::<Datos>().set_color_elegido(i);
        c.mostrar_color();
    });
    // Posición en la rueda, de -1 a 1 desde el centro.
    al!(d, c, on_tocar_rueda, move |x, y| {
        let app = c.app();
        let d = app.global::<Datos>();
        d.set_color_tono((y.atan2(x) / std::f32::consts::TAU).rem_euclid(1.0));
        d.set_color_saturacion(x.hypot(y).min(1.0));
        if d.get_color_brillo() < 5.0 {
            d.set_color_brillo(100.0); // sobre negro, la rueda no tendría efecto
        }
        d.invoke_color_hsv();
    });
    al!(d, c, on_color_hsv, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let v = tema::de_hsv([d.get_color_tono(), d.get_color_saturacion(), d.get_color_brillo() / 100.0]);
        d.set_color_hex(format!("#{v:06X}").into());
        c.pintar(Some(v));
    });
    al!(d, c, on_color_escrito, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        if let Some(v) = tema::de_hex(&d.get_color_hex()) {
            let [h, s, b] = tema::a_hsv(v);
            d.set_color_tono(h);
            d.set_color_saturacion(s);
            d.set_color_brillo(b * 100.0);
            c.pintar(Some(v));
        }
    });
    al!(d, c, on_color_del_clan, move |todos| {
        if todos {
            c.e.borrow_mut().ficha.colores = Default::default();
        }
        c.pintar(None);
        c.mostrar_color();
    });

    al!(d, c, on_stat_valor, move |i, v| {
        let i = i as usize;
        let mut e = c.e.borrow_mut();
        let pedido = v.clamp(0, e.ficha.estrellas as i32) as u8;
        let ok = e.ficha.poner_stat(i, pedido);
        let Some(f) = filas_stats(&e.ficha).into_iter().nth(i) else { return };
        let (minimo, maximo, fija) = e.ficha.rango_stat(i);
        let stats = e.stats.clone();
        drop(e);
        stats.set_row_data(i, f);
        c.mostrar_puntos();
        c.cambio();
        c.aviso(if ok {
            Ok(String::new())
        } else if fija && !(minimo..=maximo).contains(&pedido) {
            Err(tr!("En este servidor va de {} a {} para ese clan. Abre el candado para cambiarlo.", minimo, maximo))
        } else {
            Err(tr!("No quedan puntos: sube el límite o baja otra estadística").into())
        });
    });
    al!(d, c, on_stat_nombre, move |i, t| {
        if let Some(s) = c.e.borrow_mut().ficha.stats.get_mut(i as usize) {
            s.nombre = t.into();
        }
        // El nombre nuevo puede tener una regla del servidor.
        if c.e.borrow_mut().ficha.aplicar_reglas() {
            c.mostrar_reglas();
        }
        c.cambio();
    });
    al!(d, c, on_stat_agregar, move || {
        let mut e = c.e.borrow_mut();
        let err = if e.ficha.stats.len() >= MAX_STATS {
            Some(tr!("El máximo es de {} estadísticas", MAX_STATS))
        } else {
            // Sin puntos libres entra con cero estrellas.
            let valor = (e.ficha.puntos() < e.ficha.limite) as u8;
            e.ficha.stats.push(Stat { nombre: tr!("Nueva").into(), valor });
            None
        };
        drop(e);
        match err {
            Some(m) => c.aviso(Err(m)),
            None => {
                c.mostrar_stats();
                c.cambio();
            }
        }
    });
    al!(d, c, on_stat_quitar, move |i| {
        let nombre = match c.e.borrow().ficha.stats.get(i as usize) {
            Some(s) => s.nombre.trim().to_string(),
            None => return,
        };
        let texto = if nombre.is_empty() {
            tr!("¿Borrar esta estadística? Se perderán su nombre y sus estrellas.").to_string()
        } else {
            tr!("¿Borrar la estadística «{}»? Se perderán su nombre y sus estrellas.", nombre)
        };
        c.pedir_confirmacion(Pendiente::Stat(i as usize), tr!("Borrar estadística"), &texto);
    });
    al!(d, c, on_stat_llevar, move |desde, hasta| {
        {
            let stats = &mut c.e.borrow_mut().ficha.stats;
            let (desde, hasta) = (desde as usize, hasta as usize);
            if desde >= stats.len() || hasta >= stats.len() || desde == hasta {
                return;
            }
            let s = stats.remove(desde);
            stats.insert(hasta, s);
        }
        // Diferido: el asa que lo pidió es parte de la fila que se rehace.
        let c = c.clone();
        Timer::single_shot(Duration::ZERO, move || {
            c.mostrar_stats();
            c.cambio();
        });
    });
    al!(d, c, on_ver_stats, move || c.mostrar_grafico());
    al!(d, c, on_cambiar_limite, move |v| {
        {
            let f = &mut c.e.borrow_mut().ficha;
            f.limite = v.clamp(1, f.estrellas as i32 * MAX_STATS as i32) as u32;
        }
        c.mostrar_puntos();
        c.cambio();
    });
    al!(d, c, on_cambiar_estrellas, move |v| {
        let usadas = {
            let f = &mut c.e.borrow_mut().ficha;
            let usadas = f.stats.iter().map(|s| s.valor).max().unwrap_or(1);
            let v = v.clamp(ESTRELLAS as i32, MAX_ESTRELLAS as i32) as u8;
            // No se borran estrellas ya puestas: primero hay que bajar esa estadística.
            f.estrellas = v.max(usadas);
            f.limite = f.limite.min(f.estrellas as u32 * MAX_STATS as u32);
            (f.estrellas != v).then_some(usadas)
        };
        c.mostrar_reglas();
        c.cambio();
        c.aviso(match usadas {
            Some(n) => Err(tr!("Hay una estadística con {} estrellas: bájala primero", n)),
            None => Ok(String::new()),
        });
    });

    // Servidores.
    al!(d, c, on_elegir_servidor, move |n| {
        let s = (n > 0).then(|| c.opciones_servidor().get(n as usize - 1).cloned()).flatten();
        {
            let f = &mut c.e.borrow_mut().ficha;
            f.servidor = s;
            f.candado = true;
        }
        // Diferido: la lista que lo pidió se está cerrando y sus opciones se rehacen.
        let c = c.clone();
        Timer::single_shot(Duration::ZERO, move || c.aplicar_reglas());
    });
    al!(d, c, on_cambiar_candado, move || {
        {
            let f = &mut c.e.borrow_mut().ficha;
            f.candado = !f.candado;
        }
        c.aplicar_reglas();
    });
    al!(d, c, on_nuevo_servidor, move || {
        if c.e.borrow().servidores.len() >= servidor::MAX_SERVIDORES {
            return c.aviso(Err(tr!("El máximo es de {} servidores", servidor::MAX_SERVIDORES)));
        }
        c.editar_servidor(Servidor::default());
    });
    al!(d, c, on_editar_servidor, move |id| {
        let s = c.e.borrow().servidores.iter().find(|s| s.id == id.as_str()).cloned();
        if let Some(s) = s {
            c.editar_servidor(s);
        }
    });
    al!(d, c, on_personaje_de_servidor, move |id| {
        let Some(s) = c.e.borrow().servidores.iter().find(|s| s.id == id.as_str()).cloned() else { return };
        let nombre = s.nombre.clone();
        let mut f = Ficha { servidor: Some(s), ..Default::default() };
        f.aplicar_reglas();
        let nuevo = almacen::nuevo_id();
        c.abrir(nuevo.clone(), f, false);
        if c.e.borrow().id == nuevo {
            c.app().set_pagina(PAG_IDENTIDAD);
            c.aviso(Ok(tr!("Personaje nuevo con las reglas de {}: se guarda solo cuando empiezas a escribir", nombre)));
        }
    });
    al!(d, c, on_exportar_reglas, move |id| c.exportar_reglas(&id));
    al!(d, c, on_compartir_reglas, move |id| c.compartir_reglas(&id));
    al!(d, c, on_importar_reglas, move |t| c.importar_reglas(&t));
    al!(d, c, on_copiar_reglas, move |t| {
        let app = c.app();
        app.global::<Datos>().set_reglas_aviso(plataforma::copiar_texto(&t).map_or_else(|m| m.into(), |()| tr!("Enlace copiado").into()));
    });
    d.on_pegar_reglas(|| plataforma::leer_texto().unwrap_or_default().trim().into());
    al!(d, c, on_borrar_servidor, move |id| {
        let Some(s) = c.e.borrow().servidores.iter().find(|s| s.id == id.as_str()).cloned() else { return };
        let texto = tr!("¿Borrar el servidor «{}»? Los personajes que lo usan conservan sus reglas.", s.nombre);
        c.pedir_confirmacion(Pendiente::Servidor(s.id), tr!("Borrar servidor"), &texto);
    });
    al!(d, c, on_borrador_numero, move |cual, v| {
        {
            let s = &mut c.e.borrow_mut().borrador;
            let v = v.max(0) as u32;
            match cual {
                0 => {
                    let nuevas = v.clamp(ESTRELLAS as u32, MAX_ESTRELLAS as u32) as u8;
                    // Una regla que llegaba hasta el tope sigue llegando.
                    let antes = std::mem::replace(&mut s.estrellas, nuevas);
                    s.reglas.iter_mut().filter(|r| r.maximo == antes).for_each(|r| r.maximo = nuevas);
                    for r in &mut s.reglas {
                        r.maximo = r.maximo.min(nuevas);
                        r.minimo = r.minimo.min(r.maximo);
                    }
                }
                3 => s.limitar_habilidades = v > 0,
                1 => s.puntos = v.clamp(1, servidor::MAX_PUNTOS),
                _ => s.habilidades = v.min(servidor::MAX_HABILIDADES),
            }
        }
        c.mostrar_borrador();
    });
    al!(d, c, on_regla_agregar, move || {
        let e = &mut *c.e.borrow_mut();
        if e.borrador.reglas.len() < servidor::MAX_REGLAS {
            let r = Regla { clan: tr!(tema::TEMAS[0].nombre).into(), stat: tr!(modelo::STATS[0]).into(), minimo: 0, maximo: e.borrador.estrellas };
            e.reglas.push(fila_regla(&r));
            e.borrador.reglas.push(r);
        }
    });
    al!(d, c, on_regla_quitar, move |n| {
        // Diferido: el botón que lo pidió es parte de la fila que desaparece.
        let c = c.clone();
        Timer::single_shot(Duration::ZERO, move || {
            let e = &mut *c.e.borrow_mut();
            if (n as usize) < e.borrador.reglas.len() {
                e.borrador.reglas.remove(n as usize);
                // Lista entera: así ninguna fila conserva lo escrito en otra.
                e.reglas.set_vec(e.borrador.reglas.iter().map(fila_regla).collect::<Vec<_>>());
            }
        });
    });
    al!(d, c, on_regla_texto, move |n, clan, t| {
        if let Some(r) = c.e.borrow_mut().borrador.reglas.get_mut(n as usize) {
            if !clan {
                r.stat = t.into();
            } else {
                r.clan = if t == tr!("Todos los clanes") { String::new() } else { t.into() };
            }
        }
    });
    al!(d, c, on_regla_numero, move |n, maximo, v| {
        {
            let s = &mut c.e.borrow_mut().borrador;
            let tope = s.estrellas as i32;
            let Some(r) = s.reglas.get_mut(n as usize) else { return };
            // Al empujar uno contra el otro, se corren los dos.
            let v = v.clamp(0, tope) as u8;
            if maximo {
                (r.maximo, r.minimo) = (v, r.minimo.min(v));
            } else {
                (r.minimo, r.maximo) = (v, r.maximo.max(v));
            }
        }
        c.mostrar_borrador();
    });
    al!(d, c, on_don_agregar, move || {
        let e = &mut *c.e.borrow_mut();
        if e.borrador.dones.len() < servidor::MAX_DONES {
            // El primer clan que todavía no tiene la suya.
            let libre = tema::TEMAS.iter().map(|t| tr!(t.nombre)).find(|n| !e.borrador.dones.iter().any(|d| d.clan == *n));
            let don = Don { clan: libre.unwrap_or_default().into(), texto: String::new() };
            e.dones.push(fila_don(&don));
            e.borrador.dones.push(don);
        }
    });
    al!(d, c, on_don_quitar, move |n| {
        // Diferido, como las reglas.
        let c = c.clone();
        Timer::single_shot(Duration::ZERO, move || {
            let e = &mut *c.e.borrow_mut();
            if (n as usize) < e.borrador.dones.len() {
                e.borrador.dones.remove(n as usize);
                e.dones.set_vec(e.borrador.dones.iter().map(fila_don).collect::<Vec<_>>());
            }
        });
    });
    al!(d, c, on_don_texto, move |n, clan, t| {
        if let Some(d) = c.e.borrow_mut().borrador.dones.get_mut(n as usize) {
            if !clan {
                d.texto = t.into();
            } else {
                d.clan = if t == tr!("Todos los clanes") { String::new() } else { t.into() };
            }
        }
    });
    al!(d, c, on_mostrar_habilidad_clan, move |si| {
        c.e.borrow_mut().ficha.ver_habilidad_clan = si;
        c.cambio();
    });
    al!(d, c, on_guardar_servidor, move || c.guardar_borrador());

    al!(d, c, on_cargar_retrato, move || {
        c.pedir_imagen(1400, |c, i| {
            {
                let f = &mut c.e.borrow_mut().ficha;
                f.mini = i.miniatura(88);
                f.retrato = Some(i);
                // Imagen nueva: encuadre desde cero.
                (f.retrato_zoom, f.retrato_x, f.retrato_y) = (modelo::RETRATO_ZOOM, modelo::RETRATO_X, modelo::RETRATO_Y);
            }
            c.mostrar_retrato();
            c.app().global::<Datos>().set_tiene_retrato(true);
            c.cambio();
        })
    });
    al!(d, c, on_centrar_retrato, move || {
        {
            let f = &mut c.e.borrow_mut().ficha;
            (f.retrato_zoom, f.retrato_x, f.retrato_y) = (modelo::RETRATO_ZOOM, modelo::RETRATO_X, modelo::RETRATO_Y);
        }
        c.mostrar_retrato();
        c.cambio();
    });
    al!(d, c, on_quitar_retrato, move || {
        {
            let f = &mut c.e.borrow_mut().ficha;
            (f.retrato, f.mini) = (None, None);
        }
        c.mostrar_retrato();
        c.app().global::<Datos>().set_tiene_retrato(false);
        c.cambio();
    });
    al!(d, c, on_cargar_sticker, move || {
        let c2 = c.clone();
        plataforma::elegir(&c.app(), Pedido::Imagenes, move |archivos| {
            for a in archivos {
                match Imagen::desde_bytes(&a.datos) {
                    Ok(i) => {
                        c2.recordar_sticker(&i);
                        c2.agregar_sticker(i, 260.0);
                    }
                    Err(m) => c2.aviso(Err(m)),
                }
            }
        });
    });
    al!(d, c, on_mi_sticker, move |i| {
        let Some(r) = c.e.borrow().mis_stickers.get(i as usize).cloned() else { return };
        match std::fs::read(&r).map_err(|e| e.to_string()).and_then(|d| Imagen::desde_bytes(&d)) {
            Ok(i) => c.agregar_sticker(i, 260.0),
            Err(m) => c.aviso(Err(m)),
        }
    });
    al!(d, c, on_quitar_mi_sticker, move |i| {
        let c = c.clone();
        // Diferido: el botón que disparó esto pertenece a la fila que desaparece.
        Timer::single_shot(Duration::ZERO, move || {
            let mut e = c.e.borrow_mut();
            if (i as usize) < e.mis_stickers.len() {
                let _ = std::fs::remove_file(e.mis_stickers.remove(i as usize));
                e.miniaturas.remove(i as usize);
            }
        });
    });
    al!(d, c, on_pegar_sticker, move || {
        match plataforma::pegar_imagen() {
            Ok(i) => {
                c.recordar_sticker(&i);
                c.agregar_sticker(i, 260.0);
            }
            Err(m) => c.aviso(Err(m)),
        }
    });
    al!(d, c, on_emoji_sticker, move |i| {
        let Some(&n) = c.e.borrow().emojis.get(i as usize) else { return };
        let pm = c.e.borrow_mut().fuentes.emoji(EMOJIS[n], 320);
        if let Some(Ok(img)) = pm.map(|p| Imagen::desde_rgba(320, 320, p.take_demultiplied())) {
            c.agregar_sticker(img, 120.0);
        }
    });
    // Un emoji escrito o elegido en el panel de emojis del sistema se vuelve sticker.
    // Se lee un momento después: un emoji de varios caracteres (❤️, 🐈‍⬛) puede llegar en partes.
    al!(d, c, on_emoji_escrito, move || {
        let c = c.clone();
        Timer::single_shot(Duration::from_millis(150), move || {
            let app = c.app();
            let d = app.global::<Datos>();
            let t = d.get_emoji_otro().trim().to_string();
            if t.is_empty() || t.chars().any(char::is_alphanumeric) || !t.chars().any(|ch| ch as u32 >= 0x2000) {
                return;
            }
            d.set_emoji_otro("".into());
            let pm = c.e.borrow_mut().fuentes.emoji(&t, 320);
            match pm.map(|p| Imagen::desde_rgba(320, 320, p.take_demultiplied())) {
                Some(Ok(img)) => c.agregar_sticker(img, 120.0),
                _ => c.aviso(Err(tr!("Este emoji no se puede dibujar en este dispositivo").into())),
            }
        });
    });
    d.on_abrir_emojis(plataforma::panel_emojis);
    let toques = RefCell::new(sorpresa::Toques::default());
    al!(d, c, on_tocar_logo, move || {
        let aparece = toques.borrow_mut().tocar(std::time::Instant::now());
        plataforma::sonar(sorpresa::MAULLIDO);
        if aparece && let Ok(i) = Imagen::desde_bytes(sorpresa::DIBUJO) {
            let app = c.app();
            let d = app.global::<Datos>();
            d.set_dedicatoria(a_slint(&i.pix));
            d.set_ver_dedicatoria(true);
        }
    });
    al!(d, c, on_seleccionar, move |i| c.seleccionar(i));
    al!(d, c, on_mover, move |i, dx, dy| {
        let i = i as usize;
        let mut e = c.e.borrow_mut();
        let alto = e.capas.as_ref().map_or(1180.0, |c| c.alto);
        let Some(s) = e.ficha.stickers.get_mut(i) else { return };
        s.x = (s.x + dx).clamp(0.0, dibujo::ANCHO);
        s.y = (s.y + dy).clamp(0.0, alto);
        let (f, m) = (fila(s), e.stickers.clone());
        drop(e);
        m.set_row_data(i, f);
        c.recomponer();
        c.marcar();
    });
    al!(d, c, on_ajustar_sticker, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let i = d.get_elegido() as usize;
        let mut e = c.e.borrow_mut();
        let Some(s) = e.ficha.stickers.get_mut(i) else { return };
        s.ancho = d.get_tam_sticker().clamp(30.0, 900.0);
        s.giro = d.get_giro();
        s.detras = d.get_detras();
        let (f, m) = (fila(s), e.stickers.clone());
        drop(e);
        m.set_row_data(i, f);
        c.recomponer();
        c.marcar();
    });
    al!(d, c, on_borrar_sticker, move || {
        let i = c.app().global::<Datos>().get_elegido() as usize;
        if i < c.e.borrow().ficha.stickers.len() {
            c.e.borrow_mut().ficha.stickers.remove(i);
            c.mostrar_stickers(-1);
            c.recomponer();
            c.marcar();
        }
    });
    al!(d, c, on_al_frente, move || {
        let i = c.app().global::<Datos>().get_elegido() as usize;
        let n = c.e.borrow().ficha.stickers.len();
        if i < n {
            let s = &mut c.e.borrow_mut().ficha.stickers;
            let x = s.remove(i);
            s.push(x);
        }
        c.mostrar_stickers(n as i32 - 1);
        c.recomponer();
        c.marcar();
    });

    // ───── Árbol genealógico ─────
    al!(d, c, on_ver_arbol, move || {
        c.leer();
        let i = c.app().global::<Datos>().get_familiar();
        c.mostrar_familia(i);
        c.e.borrow_mut().arbol_hecho = None;
        c.dibujar_arbol();
    });
    al!(d, c, on_vista_arbol, move |x, y, w, h, esc| {
        let esc = esc * c.app().window().scale_factor();
        if [x, y, w, h, esc].iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0 && esc > 0.0 {
            c.e.borrow_mut().camara = Some(([x, y, w, h], esc));
            c.programar_arbol();
        }
    });
    al!(d, c, on_agregar_familiar, move || c.agregar_familiar(Familiar::default()));
    al!(d, c, on_agregar_personaje, move |id| {
        c.leer();
        let f = if id.as_str() == c.e.borrow().id {
            Ok(c.e.borrow().ficha.clone())
        } else {
            c.e.borrow().almacen.cargar(&id)
        };
        match f {
            Ok(f) => {
                let imagen = f.retrato.as_ref().and_then(|r| r.miniatura(400)).or(f.mini);
                c.agregar_familiar(Familiar { nombre: f.nombre.trim().into(), imagen, ..Default::default() });
            }
            Err(m) => c.aviso(Err(tr!("No se pudo abrir: {}", m))),
        }
    });
    al!(d, c, on_elegir_familiar, move |i| c.mostrar_familiar(i));
    // Arrastrar no redibuja el árbol: al empezar se dibuja una vez sin ese gato y su recuadro
    // suelto; mientras tanto sólo se mueven el recuadro y sus uniones; al soltar, todo de nuevo.
    al!(d, c, on_mover_familiar, move |i, dx, dy| {
        let app = c.app();
        let d = app.global::<Datos>();
        let i = i as usize;
        let mut e = c.e.borrow_mut();
        let Some(g) = e.ficha.arbol.get_mut(i) else { return };
        (g.x, g.y) = modelo::dentro(g.x + dx, g.y + dy);
        let (id, x, y, m) = (g.id, g.x, g.y, e.familia.clone());
        let empieza = e.arrastre != Some(id);
        if empieza {
            e.arrastre = Some(id);
            let esc = e.camara.map_or(1.0, |c| c.1);
            let Estado { ficha, fuentes, .. } = &mut *e;
            let suelto = dibujo::arbol::recuadro(ficha, fuentes, id, esc);
            d.set_arbol_caja(suelto.map(|p| a_slint(&p)).unwrap_or_default());
            d.set_arbol_tinta(color(dibujo::arbol::tinta(ficha)));
        }
        let trazos = dibujo::arbol::trazos(&e.ficha, id);
        drop(e);
        if let Some(f) = m.row_data(i) {
            m.set_row_data(i, FamiliarFila { x, y, ..f });
        }
        d.set_arbol_trazos(trazos.into());
        if empieza {
            d.set_arrastrando(i as i32);
            c.e.borrow_mut().arbol_hecho = None;
            c.dibujar_arbol();
        }
        c.marcar();
    });
    al!(d, c, on_soltar_familiar, move || {
        if c.e.borrow_mut().arrastre.take().is_some() {
            let app = c.app();
            let d = app.global::<Datos>();
            c.e.borrow_mut().arbol_hecho = None;
            c.dibujar_arbol();
            d.set_arrastrando(-1);
            d.set_arbol_trazos(SharedString::new());
            c.mostrar_encuadre();
        }
    });
    al!(d, c, on_familiar_editado, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let i = d.get_familiar();
        let mut e = c.e.borrow_mut();
        let Some(g) = e.ficha.arbol.get_mut(i.max(0) as usize).filter(|_| i >= 0) else { return };
        g.nombre = d.get_familiar_nombre().into();
        let (nombre, m) = (nombre_o_nada(&g.nombre), e.familia.clone());
        drop(e);
        if let Some(f) = m.row_data(i as usize) {
            m.set_row_data(i as usize, FamiliarFila { nombre: nombre.into(), ..f });
        }
        c.marcar();
        c.pedir_arbol();
    });
    al!(d, c, on_sexo_familiar, move |macho| {
        let i = c.app().global::<Datos>().get_familiar();
        let cambio = match c.e.borrow_mut().ficha.arbol.get_mut(i.max(0) as usize).filter(|_| i >= 0) {
            Some(g) if g.macho != macho => {
                g.macho = macho;
                true
            }
            _ => false,
        };
        if cambio {
            c.cambio_arbol(i);
        }
    });
    al!(d, c, on_imagen_familiar, move || {
        let i = c.app().global::<Datos>().get_familiar();
        let id = c.e.borrow().ficha.arbol.get(i.max(0) as usize).filter(|_| i >= 0).map(|g| g.id);
        let Some(id) = id else { return };
        c.pedir_imagen(400, move |c, img| {
            // Se busca por id: mientras se elegía la imagen pudo cambiar el orden.
            let n = {
                let a = &mut c.e.borrow_mut().ficha.arbol;
                a.iter().position(|g| g.id == id).inspect(|&n| a[n].imagen = Some(img))
            };
            if let Some(n) = n {
                c.cambio_arbol(n as i32);
            }
        });
    });
    al!(d, c, on_quitar_imagen_familiar, move || {
        let i = c.app().global::<Datos>().get_familiar();
        if let Some(g) = c.e.borrow_mut().ficha.arbol.get_mut(i.max(0) as usize).filter(|_| i >= 0) {
            g.imagen = None;
        }
        c.cambio_arbol(i);
    });
    al!(d, c, on_elegir_padre, move |lugar, n| {
        let i = c.app().global::<Datos>().get_familiar();
        let lugar = lugar.clamp(0, 1) as usize;
        let id = c.e.borrow().padres[lugar].get(n.max(0) as usize).copied().flatten();
        if let Some(g) = c.e.borrow_mut().ficha.arbol.get_mut(i.max(0) as usize).filter(|_| i >= 0) {
            g.poner_padre(lugar, id);
        }
        c.e.borrow_mut().ficha.exigir_adoptivo(i.max(0) as usize, lugar);
        c.cambio_arbol(i);
    });
    al!(d, c, on_padre_adoptivo, move |lugar, si| {
        let i = c.app().global::<Datos>().get_familiar();
        let lugar = lugar.clamp(0, 1) as usize;
        if let Some(g) = c.e.borrow_mut().ficha.arbol.get_mut(i.max(0) as usize).filter(|_| i >= 0) {
            g.adoptivos[lugar] = si;
        }
        // Si era el único y hace falta uno, la marca pasa al otro.
        c.e.borrow_mut().ficha.exigir_adoptivo(i.max(0) as usize, 1 - lugar);
        c.cambio_arbol(i);
    });
    al!(d, c, on_borrar_familiar, move || {
        let i = c.app().global::<Datos>().get_familiar();
        let Some(nombre) = c.e.borrow().ficha.arbol.get(i.max(0) as usize).filter(|_| i >= 0).map(|g| g.nombre.trim().to_string())
        else {
            return;
        };
        // En la computadora no se pregunta: se devuelve con Ctrl+Z.
        if !plataforma::MOVIL {
            // Se difiere: el botón que disparó esto desaparece con el gato.
            let c = c.clone();
            Timer::single_shot(Duration::ZERO, move || c.quitar_familiar(i as usize));
            return;
        }
        let texto = if nombre.is_empty() {
            tr!("¿Quitar este gato del árbol? Se borran su recuadro, su imagen y sus uniones.").to_string()
        } else {
            tr!("¿Quitar a {} del árbol? Se borran su recuadro, su imagen y sus uniones.", nombre)
        };
        c.pedir_confirmacion(Pendiente::Familiar(i as usize), tr!("Quitar del árbol"), &texto);
    });
    al!(d, c, on_devolver_familiar, move || {
        let fila = {
            let mut e = c.e.borrow_mut();
            let Some(q) = e.quitados.pop() else { return };
            let nombre = nombre_o_nada(&q.gato.nombre);
            e.ficha.devolver_familiar(q).map(|n| (n, nombre))
        };
        match fila {
            Some((n, nombre)) => {
                c.cambio_arbol(n as i32);
                c.aviso(Ok(tr!("{} volvió al árbol", nombre)));
            }
            None => c.aviso(Err(tr!("El árbol admite hasta {} gatos", modelo::MAX_FAMILIARES))),
        }
    });
    al!(d, c, on_exportar_arbol, move || {
        c.leer();
        let nombre = c.e.borrow().ficha.nombre.trim().to_string();
        if c.e.borrow().ficha.arbol.is_empty() {
            return c.aviso(Err(tr!("Agrega al menos un gato al árbol").into()));
        }
        let titulo = if nombre.is_empty() { tr!("Árbol genealógico").to_string() } else { tr!("Árbol genealógico de {}", nombre) };
        let archivo = format!("{} - {}.png", c.nombre_archivo("png").trim_end_matches(".png"), tr!("árbol"));
        let datos = || {
            let mut e = c.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            let pm = dibujo::arbol::imagen(ficha, fuentes, &titulo).ok_or_else(|| tr!("El árbol es demasiado grande").to_string())?;
            exportar::png_de(pm)
        };
        if let Some(r) = plataforma::guardar(&c.app(), &archivo, "png", datos) {
            c.aviso(r.map_err(|e| tr!("No se pudo exportar: {}", e)));
        }
    });

    // ───── Línea temporal ─────
    al!(d, c, on_agregar_suceso, move || {
        let i = c.app().global::<Datos>().get_suceso();
        let n = {
            let s = &mut c.e.borrow_mut().ficha.sucesos;
            if s.len() >= modelo::MAX_SUCESOS {
                None
            } else {
                // Después del que está abierto, o al final.
                let n = if i >= 0 && (i as usize) < s.len() { i as usize + 1 } else { s.len() };
                s.insert(n, Suceso::default());
                Some(n)
            }
        };
        match n {
            Some(n) => {
                let c = c.clone();
                // Diferido: el editor abierto (si lo hay) pertenece a una fila que se rehace.
                Timer::single_shot(Duration::ZERO, move || {
                    c.mostrar_sucesos(n as i32);
                    c.marcar();
                });
            }
            None => c.aviso(Err(tr!("La línea temporal admite hasta {} sucesos", modelo::MAX_SUCESOS))),
        }
    });
    al!(d, c, on_elegir_suceso, move |i| c.mostrar_suceso(i));
    al!(d, c, on_suceso_editado, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let i = d.get_suceso();
        let mut e = c.e.borrow_mut();
        let Some(s) = e.ficha.sucesos.get_mut(i.max(0) as usize).filter(|_| i >= 0) else { return };
        s.cuando = d.get_suceso_cuando().into();
        s.titulo = d.get_suceso_titulo().into();
        s.texto = d.get_suceso_texto().into();
        let (fila, m) = (fila_suceso(s), e.sucesos.clone());
        drop(e);
        if m.row_data(i as usize).as_ref() != Some(&fila) {
            m.set_row_data(i as usize, fila);
        }
        c.marcar();
    });
    al!(d, c, on_mover_suceso, move |paso| {
        let i = c.app().global::<Datos>().get_suceso();
        let movido = {
            let s = &mut c.e.borrow_mut().ficha.sucesos;
            let j = i + paso;
            if i >= 0 && j >= 0 && (i as usize) < s.len() && (j as usize) < s.len() {
                s.swap(i as usize, j as usize);
                Some(j)
            } else {
                None
            }
        };
        if let Some(j) = movido {
            let c = c.clone();
            Timer::single_shot(Duration::ZERO, move || {
                c.mostrar_sucesos(j);
                c.marcar();
            });
        }
    });
    al!(d, c, on_borrar_suceso, move || {
        let i = c.app().global::<Datos>().get_suceso();
        let Some(titulo) = c.e.borrow().ficha.sucesos.get(i.max(0) as usize).filter(|_| i >= 0).map(|s| s.titulo.trim().to_string())
        else {
            return;
        };
        let texto = if titulo.is_empty() {
            tr!("¿Borrar este suceso de la línea temporal? Se perderá lo que escribiste.").to_string()
        } else {
            tr!("¿Borrar «{}» de la línea temporal? Se perderá lo que escribiste.", titulo)
        };
        c.pedir_confirmacion(Pendiente::Suceso(i as usize), tr!("Borrar suceso"), &texto);
    });

    // ───── Enfermedades ─────
    al!(d, c, on_agregar_enfermedad, move || {
        let n = {
            let v = &mut c.e.borrow_mut().ficha.enfermedades;
            // Una que quedó sin escribir se reusa.
            v.iter().position(Enfermedad::vacia).or_else(|| {
                (v.len() < modelo::MAX_ENFERMEDADES).then(|| {
                    v.push(Enfermedad::default());
                    v.len() - 1
                })
            })
        };
        match n {
            Some(n) => {
                let c = c.clone();
                // Diferido: el editor abierto (si lo hay) pertenece a una fila que se rehace.
                Timer::single_shot(Duration::ZERO, move || {
                    c.mostrar_enfermedades(n as i32);
                    c.cambio();
                });
            }
            None => c.aviso(Err(tr!("Se pueden agregar hasta {} enfermedades", modelo::MAX_ENFERMEDADES))),
        }
    });
    al!(d, c, on_elegir_enfermedad, move |i| c.mostrar_enfermedad(i));
    al!(d, c, on_enfermedad_editada, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let i = d.get_enfermedad();
        let mut e = c.e.borrow_mut();
        let Some(x) = e.ficha.enfermedades.get_mut(i.max(0) as usize).filter(|_| i >= 0) else { return };
        x.nombre = d.get_enfermedad_nombre().into();
        x.sintomas = d.get_enfermedad_sintomas().into();
        let (fila, m) = (SharedString::from(x.nombre.trim()), e.enfermedades.clone());
        drop(e);
        if m.row_data(i as usize).as_ref() != Some(&fila) {
            m.set_row_data(i as usize, fila);
        }
        c.cambio();
    });
    al!(d, c, on_borrar_enfermedad, move || {
        let i = c.app().global::<Datos>().get_enfermedad();
        let Some(x) = c.e.borrow().ficha.enfermedades.get(i.max(0) as usize).filter(|_| i >= 0).cloned() else { return };
        let nombre = x.nombre.trim();
        let texto = if nombre.is_empty() {
            tr!("¿Borrar esta enfermedad? Se perderá lo que escribiste.").to_string()
        } else {
            tr!("¿Borrar «{}» de las enfermedades? Se perderá lo que escribiste.", nombre)
        };
        c.pedir_confirmacion(Pendiente::Enfermedad(i as usize), tr!("Borrar enfermedad"), &texto);
    });

    al!(d, c, on_cargar_fuente, move || {
        let c2 = c.clone();
        plataforma::elegir(&c.app(), Pedido::Fuente, move |archivos| {
            let Some(a) = archivos.into_iter().next() else { return };
            let base = a.nombre.rsplit_once('.').map_or(a.nombre.as_str(), |(n, _)| n).trim();
            let nombre = if base.is_empty() { "Propia".to_string() } else { base.to_string() };
            let res = {
                let mut e = c2.e.borrow_mut();
                e.fuentes.agregar(&nombre, &a.datos).map(|()| {
                    if !e.ficha.fuentes_propias.iter().any(|f| f.nombre == nombre) {
                        e.ficha.fuentes_propias.push(FuentePropia { nombre: nombre.clone(), datos: a.datos });
                    }
                    tr!("«{}» ya está en las listas de tipografías", nombre)
                })
            };
            c2.mostrar_fuentes();
            c2.marcar();
            c2.aviso(res);
        });
    });

    al!(d, c, on_cambio_pagina, move |p| {
        if p == PAG_INICIO {
            c.guardar();
            c.mostrar_inicio();
        } else if (PAG_IDENTIDAD..=PAG_ESTILO).contains(&p) {
            c.e.borrow_mut().pagina = p;
            if c.esta_guardado() {
                let mut e = c.e.borrow_mut();
                let id = e.id.clone();
                if e.ajustes.paginas.insert(id, p) != Some(p) {
                    e.almacen.guardar_ajustes(&e.ajustes);
                }
            }
        }
    });
    // Sigue con un personaje en la pestaña donde se dejó; sin id, con el abierto.
    al!(d, c, on_continuar, move |id| {
        if !id.is_empty() {
            c.abrir_guardado(&id);
            if c.e.borrow().id != id.as_str() {
                return;
            }
        }
        let p = c.e.borrow().pagina;
        c.app().set_pagina(p);
    });
    al!(d, c, on_cambio_inicio, move || {
        let mut e = c.e.borrow_mut();
        e.ajustes.inicio_recientes = c.app().global::<Datos>().get_inicio_recientes();
        e.almacen.guardar_ajustes(&e.ajustes);
    });
    al!(d, c, on_empezar_asistente, move || {
        let antes = c.esta_guardado().then(|| c.e.borrow().id.clone());
        let id = almacen::nuevo_id();
        c.abrir(id.clone(), Ficha::default(), false);
        // Si el personaje de antes no se pudo guardar, sigue abierto y ya hay un aviso.
        if c.e.borrow().id == id {
            c.e.borrow_mut().antes = antes;
            c.aviso(Ok(String::new()));
            c.app().global::<Datos>().set_ver_asistente(true);
        }
    });
    al!(d, c, on_terminar_asistente, move |completo| {
        let app = c.app();
        app.global::<Datos>().set_ver_asistente(false);
        app.global::<Datos>().set_ver_previa(false);
        c.guardar();
        let antes = c.e.borrow_mut().antes.take();
        if !c.esta_guardado() && !c.e.borrow().sucia {
            // No se escribió nada: no queda ningún personaje vacío.
            if let Some(id) = antes {
                c.abrir_guardado(&id);
            }
        } else if completo {
            app.set_pagina(PAG_IDENTIDAD);
            app.set_ver_ficha(plataforma::MOVIL);
            c.aviso(Ok(tr!("¡Personaje creado! Puedes cambiar lo que quieras desde las pestañas").into()));
            return;
        } else if !c.e.borrow().sucia {
            c.aviso(Ok(tr!("Lo que escribiste quedó guardado").into()));
        }
        c.mostrar_inicio();
    });
    al!(d, c, on_nuevo, move || {
        c.abrir(almacen::nuevo_id(), Ficha::default(), false);
        c.app().set_pagina(1);
        c.aviso(Ok(tr!("Personaje nuevo: se guarda solo cuando empiezas a escribir").into()));
    });
    al!(d, c, on_elegir_personaje, move |id| c.abrir_guardado(&id));
    al!(d, c, on_duplicar, move |id| {
        c.guardar();
        let f = c.e.borrow().almacen.cargar(&id);
        match f {
            Ok(mut f) => {
                f.nombre = tr!("{} (copia)", f.nombre.trim());
                c.abrir(almacen::nuevo_id(), f, true);
            }
            Err(m) => c.aviso(Err(m)),
        }
    });
    al!(d, c, on_pedir_borrar, move |id| {
        let p = c.e.borrow().personajes.iter().find(|p| p.id == id);
        let nombre = p.map(|p| p.nombre.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| tr!("este personaje").into());
        let texto = tr!("¿Borrar a {}? El borrado es permanente: se perderán su ficha, su historia y sus imágenes, y no se podrá recuperar.", nombre);
        c.pedir_confirmacion(Pendiente::Personaje(id.into()), tr!("Borrar personaje"), &texto);
    });
    al!(d, c, on_confirmar, move |si| {
        c.app().global::<Datos>().set_ver_confirmar(false);
        let Some(cosa) = c.e.borrow_mut().pendiente.take().filter(|_| si) else { return };
        let id = match cosa {
            Pendiente::Personaje(id) => id,
            Pendiente::Subir(datos) => return c.subir_enlace(datos),
            Pendiente::Reglas(s) => return c.recibir_reglas(*s),
            Pendiente::Actualizar => return c.app().global::<Datos>().invoke_actualizar(),
            Pendiente::Importar(f) => {
                let id = almacen::nuevo_id();
                c.conocer_servidor(&f);
                c.abrir(id.clone(), *f, true);
                // Si algo no se pudo guardar, queda a la vista el aviso que lo dice.
                let guardado = {
                    let e = c.e.borrow();
                    e.id == id && !e.sucia
                };
                if guardado {
                    c.app().set_pagina(1);
                    c.aviso(Ok(tr!("Personaje importado").into()));
                }
                return;
            }
            Pendiente::Servidor(id) => {
                let mut v = c.e.borrow().servidores.clone();
                v.retain(|s| s.id != id);
                if c.guardar_servidores(v) {
                    c.mostrar_servidor();
                    c.aviso(Ok(tr!("Servidor borrado").into()));
                }
                return;
            }
            Pendiente::Familiar(i) => {
                let c = c.clone();
                Timer::single_shot(Duration::ZERO, move || c.quitar_familiar(i));
                return;
            }
            Pendiente::Suceso(i) => {
                {
                    let s = &mut c.e.borrow_mut().ficha.sucesos;
                    if i >= s.len() {
                        return;
                    }
                    s.remove(i);
                }
                let c = c.clone();
                Timer::single_shot(Duration::ZERO, move || {
                    c.mostrar_sucesos(-1);
                    c.marcar();
                });
                return;
            }
            Pendiente::Enfermedad(i) => {
                {
                    let v = &mut c.e.borrow_mut().ficha.enfermedades;
                    if i >= v.len() {
                        return;
                    }
                    v.remove(i);
                }
                let c = c.clone();
                Timer::single_shot(Duration::ZERO, move || {
                    c.mostrar_enfermedades(-1);
                    c.cambio();
                });
                return;
            }
            Pendiente::Stat(i) => {
                {
                    let stats = &mut c.e.borrow_mut().ficha.stats;
                    if i >= stats.len() || stats.len() <= 1 {
                        return;
                    }
                    stats.remove(i);
                }
                // Se difiere: el botón que disparó esto pertenece a la fila que desaparece.
                let c = c.clone();
                Timer::single_shot(Duration::ZERO, move || {
                    c.mostrar_stats();
                    c.cambio();
                });
                return;
            }
        };
        let r = c.e.borrow().almacen.borrar(&id);
        if let Err(m) = r {
            return c.aviso(Err(tr!("No se pudo borrar: {}", m)));
        }
        let m = c.e.borrow().personajes.clone();
        if let Some(i) = m.iter().position(|p| p.id == id) {
            m.remove(i);
        }
        {
            let mut e = c.e.borrow_mut();
            e.recientes.retain(|r| *r != id);
            e.ajustes.paginas.remove(&id);
            e.almacen.guardar_ajustes(&e.ajustes);
        }
        if c.e.borrow().id == id {
            c.e.borrow_mut().sucia = false; // que no se vuelva a crear al cambiar
            match m.row_data(0) {
                Some(p) => c.abrir_guardado(&p.id),
                None => c.abrir(almacen::nuevo_id(), Ficha::default(), false),
            }
        }
        c.aviso(Ok(tr!("Personaje borrado").into()));
    });
    al!(d, c, on_importar_ficha, move || c.importar_ficha());
    al!(d, c, on_compartir_enlace, move || c.compartir_enlace());
    al!(d, c, on_abrir_enlace, move || c.abrir_enlace(&plataforma::leer_texto().unwrap_or_default()));
    al!(d, c, on_exportar_ficha, move || c.exportar("warriors", |f, _| f.a_json()));
    al!(d, c, on_exportar_todos, move || c.exportar_todos());
    al!(d, c, on_guardar, move || {
        c.guardar();
    });
    let t = app.global::<Tono>();
    al!(t, c, on_cambio, move || {
        let app = c.app();
        let t = app.global::<Tono>();
        {
            let a = &mut c.e.borrow_mut().ajustes;
            a.claro = t.get_modo_claro();
            a.tema = ventana::tema(t.get_elegido()).into();
            a.acabado = ventana::ACABADOS[t.get_acabado().clamp(0, ventana::ACABADOS.len() as i32 - 1) as usize].0.into();
            ventana::aplicar(&app, a);
        }
        let e = c.e.borrow();
        e.almacen.guardar_ajustes(&e.ajustes);
    });
    al!(d, c, on_ofrecer_version, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        // Si hay otra pregunta abierta, no se la pisa: queda el aviso de arriba.
        // Durante la bienvenida espera: se pregunta después de elegir el idioma.
        if d.get_ver_confirmar() || d.get_elegir_idioma() {
            return;
        }
        let texto = tr!(
            "Salió la versión {} (tienes la {}). ¿Quieres descargarla e instalarla ahora? Tus personajes se conservan.",
            d.get_version_nueva(),
            actualizar::ACTUAL
        );
        PREGUNTADA.set(d.get_version_nueva().into());
        c.pedir_confirmacion(Pendiente::Actualizar, &tr!("Versión nueva"), &texto);
    });
    al!(d, c, on_actualizar, move || {
        // Se guarda antes de bajar nada; el nuevo exe abre el mismo personaje.
        c.leer();
        c.guardar();
        let app = c.app();
        let d = app.global::<Datos>();
        d.set_actualizando(true);
        d.set_aviso_error(false);
        d.set_aviso(tr!("Descargando la versión {}…", d.get_version_nueva()).into());
        let w = app.as_weak();
        std::thread::spawn(move || {
            let r = actualizar::descargar();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = w.upgrade() else { return };
                let d = app.global::<Datos>();
                match r {
                    Ok(nuevo) => d.invoke_instalar(nuevo.to_string_lossy().as_ref().into()),
                    Err(m) => {
                        d.set_actualizando(false);
                        d.set_aviso_error(true);
                        d.set_aviso(m.into());
                    }
                }
            });
        });
    });
    al!(d, c, on_instalar, move |ruta| {
        c.leer();
        c.guardar();
        let app = c.app();
        let d = app.global::<Datos>();
        match plataforma::instalar(std::path::Path::new(ruta.as_str())) {
            Ok(true) => {
                let _ = slint::quit_event_loop();
            }
            Ok(false) => {
                d.set_actualizando(false);
                d.set_version_nueva("".into());
                c.aviso(Ok(tr!("Confirma la instalación en la ventana de Android; tus personajes se conservan").into()));
            }
            Err(m) => {
                d.set_actualizando(false);
                c.aviso(Err(m));
            }
        }
    });
    al!(d, c, on_buscar_version, move || buscar_version(&c.app(), true));
    al!(d, c, on_reporte_adjuntar, move || c.adjuntar_captura());
    al!(d, c, on_reporte_quitar, move |i| {
        let c = c.clone();
        // Diferido: el botón que disparó esto pertenece a la miniatura que desaparece.
        Timer::single_shot(Duration::ZERO, move || {
            let mut e = c.e.borrow_mut();
            if (i as usize) < e.capturas.len() {
                e.capturas.remove(i as usize);
                e.capturas_mini.remove(i as usize);
            }
        });
    });
    al!(d, c, on_reporte_enviar, move || c.enviar_reporte());
    d.on_contar_letras(|t| t.trim().chars().count() as i32);
    al!(d, c, on_abrir_notas, move || mostrar_novedades(&c.app(), novedades::VERSIONES, false));
    al!(d, c, on_copiar_contacto, move || {
        c.aviso(plataforma::copiar_texto(DISCORD_USUARIO).map(|_| tr!("Usuario copiado: {}", DISCORD_USUARIO)));
    });
    al!(d, c, on_abrir_servidor, move || {
        if let Err(m) = plataforma::abrir_enlace(DISCORD_SERVIDOR) {
            c.aviso(Err(tr!("No se pudo abrir el enlace: {}", m)));
        }
    });
    al!(d, c, on_cambio_busqueda, move || {
        let mut e = c.e.borrow_mut();
        e.ajustes.buscar_versiones = c.app().global::<Datos>().get_buscar_versiones();
        e.almacen.guardar_ajustes(&e.ajustes);
    });
    al!(d, c, on_cambiar_idioma, move |codigo| {
        if !idioma::IDIOMAS.contains(&codigo.as_str()) {
            return;
        }
        idioma::poner(&codigo);
        {
            let mut e = c.e.borrow_mut();
            e.ajustes.idioma = codigo.to_string();
            e.ajustes.elegir_idioma = false;
            e.almacen.guardar_ajustes(&e.ajustes);
        }
        let app = c.app();
        app.global::<Datos>().set_idioma(codigo);
        app.global::<Datos>().set_aviso("".into());
        listas(&app);
        c.mostrar_tema();
        c.mostrar_banners();
        c.mostrar_servidor();
        c.redibujar();
        let d = app.global::<Datos>();
        if d.get_elegir_idioma() {
            d.set_elegir_idioma(false);
            // La ficha en blanco nació en castellano: se rehace con los textos del idioma elegido.
            let vacia = !c.esta_guardado() && !c.e.borrow().sucia;
            if vacia {
                c.abrir(almacen::nuevo_id(), Ficha::default(), false);
            }
            c.mostrar_inicio();
            if !d.get_version_nueva().is_empty() {
                d.invoke_ofrecer_version();
            }
        }
    });
    al!(d, c, on_exportar_png, move || c.exportar("png", exportar::png));
    al!(d, c, on_exportar_stats, move || {
        c.leer();
        let nombre = format!("{} - {}", tr!("Estadísticas"), c.nombre_archivo("png"));
        let datos = || {
            let mut e = c.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            exportar::png_de(dibujo::estadisticas(ficha, fuentes, 1.5)?)
        };
        if let Some(r) = plataforma::guardar(&c.app(), &nombre, "png", datos) {
            c.aviso(r.map_err(|e| tr!("No se pudo exportar: {}", e)));
        }
    });
    al!(d, c, on_copiar_stats, move || {
        c.leer();
        let nombre = format!("{} - {}", tr!("Estadísticas"), c.nombre_archivo("png"));
        let r = {
            let mut e = c.e.borrow_mut();
            let Estado { ficha, fuentes, .. } = &mut *e;
            dibujo::estadisticas(ficha, fuentes, 1.5)
        };
        c.aviso(r.and_then(|pm| plataforma::compartir_imagen(pm, &nombre)));
    });
    al!(d, c, on_exportar_pdf, move || c.exportar("pdf", exportar::pdf));
    al!(d, c, on_copiar_imagen, move || c.copiar_imagen());
    al!(d, c, on_discord, move || c.discord());
    al!(d, c, on_copiar_texto, move || {
        let app = c.app();
        let d = app.global::<Datos>();
        let p = c.partes_discord();
        let i = (d.get_parte().max(0) as usize).min(p.len() - 1);
        let r = plataforma::copiar_texto(&p[i]);
        if p.len() == 1 {
            d.set_ver_discord(false);
        } else if i + 1 < p.len() && r.is_ok() {
            d.set_parte(i as i32 + 1); // queda listo el siguiente mensaje
            c.discord();
        }
        c.aviso(r.map(|_| if p.len() == 1 { tr!("Texto copiado").into() } else { tr!("Mensaje {} de {} copiado", i + 1, p.len()) }));
    });
    al!(d, c, on_tam_vista, move |ancho| {
        // Diferido: en el arranque la ventana todavía no conoce su escala.
        let c2 = c.clone();
        c.vista.start(TimerMode::SingleShot, Duration::from_millis(60), move || {
            let px = (ancho * c2.app().window().scale_factor()).round().clamp(200.0, 2000.0) as u32;
            c2.e.borrow_mut().ancho_px = px;
            c2.redibujar();
        });
    });
}

fn lista(v: impl Iterator<Item = &'static str>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.map(SharedString::from).collect::<Vec<_>>()))
}

/// Abre la ventana con los cambios de esas versiones.
fn mostrar_novedades(app: &App, versiones: &[(&'static str, &'static [&'static str])], recien_actualizada: bool) {
    let filas = versiones.iter().map(|(version, cambios)| {
        let (tema, tema_nombre) = ventana::de_novedades(version).unwrap_or((-1, String::new()));
        NovedadFila {
            version: (*version).into(),
            cambios: ModelRc::new(VecModel::from(cambios.iter().map(|t| tr!(*t).into()).collect::<Vec<SharedString>>())),
            tema,
            tema_nombre: tema_nombre.into(),
        }
    });
    let d = app.global::<Datos>();
    d.set_novedades(ModelRc::new(VecModel::from(filas.collect::<Vec<_>>())));
    d.set_recien_actualizada(recien_actualizada);
    d.set_ver_novedades(true);
}

/// Las listas que vienen de Rust y dependen del idioma.
fn listas(app: &App) {
    let d = app.global::<Datos>();
    d.set_temas(lista(tema::TEMAS.iter().map(|t| tr!(t.nombre))));
    // En inglés varios rangos son iguales en masculino y femenino: van una sola vez.
    let mut rangos: Vec<&'static str> = Vec::new();
    for r in tema::RANGOS.iter().map(|r| tr!(*r)) {
        if !rangos.contains(&r) {
            rangos.push(r);
        }
    }
    d.set_rangos(lista(rangos.into_iter()));
    // En castellano se ofrecen también las palabras inglesas; en inglés ya son las mismas.
    let mut sexos = vec![tr!("Macho"), tr!("Hembra"), "Tom", "She-cat"];
    if sexos[0] == sexos[2] {
        sexos.truncate(2);
    }
    d.set_sexos(lista(sexos.into_iter()));
    let razas = tema::RAZAS.iter().chain([&tema::TITULO_GRANDES]).chain(tema::RAZAS_GRANDES).map(|r| tr!(*r));
    d.set_razas(lista(razas));
    d.set_separador_razas(tema::RAZAS.len() as i32);
    let t = app.global::<Tono>();
    t.set_temas(ModelRc::new(VecModel::from(ventana::nombres_de_temas().into_iter().map(SharedString::from).collect::<Vec<_>>())));
    t.set_acabados(lista(ventana::ACABADOS.iter().map(|(_, n)| tr!(*n))));
}

/// Abre la ventana y corre la app hasta que se cierra.
pub fn ejecutar() -> Result<(), slint::PlatformError> {
    let enlace = plataforma::enlace_inicial();
    // Si la app ya está abierta, el enlace lo atiende esa ventana.
    if enlace.as_deref().is_some_and(plataforma::pasar_enlace) {
        return Ok(());
    }
    let app = App::new()?;
    let almacen = Almacen::del_usuario();
    let ajustes = almacen.ajustes();
    // Antes de crear la primera ficha, que nace con los textos en el idioma elegido.
    idioma::poner(&ajustes.idioma);
    app.global::<Datos>().set_titulo(TITULO.into());
    app.global::<Datos>().set_idioma(ajustes.idioma.as_str().into());
    let guardados = almacen.personajes();

    let ya_usaba = !guardados.is_empty() || !ajustes.ultimo.is_empty();
    // Orden: ficha pasada como argumento, última abierta, más reciente, o una nueva.
    let argumento = std::env::args_os().nth(1).and_then(|r| Ficha::desde_json(&std::fs::read(r).ok()?).ok());
    let sucia = argumento.is_some();
    let (id, ficha) = argumento
        .map(|f| (almacen::nuevo_id(), f))
        .or_else(|| {
            let ids = std::iter::once(&ajustes.ultimo).chain(guardados.iter().map(|r| &r.id)).filter(|i| !i.is_empty());
            ids.into_iter().find_map(|i| Some((i.clone(), almacen.cargar(i).ok()?)))
        })
        .unwrap_or_else(|| (almacen::nuevo_id(), Ficha::default()));

    let servidores = almacen.servidores();
    let reglas = Rc::new(VecModel::default());
    let dones = Rc::new(VecModel::default());
    app.global::<Datos>().set_dones(dones.clone().into());
    app.global::<Datos>().set_reglas(reglas.clone().into());
    let stickers = Rc::new(VecModel::default());
    let stats = Rc::new(VecModel::default());
    let partes = Rc::new(VecModel::default());
    let familia = Rc::new(VecModel::default());
    let sucesos = Rc::new(VecModel::default());
    let enfermedades = Rc::new(VecModel::default());
    let colores = Rc::new(VecModel::default());
    let banners = Rc::new(VecModel::default());
    let patrones = Rc::new(VecModel::default());
    let personajes = Rc::new(VecModel::from(guardados.iter().map(|r| fila_personaje(r, &id)).collect::<Vec<_>>()));
    let mis_stickers = almacen.stickers();
    let miniaturas = Rc::new(VecModel::from(
        mis_stickers
            .iter()
            .map(|r| mini_sticker(r))
            .collect::<Vec<_>>(),
    ));
    let t = app.global::<Tono>();
    t.set_modo_claro(ajustes.claro);
    t.set_elegido(ventana::elegido(&ajustes.tema));
    t.set_acabado(ventana::indice(ventana::ACABADOS, &ajustes.acabado) as i32);
    t.set_emblema(Imagen::desde_bytes(include_bytes!("../assets/emblema-starlogs.png")).map(|i| a_slint(&i.pix)).unwrap_or_default());
    t.set_iconos(ModelRc::new(VecModel::from(dibujo::iconos(40).iter().map(a_slint).collect::<Vec<_>>())));
    let (luces, tramos) = dibujo::paisaje::arbol_de_estrellas();
    let luces = luces.into_iter().map(|l| LuzFila {
        x: l.x,
        y: l.y,
        adelante: l.frente > 0.0,
        lado: l.frente,
        turno: l.turno,
        luz: l.color.is_some(),
        tinta: slint::Color::from_argb_encoded(0xff00_0000 | l.color.unwrap_or(0)),
    });
    t.set_luces(ModelRc::new(VecModel::from(luces.collect::<Vec<_>>())));
    let tramos = tramos.into_iter().map(|l| TramoFila {
        trazo: l.trazo.into(),
        x: l.caja.x(),
        y: l.caja.y(),
        ancho: l.caja.width(),
        alto: l.caja.height(),
        turno: l.turno,
        adelante: l.adelante,
    });
    t.set_tramos(ModelRc::new(VecModel::from(tramos.collect::<Vec<_>>())));
    let chispas = |v: Vec<dibujo::paisaje::Chispa>| {
        let filas = v.into_iter().map(|c| ChispaFila { x: c.x, y: c.y, tinta: slint::Color::from_argb_encoded(0xff00_0000 | c.color), brilla: c.brilla });
        ModelRc::new(VecModel::from(filas.collect::<Vec<_>>()))
    };
    t.set_anio(chispas(dibujo::paisaje::cifras(fiestas::ANIO)));
    t.set_logo_chispas(chispas(dibujo::paisaje::logo_de_chispas()));
    ventana::conectar(&app);
    ventana::aplicar(&app, &ajustes);

    let d = app.global::<Datos>();
    d.set_apertura(fiestas::animacion(&ajustes.tema) as i32);
    d.set_personajes(personajes.clone().into());
    d.set_mis_stickers(miniaturas.clone().into());
    let capturas_mini = Rc::new(VecModel::default());
    d.set_reporte_capturas(capturas_mini.clone().into());
    d.set_reporte_maximo(avisos::LETRAS as i32);
    d.set_stickers(stickers.clone().into());
    d.set_stats(stats.clone().into());
    d.set_colores(colores.clone().into());
    d.set_banners(banners.clone().into());
    d.set_patrones(patrones.clone().into());
    d.set_rueda(dibujo::rueda(400).map(|p| a_slint(&p)).unwrap_or_default());
    d.set_partes_historia(partes.clone().into());
    d.set_familia(familia.clone().into());
    d.set_sucesos(sucesos.clone().into());
    d.set_enfermedades(enfermedades.clone().into());
    d.set_lienzo_ancho(modelo::ARBOL_ANCHO);
    d.set_lienzo_alto(modelo::ARBOL_ALTO);
    d.set_caja_ancho(modelo::CAJA_ANCHO);
    d.set_caja_alto(modelo::CAJA_ALTO);
    listas(&app);

    let mut fuentes = Fuentes::new();
    // Sólo los que el sistema sabe dibujar; `emojis` recuerda a cuál de EMOJIS corresponde cada uno.
    let (emojis, vistas): (Vec<usize>, Vec<slint::Image>) =
        EMOJIS.iter().enumerate().filter_map(|(n, e)| Some((n, a_slint(&fuentes.emoji(e, 60)?)))).unzip();
    d.set_emojis(ModelRc::new(VecModel::from(vistas)));

    let pagina = ajustes.paginas.get(&id).copied().unwrap_or(PAG_IDENTIDAD).clamp(PAG_IDENTIDAD, PAG_ESTILO);
    let c: C = Rc::new(Ctx {
        app: app.as_weak(),
        e: RefCell::new(Estado {
            ficha,
            fuentes,
            capas: None,
            ancho_px: 0,
            id,
            sucia,
            pendiente: None,
            almacen,
            ajustes,
            servidores,
            borrador: Servidor::default(),
            reglas,
            dones,
            mis_stickers,
            emojis,
            miniaturas,
            capturas: Vec::new(),
            capturas_mini,
            personajes,
            stickers,
            stats,
            colores,
            banners,
            partes,
            familia,
            sucesos,
            enfermedades,
            camara: None,
            arbol_hecho: None,
            patrones,
            patrones_de: None,
            arrastre: None,
            padres: Default::default(),
            quitados: vec![],
            recientes: guardados.iter().map(|r| r.id.clone()).collect(),
            pagina,
            antes: None,
        }),
        dibujar: Timer::default(),
        costo: Cell::new(Duration::ZERO),
        fin: Cell::new(Instant::now()),
        guardado: Timer::default(),
        vista: Timer::default(),
        arbol: Timer::default(),
    });
    plataforma::limpiar();
    conectar(&c);
    CTX.set(Rc::downgrade(&c));
    {
        let c = c.clone();
        plataforma::al_pausar(move || {
            // Android avisa varias veces al salir: vale la primera.
            let _ = FUERA.compare_exchange(0, ahora(), Ordering::Relaxed, Ordering::Relaxed);
            c.leer();
            c.guardar();
        });
    }
    d.set_movil(plataforma::MOVIL);
    c.conocer_servidor_abierto(sucia);
    c.refrescar_servidor();
    c.mostrar();
    d.set_inicio_recientes(c.e.borrow().ajustes.inicio_recientes);
    c.mostrar_inicio();
    // Un archivo abierto con la app se muestra directamente.
    app.set_pagina(if sucia { PAG_IDENTIDAD } else { PAG_INICIO });
    d.set_version(actualizar::ACTUAL.into());
    d.set_buscar_versiones(c.e.borrow().ajustes.buscar_versiones);
    // Busca versiones nuevas al abrir, al volver a la app y, mientras se usa, cada tanto.
    ENTRADA.store(ahora(), Ordering::Relaxed);
    let buscar = {
        let c = c.clone();
        Rc::new(move || {
            let activa = c.e.try_borrow().is_ok_and(|e| e.ajustes.buscar_versiones) && !PRUEBA;
            let libre = FUERA.load(Ordering::Relaxed) == 0 && !CONSULTANDO.load(Ordering::Relaxed);
            if activa && libre && toca_consultar(CONSULTADO.load(Ordering::Relaxed), ahora(), FALLOS.load(Ordering::Relaxed)) {
                buscar_version(&c.app(), false);
            }
        })
    };
    buscar();
    let reloj_version = Timer::default();
    {
        let buscar = buscar.clone();
        reloj_version.start(TimerMode::Repeated, Duration::from_secs(ESPERA_FALLO), move || buscar());
    }
    plataforma::al_volver(move || {
        let desde = FUERA.swap(0, Ordering::Relaxed);
        if desde != 0 && ahora().saturating_sub(desde) >= RECIEN {
            ENTRADA.store(ahora(), Ordering::Relaxed);
            CONSULTADO.store(0, Ordering::Relaxed); // tras un rato afuera se consulta ya
        }
        buscar();
    });
    {
        // Una vez por versión. A quien recién instala la app no hay nada que contarle.
        let mut e = c.e.borrow_mut();
        // La primera vez se elige el idioma; si se cierra sin elegir, se vuelve a preguntar.
        if !ya_usaba && e.ajustes.novedades.is_empty() {
            e.ajustes.elegir_idioma = true;
        }
        d.set_elegir_idioma(e.ajustes.elegir_idioma);
        if e.ajustes.novedades != actualizar::ACTUAL {
            let nuevas = novedades::desde(&e.ajustes.novedades);
            if ya_usaba && !nuevas.is_empty() {
                mostrar_novedades(&app, nuevas, true);
            }
            e.ajustes.novedades = actualizar::ACTUAL.into();
            e.almacen.guardar_ajustes(&e.ajustes);
        }
    }
    c.guardar(); // una ficha recibida como argumento entra a la lista de inmediato
    {
        let c = c.clone();
        plataforma::al_abrir_enlace(move |e| c.abrir_enlace(&e));
    }
    if let Some(e) = enlace {
        c.abrir_enlace(&e);
    }
    let r = app.run();
    c.guardar();
    r
}

#[cfg(test)]
mod pruebas_busqueda {
    use super::*;

    #[test]
    fn espera_entre_consultas() {
        assert!(toca_consultar(0, 1_800_000_000, 0)); // nunca se consultó
        assert!(!toca_consultar(1000, 1000 + ESPERA_CONSULTA - 1, 0));
        assert!(toca_consultar(1000, 1000 + ESPERA_CONSULTA, 0));
        assert!(toca_consultar(1000, 900, 0)); // el reloj se atrasó
        // Sin respuesta, cada vez más espaciado y nunca más que la espera normal.
        assert!(!toca_consultar(1000, 1019, 1) && toca_consultar(1000, 1020, 1));
        assert!(!toca_consultar(1000, 1039, 2) && toca_consultar(1000, 1040, 2));
        assert!(toca_consultar(1000, 1000 + ESPERA_CONSULTA, u32::MAX));
    }
}
