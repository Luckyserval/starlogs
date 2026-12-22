//! Escenas de la cabecera: un paisaje por afiliación, pintado con los colores de la ficha.
//! Miden 1000×240; lo que sobresale por abajo lo tapa el papel.

use super::*;

const H: f32 = CABECERA;

/// Nombres cortos de las escenas, en el mismo orden que `tema::TEMAS`.
pub const NOMBRES: &[&str] = &[
    "Trueno",
    "Río",
    "Viento",
    "Sombra",
    "Cielo",
    "Estelar",
    "Bosque Oscuro",
    "Sangre",
    "Tribu",
    "Solitario",
    "Proscrito",
    "Doméstico",
];

pub fn dibujar(p: &mut Pincel, id: &str, t: &Tema) {
    let negro = mezcla(t.oscuro, 0x000000, 0.35);
    let tono = |k: f32| rgb(mezcla(negro, t.medio, k));
    let negro = rgb(negro);
    match id {
        "rio" => rio(p, t, negro, tono),
        "viento" => viento(p, t, negro, tono),
        "sombra" => sombra(p, t, negro, tono),
        "cielo" => cielo(p, t, negro, tono),
        "estelar" => estelar(p, t, negro, tono),
        "oscuro" => bosque_oscuro(p, t, negro, tono),
        "sangre" => sangre(p, t, negro, tono),
        "tribu" => tribu(p, t, negro, tono),
        "solitario" => solitario(p, t, negro, tono),
        "proscrito" => proscrito(p, t, negro, tono),
        "domestico" => domestico(p, t, negro, tono),
        _ => trueno(p, t, negro, tono),
    }
}

// ───────────── Piezas comunes ─────────────

fn firmamento(p: &mut Pincel, arriba: u32, abajo: u32) {
    p.degradado(&rect(0.0, 0.0, ANCHO, H), (0.0, 0.0), (0.0, H), vec![parada(0.0, rgb(arriba)), parada(1.0, rgb(abajo))]);
}

fn noche(p: &mut Pincel, t: &Tema) {
    firmamento(p, t.oscuro, mezcla(t.oscuro, t.medio, 0.95));
}

fn estrellas(p: &mut Pincel, t: &Tema, n: u32, hasta: f32) {
    for i in 0..n {
        let (x, y) = (azar(i * 7 + 1) * ANCHO, azar(i * 7 + 2) * hasta);
        p.rellenar(&circulo(x, y, 0.7 + azar(i * 7 + 3) * 1.3), alfa(t.luna, 0.25 + azar(i * 7 + 4) * 0.6));
    }
}

fn luna(p: &mut Pincel, t: &Tema, x: f32, y: f32, r: f32) {
    p.halo(x, y, r * 3.3, t.luna, 0.38);
    p.rellenar(&circulo(x, y, r), rgb(t.luna));
    for (dx, dy, k) in [(-0.35, -0.23, 0.21), (0.27, 0.31, 0.27), (0.38, -0.38, 0.12), (-0.23, 0.46, 0.13)] {
        p.rellenar(&circulo(x + dx * r, y + dy * r, k * r), alfa(t.medio, 0.13));
    }
}

/// Banda de niebla que se desvanece hacia arriba y hacia abajo.
fn niebla(p: &mut Pincel, c: u32, y: f32, alto: f32, a: f32) {
    let paradas = vec![parada(0.0, alfa(c, 0.0)), parada(0.5, alfa(c, a)), parada(1.0, alfa(c, 0.0))];
    p.degradado(&rect(0.0, y, ANCHO, alto), (0.0, y), (0.0, y + alto), paradas);
}

fn trazo(p: &mut Pincel, d: &str, c: Color, ancho: f32) {
    p.linea(&trazado(d), c, ancho);
}

fn segmento(p: &mut Pincel, a: (f32, f32), b: (f32, f32), c: Color, ancho: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    if let Some(d) = pb.finish() {
        p.linea(&d, c, ancho);
    }
}

/// Árbol sin hojas; `giro` en radianes desde la vertical.
fn rama(p: &mut Pincel, (x, y): (f32, f32), giro: f32, largo: f32, ancho: f32, n: u32, c: Color) {
    let fin = (x + giro.sin() * largo, y - giro.cos() * largo);
    segmento(p, (x, y), fin, c, ancho);
    if ancho < 1.2 || largo < 5.0 {
        return;
    }
    rama(p, fin, giro - 0.25 - azar(n) * 0.5, largo * (0.62 + azar(n + 1) * 0.2), ancho * 0.66, n * 2 + 1, c);
    rama(p, fin, giro + 0.2 + azar(n + 2) * 0.55, largo * (0.58 + azar(n + 3) * 0.22), ancho * 0.6, n * 2 + 2, c);
}

/// Mata de pasto inclinada.
fn pasto(p: &mut Pincel, desde: f32, hasta: f32, base: f32, alto: f32, viento: f32, c: Color) {
    let mut pb = PathBuilder::new();
    let (mut x, mut i) = (desde, 900);
    while x < hasta {
        let h = alto * (0.5 + azar(i) * 0.8);
        let dx = h * (viento + azar(i + 1) * 0.4 - 0.2);
        pb.move_to(x - 2.5, base);
        pb.quad_to(x, base - h * 0.6, x + dx, base - h);
        pb.quad_to(x + 2.5, base - h * 0.5, x + 3.0, base);
        pb.close();
        x += 5.0 + azar(i + 2) * 6.0;
        i += 3;
    }
    if let Some(d) = pb.finish() {
        p.rellenar(&d, c);
    }
}

fn junco(p: &mut Pincel, x: f32, h: f32, inclina: f32, c: Color) {
    let punta = (x + inclina, H - h);
    segmento(p, (x, H + 4.0), punta, c, 2.4);
    segmento(p, (x + inclina * 0.93, H - h * 0.93), (x + inclina * 0.7, H - h * 0.7), c, 7.5);
}

fn nube(p: &mut Pincel, x: f32, y: f32, k: f32, c: Color) {
    let mut pb = PathBuilder::new();
    for (dx, dy, r) in [(-46.0, 4.0, 16.0), (-22.0, -8.0, 24.0), (10.0, -14.0, 28.0), (38.0, -2.0, 20.0), (58.0, 6.0, 13.0)] {
        pb.push_circle(x + dx * k, y + dy * k, r * k);
    }
    pb.push_rect(Rect::from_xywh(x - 46.0 * k, y, 104.0 * k, 20.0 * k).unwrap());
    if let Some(d) = pb.finish() {
        p.rellenar(&d, c);
    }
}

// ───────────── Escenas ─────────────

/// Robledal con hojas que caen.
fn trueno(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 60, H * 0.55);
    luna(p, t, 862.0, 92.0, 52.0);
    for i in 0..15u32 {
        let x = i as f32 * 72.0 - 10.0 + azar(i + 5) * 24.0;
        roble(p, x, 226.0, 78.0 + azar(i + 25) * 26.0, i * 40 + 900, tono(0.6));
    }
    p.rellenar(&rect(0.0, 216.0, ANCHO, 26.0), tono(0.6));
    for (i, x) in [2.0, 118.0, 226.0, 330.0, 440.0, 548.0, 662.0, 1004.0].into_iter().enumerate() {
        let i = i as u32;
        let h = if x == 662.0 { 116.0 } else if x > 900.0 { 150.0 } else { 66.0 + azar(i + 45) * 22.0 };
        roble(p, x, 238.0, h, i * 40 + 2000, tono(0.12));
    }
    p.rellenar(&trazado("M0 241 L0 230 C200 222 420 234 620 226 C760 214 880 192 1001 212 L1001 241 Z"), negro);
    for i in 0..26 {
        let (x, y) = (500.0 + azar(i + 640) * 480.0, 24.0 + azar(i + 670) * 200.0);
        let c = mezcla(t.acento, t.medio, azar(i + 700) * 0.45);
        hoja_roble(p, x, y, 15.0 + azar(i + 730) * 9.0, azar(i + 760) * 360.0, alfa(c, 0.95));
    }
    gato(p, 812.0, 88.0, 1.02, negro);
}

/// Roble: tronco ancho y copa redonda.
fn roble(p: &mut Pincel, x: f32, base: f32, h: f32, n: u32, c: Color) {
    let w = h * 0.07;
    p.rellenar(&poligono(&[(x - w * 1.8, base + 4.0), (x - w, base - h * 0.2), (x - w, base - h * 0.6), (x + w, base - h * 0.6), (x + w, base - h * 0.2), (x + w * 1.8, base + 4.0)]), c);
    for s in [-1.0, 1.0] {
        segmento(p, (x, base - h * 0.3), (x + s * h * 0.26, base - h * 0.55), c, w);
    }
    let mut pb = PathBuilder::new();
    pb.push_circle(x, base - h * 0.68, h * 0.27);
    for i in 0..9 {
        let a = i as f32 * 0.698;
        let r = h * (0.13 + azar(n + i) * 0.07);
        pb.push_circle(x + a.cos() * h * 0.30, base - h * 0.67 + a.sin() * h * 0.19, r);
    }
    p.rellenar(&pb.finish().unwrap(), c);
}

fn hoja_roble(p: &mut Pincel, x: f32, y: f32, l: f32, giro: f32, c: Color) {
    const HOJA: &str = "M50 4 C62 6 64 16 60 24 C72 20 78 32 66 40 C80 40 82 54 66 58 C76 64 70 76 54 74 L52 98 L48 98 L46 74 C30 76 24 64 34 58 C18 54 20 40 34 40 C22 32 28 20 40 24 C36 16 38 6 50 4 Z";
    p.figura(&[HOJA], &[], (x, y), l, giro, c);
}

/// Río ancho con juncos y el reflejo de la luna.
fn rio(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 60, 110.0);
    luna(p, t, 838.0, 74.0, 46.0);
    p.rellenar(&trazado("M0 146 C160 112 300 138 460 124 C620 112 780 138 1000 116 L1000 164 L0 164 Z"), tono(0.5));
    let agua = rect(0.0, 156.0, ANCHO, H - 156.0);
    let paradas = vec![parada(0.0, rgb(mezcla(t.medio, t.acento, 0.55))), parada(1.0, rgb(mezcla(t.oscuro, t.medio, 0.45)))];
    p.degradado(&agua, (0.0, 156.0), (0.0, H), paradas);
    for i in 0..46 {
        let (x, y) = (azar(i * 5 + 11) * ANCHO, 162.0 + azar(i * 5 + 12) * 74.0);
        let l = 18.0 + azar(i * 5 + 13) * 60.0;
        segmento(p, (x, y), (x + l, y), alfa(t.luna, 0.10 + azar(i * 5 + 14) * 0.14), 1.6);
    }
    for i in 0..10 {
        let w = 78.0 - i as f32 * 4.5 + azar(i + 60) * 22.0;
        let x = 838.0 - w / 2.0 + azar(i + 80) * 14.0 - 7.0;
        let y = 163.0 + i as f32 * 7.6;
        segmento(p, (x, y), (x + w, y), alfa(t.luna, 0.62 - i as f32 * 0.04), 3.4);
    }
    for i in 0..9 {
        junco(p, 12.0 + i as f32 * 11.0, 44.0 + azar(i + 200) * 52.0, azar(i + 220) * 20.0 - 8.0, negro);
    }
    for i in 0..13 {
        junco(p, 590.0 + i as f32 * 13.0, 26.0 + azar(i + 240) * 50.0, azar(i + 260) * 18.0 - 6.0, negro);
    }
    pasto(p, 0.0, 170.0, H, 26.0, 0.1, negro);
    pasto(p, 560.0, 800.0, H, 20.0, 0.1, negro);
    p.rellenar(&trazado("M846 241 C862 214 892 204 930 206 C962 208 980 196 1001 198 L1001 241 Z"), negro);
    gato(p, 878.0, 108.0, 0.9, negro);
}

/// Páramo abierto barrido por el viento.
fn viento(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    firmamento(p, t.oscuro, mezcla(t.medio, t.acento, 0.6));
    estrellas(p, t, 45, 90.0);
    luna(p, t, 862.0, 96.0, 56.0);
    for (d, a) in [
        ("M470 44 C560 26 640 58 730 40 C790 28 800 62 770 62 C752 62 752 46 766 46", 0.34),
        ("M540 70 C640 54 700 86 800 70", 0.22),
        ("M250 34 C330 18 380 44 450 28", 0.18),
        ("M880 30 C920 18 950 36 1000 22", 0.26),
    ] {
        trazo(p, d, alfa(t.luna, a), 2.6);
    }
    p.rellenar(&trazado("M0 168 C150 132 300 146 450 168 C600 188 760 144 1000 156 L1000 241 L0 241 Z"), tono(0.72));
    p.rellenar(&trazado("M0 200 C200 164 380 196 560 206 C700 212 820 166 1000 186 L1000 241 L0 241 Z"), tono(0.4));
    p.rellenar(&trazado("M0 230 C250 212 450 234 640 224 C740 218 790 194 866 194 C930 194 970 204 1001 210 L1001 241 L0 241 Z"), negro);
    pasto(p, 0.0, 730.0, 236.0, 24.0, 0.9, negro);
    pasto(p, 730.0, 1000.0, 218.0, 24.0, 0.9, negro);
    gato(p, 806.0, 86.0, 1.0, negro);
}

/// Pinar cerrado sobre el pantano, con niebla y luna menguante.
fn sombra(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 34, 110.0);
    p.halo(852.0, 80.0, 165.0, t.luna, 0.32);
    p.figura(tema::buscar("sombra").rellenos, &[], (852.0, 80.0), 104.0, 0.0, rgb(t.luna));
    for (fila, k, base, alto) in [(0u32, 0.75, 222.0, 112.0), (1, 0.42, 232.0, 100.0), (2, 0.0, 244.0, 84.0)] {
        let mut pb = PathBuilder::new();
        let (mut x, mut i) = (-12.0 + fila as f32 * 7.0, fila * 500 + 40);
        while x < ANCHO + 20.0 {
            // Claro para la luna y el gato; a los lados, pinos más altos.
            let k = match x {
                770.0..950.0 => 0.30 + fila as f32 * 0.04,
                ..60.0 | 660.0..770.0 | 950.0.. => 1.1 + azar(i) * 0.5,
                _ => 0.6 + azar(i) * 0.5,
            };
            pino(&mut pb, x, base, alto * k);
            x += 20.0 + azar(i + 1) * 18.0;
            i += 2;
        }
        p.rellenar(&pb.finish().unwrap(), tono(k));
        p.rellenar(&rect(0.0, base - 2.0, ANCHO, H - base + 3.0), tono(k));
        niebla(p, mezcla(t.medio, t.luna, 0.35), base - 58.0, 62.0, 0.22);
    }
    p.rellenar(&trazado("M700 241 C780 206 900 198 1001 214 L1001 241 Z"), negro);
    gato(p, 820.0, 94.0, 1.0, negro);
}

/// Amanecer entre nubes, sobre el borde de la barranca.
fn cielo(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    let paradas = vec![
        parada(0.0, rgb(t.oscuro)),
        parada(0.6, rgb(t.medio)),
        parada(1.0, rgb(mezcla(t.medio, t.acento, 0.75))),
    ];
    p.degradado(&rect(0.0, 0.0, ANCHO, H), (0.0, 0.0), (0.0, H), paradas);
    estrellas(p, t, 24, 60.0);
    luna(p, t, 850.0, 84.0, 46.0);
    for (x, y, k, a) in [(640.0, 52.0, 0.7, 0.20), (960.0, 60.0, 0.9, 0.30), (330.0, 40.0, 0.6, 0.12), (740.0, 126.0, 0.9, 0.24)] {
        nube(p, x, y, k, alfa(t.luna, a));
    }
    for i in 0..9 {
        nube(p, i as f32 * 125.0, 206.0 + azar(i + 4) * 14.0, 1.2, rgb(mezcla(t.medio, t.luna, 0.42)));
    }
    for i in 0..9 {
        nube(p, 50.0 + i as f32 * 125.0, 230.0 + azar(i + 24) * 10.0, 1.2, rgb(mezcla(t.medio, t.luna, 0.66)));
    }
    for (x, y, k) in [(700.0, 74.0, 1.0), (728.0, 60.0, 0.7), (672.0, 58.0, 0.6)] {
        for s in [-1.0, 1.0] {
            segmento(p, (x, y), (x + s * 13.0 * k, y - 7.0 * k), negro, 2.6);
        }
    }
    p.rellenar(&trazado("M736 241 L752 214 L744 200 L772 190 L784 172 L1001 160 L1001 241 Z"), tono(0.25));
    p.rellenar(&trazado("M736 241 L752 214 L744 200 L800 206 L860 198 L930 206 L1001 196 L1001 241 Z"), negro);
    let mut pb = PathBuilder::new();
    for (x, h) in [(968.0, 74.0), (990.0, 96.0), (945.0, 40.0)] {
        pino(&mut pb, x, 168.0, h);
    }
    p.rellenar(&pb.finish().unwrap(), tono(0.1));
    gato(p, 806.0, 70.0, 0.94, tono(0.06));
}

/// Cielo del Manto Plateado, con un gato hecho constelación.
fn estelar(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    for i in 0..16 {
        let k = i as f32 / 15.0;
        let (x, y) = (180.0 + k * 820.0, 205.0 - k * 170.0 + azar(i + 3) * 40.0 - 20.0);
        p.halo(x, y, 85.0 + azar(i + 9) * 50.0, if i % 3 == 0 { t.luna } else { t.acento }, 0.15);
    }
    estrellas(p, t, 210, 225.0);
    let brillo = tema::buscar("estelar").rellenos;
    for (x, y, l) in [(690.0, 50.0, 26.0), (770.0, 150.0, 16.0), (970.0, 60.0, 22.0), (560.0, 30.0, 14.0), (610.0, 178.0, 18.0), (250.0, 36.0, 14.0)] {
        p.halo(x, y, l * 1.4, t.luna, 0.3);
        p.figura(brillo, &[], (x, y), l, 0.0, rgb(t.luna));
    }
    p.rellenar(&trazado("M0 241 L0 214 C180 196 330 226 520 214 C700 204 820 226 1001 206 L1001 241 Z"), tono(0.15));
    pasto(p, 0.0, 1000.0, 226.0, 18.0, 0.1, tono(0.15));
    p.rellenar(&rect(0.0, 224.0, ANCHO, 17.0), tono(0.15));

    let en = |(x, y): (f32, f32)| (802.0 + x * 1.5, 36.0 + y * 1.5);
    let cuerpo = [
        (22.0, 4.0), (37.0, 18.0), (47.0, 3.0), (52.0, 32.0), (70.0, 56.0), (87.0, 84.0), (82.0, 112.0), (44.0, 112.0),
        (26.0, 110.0), (30.0, 80.0), (32.0, 46.0), (17.0, 36.0),
    ]
    .map(en);
    let cola = [(82.0, 112.0), (104.0, 104.0), (108.0, 86.0), (99.0, 74.0), (109.0, 60.0)].map(en);
    p.rellenar(&poligono(&cuerpo), alfa(t.luna, 0.12));
    p.linea(&poligono(&cuerpo), alfa(t.luna, 0.6), 1.5);
    for par in cola.windows(2) {
        segmento(p, par[0], par[1], alfa(t.luna, 0.6), 1.5);
    }
    for (i, &(x, y)) in cuerpo.iter().chain(&cola[1..]).enumerate() {
        p.halo(x, y, 11.0, t.luna, 0.5);
        p.rellenar(&circulo(x, y, 2.2 + azar(i as u32 + 50) * 1.8), rgb(t.luna));
    }
    let _ = negro;
}

/// Troncos retorcidos sin luna ni estrellas, con ojos entre la niebla.
fn bosque_oscuro(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    firmamento(p, mezcla(t.oscuro, 0, 0.3), mezcla(t.oscuro, t.medio, 0.9));
    p.halo(850.0, 190.0, 230.0, t.acento, 0.28);
    for i in 0..14u32 {
        let x = i as f32 * 76.0 + azar(i + 70) * 40.0;
        rama(p, (x, H), azar(i + 71) * 0.3 - 0.15, 50.0 + azar(i + 72) * 22.0, 9.0, i * 13 + 5, tono(0.5));
    }
    niebla(p, t.medio, 110.0, 120.0, 0.55);
    for (x, l, g, n) in [(-4.0, 74.0, 0.1, 19), (640.0, 58.0, -0.12, 58), (764.0, 70.0, 0.1, 33), (996.0, 80.0, -0.12, 47)] {
        rama(p, (x, H + 6.0), g, l, 19.0, n, negro);
    }
    let ojos = trazado("M0 50 C20 24 60 24 100 60 C64 76 20 78 0 50 Z");
    for (x, y, k) in [(566.0, 176.0, 0.13), (700.0, 150.0, 0.16), (520.0, 206.0, 0.10), (812.0, 120.0, 0.11), (300.0, 204.0, 0.10)] {
        p.halo(x, y, k * 170.0, t.acento, 0.5);
        for s in [-1.0, 1.0] {
            let m = p.t().pre_translate(x + s * 130.0 * k, y - 50.0 * k).pre_scale(-s * k, k);
            p.pm.fill_path(&ojos, &liso(rgb(mezcla(t.acento, t.luna, 0.3))), FillRule::Winding, m, None);
        }
    }
    p.rellenar(&trazado("M0 241 L0 226 C160 214 300 232 460 226 C620 220 760 226 840 212 C900 204 960 208 1001 212 L1001 241 Z"), negro);
    niebla(p, t.medio, 190.0, 56.0, 0.35);
    gato(p, 846.0, 102.0, 1.0, negro);
    p.rellenar(&circulo(872.0, 130.0, 3.0), rgb(t.acento));
}

/// Azoteas del poblado de Dos Patas.
fn sangre(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 22, 90.0);
    luna(p, t, 856.0, 84.0, 50.0);
    for (fila, k, alto) in [(0u32, 0.6, 104.0), (1, 0.28, 70.0)] {
        let (mut x, mut i) = (-12.0, 300 + fila * 400);
        while x < ANCHO {
            let w = 46.0 + azar(i) * 50.0;
            // Más bajos detrás del nombre y de la luna.
            let h = alto * (0.5 + azar(i + 1) * 0.5) * if (200.0..960.0).contains(&x) { 0.8 } else { 1.15 };
            let y = 214.0 - h;
            p.rellenar(&rect(x, y, w, h + 30.0), tono(k));
            if azar(i + 2) > 0.45 {
                p.rellenar(&rect(x + w * 0.2, y - 14.0, 9.0, 15.0), tono(k));
            }
            if azar(i + 3) > 0.6 {
                segmento(p, (x + w * 0.7, y), (x + w * 0.7, y - 22.0), tono(k), 2.0);
            }
            if fila == 1 {
                for j in 0..12 {
                    let (cx, cy) = (x + 9.0 + (j % 3) as f32 * (w - 20.0) / 2.4, y + 10.0 + (j / 3) as f32 * 15.0);
                    if azar(i * 31 + j) > 0.62 && cy < 196.0 {
                        p.rellenar(&rect(cx, cy, 6.0, 8.0), alfa(mezcla(t.acento, t.luna, 0.55), 0.85));
                    }
                }
            }
            x += w + azar(i + 4) * 6.0;
            i += 5;
        }
    }
    // Muro de ladrillo.
    p.rellenar(&rect(0.0, 204.0, ANCHO, 40.0), negro);
    for fila in 0..3 {
        let y = 212.0 + fila as f32 * 12.0;
        segmento(p, (0.0, y), (ANCHO, y), tono(0.45), 1.2);
        for j in 0..34 {
            let x = j as f32 * 31.0 + (fila % 2) as f32 * 15.0;
            segmento(p, (x, y), (x, y + 12.0), tono(0.45), 1.2);
        }
    }
    p.rellenar(&rect(0.0, 200.0, ANCHO, 7.0), negro);
    gato(p, 806.0, 89.0, 1.0, negro);
}

/// Montañas nevadas con la cascada.
fn tribu(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 60, 110.0);
    luna(p, t, 866.0, 66.0, 40.0);
    let mut cumbre = |x: f32, y: f32, w: f32, c: Color, nieve: f32| {
        p.rellenar(&poligono(&[(x, y), (x + w, 242.0), (x - w, 242.0)]), c);
        let k = 0.30;
        let (dx, dy) = (w * k, (242.0 - y) * k);
        let picos = [
            (x, y), (x + dx, y + dy), (x + dx * 0.55, y + dy * 0.82), (x + dx * 0.25, y + dy * 1.25),
            (x - dx * 0.1, y + dy * 0.8), (x - dx * 0.5, y + dy * 1.2), (x - dx * 0.7, y + dy * 0.85), (x - dx, y + dy),
        ];
        p.rellenar(&poligono(&picos), alfa(t.luna, nieve));
    };
    for (x, y, w) in [(120.0, 92.0, 170.0), (330.0, 118.0, 180.0), (530.0, 104.0, 190.0), (940.0, 84.0, 210.0)] {
        cumbre(x, y, w, tono(0.75), 0.42);
    }
    for (x, y, w) in [(20.0, 120.0, 150.0), (640.0, 86.0, 170.0), (790.0, 120.0, 130.0)] {
        cumbre(x, y, w, tono(0.42), 0.75);
    }
    // Cascada que cae por la garganta.
    let agua = trazado("M706 150 C712 176 704 204 694 242 L758 242 C746 206 740 176 740 150 C730 144 716 144 706 150 Z");
    let paradas = vec![parada(0.0, rgb(mezcla(t.luna, t.acento, 0.35))), parada(1.0, rgb(t.luna))];
    p.degradado(&agua, (0.0, 146.0), (0.0, H), paradas);
    for (x, dx) in [(714.0, -5.0), (722.0, -1.0), (730.0, 4.0), (736.0, 9.0)] {
        segmento(p, (x, 156.0), (x + dx, 232.0), alfa(t.acento, 0.5), 1.8);
    }
    p.rellenar(&trazado("M0 241 L0 222 L70 214 L130 226 L250 220 L360 230 L520 222 L640 228 L690 222 L704 241 Z"), negro);
    p.rellenar(&trazado("M744 241 L756 214 L790 206 L806 194 L900 192 L940 182 L1001 186 L1001 241 Z"), negro);
    p.halo(726.0, 238.0, 70.0, t.luna, 0.6);
    gato(p, 824.0, 84.0, 0.96, negro);
}

/// Campos de otoño con granero y cerca.
fn solitario(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    firmamento(p, t.oscuro, mezcla(t.medio, t.acento, 0.65));
    estrellas(p, t, 40, 90.0);
    luna(p, t, 850.0, 88.0, 50.0);
    p.rellenar(&trazado("M0 176 C180 150 360 172 520 164 C700 154 840 176 1000 158 L1000 241 L0 241 Z"), tono(0.7));
    p.rellenar(&trazado("M0 206 C220 184 420 208 620 198 C780 190 880 204 1000 194 L1000 241 L0 241 Z"), tono(0.42));
    // Granero.
    p.rellenar(&poligono(&[(628.0, 204.0), (628.0, 160.0), (640.0, 140.0), (666.0, 126.0), (692.0, 140.0), (704.0, 160.0), (704.0, 204.0)]), tono(0.12));
    p.rellenar(&rect(654.0, 174.0, 24.0, 30.0), tono(0.5));
    trazo(p, "M654 174 L678 204", tono(0.12), 2.0);
    trazo(p, "M678 174 L654 204", tono(0.12), 2.0);
    p.rellenar(&rect(660.0, 144.0, 12.0, 12.0), alfa(mezcla(t.acento, t.luna, 0.5), 0.95));
    // Árbol con las últimas hojas.
    rama(p, (966.0, 226.0), -0.08, 46.0, 12.0, 23, negro);
    for i in 0..46 {
        let (a, r) = (azar(i + 400) * 6.28, azar(i + 450).sqrt() * 62.0);
        let (x, y) = (962.0 + a.cos() * r * 1.05, 112.0 + a.sin() * r * 0.8);
        p.rellenar(&circulo(x, y, 4.0 + azar(i + 500) * 6.0), alfa(mezcla(t.acento, t.medio, azar(i + 550) * 0.7), 0.85));
    }
    p.rellenar(&trazado("M0 241 L0 230 C200 222 480 234 700 226 C800 222 860 208 1001 212 L1001 241 Z"), negro);
    for i in 0..12 {
        let x = 14.0 + i as f32 * 64.0;
        segmento(p, (x, 240.0), (x + azar(i + 600) * 4.0 - 2.0, 200.0), negro, 6.5);
    }
    segmento(p, (0.0, 209.0), (730.0, 208.0), negro, 4.0);
    segmento(p, (0.0, 223.0), (730.0, 222.0), negro, 4.0);
    for i in 0..13 {
        let (x, y) = (560.0 + azar(i + 640) * 400.0, 40.0 + azar(i + 660) * 160.0);
        p.figura(&["M50 4 C84 30 84 66 50 96 C16 66 16 30 50 4 Z"], &[], (x, y), 13.0, azar(i + 680) * 360.0, alfa(t.acento, 0.9));
    }
    gato(p, 800.0, 106.0, 0.96, negro);
}

/// Tierra quemada: peñascos afilados, árboles muertos, zarzas y brasas bajo una luna de fuego.
fn proscrito(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    firmamento(p, t.oscuro, mezcla(t.medio, t.acento, 0.45));
    estrellas(p, t, 18, 80.0);
    // Resplandor de incendio en el horizonte.
    niebla(p, t.acento, 150.0, 90.0, 0.35);
    luna(p, t, 862.0, 82.0, 48.0);
    // Zarpazos que desgarran la luna, lejos del nombre.
    for x in [838.0, 860.0, 882.0] {
        let d = format!("M{} 26 C{} 50 {} 84 {} 132 C{} 86 {} 52 {} 26 Z", x, x + 9.0, x + 9.0, x - 4.0, x + 17.0, x + 17.0, x + 3.0);
        p.rellenar(&trazado(&d), rgb(mezcla(t.oscuro, t.acento, 0.3)));
    }
    // Peñascos de bordes cortantes: altos a los lados, bajos detrás del nombre.
    let lejos = "M0 241 L0 120 L38 96 L64 132 L96 84 L130 128 L170 150 L240 164 L330 158 L420 170 L520 160 \
                 L600 168 L700 150 L760 128 L800 150 L850 116 L890 140 L930 98 L970 128 L1001 110 L1001 241 Z";
    p.rellenar(&trazado(lejos), tono(0.62));
    let cerca = "M0 241 L0 160 L30 142 L52 172 L84 150 L120 182 L220 190 L340 184 L460 194 L580 186 \
                 L700 192 L760 170 L790 186 L830 160 L880 182 L940 150 L1001 170 L1001 241 Z";
    p.rellenar(&trazado(cerca), tono(0.34));
    // Árboles muertos, torcidos.
    rama(p, (60.0, 200.0), 0.12, 44.0, 9.0, 31, negro);
    rama(p, (962.0, 196.0), -0.18, 52.0, 10.0, 47, negro);
    rama(p, (742.0, 196.0), 0.05, 30.0, 6.0, 13, negro);
    // Zarzas espinosas al frente.
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 241.0);
    for i in 0..=50 {
        let x = i as f32 * 20.0;
        let alto = 22.0 + azar(i + 820) * 30.0;
        pb.line_to(x, 222.0 - azar(i + 800) * 6.0);
        pb.line_to(x + 7.0 + azar(i + 840) * 6.0, 222.0 - alto);
    }
    pb.line_to(1001.0, 241.0);
    pb.close();
    if let Some(d) = pb.finish() {
        p.rellenar(&d, negro);
    }
    // Brasas que suben.
    for i in 0..60 {
        let (x, y) = (azar(i + 860) * ANCHO, 70.0 + azar(i + 900) * 150.0);
        let c = mezcla(t.acento, t.luna, azar(i + 940) * 0.6);
        p.rellenar(&circulo(x, y, 1.0 + azar(i + 980) * 2.2), alfa(c, 0.5 + azar(i + 1020) * 0.5));
    }
    gato(p, 836.0, 98.0, 0.96, negro);
}

/// Jardines de Dos Patas, con ventanas encendidas y cerca blanca.
fn domestico(p: &mut Pincel, t: &Tema, negro: Color, tono: impl Fn(f32) -> Color) {
    noche(p, t);
    estrellas(p, t, 50, 110.0);
    luna(p, t, 866.0, 80.0, 46.0);
    let luz = mezcla(t.acento, t.luna, 0.45);
    for (i, x) in [-30.0, 108.0, 246.0, 384.0, 522.0, 660.0, 940.0].into_iter().enumerate() {
        let h = 44.0 + azar(i as u32 + 700) * 16.0;
        let (c, y) = (tono(if i % 2 == 0 { 0.34 } else { 0.5 }), 222.0 - h);
        p.rellenar(&rect(x + 82.0, y - 40.0, 11.0, 34.0), c);
        p.rellenar(&rect(x, y, 116.0, h + 20.0), c);
        p.rellenar(&poligono(&[(x - 10.0, y + 1.0), (x + 58.0, y - 40.0), (x + 126.0, y + 1.0)]), c);
        for dx in [20.0, 74.0] {
            p.halo(x + dx + 11.0, y + 20.0, 26.0, luz, 0.35);
            p.rellenar(&rect(x + dx, y + 10.0, 22.0, 20.0), rgb(luz));
            segmento(p, (x + dx + 11.0, y + 10.0), (x + dx + 11.0, y + 30.0), c, 2.0);
            segmento(p, (x + dx, y + 20.0), (x + dx + 22.0, y + 20.0), c, 2.0);
        }
    }
    let mut seto = PathBuilder::new();
    for i in 0..44 {
        seto.push_circle(i as f32 * 24.0, 226.0 + azar(i + 740) * 6.0, 15.0 + azar(i + 760) * 5.0);
    }
    p.rellenar(&seto.finish().unwrap(), negro);
    let tabla = rgb(mezcla(t.luna, t.medio, 0.3));
    for y in [212.0, 228.0] {
        p.rellenar(&rect(0.0, y, ANCHO, 5.0), tabla);
    }
    for i in 0..46 {
        let x = i as f32 * 22.0;
        p.rellenar(&poligono(&[(x, 242.0), (x, 206.0), (x + 6.0, 198.0), (x + 12.0, 206.0), (x + 12.0, 242.0)]), tabla);
    }
    gato(p, 816.0, 94.0, 0.96, negro);
}
