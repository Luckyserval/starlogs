//! Dibujo de fondo de la ventana, uno por tema: se apoya abajo y lleva colores plenos; la
//! ventana lo mezcla con su fondo tan tenue como haga falta para que los textos se lean.

use super::*;
use std::f32::consts::{PI, TAU};

/// Los colores de un paisaje, del que más se usa al que menos.
pub type Tonos = [u32; 8];

/// Colores del paisaje de un tema de la ventana, sacados de los suyos: (oscuro, medio, acento).
pub fn tonos(id: &str, (o, m, a): (u32, u32, u32)) -> Tonos {
    let claro = |c, k| mezcla(c, 0xffffff, k);
    let verde = 0x5d8a4e;
    match id {
        // Líneas, estrellas de las constelaciones y estrellas sueltas.
        "starlogs" => [claro(m, 0.25), claro(a, 0.45), claro(m, 0.45), m, m, m, m, m],
        // Rama y cuatro hojas.
        "trueno" => [mezcla(0x6b4a2b, o, 0.25), claro(m, 0.12), mezcla(m, a, 0.3), mezcla(m, o, 0.2), mezcla(a, m, 0.35), m, m, m],
        // Arena, cuatro corales, dos algas y burbujas.
        "rio" => [claro(m, 0.12), 0xe0705f, 0xe39a5c, 0xc7649a, claro(a, 0.1), 0x3f9a78, 0x2f7f78, claro(a, 0.45)],
        // Sol, tres dunas, cactus, sus espinas y sus flores.
        "viento" => [claro(a, 0.25), mezcla(m, o, 0.42), mezcla(m, a, 0.25), mezcla(a, m, 0.35), mezcla(verde, o, 0.12), claro(verde, 0.3), 0xe08a7a, a],
        // Rama, tres hojas, dos ciruelas, su brillo y su surco.
        "sombra" => [mezcla(0x6d4a4a, o, 0.2), 0x5d8a58, 0x4b7550, 0x7a9a5e, 0x7a3fa6, 0x9a4f9e, 0xd9b8f0, 0x54297a],
        // Luna, cráteres, nubes, colina, estrellas y luciérnagas.
        "estelar" => [mezcla(0xe9e6ff, a, 0.12), claro(a, 0.35), claro(m, 0.16), mezcla(m, o, 0.45), claro(a, 0.5), 0xf3d27a, m, m],
        // Tiza fuerte, tiza suave y agua.
        "tribu" => [mezcla(0xe8eef0, m, 0.15), mezcla(0xe8eef0, m, 0.5), claro(a, 0.25), m, m, m, m, m],
        // Fuegos dorados, rosas, celestes y blancos, edificios de atrás y de adelante, y ventanas.
        "anionuevo" => [a, 0xf08fb4, 0x86c5f2, 0xfff3dc, mezcla(m, o, 0.62), mezcla(m, o, 0.8), claro(a, 0.2), a],
        // Navidad: nieve y estrellas, dos colinas, dos pinos y puntas.
        _ => [0xf3f0e4, mezcla(mezcla(0xdfeafc, m, 0.25), o, 0.5), mezcla(mezcla(0xeaf2ff, m, 0.12), o, 0.3), claro(m, 0.05), mezcla(m, o, 0.3), a, a, a],
    }
}

/// Dibuja el paisaje sobre transparencia, en píxeles. `esc`: píxeles por unidad de la ventana.
pub fn pintar(id: &str, tonos: &Tonos, ancho: u32, alto: u32, esc: f32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(ancho, alto)?;
    let (w, h) = (ancho as f32 / esc, alto as f32 / esc);
    let cel = w < 700.0;
    let mut m = pm.as_mut();
    let mut l = Lamina {
        p: Pincel { pm: &mut m, esc },
        w,
        h,
        cel,
        k: if cel { 0.72 * (w / 400.0).clamp(0.8, 1.5) } else { (w / 1240.0).clamp(0.9, 1.4) },
        c: tonos.map(rgb),
        n: id.len() as u32 * 1000,
    };
    match id {
        "starlogs" => l.constelaciones(),
        "trueno" => l.bosque(),
        "rio" => l.arrecife(),
        "viento" => l.dunas(),
        "sombra" => l.ciruelas(),
        "estelar" => l.medianoche(),
        "tribu" => l.pizarra(),
        "anionuevo" => l.fuegos(),
        _ => l.navidad(),
    }
    Some(pm)
}

/// Estrella de cuatro puntas, como la del logo.
fn destello(x: f32, y: f32, r: f32) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(x, y - r);
    for (dx, dy, a, c) in [(1.0, 0.0, 1.0, -1.0), (0.0, 1.0, 1.0, 1.0), (-1.0, 0.0, -1.0, 1.0), (0.0, -1.0, -1.0, -1.0)] {
        b.quad_to(x + a * r * 0.16, y + c * r * 0.16, x + dx * r, y + dy * r);
    }
    b.close();
    b.finish().unwrap()
}
fn ovalo(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, 2.0 * rx, 2.0 * ry).unwrap()).unwrap()
}
fn curva(a: (f32, f32), c: (f32, f32), b: (f32, f32)) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(a.0, a.1);
    p.quad_to(c.0, c.1, b.0, b.1);
    p.finish().unwrap()
}
fn quebrada(puntos: &[(f32, f32)]) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(puntos[0].0, puntos[0].1);
    puntos[1..].iter().for_each(|q| p.line_to(q.0, q.1));
    p.finish().unwrap()
}

struct Lamina<'a, 'p> {
    p: Pincel<'a, 'p>,
    w: f32,
    h: f32,
    /// Ventana angosta, como la de un celular.
    cel: bool,
    /// Tamaño de las figuras.
    k: f32,
    c: [Color; 8],
    /// Cuántos números al azar van.
    n: u32,
}

impl Lamina<'_, '_> {
    fn r(&mut self) -> f32 {
        self.n += 1;
        azar(self.n)
    }
    /// Lugares a lo ancho: pensados para 1240 de ancho, o para 400 en el celular.
    fn xs(&self, pc: &[f32], cel: &[f32]) -> Vec<f32> {
        let (l, de) = if self.cel { (cel, 400.0) } else { (pc, 1240.0) };
        l.iter().map(|x| x * self.w / de).collect()
    }
    fn x(&self, pc: f32, cel: f32) -> f32 {
        self.xs(&[pc], &[cel])[0]
    }
    fn cuantos(&self, pc: u32, cel: u32) -> u32 {
        if self.cel { cel } else { (pc as f32 * self.w / 1240.0) as u32 }
    }
    fn llena(&mut self, p: Path, c: usize) {
        self.p.rellenar(&p, self.c[c]);
    }
    fn raya(&mut self, p: Path, c: usize, g: f32) {
        self.p.linea(&p, self.c[c], g);
    }
    fn cielo(&mut self, n: u32, hasta: f32, c: usize) {
        for _ in 0..n {
            let (x, y, r) = (self.r() * self.w, self.r() * hasta, 0.8 + self.r() * 1.4);
            self.llena(circulo(x, y, r), c);
        }
    }
    /// Terreno: rellena desde la altura que da `f` hasta abajo.
    fn terreno(&mut self, c: usize, f: impl Fn(f32) -> f32) {
        let mut puntos = vec![(0.0, self.h + 1.0)];
        puntos.extend((0..).map(|i| i as f32 * 10.0).take_while(|x| *x < self.w + 10.0).map(|x| (x, f(x))));
        puntos.push((self.w + 10.0, self.h + 1.0));
        self.llena(poligono(&puntos), c);
    }
    fn hoja(&mut self, x: f32, y: f32, giro: f32, largo: f32, c: usize, nervio: usize) {
        let t = self.p.t().pre_translate(x, y).pre_concat(Transform::from_rotate(giro.to_degrees())).pre_scale(largo / 10.0, largo / 10.0);
        let forma = trazado("M0 0 C2.5 -4.5 7.5 -4 10 0 C7.5 4 2.5 4.5 0 0 Z");
        self.p.pm.fill_path(&forma, &liso(self.c[c]), FillRule::Winding, t, None);
        let s = Stroke { width: 0.45, line_cap: LineCap::Round, ..Default::default() };
        self.p.pm.stroke_path(&trazado("M0 0 L8.5 0"), &liso(self.c[nervio]), &s, t, None);
    }
    /// Rama que sale de un punto con hojas a los lados; con `fruta`, también ciruelas colgando.
    fn rama(&mut self, (mut x, mut y): (f32, f32), angulo: f32, largo: f32, hojas: std::ops::Range<usize>, fruta: bool) {
        const N: usize = 9;
        let (mut g, mut brotes, mut frutas) = (angulo, Vec::new(), Vec::new());
        for i in 0..N {
            g += (self.r() - 0.5) * 0.32;
            let q = (x + g.cos() * largo / N as f32, y + g.sin() * largo / N as f32);
            self.raya(quebrada(&[(x, y), q]), 0, ((1.0 - i as f32 / N as f32) * largo * 0.026).max(1.5));
            (x, y) = q;
            if i > 0 {
                for lado in [-1.0, 1.0] {
                    brotes.push((x, y, g + lado * (0.7 + self.r() * 0.5), largo * (0.085 + self.r() * 0.05)));
                }
            }
            if fruta && i > 1 && i % 2 == 0 {
                frutas.push((x, y));
            }
        }
        brotes.push((x, y, g, largo * 0.12));
        for (x, y, g, l) in brotes {
            let c = hojas.start + (self.r() * 0.999 * hojas.len() as f32) as usize;
            self.hoja(x, y, g, l, c, 0);
        }
        for (x, y) in frutas {
            self.ciruela(x, y);
        }
    }
    fn ciruela(&mut self, x: f32, y: f32) {
        let q = 20.0 * self.k;
        let cy = y + q * 1.35;
        let c = if self.r() > 0.4 { 4 } else { 5 };
        self.raya(quebrada(&[(x, y), (x, cy - q)]), 0, 2.4);
        self.llena(ovalo(x, cy, q * 0.92, q), c);
        self.raya(curva((x, cy - q), (x + q * 0.62, cy), (x + q * 0.1, cy + q * 0.95)), 7, 2.0);
        self.llena(ovalo(x - q * 0.38, cy - q * 0.35, q * 0.16, q * 0.28), 6);
    }

    fn constelaciones(&mut self) {
        self.cielo(self.cuantos(210, 90), self.h, 2);
        let gato = [(0.0, 1.5), (0.3, -1.2), (1.5, 0.1), (3.0, 0.1), (4.2, -1.2), (4.5, 1.5), (3.6, 3.3), (2.25, 4.0), (0.9, 3.3), (0.0, 1.5)];
        let osa = [(0.0, 2.0), (1.6, 1.1), (2.9, 1.3), (4.2, 1.9), (4.5, 3.4), (6.6, 3.3), (6.7, 1.5), (4.2, 1.9)];
        let casiopea = [(0.0, 0.0), (1.4, 1.7), (2.8, 0.5), (4.2, 2.0), (5.6, 0.6)];
        let k = self.k;
        let lugares: Vec<(f32, f32, f32, &[(f32, f32)])> = if self.cel {
            vec![(self.x(0.0, 40.0), 260.0, 36.0, &gato), (self.x(0.0, 215.0), 130.0, 30.0, &osa), (self.x(0.0, 210.0), 320.0, 36.0, &casiopea)]
        } else {
            vec![
                (self.x(250.0, 0.0), 220.0, 34.0, &gato),
                (self.x(440.0, 0.0), 260.0, 20.0, &osa),
                (self.x(660.0, 0.0), 85.0, 34.0, &casiopea),
                (self.x(960.0, 0.0), 120.0, 30.0, &osa),
            ]
        };
        for (x, abajo, q, figura) in lugares {
            let y = self.h - abajo * k;
            let puntos: Vec<_> = figura.iter().map(|(a, b)| (x + a * q * k, y + b * q * k)).collect();
            self.raya(quebrada(&puntos), 0, 1.3);
            // La última repite un punto cuando la figura se cierra.
            for (i, &(x, y)) in puntos.iter().enumerate().filter(|(i, _)| *i < 7 || figura.len() > 8 && *i < 9) {
                self.llena(destello(x, y, if i % 3 == 0 { 8.5 } else { 5.5 }), 1);
            }
        }
    }

    fn bosque(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        self.rama((-10.0, h + 6.0), -0.55, 330.0 * k, 1..5, false);
        self.rama((w + 10.0, h - 10.0), -2.7, 360.0 * k, 1..5, false);
        self.rama((w + 10.0, if self.cel { h * 0.52 } else { 80.0 }), 2.55, 190.0 * k, 1..5, false);
        if !self.cel {
            self.rama((self.x(560.0, 0.0), h + 20.0), -1.9, 270.0 * k, 1..5, false);
            self.rama((212.0, h + 10.0), -0.9, 200.0 * k, 1..5, false);
        }
        for _ in 0..self.cuantos(22, 10) {
            let (x, y, g, l) = (self.r() * w, h * (0.45 + self.r() * 0.5), self.r() * TAU, 13.0 + self.r() * 9.0);
            let c = 1 + (self.r() * 3.99) as usize;
            self.hoja(x, y, g, l, c, 0);
        }
    }

    fn coral(&mut self, (x, y): (f32, f32), g: f32, largo: f32, grosor: f32, n: u32, c: usize) {
        let q = (x + g.cos() * largo, y + g.sin() * largo);
        self.raya(quebrada(&[(x, y), q]), c, grosor);
        if n > 0 {
            for lado in [-1.0, 1.0] {
                let g = g + lado * (0.3 + self.r() * 0.3);
                self.coral(q, g, largo * 0.8, grosor * 0.78, n - 1, c);
            }
        }
    }
    fn arrecife(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        let suelo = h - 25.0;
        let onda = |y: f32, a: f32| move |x: f32| y + a * (x * 0.011 + y).sin() + a * 0.4 * (x * 0.037).sin();
        self.terreno(0, onda(h - 62.0, 12.0));
        for (i, x) in self.xs(&[225.0, 330.0, 470.0, 600.0, 720.0, 850.0, 980.0, 1110.0, 1210.0], &[30.0, 120.0, 215.0, 300.0, 372.0]).into_iter().enumerate() {
            // Algas que ondulan.
            for (j, dx, largo) in [(0, -34.0, 90.0), (1, -20.0, 60.0)] {
                let alto = (largo + self.r() * 55.0) * k;
                let mut b = PathBuilder::new();
                b.move_to(x + dx, suelo + 5.0);
                for s in 1..=6 {
                    let y = |t: f32| suelo + 5.0 - alto * t / 6.0;
                    b.quad_to(x + dx + if s % 2 == 1 { 13.0 } else { -13.0 }, y(s as f32 - 0.5), x + dx, y(s as f32));
                }
                self.raya(b.finish().unwrap(), 5 + (i + j) % 2, 6.0);
            }
            match i % 5 {
                1 => {
                    // Abanico de mar.
                    let r = 95.0 * k;
                    let punta = |g: f32, r: f32| (x + g.sin() * r, suelo - g.cos() * r);
                    for v in -5..=5 {
                        let g = v as f32 * 0.21;
                        self.raya(curva((x, suelo), (x + g.sin() * r * 0.4, suelo - r * 0.6), punta(g, r)), 3, 3.0);
                    }
                    for q in [0.45, 0.7, 0.92] {
                        let arco: Vec<_> = (-10..=10).map(|v| punta(v as f32 * 0.105, r * q)).collect();
                        self.raya(quebrada(&arco), 3, 2.0);
                    }
                }
                2 => {
                    // Esponjas de tubo.
                    for (v, q) in [0.7, 1.0, 0.55].into_iter().enumerate() {
                        let (tx, alto) = (x + v as f32 * 19.0 * k + 8.0 * k, 85.0 * k * q);
                        self.raya(quebrada(&[(tx, suelo + 6.0), (tx, suelo - alto)]), 2, 16.0 * k);
                        self.llena(ovalo(tx, suelo - alto - 2.0 * k, 5.0 * k, 3.0 * k), 0);
                    }
                }
                4 => self.coral((x, suelo), -1.45, 27.0 * k, 8.0 * k, 4, 2),
                v => self.coral((x, suelo), -PI / 2.0, 34.0 * k, 11.0 * k, 4, if v == 0 { 1 } else { 3 }),
            }
        }
        self.terreno(0, onda(h - 24.0, 8.0));
        for _ in 0..self.cuantos(34, 14) {
            let (x, y, r) = (self.r() * w, h * (0.35 + self.r() * 0.5), 2.0 + self.r() * 5.0);
            self.raya(circulo(x, y, r), 7, 1.4);
        }
        let peces: &[(f32, f32, f32, usize)] =
            if self.cel { &[(70.0, 235.0, 1.0, 2), (330.0, 275.0, -0.8, 1)] } else { &[(380.0, 245.0, 1.0, 2), (430.0, 220.0, 0.7, 2), (560.0, 280.0, -0.9, 1), (1190.0, 260.0, -1.1, 2)] };
        for &(x, abajo, q, c) in peces {
            let t = self.p.t().pre_translate(self.x(x, x), h - abajo * k).pre_scale(q * k, q.abs() * k);
            let forma = trazado("M0 0 C8 -10 24 -9 32 0 C24 9 8 10 0 0 Z M3 0 L-9 -8 L-6 0 L-9 8 Z");
            self.p.pm.fill_path(&forma, &liso(self.c[c]), FillRule::Winding, t, None);
            self.p.pm.fill_path(&circulo(25.0, -2.0, 1.8), &liso(self.c[6]), FillRule::Winding, t, None);
        }
    }

    fn cactus(&mut self, x: f32, y: f32, k: f32) {
        let q = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
        for (c, g) in [(4, true), (5, false)] {
            let grosor = |g_: f32| if g { g_ * k } else { 1.5 * k };
            for (lado, codo, alto) in [(-25.0, -36.0, -74.0), (25.0, -50.0, -92.0)] {
                self.raya(curva(q(lado, codo - 16.0), q(lado, codo), q(0.0, codo)), c, grosor(13.0));
                self.raya(quebrada(&[q(lado, codo - 16.0), q(lado, alto)]), c, grosor(13.0));
            }
            self.raya(quebrada(&[q(0.0, 4.0), q(0.0, -112.0)]), c, grosor(19.0));
        }
        for (dx, dy, r) in [(0.0, -124.0, 8.0), (25.0, -101.0, 6.0)] {
            let (fx, fy) = q(dx, dy);
            self.llena(destello(fx, fy, r * k), 6);
        }
    }
    fn dunas(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        // Suben despacio y caen de golpe, como las que arma el viento.
        let duna = |y: f32, alto: f32, fase: f32, largo: f32| {
            move |x: f32| {
                let t = (x / largo + fase).rem_euclid(1.0);
                let z = if t < 0.68 { (t / 0.68 * PI / 2.0).sin() } else { ((t - 0.68) / 0.32 * PI / 2.0).cos() };
                y - alto * z * z
            }
        };
        self.llena(circulo(self.x(500.0, 300.0), h - 245.0 * k, 56.0 * k), 0);
        self.terreno(1, duna(h - 95.0 * k, 95.0 * k, 0.2, w * 0.62));
        self.cactus(self.x(1090.0, 330.0), h - 110.0 * k, 0.75 * k);
        self.terreno(2, duna(h - 50.0 * k, 85.0 * k, 0.55, w * 0.5));
        self.cactus(self.x(300.0, 70.0), h - 74.0 * k, 1.05 * k);
        if !self.cel {
            self.cactus(self.x(690.0, 0.0), h - 66.0 * k, 0.85 * k);
        }
        self.terreno(3, duna(h - 12.0 * k, 62.0 * k, 0.05, w * 0.72));
    }

    fn ciruelas(&mut self) {
        let (w, h, k, cel) = (self.w, self.h, self.k, self.cel);
        self.rama((w + 10.0, if cel { h - 310.0 * k } else { h - 250.0 * k }), 2.95, 330.0 * k, 1..4, true);
        self.rama((-10.0, h - 210.0 * k), 0.12, 330.0 * k, 1..4, true);
        if !cel {
            self.rama((self.x(400.0, 0.0), h + 10.0), -0.55, 300.0 * k, 1..4, true);
            self.rama((w + 10.0, 90.0), 2.75, 190.0 * k, 1..4, true);
        }
        for x in self.xs(&[245.0, 300.0, 430.0, 760.0, 840.0, 1010.0, 1180.0], &[60.0, 150.0, 290.0]) {
            self.ciruela(x, h - 47.0 * k);
        }
    }

    fn nube(&mut self, x: f32, y: f32, q: f32) {
        for (dx, dy, rx, ry) in [(0.0, -11.0, 22.0, 11.0), (26.0, -24.0, 22.0, 18.0), (54.0, -20.0, 24.0, 20.0), (78.0, -11.0, 22.0, 11.0), (38.0, -9.0, 44.0, 9.0)] {
            self.llena(ovalo(x + dx * q, y + dy * q, rx * q, ry * q), 2);
        }
    }
    fn medianoche(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        self.cielo(self.cuantos(120, 50), h * 0.95, 4);
        let (x, y, l) = (self.x(500.0, 285.0), h - 215.0 * k, 88.0 * k);
        self.llena(circulo(x, y, l), 0);
        for (dx, dy, r) in [(-0.45, -0.3, 0.2), (0.42, 0.05, 0.24), (-0.55, 0.35, 0.12), (0.3, -0.5, 0.11)] {
            self.llena(circulo(x + dx * l, y + dy * l, r * l), 1);
        }
        self.nube(x - l * 1.7, y + l * 0.72, 1.05 * k);
        self.nube(x + l * 0.45, y - l * 0.35, 0.85 * k);
        let nubes: &[(f32, f32, f32)] = if self.cel { &[(40.0, 350.0, 1.0)] } else { &[(260.0, 290.0, 0.8), (700.0, 190.0, 1.2), (1000.0, 250.0, 0.9)] };
        for &(nx, abajo, q) in nubes {
            self.nube(self.x(nx, nx), h - abajo * k, q * k);
        }
        let colina = |x: f32| h - (84.0 + 34.0 * (x / w * 7.0 + 0.6).sin()) * k;
        self.terreno(3, colina);
        let q = 0.95 * k;
        let gx = x - 45.0 * q;
        gato(&mut self.p, gx, colina(x) - 106.0 * q, q, self.c[3]);
        for _ in 0..self.cuantos(20, 8) {
            let lx = self.r() * w;
            let ly = colina(lx) + 16.0 - self.r() * 70.0;
            self.llena(circulo(lx, ly, 1.8), 5);
        }
    }

    /// Trazo de tiza: dos pasadas que tiemblan y se cortan.
    fn tiza(&mut self, puntos: &[(f32, f32)], c: usize, g: f32) {
        for j in 0..2 {
            let t: Vec<_> = puntos.iter().map(|(x, y)| (x + (self.r() - 0.5) * 2.6, y + (self.r() - 0.5) * 2.6)).collect();
            let j = j as f32;
            let s = Stroke {
                width: g - j * 0.9,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                dash: StrokeDash::new(vec![18.0 + j * 9.0, 1.5 + j * 2.0], 0.0),
                ..Default::default()
            };
            let forma = quebrada(&t);
            self.p.pm.stroke_path(&forma, &liso(self.c[c]), &s, self.p.t(), None);
        }
    }
    fn montana(&mut self, x: f32, b: f32, w: f32, h: f32) {
        let q = |dx: f32, dy: f32| (x + w * dx, b - h * dy);
        self.tiza(&[q(-0.5, 0.0), q(-0.28, 0.5), q(-0.18, 0.55), q(0.0, 1.0), q(0.16, 0.62), q(0.27, 0.52), q(0.5, 0.0)], 0, 2.2);
        self.tiza(&[q(-0.13, 0.7), q(-0.05, 0.6), q(0.02, 0.72), q(0.13, 0.64)], 0, 1.8);
        for i in 1..6 {
            let (sx, sy) = q(0.05 * i as f32, 0.7 - i as f32 * 0.1);
            self.tiza(&[(sx, sy), (sx - 14.0 * self.k, sy + 30.0 * self.k)], 1, 1.5);
        }
    }
    fn pizarra(&mut self) {
        let (w, h, k, cel) = (self.w, self.h, self.k, self.cel);
        let b = h - 34.0;
        let montes: &[(f32, f32, f32)] = if cel { &[(110.0, 270.0, 220.0), (285.0, 300.0, 300.0)] } else { &[(310.0, 230.0, 170.0), (480.0, 270.0, 235.0), (960.0, 330.0, 150.0)] };
        for &(x, mw, mh) in montes {
            self.montana(self.x(x, x), b, mw * k, mh * k);
        }
        let pinos: &[(f32, f32)] = if cel { &[(36.0, 80.0), (368.0, 95.0)] } else { &[(232.0, 60.0), (600.0, 74.0), (650.0, 52.0), (1150.0, 70.0), (1200.0, 50.0)] };
        for &(x, alto) in pinos {
            let (x, l) = (self.x(x, x), alto * k);
            let q = |dx: f32, dy: f32| (x + l * dx, b - l * dy);
            self.tiza(&[q(0.0, 1.0), q(0.2, 0.6), q(0.1, 0.6), q(0.28, 0.18), q(-0.28, 0.18), q(-0.1, 0.6), q(-0.2, 0.6), q(0.0, 1.0)], 0, 1.9);
            self.tiza(&[q(0.0, 0.18), q(0.0, 0.0)], 0, 1.9);
        }
        // Cascada.
        let x = self.x(496.0, 300.0);
        for i in 0..5 {
            let i = i as f32;
            self.tiza(&[(x + i * 6.0 * k, b - 92.0 * k), (x + (i * 6.0 + 2.0) * k, b - 50.0 * k), (x + (i * 8.0 - 3.0) * k, b)], 2, 1.8);
        }
        self.tiza(&[(0.0, b), (w * 0.3, b + 3.0), (w * 0.6, b - 2.0), (w, b + 1.0)], 0, 2.2);
        // Luna creciente.
        let (lx, ly, r) = (self.x(400.0, 80.0), h - 300.0 * k, 24.0 * k);
        let arco = |cx: f32, cy: f32, r: f32, a: f32, b: f32| (0..=14).map(move |i| a + (b - a) * i as f32 / 14.0).map(move |g| (cx + r * g.cos(), cy + r * g.sin()));
        let luna: Vec<_> = arco(lx, ly, r, 5.6, 0.7).chain(arco(lx + r * 0.62, ly - r * 0.02, r * 0.76, 1.35, 4.93)).collect();
        self.tiza(&luna, 0, 2.0);
        // Huellas que caminan al pie.
        for (i, x) in (0..).map(|i| (i, self.x(215.0 + i as f32 * 103.0, 30.0 + i as f32 * 95.0))).take_while(|(_, x)| *x < w).collect::<Vec<_>>() {
            self.p.figura(HUELLA, &[], (x, h - 13.0 - (i % 2) as f32 * 9.0), 20.0, 78.0, self.c[1]);
        }
        for _ in 0..9 {
            let (x, y, r) = (self.r() * w, h * (0.5 + self.r() * 0.18), 5.0 + self.r() * 4.0);
            self.raya(destello(x, y, r), 1, 1.3);
        }
    }

    /// Un fuego artificial abierto: rayos que salen del centro, con una luz en la punta.
    fn fuego(&mut self, x: f32, y: f32, r: f32, c: usize) {
        const RAYOS: usize = 18;
        for i in 0..RAYOS {
            let g = (i as f32 + self.r() * 0.4) * TAU / RAYOS as f32;
            let l = r * (0.82 + self.r() * 0.18);
            // Las chispas ya empiezan a caer.
            let q = |k: f32| (x + g.cos() * l * k, y + g.sin() * l * k + r * 0.16 * k * k);
            self.raya(curva(q(0.38), q(0.7), q(0.92)), c, 1.6);
            let (px, py) = q(1.0);
            if i % 3 == 0 { self.llena(destello(px, py, 5.0), 3) } else { self.llena(circulo(px, py, 1.9), c) }
            let (px, py) = (x + (g + 0.17).cos() * l * 0.5, y + (g + 0.17).sin() * l * 0.5 + r * 0.04);
            self.llena(circulo(px, py, 1.4), 3);
        }
    }
    /// Una hilera de edificios; `c`: su color.
    fn edificios(&mut self, c: usize, altos: (f32, f32), ventanas: bool) {
        let mut x = -10.0;
        while x < self.w {
            let (a, h) = ((44.0 + self.r() * 44.0) * self.k, (altos.0 + self.r() * (altos.1 - altos.0)) * self.k);
            let y = self.h - h;
            self.llena(poligono(&[(x, self.h + 1.0), (x, y), (x + a, y), (x + a, self.h + 1.0)]), c);
            if self.r() > 0.6 {
                self.raya(quebrada(&[(x + a / 2.0, y), (x + a / 2.0, y - 22.0 * self.k)]), c, 2.0);
            }
            let paso = 13.0 * self.k;
            for f in 1..(h / paso) as u32 {
                for v in 0..((a - 10.0) / paso) as u32 {
                    if ventanas && self.r() > 0.66 {
                        let (vx, vy) = (x + 8.0 + v as f32 * paso, y + f as f32 * paso - 4.0);
                        let l = 4.5 * self.k;
                        self.llena(poligono(&[(vx, vy), (vx + l, vy), (vx + l, vy + l * 1.2), (vx, vy + l * 1.2)]), 6);
                    }
                }
            }
            x += a + self.r() * 5.0;
        }
    }
    fn fuegos(&mut self) {
        let (h, k) = (self.h, self.k);
        self.cielo(self.cuantos(110, 50), h * 0.9, 3);
        let fuegos: &[(f32, f32, f32, usize)] = if self.cel {
            &[(105.0, 330.0, 92.0, 0), (300.0, 410.0, 74.0, 1), (318.0, 235.0, 60.0, 2), (60.0, 520.0, 46.0, 2)]
        } else {
            &[(330.0, 285.0, 92.0, 0), (505.0, 390.0, 62.0, 2), (980.0, 300.0, 100.0, 1), (1160.0, 430.0, 66.0, 0), (760.0, 480.0, 48.0, 1), (820.0, 215.0, 52.0, 2)]
        };
        for &(x, abajo, r, c) in fuegos {
            // La estela por donde subió.
            let (x, y) = (self.x(x, x), h - abajo * k);
            self.raya(curva((x + r * 0.18 * k, y + r * 1.7 * k), (x + r * 0.05 * k, y + r * 1.1 * k), (x, y + r * 0.5 * k)), c, 1.2);
            self.fuego(x, y, r * k, c);
        }
        self.edificios(4, (70.0, 150.0), false);
        self.edificios(5, (34.0, 92.0), true);
        // Un gato mira desde una azotea.
        let (x, q) = (self.x(640.0, 190.0), 0.5 * k);
        let y = h - 104.0 * k;
        self.llena(poligono(&[(x - 34.0 * k, h + 1.0), (x - 34.0 * k, y), (x + 52.0 * k, y), (x + 52.0 * k, h + 1.0)]), 5);
        gato(&mut self.p, x - 20.0 * q, y - 110.0 * q, q, self.c[5]);
    }

    fn navidad(&mut self) {
        let (w, h, k) = (self.w, self.h, self.k);
        self.cielo(self.cuantos(140, 60), h * 0.9, 0);
        let colina = |abajo: f32, a: f32, f: f32| move |x: f32| h - abajo * k + a * (x / w * 6.0 + f).sin();
        self.terreno(1, colina(72.0, 14.0, 1.0));
        let altos = [130.0, 86.0, 150.0, 70.0, 110.0, 90.0, 100.0, 150.0, 95.0];
        let xs = self.xs(&[235.0, 300.0, 380.0, 455.0, 560.0, 720.0, 1040.0, 1130.0, 1200.0], &[34.0, 95.0, 372.0, 300.0, 180.0]);
        for (i, (x, alto)) in xs.into_iter().zip(altos).enumerate() {
            let (base, l) = (h - 48.0 * k, alto * k);
            let mut b = PathBuilder::new();
            pino(&mut b, x, base, l);
            self.llena(b.finish().unwrap(), 3 + i % 2);
            self.llena(destello(x, base - l - 2.0, 5.5), 5);
        }
        self.terreno(2, colina(40.0, 9.0, 3.0));
        for _ in 0..self.cuantos(40, 18) {
            let (x, y, r) = (self.r() * w, h * (0.3 + self.r() * 0.65), 1.5 + self.r() * 2.0);
            self.llena(circulo(x, y, r), 0);
        }
        for _ in 0..self.cuantos(12, 5) {
            let (x, y, r) = (self.r() * w, h * (0.35 + self.r() * 0.35), 6.0 + self.r() * 4.0);
            self.llena(destello(x, y, r), 5);
        }
    }
}

/// Una luz del árbol de estrellas de la animación navideña, con el alto del árbol como unidad:
/// `x` desde el centro e `y` desde la punta.
pub struct Luz {
    pub x: f32,
    pub y: f32,
    /// De -1 (atrás) a 1 (adelante).
    pub frente: f32,
    /// En qué momento de la subida se enciende, de 0 a 1.
    pub turno: f32,
    /// Color de la luz, o nada si es una de las chispas que las unen.
    pub color: Option<u32>,
}

/// La espiral que recorre el cometa; la app usa la misma cuenta para moverlo.
fn espiral(u: f32) -> (f32, f32, f32) {
    let (a, r) = (u * 5.5 * TAU - 0.4, (1.0 - u).powf(0.92) * 0.47 + 0.01);
    (r * a.cos(), 1.0 - u * 0.9 + r * 0.2 * a.sin(), a.sin())
}

/// Una línea entre luces: su recuadro, con las medidas de `Luz`, y su dibujo dentro, en milésimas.
pub struct Tramo {
    pub trazo: String,
    pub caja: Rect,
    pub turno: f32,
    pub adelante: bool,
}

/// Las luces del árbol, de atrás hacia adelante, y las líneas que las unen.
pub fn arbol_de_estrellas() -> (Vec<Luz>, Vec<Tramo>) {
    const N: usize = 96;
    const COLORES: [u32; 5] = [0xe2544f, 0xf2c04a, 0x4fbf83, 0x58b7f0, 0xf5f1e6];
    let turno = |i: usize| i as f32 / (N - 1) as f32;
    let puntos: Vec<_> = (0..N).map(|i| espiral(turno(i))).collect();
    // De a pocas líneas, y separadas las de adelante de las de atrás.
    let mut grupos: Vec<(usize, usize, bool)> = Vec::new();
    for i in 1..N {
        let adelante = puntos[i].2 > 0.0;
        match grupos.last_mut() {
            Some((desde, hasta, a)) if *a == adelante && *hasta - *desde < 4 => *hasta = i,
            _ => grupos.push((i - 1, i, adelante)),
        }
    }
    let tramos = grupos.into_iter().map(|(desde, hasta, adelante)| {
        // Con un borde para que entre el grosor de la línea.
        let lados = puntos[desde..=hasta].iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |l, p| [l[0].min(p.0), l[1].min(p.1), l[2].max(p.0), l[3].max(p.1)]);
        let caja = Rect::from_ltrb(lados[0] - 0.01, lados[1] - 0.01, lados[2] + 0.01, lados[3] + 0.01).unwrap();
        let q = |(x, y, _): (f32, f32, f32)| format!("{:.1} {:.1}", (x - caja.x()) * 1000.0, (y - caja.y()) * 1000.0);
        let trazo = format!("M {}", puntos[desde..=hasta].iter().map(|p| q(*p)).collect::<Vec<_>>().join(" L "));
        Tramo { trazo, caja, turno: turno(desde), adelante }
    });
    let tramos = tramos.collect();
    let mut luces: Vec<_> = puntos
        .iter()
        .enumerate()
        .map(|(i, &(x, y, frente))| Luz { x, y, frente, turno: turno(i), color: (i % 3 == 1).then(|| COLORES[i / 3 % 5]) })
        .collect();
    luces.sort_by(|a, b| a.frente.total_cmp(&b.frente));
    (luces, tramos)
}

/// Una chispa de los fuegos artificiales que forman una figura: su lugar desde el centro, con el
/// alto de la figura como unidad.
pub struct Chispa {
    pub x: f32,
    pub y: f32,
    pub color: u32,
    /// Si es una estrella de cuatro puntas o un punto.
    pub brilla: bool,
}

/// Reparte puntos a la misma distancia a lo largo de una línea, con los dos extremos incluidos.
fn repartir(linea: &[(f32, f32)], paso: f32) -> Vec<(f32, f32)> {
    let largo = |p: &[(f32, f32)]| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1);
    let total: f32 = linea.windows(2).map(largo).sum();
    let paso = total / (total / paso).round().max(1.0);
    let (mut sal, mut hecho) = (Vec::new(), 0.0);
    for p in linea.windows(2) {
        let l = largo(p);
        while l > 0.0 && sal.len() as f32 * paso <= hecho + l + total * 1e-4 {
            let k = ((sal.len() as f32 * paso - hecho) / l).clamp(0.0, 1.0);
            sal.push((p[0].0 + (p[1].0 - p[0].0) * k, p[0].1 + (p[1].1 - p[0].1) * k));
        }
        hecho += l;
    }
    sal
}

/// El logo de la app hecho de chispas, con las mismas líneas y colores que `assets/logo.svg`.
pub fn logo_de_chispas() -> Vec<Chispa> {
    const CENTRO: (f32, f32) = (512.0, 372.0);
    const ORO: u32 = 0xffb84a;
    // La estrella: de punta a punta por curvas que pasan cerca del centro.
    let estrella = |r: f32, k: f32| -> Vec<(f32, f32)> {
        let puntas = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        let lados = puntas.windows(2).flat_map(|p| {
            let (a, b) = (p[0], p[1]);
            let c = ((a.0 + b.0) * k, (a.1 + b.1) * k);
            (0..=16).map(move |i| i as f32 / 16.0).map(move |t| {
                let v = |a: f32, c: f32, b: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * c + t * t * b;
                (v(a.0, c.0, b.0), v(a.1, c.1, b.1))
            })
        });
        lados.map(|(x, y)| (CENTRO.0 + x * r, CENTRO.1 + y * r)).collect()
    };
    // Lo que queda detrás de la estrella no se ve.
    let tapado = |(x, y): (f32, f32)| ((x - CENTRO.0).abs() / 212.0).sqrt() + ((y - CENTRO.1).abs() / 212.0).sqrt() < 1.0;
    let (sin, cos) = (-30f32).to_radians().sin_cos();
    let orbita: Vec<_> = (0..=90)
        .map(|i| (i as f32 * 4.0).to_radians())
        .map(|g| (302.0 * g.cos(), 142.0 * g.sin()))
        .map(|(x, y)| (507.0 + x * cos - y * sin, 497.0 + x * sin + y * cos))
        .collect();
    let cinta = [(390.0, 412.0), (390.0, 834.0), (512.0, 714.0), (634.0, 834.0), (634.0, 412.0)];

    let mut sal = Vec::new();
    let mut poner = |puntos: Vec<(f32, f32)>, color: u32, brilla: &dyn Fn(usize) -> bool| {
        for (i, (x, y)) in puntos.into_iter().enumerate() {
            sal.push(Chispa { x: (x - 512.0) / 720.0, y: (y - 508.0) / 720.0, color, brilla: brilla(i) });
        }
    };
    let sin_repetir = |mut l: Vec<(f32, f32)>| {
        l.pop(); // la línea vuelve al principio
        l
    };
    poner(repartir(&cinta, 32.0).into_iter().filter(|q| !tapado(*q)).collect(), 0x8f93ff, &|i| i % 6 == 3);
    poner(sin_repetir(repartir(&orbita, 34.0)).into_iter().filter(|q| !tapado(*q)).collect(), 0xc9cffb, &|_| false);
    poner(sin_repetir(repartir(&estrella(190.0, 0.15), 28.0)), ORO, &|_| false);
    poner(sin_repetir(repartir(&estrella(118.0, 0.24), 28.0)), 0x5cc4ff, &|_| false);
    let puntas = [(512.0, 182.0), (702.0, 372.0), (512.0, 562.0), (322.0, 372.0), CENTRO];
    poner(puntas.to_vec(), 0xfff3dc, &|_| true);
    // Los astros de la órbita.
    poner(vec![(696.3, 304.5), (725.4, 499.2), (280.5, 505.0), (317.7, 689.5)], ORO, &|_| true);
    sal
}

/// Un número dibujado con chispas.
pub fn cifras(numero: &str) -> Vec<Chispa> {
    const COLORES: [u32; 5] = [0xf3cf7a, 0xfff3dc, 0xf3cf7a, 0xf08fb4, 0x86c5f2];
    const PASO: f32 = 0.105;
    let arco = |cx: f32, cy: f32, rx: f32, ry: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        (0..=40).map(|i| (a + (b - a) * i as f32 / 40.0).to_radians()).map(|g| (cx + rx * g.cos(), cy + ry * g.sin())).collect()
    };
    let une = |partes: Vec<Vec<(f32, f32)>>| partes.concat();
    // Cada cifra entra en un lugar de 0,6 de ancho por 1 de alto.
    let trazos = |c: char| -> Vec<Vec<(f32, f32)>> {
        match c {
            '0' => vec![arco(0.3, 0.5, 0.28, 0.5, -90.0, 270.0)],
            '1' => vec![vec![(0.12, 0.22), (0.34, 0.0), (0.34, 1.0)]],
            '2' => vec![une(vec![arco(0.3, 0.28, 0.26, 0.28, 190.0, 395.0), vec![(0.03, 1.0), (0.58, 1.0)]])],
            '3' => vec![une(vec![arco(0.28, 0.24, 0.25, 0.24, 200.0, 450.0), arco(0.28, 0.74, 0.28, 0.26, 270.0, 515.0)])],
            '4' => vec![vec![(0.44, 1.0), (0.44, 0.0), (0.02, 0.68), (0.6, 0.68)]],
            '5' => vec![une(vec![vec![(0.54, 0.0), (0.11, 0.0), (0.07, 0.44)], arco(0.28, 0.69, 0.28, 0.31, 235.0, 505.0)])],
            '6' => vec![une(vec![vec![(0.46, 0.0), (0.16, 0.36)], arco(0.3, 0.69, 0.27, 0.31, 190.0, 550.0)])],
            '7' => vec![vec![(0.03, 0.0), (0.57, 0.0), (0.22, 1.0)]],
            '8' => vec![arco(0.3, 0.24, 0.23, 0.24, 90.0, 450.0), arco(0.3, 0.74, 0.28, 0.26, -90.0, 270.0)],
            '9' => vec![une(vec![arco(0.3, 0.31, 0.27, 0.31, 10.0, 370.0), vec![(0.44, 0.64), (0.14, 1.0)]])],
            _ => vec![],
        }
    };
    let ancho = 0.8 * numero.chars().count() as f32 - 0.2;
    let mut sal: Vec<Chispa> = Vec::new();
    for (i, c) in numero.chars().enumerate() {
        let izquierda = i as f32 * 0.8 - ancho / 2.0;
        for t in trazos(c) {
            for (x, y) in repartir(&t, PASO) {
                sal.push(Chispa { x: izquierda + x, y: y - 0.5, color: COLORES[sal.len() % COLORES.len()], brilla: sal.len() % 3 == 0 });
            }
        }
    }
    sal
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hay_un_paisaje_para_cada_tema() {
        let carpeta = std::env::var("MUESTRAS").ok();
        let mut vistos = Vec::new();
        for (id, _) in crate::ventana::TEMAS {
            let t = tonos(id, crate::ventana::colores(id));
            for (w, h, esc) in [(1240, 820, 1.0), (1080, 2400, 2.6), (900, 560, 1.0), (1, 1, 1.0), (2560, 1400, 1.5)] {
                let pm = pintar(id, &t, w, h, esc).unwrap();
                if w == 1240 {
                    assert!(pm.pixels().iter().filter(|p| p.alpha() > 0).count() > 2000, "{id} está vacío");
                    assert!(!vistos.contains(&pm.data().to_vec()), "{id} se repite");
                    vistos.push(pm.data().to_vec());
                }
                if let Some(c) = &carpeta {
                    let mut f = Pixmap::new(w, h).unwrap();
                    f.fill(rgb(0x14161c));
                    f.draw_pixmap(0, 0, pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                    f.save_png(format!("{c}/paisaje-{id}-{w}.png")).unwrap();
                }
            }
        }
    }

    #[test]
    fn todas_las_cifras_se_dibujan() {
        for c in "0123456789".chars() {
            let p = cifras(&c.to_string());
            assert!((10..45).contains(&p.len()), "{c}: {}", p.len());
            assert!(p.iter().all(|c| c.x.abs() <= 0.34 && c.y.abs() <= 0.51), "{c}");
        }
        let p = cifras(crate::fiestas::ANIO);
        assert!((60..160).contains(&p.len()));
        // Centradas.
        let lados = p.iter().fold((0f32, 0f32), |l, p| (l.0.min(p.x), l.1.max(p.x)));
        assert!((lados.0 + lados.1).abs() < 0.15);
    }

    #[test]
    fn el_logo_de_chispas_entra_en_su_lugar() {
        let l = logo_de_chispas();
        assert!((90..200).contains(&l.len()), "{}", l.len());
        assert!(l.iter().all(|c| c.x.abs() < 0.5 && c.y.abs() < 0.5));
        assert_eq!(l.iter().filter(|c| c.color == 0xffb84a && c.brilla).count(), 4);
    }

    #[test]
    fn el_arbol_de_estrellas_sube_hasta_la_punta() {
        let (luces, tramos) = arbol_de_estrellas();
        assert_eq!(luces.len(), 96);
        assert!(luces.iter().all(|l| l.x.abs() < 0.5 && (0.0..1.15).contains(&l.y)));
        assert!(luces.windows(2).all(|p| p[0].frente <= p[1].frente));
        assert!(tramos.iter().all(|t| t.trazo.starts_with('M') && t.trazo.contains('L')));
        // Recuadros chicos: si no, la animación va a los saltos en el celular.
        assert!(tramos.iter().map(|t| t.caja.width() * t.caja.height()).sum::<f32>() < 0.6);
    }
}
