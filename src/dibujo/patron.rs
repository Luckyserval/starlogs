//! Fondo del árbol genealógico: el papel y el patrón que lo decora. Cada celda del lienzo lleva
//! sus figuras en un lugar fijo, así un trozo dibujado aparte calza con el resto.

use super::*;

/// (id, nombre) de cada patrón. El primero, sin id, es el de siempre.
pub const TODOS: [(&str, &str); 9] = [
    ("", "Huellas"),
    ("estrellas", "Estrellas"),
    ("hojas", "Hojas"),
    ("ramas", "Ramas"),
    ("flores", "Flores"),
    ("lunas", "Lunas"),
    ("plumas", "Plumas"),
    ("copos", "Copos de nieve"),
    ("liso", "Liso"),
];

/// Una figura en una caja de 100×100: lo que se rellena, las líneas y lo que se recorta
/// (se pinta del color del papel). Los números son grosores.
#[derive(Default)]
struct Motivo {
    rellenos: Vec<Path>,
    lineas: Vec<(Path, f32)>,
    cortes: Vec<(Path, f32)>,
    huecos: Vec<Path>,
    lado: f32,
}

fn trazos(d: &[&str], grosor: f32) -> Vec<(Path, f32)> {
    d.iter().map(|d| (trazado(d), grosor)).collect()
}

fn motivos(id: &str) -> Vec<Motivo> {
    let rellenos = |d: &[&str]| d.iter().map(|d| trazado(d)).collect::<Vec<_>>();
    // Puntos a distancia `r` del centro, `n` por vuelta.
    let vuelta = |n: usize, r: f32| (0..n).map(move |i| {
        let a = (i as f32 / n as f32 - 0.25) * std::f32::consts::TAU;
        (50.0 + r * a.cos(), 50.0 + r * a.sin())
    });
    let flor = |n: usize, r: f32, petalo: f32, centro: f32, lado: f32| Motivo {
        rellenos: vuelta(n, r).map(|(x, y)| circulo(x, y, petalo)).collect(),
        huecos: vec![circulo(50.0, 50.0, centro)],
        lado,
        ..Default::default()
    };
    match id {
        "estrellas" => vec![
            Motivo { rellenos: rellenos(&["M50 6 L61 38 L95 38 L68 58 L78 91 L50 71 L22 91 L32 58 L5 38 L39 38 Z"]), lado: 62.0, ..Default::default() },
            Motivo { rellenos: rellenos(&["M50 2 C53 38 62 47 98 50 C62 53 53 62 50 98 C47 62 38 53 2 50 C38 47 47 38 50 2 Z"]), lado: 84.0, ..Default::default() },
            Motivo { rellenos: vec![circulo(26.0, 34.0, 11.0), circulo(70.0, 22.0, 7.0), circulo(62.0, 74.0, 9.0)], lado: 58.0, ..Default::default() },
        ],
        "hojas" => vec![
            Motivo {
                rellenos: rellenos(&["M50 92 C16 72 14 34 50 4 C86 34 84 72 50 92 Z"]),
                lineas: trazos(&["M50 90 L50 100"], 5.0),
                cortes: trazos(&["M50 92 L50 24", "M50 74 L32 58", "M50 74 L68 58", "M50 54 L35 40", "M50 54 L65 40"], 3.5),
                lado: 82.0,
                ..Default::default()
            },
            Motivo {
                rellenos: rellenos(&["M50 90 C38 92 30 84 34 74 C20 76 14 62 24 54 C12 48 16 34 28 36 C26 22 40 16 44 22 C46 10 54 10 56 22 C60 16 74 22 72 36 C84 34 88 48 76 54 C86 62 80 76 66 74 C70 84 62 92 50 90 Z"]),
                lineas: trazos(&["M50 88 L52 100"], 5.0),
                cortes: trazos(&["M50 90 L50 30", "M50 72 L38 62", "M50 72 L62 62", "M50 52 L36 44", "M50 52 L64 44"], 3.5),
                lado: 92.0,
                ..Default::default()
            },
        ],
        "ramas" => vec![
            Motivo {
                rellenos: rellenos(&[
                    "M36 70 C26 60 26 48 34 40 C42 48 44 60 36 70 Z",
                    "M46 64 C58 74 70 74 78 66 C70 56 58 54 46 64 Z",
                    "M58 50 C48 42 46 30 52 20 C62 28 66 40 58 50 Z",
                    "M70 38 C80 46 90 44 96 36 C88 28 78 28 70 38 Z",
                    "M20 80 C28 90 40 92 50 86 C44 78 32 74 20 80 Z",
                ]),
                lineas: trazos(&["M4 86 C34 74 60 52 90 10"], 4.5),
                lado: 118.0,
                ..Default::default()
            },
            Motivo {
                lineas: trazos(
                    &[
                        "M50 98 L50 6", "M50 88 L26 72", "M50 88 L74 72", "M50 72 L24 54", "M50 72 L76 54", "M50 56 L28 38",
                        "M50 56 L72 38", "M50 40 L32 24", "M50 40 L68 24", "M50 24 L39 12", "M50 24 L61 12",
                    ],
                    5.0,
                ),
                lado: 104.0,
                ..Default::default()
            },
        ],
        "flores" => vec![flor(5, 25.0, 18.0, 10.0, 78.0), flor(8, 32.0, 11.0, 15.0, 72.0), flor(4, 19.0, 18.0, 8.0, 48.0)],
        "lunas" => vec![
            Motivo { rellenos: rellenos(&["M62 6 C30 8 10 40 20 66 C30 92 62 100 84 80 C58 84 38 64 40 40 C41 26 50 13 62 6 Z"]), lado: 84.0, ..Default::default() },
            Motivo { rellenos: rellenos(&["M50 14 C52 40 60 48 86 50 C60 52 52 60 50 86 C48 60 40 52 14 50 C40 48 48 40 50 14 Z"]), lado: 58.0, ..Default::default() },
        ],
        "plumas" => vec![Motivo {
            rellenos: rellenos(&["M90 6 C54 10 24 34 24 76 C60 76 86 48 90 6 Z"]),
            lineas: trazos(&["M8 94 L28 72"], 4.5),
            cortes: trazos(&["M24 76 L74 24", "M40 60 L36 40", "M40 60 L62 62", "M56 43 L54 26", "M56 43 L74 44"], 3.0),
            lado: 100.0,
            ..Default::default()
        }],
        "copos" => {
            let copo = |rama: f32, lado: f32| {
                let mut lineas = vec![];
                for (i, (x, y)) in vuelta(6, 46.0).enumerate() {
                    lineas.push((segmentos(&[(50.0, 50.0), (x, y)]), 5.0));
                    // Las dos puntas de cada brazo, a 60 grados.
                    let a = (i as f32 / 6.0 - 0.25) * std::f32::consts::TAU;
                    let (bx, by) = (50.0 + 26.0 * a.cos(), 50.0 + 26.0 * a.sin());
                    for g in [a - 1.0, a + 1.0] {
                        lineas.push((segmentos(&[(bx, by), (bx + rama * g.cos(), by + rama * g.sin())]), 5.0));
                    }
                }
                Motivo { lineas, lado, ..Default::default() }
            };
            vec![copo(17.0, 82.0), copo(10.0, 52.0)]
        }
        _ => vec![],
    }
}

fn segmentos(puntos: &[(f32, f32); 2]) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(puntos[0].0, puntos[0].1);
    pb.line_to(puntos[1].0, puntos[1].1);
    pb.finish().unwrap()
}

/// Pinta el papel de la región `[x, y, ancho, alto]` del lienzo y su patrón; (vx, vy) es la
/// esquina de la imagen. Con `borde`, las figuras no pisan la orilla (la imagen descargada).
pub(super) fn fondo(p: &mut Pincel, c: &Colores, id: &str, [x, y, w, h]: [f32; 4], (vx, vy): (f32, f32), borde: bool) {
    p.rellenar(&rect(x - vx, y - vy, w, h), rgb(c.papel));
    if id == "liso" {
        return;
    }
    let motivos = motivos(id);
    let huellas = motivos.is_empty();
    let celda = if huellas { 300.0 } else { 215.0 };
    let orilla = if huellas { 40.0 } else { 75.0 };
    let (c0, c1) = ((x / celda).floor() as i64, ((x + w) / celda).floor() as i64);
    let (f0, f1) = ((y / celda).floor() as i64, ((y + h) / celda).floor() as i64);
    // Las figuras de las celdas de al lado pueden asomar.
    let (c0, c1, f0, f1) = if huellas { (c0, c1, f0, f1) } else { (c0 - 1, c1 + 1, f0 - 1, f1 + 1) };
    // Muy de lejos no se distinguen: no vale la pena dibujarlas.
    if (c1 - c0 + 1) * (f1 - f0 + 1) > 2500 || 60.0 * p.esc < 4.0 {
        return;
    }
    let base = match id {
        "hojas" | "ramas" | "plumas" => c.t.medio,
        _ => c.t.acento,
    };
    let tinta = alfa(tema::legible(base, c.papel, 2.2), if c.noche { 0.5 } else { 0.34 });
    for cx in c0..=c1 {
        for cy in f0..=f1 {
            let n = (cx as u32).wrapping_mul(73_856_093) ^ (cy as u32).wrapping_mul(19_349_663);
            // Las figuras son más grandes que las huellas: se mueven menos para no encimarse.
            let (m, k) = if huellas { (0.15, 0.7) } else { (0.28, 0.44) };
            let (fx, fy) = ((cx as f32 + m + azar(n) * k) * celda, (cy as f32 + m + azar(n ^ 0x55) * k) * celda);
            if borde && !(fx > x + orilla && fx < x + w - orilla && fy > y + orilla && fy < y + h - orilla) {
                continue;
            }
            let (en, giro) = ((fx - vx, fy - vy), azar(n ^ 0xaa));
            if huellas {
                p.figura(HUELLA, &[], en, 60.0, giro * 80.0 - 40.0, alfa(c.suave, 0.07));
                continue;
            }
            let i = (cx + cy).rem_euclid(motivos.len() as i64) as usize;
            let giro = match id {
                "estrellas" | "lunas" => giro * 50.0 - 25.0,
                _ => giro * 360.0,
            };
            motivo(p, &motivos[i], en, 0.85 + azar(n ^ 0x3c) * 0.3, giro, tinta, alfa(c.papel, 0.85));
        }
    }
}

fn motivo(p: &mut Pincel, m: &Motivo, (x, y): (f32, f32), tam: f32, giro: f32, tinta: Color, papel: Color) {
    let k = m.lado * tam / 100.0;
    let t = p.t().pre_translate(x, y).pre_concat(Transform::from_rotate(giro)).pre_scale(k, k).pre_translate(-50.0, -50.0);
    // Todo en un solo trazado: donde dos partes se pisan, el color no se carga.
    let mut pb = PathBuilder::new();
    m.rellenos.iter().for_each(|r| pb.push_path(r));
    if let Some(r) = pb.finish() {
        p.pm.fill_path(&r, &liso(tinta), FillRule::Winding, t, None);
    }
    let mut trazar = |lineas: &[(Path, f32)], c: Color| {
        let Some(&(_, width)) = lineas.first() else { return };
        let mut pb = PathBuilder::new();
        lineas.iter().for_each(|(l, _)| pb.push_path(l));
        if let Some(l) = pb.finish() {
            let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            p.pm.stroke_path(&l, &liso(c), &s, t, None);
        }
    };
    trazar(&m.lineas, tinta);
    trazar(&m.cortes, papel);
    for h in &m.huecos {
        p.pm.fill_path(h, &liso(papel), FillRule::Winding, t, None);
    }
}
