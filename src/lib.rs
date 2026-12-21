//! Warrior Cats Sheet Maker: editor liviano de fichas de rol inspiradas en Warrior Cats.
//!
//! La interfaz (Slint, render por software) sólo se redibuja cuando algo cambia; la ficha la
//! dibuja `dibujo` y se muestra como una imagen, la misma que luego se exporta.

#[macro_use]
mod idioma;
mod actualizar;
mod almacen;
mod dibujo;
mod enlaces;
mod exportar;
mod modelo;
mod plataforma;
mod tema;
mod texto;
mod ventana;

#[cfg(target_os = "android")]
pub use plataforma::android_main;

use almacen::{Ajustes, Almacen, Resumen};
use dibujo::Capas;
use plataforma::Pedido;
use modelo::{COLORES, Ficha, FuentePropia, Imagen, PAPEL, Stat, Sticker};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use texto::Fuentes;

slint::include_modules!();

/// Versión de prueba (`--features prueba`): convive con la normal sin tocar sus datos.
const PRUEBA: bool = cfg!(feature = "prueba");
const TITULO: &str = if PRUEBA { "Warrior Cats Sheet Maker (prueba)" } else { "Warrior Cats Sheet Maker" };
/// Carpeta de datos de la app.
const CARPETA: &str = if PRUEBA { "WarriorCatsSheetMaker-prueba" } else { "WarriorCatsSheetMaker" };

pub const MAX_STATS: usize = 14;
const PAG_STATS: i32 = 2;
/// Contacto del autor, en Configuración.
const DISCORD_USUARIO: &str = "luckyserval";
const DISCORD_SERVIDOR: &str = "https://discord.gg/p47XUvuVHE";
const PAG_ESTILO: i32 = 8;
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
    /// Guardar el personaje que llegó por un enlace.
    Importar(Box<Ficha>),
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
    mis_stickers: Vec<PathBuf>,
    /// Índice en EMOJIS de cada emoji que se muestra.
    emojis: Vec<usize>,
    miniaturas: Rc<VecModel<slint::Image>>,
    personajes: Rc<VecModel<PersonajeFila>>,
    stickers: Rc<VecModel<StickerFila>>,
    stats: Rc<VecModel<StatFila>>,
    colores: Rc<VecModel<ColorFila>>,
    banners: Rc<VecModel<BannerFila>>,
    partes: Rc<VecModel<ParteFila>>,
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
}

type C = Rc<Ctx>;

thread_local! {
    /// Para volver al contexto desde lo que termina en otro hilo.
    static CTX: RefCell<std::rc::Weak<Ctx>> = const { RefCell::new(std::rc::Weak::new()) };
}

fn fila(s: &Sticker) -> StickerFila {
    StickerFila { x: s.x, y: s.y, ancho: s.ancho, alto: s.alto() }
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

impl Ctx {
    fn app(&self) -> App {
        self.app.unwrap()
    }

    fn pedir_confirmacion(&self, cosa: Pendiente, titulo: &str, texto: &str) {
        let boton = match cosa {
            Pendiente::Personaje(_) | Pendiente::Stat(_) => tr!("Borrar"),
            Pendiente::Subir(_) => tr!("Crear enlace"),
            Pendiente::Importar(_) => tr!("Importar"),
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
        f.raza = d.get_raza().into();
        f.habilidades = d.get_habilidades().into();
        f.debilidades = d.get_debilidades().into();
        f.gustos = d.get_gustos().into();
        f.disgustos = d.get_disgustos().into();
        f.altura = d.get_altura().into();
        f.peso = d.get_peso().into();
        f.apariencia = d.get_apariencia().into();
        f.historia = d.get_historia().into();
        if f.papel_oscuro != d.get_papel_oscuro() {
            f.papel_oscuro = !f.papel_oscuro;
            f.colores[PAPEL] = None; // si no, el interruptor no tendría efecto
        }
        f.banner_encuadre = d.get_banner_encuadre();
        f.banner_sombra = d.get_banner_sombra();
        f.retrato_zoom = d.get_retrato_zoom().clamp(modelo::ZOOM_MIN, modelo::ZOOM_MAX);
        f.retrato_x = d.get_retrato_x().clamp(0.0, 100.0);
        f.retrato_y = d.get_retrato_y().clamp(0.0, 100.0);
        f.fuente_nombre = d.get_fuente_nombre().into();
        f.fuente_titulos = d.get_fuente_titulos().into();
        f.fuente_texto = d.get_fuente_texto().into();
        f.tam_texto = d.get_tam_texto().clamp(14, 34) as u32;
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
            d.set_raza((&f.raza).into());
            d.set_habilidades((&f.habilidades).into());
            d.set_debilidades((&f.debilidades).into());
            d.set_gustos((&f.gustos).into());
            d.set_disgustos((&f.disgustos).into());
            d.set_altura((&f.altura).into());
            d.set_peso((&f.peso).into());
            d.set_apariencia((&f.apariencia).into());
            d.set_historia((&f.historia).into());
            d.set_papel_oscuro(f.papel_oscuro);
            d.set_banner_encuadre(f.banner_encuadre);
            d.set_banner_sombra(f.banner_sombra);
            d.set_fuente_nombre((&f.fuente_nombre).into());
            d.set_fuente_titulos((&f.fuente_titulos).into());
            d.set_fuente_texto((&f.fuente_texto).into());
            d.set_tam_texto(f.tam_texto as i32);
            d.set_tiene_retrato(f.retrato.is_some());
        }
        self.mostrar_retrato();
        self.mostrar_fuentes();
        self.mostrar_tema();
        self.mostrar_stats();
        self.mostrar_stickers(-1);
        self.mostrar_partes();
        self.redibujar();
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
        let c = dibujo::paleta(&self.e.borrow().ficha)[self.color_elegido()];
        let [h, s, v] = tema::a_hsv(c);
        d.set_color_tono(h);
        d.set_color_saturacion(s);
        d.set_color_brillo(v * 100.0);
        d.set_color_hex(format!("#{c:06X}").into());
    }

    fn color_elegido(&self) -> usize {
        (self.app().global::<Datos>().get_color_elegido().max(0) as usize).min(COLORES.len() - 1)
    }

    /// Aplica un color a la ficha. Mientras se arrastra, la vista se actualiza cada poco.
    fn pintar(self: &C, valor: Option<u32>) {
        let i = self.color_elegido();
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
        drop(e);
        self.app().global::<Datos>().set_banner_propio(propia);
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
            }
            c.cambio();
        });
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
        let e = self.e.borrow();
        let filas: Vec<_> =
            e.ficha.stats.iter().map(|s| StatFila { nombre: (&s.nombre).into(), valor: s.valor as i32 }).collect();
        drop(e);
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
        e.partes.set_vec(filas);
    }

    fn mostrar_puntos(&self) {
        let app = self.app();
        let d = app.global::<Datos>();
        let e = self.e.borrow();
        d.set_puntos(e.ficha.puntos() as i32);
        d.set_limite(e.ficha.limite as i32);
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
        let oculta = app.global::<Datos>().get_movil() && !app.get_ver_ficha();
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
        self.leer();
        self.marcar();
        self.pedir_dibujo();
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
            if !sucia {
                e.ajustes.ultimo = e.id.clone();
                e.almacen.guardar_ajustes(&e.ajustes);
            }
        }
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
        let c = self.clone();
        plataforma::elegir(&self.app(), Pedido::Ficha, move |archivos| {
            let Some(a) = archivos.into_iter().next() else { return };
            match Ficha::desde_json(&a.datos) {
                Ok(f) => c.abrir(almacen::nuevo_id(), f, true),
                Err(e) => c.aviso(Err(tr!("No se pudo importar: {}", e))),
            }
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

    /// Baja el personaje de un enlace y, al llegar, pregunta si se importa.
    fn abrir_enlace(&self, texto: &str) {
        let Some(codigo) = enlaces::codigo(texto) else {
            return self.aviso(Err(tr!("No hay ningún enlace de personaje copiado.").into()));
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

/// Consulta la última versión en segundo plano. Al abrir (`a_mano` falso) sólo avisa si hay
/// una nueva; con el botón también dice si ya está al día o si no se pudo consultar.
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
    std::thread::spawn(move || {
        let ultima = actualizar::ultima().map(|v| v.numero);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = w.upgrade() else { return };
            let d = app.global::<Datos>();
            match ultima {
                Some(v) if actualizar::es_mas_nueva(&v, actualizar::ACTUAL) => {
                    d.set_version_nueva(v.into());
                    if a_mano {
                        d.set_aviso("".into());
                    }
                    // En Android se baja sola al entrar; Android pide confirmar antes de instalar.
                    if plataforma::AUTO_INSTALAR && !a_mano && !d.get_actualizando() {
                        d.invoke_actualizar();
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

    al!(d, c, on_ver_estilo, move || c.mostrar_banners());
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
        let ok = e.ficha.poner_stat(i, v.clamp(1, 5) as u8);
        let Some(s) = e.ficha.stats.get(i) else { return };
        let (f, stats) = (StatFila { nombre: (&s.nombre).into(), valor: s.valor as i32 }, e.stats.clone());
        drop(e);
        stats.set_row_data(i, f);
        c.mostrar_puntos();
        c.cambio();
        c.aviso(if ok { Ok(String::new()) } else { Err(tr!("No quedan puntos: sube el límite o baja otra estadística").into()) });
    });
    al!(d, c, on_stat_nombre, move |i, t| {
        if let Some(s) = c.e.borrow_mut().ficha.stats.get_mut(i as usize) {
            s.nombre = t.into();
        }
        c.cambio();
    });
    al!(d, c, on_stat_agregar, move || {
        let mut e = c.e.borrow_mut();
        let err = if e.ficha.stats.len() >= MAX_STATS {
            Some(tr!("El máximo es de {} estadísticas", MAX_STATS))
        } else if e.ficha.puntos() >= e.ficha.limite {
            Some(tr!("No quedan puntos para otra estadística: sube el límite").into())
        } else {
            e.ficha.stats.push(Stat { nombre: tr!("Nueva").into(), valor: 1 });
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
            f.limite = v.clamp(f.stats.len() as i32, 5 * MAX_STATS as i32) as u32;
        }
        c.mostrar_puntos();
        c.cambio();
    });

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
            Pendiente::Importar(f) => {
                let id = almacen::nuevo_id();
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
            a.tema = ventana::TEMAS[t.get_elegido().clamp(0, ventana::TEMAS.len() as i32 - 1) as usize].0.into();
            a.acabado = ventana::ACABADOS[t.get_acabado().clamp(0, ventana::ACABADOS.len() as i32 - 1) as usize].0.into();
            ventana::aplicar(&app, a);
        }
        let e = c.e.borrow();
        e.almacen.guardar_ajustes(&e.ajustes);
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
            e.almacen.guardar_ajustes(&e.ajustes);
        }
        let app = c.app();
        app.global::<Datos>().set_idioma(codigo);
        app.global::<Datos>().set_aviso("".into());
        listas(&app);
        c.mostrar_tema();
        c.mostrar_banners();
        c.redibujar();
    });
    al!(d, c, on_exportar_png, move || c.exportar("png", exportar::png));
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
    let razas = tema::RAZAS.iter().chain([&tema::TITULO_GRANDES]).chain(tema::RAZAS_GRANDES).map(|r| tr!(*r));
    d.set_razas(lista(razas));
    d.set_separador_razas(tema::RAZAS.len() as i32);
    let t = app.global::<Tono>();
    t.set_temas(lista(ventana::TEMAS.iter().map(|(_, n)| tr!(*n))));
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
    app.global::<Datos>().set_titulo(TITULO.into());
    let almacen = Almacen::del_usuario();
    let ajustes = almacen.ajustes();
    // Antes de crear la primera ficha, que nace con los textos en el idioma elegido.
    idioma::poner(&ajustes.idioma);
    app.global::<Datos>().set_idioma(ajustes.idioma.as_str().into());
    let guardados = almacen.personajes();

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

    let stickers = Rc::new(VecModel::default());
    let stats = Rc::new(VecModel::default());
    let partes = Rc::new(VecModel::default());
    let colores = Rc::new(VecModel::default());
    let banners = Rc::new(VecModel::default());
    let personajes = Rc::new(VecModel::from(guardados.iter().map(|r| fila_personaje(r, &id)).collect::<Vec<_>>()));
    let mis_stickers = almacen.stickers();
    let miniaturas = Rc::new(VecModel::from(
        mis_stickers
            .iter()
            .map(|r| {
                let i = std::fs::read(r).ok().and_then(|d| Imagen::desde_bytes(&d).ok()?.miniatura(96));
                i.map(|m| a_slint(&m.pix)).unwrap_or_default()
            })
            .collect::<Vec<_>>(),
    ));
    let t = app.global::<Tono>();
    t.set_modo_claro(ajustes.claro);
    t.set_elegido(ventana::indice(ventana::TEMAS, &ajustes.tema) as i32);
    t.set_acabado(ventana::indice(ventana::ACABADOS, &ajustes.acabado) as i32);
    let emblemas = ventana::TEMAS.iter().map(|(id, _)| dibujo::emblema(id, 160).map(|p| a_slint(&p)).unwrap_or_default());
    t.set_emblemas(ModelRc::new(VecModel::from(emblemas.collect::<Vec<_>>())));
    t.set_iconos(ModelRc::new(VecModel::from(dibujo::iconos(40).iter().map(a_slint).collect::<Vec<_>>())));
    ventana::aplicar(&app, &ajustes);

    let d = app.global::<Datos>();
    d.set_personajes(personajes.clone().into());
    d.set_mis_stickers(miniaturas.clone().into());
    d.set_stickers(stickers.clone().into());
    d.set_stats(stats.clone().into());
    d.set_colores(colores.clone().into());
    d.set_banners(banners.clone().into());
    d.set_rueda(dibujo::rueda(400).map(|p| a_slint(&p)).unwrap_or_default());
    d.set_partes_historia(partes.clone().into());
    listas(&app);

    let mut fuentes = Fuentes::new();
    // Sólo los que el sistema sabe dibujar; `emojis` recuerda a cuál de EMOJIS corresponde cada uno.
    let (emojis, vistas): (Vec<usize>, Vec<slint::Image>) =
        EMOJIS.iter().enumerate().filter_map(|(n, e)| Some((n, a_slint(&fuentes.emoji(e, 60)?)))).unzip();
    d.set_emojis(ModelRc::new(VecModel::from(vistas)));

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
            mis_stickers,
            emojis,
            miniaturas,
            personajes,
            stickers,
            stats,
            colores,
            banners,
            partes,
        }),
        dibujar: Timer::default(),
        costo: Cell::new(Duration::ZERO),
        fin: Cell::new(Instant::now()),
        guardado: Timer::default(),
        vista: Timer::default(),
    });
    plataforma::limpiar();
    conectar(&c);
    CTX.set(Rc::downgrade(&c));
    {
        let c = c.clone();
        plataforma::al_pausar(move || {
            c.leer();
            c.guardar();
        });
    }
    d.set_movil(plataforma::MOVIL);
    c.mostrar();
    d.set_version(actualizar::ACTUAL.into());
    d.set_buscar_versiones(c.e.borrow().ajustes.buscar_versiones);
    if c.e.borrow().ajustes.buscar_versiones && !PRUEBA {
        buscar_version(&app, false);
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
