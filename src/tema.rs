//! Paletas y emblemas de cada afiliación. Los emblemas son diseños propios en una caja de 100×100.

use tiny_skia::{Color, Path, PathBuilder};

#[derive(Clone, Copy)]
pub struct Tema {
    pub id: &'static str,
    pub nombre: &'static str,
    /// Cielo alto, color medio (títulos), acento y luna, en 0xRRGGBB.
    pub oscuro: u32,
    pub medio: u32,
    pub acento: u32,
    pub luna: u32,
    pub rellenos: &'static [&'static str],
    pub lineas: &'static [&'static str],
}

pub const TEMAS: &[Tema] = &[
    Tema {
        id: "trueno",
        nombre: "Clan del Trueno",
        oscuro: 0x16261a,
        medio: 0x3f6230,
        acento: 0xd9992b,
        luna: 0xf7e7b4,
        rellenos: &["M60 4 L22 56 L45 56 L34 96 L80 40 L55 40 L68 4 Z"],
        lineas: &[],
    },
    Tema {
        id: "rio",
        nombre: "Clan del Río",
        oscuro: 0x0d2638,
        medio: 0x25607f,
        acento: 0x3f9fc0,
        luna: 0xe4f3f5,
        rellenos: &["M50 4 C50 4 27 34 27 50 C27 64 37 72 50 72 C63 72 73 64 73 50 C73 34 50 4 50 4 Z"],
        lineas: &["M8 84 C18 74 28 74 38 84 C48 94 58 94 68 84 C78 74 86 74 94 84"],
    },
    Tema {
        id: "viento",
        nombre: "Clan del Viento",
        oscuro: 0x2c2f3f,
        medio: 0x77653a,
        acento: 0xc69a3e,
        luna: 0xfff0cf,
        rellenos: &[],
        lineas: &[
            "M10 40 L60 40 C80 40 80 12 62 12 C50 12 48 26 57 29",
            "M10 56 L76 56 C96 56 94 86 76 84 C65 82 66 70 75 70",
            "M20 72 L46 72 C60 72 58 92 45 90",
        ],
    },
    Tema {
        id: "sombra",
        nombre: "Clan de la Sombra",
        oscuro: 0x12101b,
        medio: 0x40375c,
        acento: 0x9a6bc0,
        luna: 0xe6dcf2,
        rellenos: &["M64 8 C34 8 14 32 18 58 C22 84 52 98 80 82 C56 82 40 66 40 44 C40 28 50 14 64 8 Z"],
        lineas: &[],
    },
    Tema {
        id: "cielo",
        nombre: "Clan del Cielo",
        oscuro: 0x1d3f63,
        medio: 0x3b779f,
        acento: 0xe2a13e,
        luna: 0xfff6d8,
        rellenos: &["M26 78 C6 78 4 52 24 50 C22 28 48 22 56 40 C68 28 88 40 81 56 C98 58 94 78 78 78 Z"],
        lineas: &[],
    },
    Tema {
        id: "estelar",
        nombre: "Clan Estelar",
        oscuro: 0x0b0f2e,
        medio: 0x3b418c,
        acento: 0x7d92ea,
        luna: 0xf4f6ff,
        rellenos: &["M50 2 C54 36 64 46 98 50 C64 54 54 64 50 98 C46 64 36 54 2 50 C36 46 46 36 50 2 Z"],
        lineas: &[],
    },
    Tema {
        id: "oscuro",
        nombre: "Bosque Oscuro",
        oscuro: 0x0c0a0c,
        medio: 0x43202a,
        acento: 0xb03a3a,
        luna: 0xd98f80,
        rellenos: &["M50 4 L70 34 L60 34 L80 62 L57 62 L57 94 L43 94 L43 62 L20 62 L40 34 L30 34 Z"],
        lineas: &[],
    },
    Tema {
        id: "sangre",
        nombre: "Clan de la Sangre",
        oscuro: 0x1a0709,
        medio: 0x6f1a20,
        acento: 0xc93336,
        luna: 0xf3c9b8,
        rellenos: &[
            "M26 8 C38 38 38 64 20 94 C28 62 26 36 26 8 Z",
            "M50 4 C64 38 64 66 46 98 C53 64 51 36 50 4 Z",
            "M75 8 C89 38 88 64 72 94 C78 62 76 36 75 8 Z",
        ],
        lineas: &[],
    },
    Tema {
        id: "tribu",
        nombre: "Tribu de las Aguas Rápidas",
        oscuro: 0x1d2c35,
        medio: 0x4b6873,
        acento: 0x5fa9b5,
        luna: 0xeaf4f4,
        rellenos: &["M4 86 L34 20 L46 46 L44 86 Z", "M56 86 L54 42 L64 28 L96 86 Z"],
        lineas: &["M50 50 L50 86"],
    },
    Tema {
        id: "solitario",
        nombre: "Solitario",
        oscuro: 0x2a211b,
        medio: 0x6d513c,
        acento: 0xc07d42,
        luna: 0xfbe6c4,
        rellenos: HUELLA,
        lineas: &[],
    },
    Tema {
        id: "proscrito",
        nombre: "Proscrito",
        oscuro: 0x150d0b,
        medio: 0x5b2a17,
        acento: 0xe2672a,
        luna: 0xf4c592,
        // Dos colmillos.
        rellenos: &[
            "M20 8 C30 6 44 10 45 22 C46 46 40 70 31 94 C25 70 18 46 16 22 C15 14 15 9 20 8 Z",
            "M80 8 C70 6 56 10 55 22 C54 46 60 70 69 94 C75 70 82 46 84 22 C85 14 85 9 80 8 Z",
        ],
        lineas: &[],
    },
    Tema {
        id: "domestico",
        nombre: "Minino doméstico",
        oscuro: 0x2e2024,
        medio: 0x7d5150,
        acento: 0xc49a5e,
        luna: 0xf3e6d6,
        rellenos: &[
            "M50 10 C26 10 25 38 24 58 L14 76 L86 76 L76 58 C75 38 74 10 50 10 Z",
            "M40 81 C40 96 60 96 60 81 Z",
        ],
        lineas: &[],
    },
];

pub const HUELLA: &[&str] = &[
    "M50 48 C34 48 22 66 24 78 C27 92 41 85 50 85 C59 85 73 92 76 78 C78 66 66 48 50 48 Z",
    "M17 37 C8 39 8 56 18 59 C28 60 29 37 17 37 Z",
    "M37 14 C26 15 27 40 38 41 C49 40 48 14 37 14 Z",
    "M63 14 C52 14 51 40 62 41 C73 40 74 15 63 14 Z",
    "M83 37 C71 37 72 60 82 59 C92 56 92 39 83 37 Z",
];

/// Sugerencias para los desplegables; el usuario puede escribir cualquier otra cosa.
pub const RANGOS: &[&str] = &[
    "Líder",
    "Lugarteniente",
    "Curandero",
    "Curandera",
    "Guerrero",
    "Guerrera",
    "Aprendiz de guerrero",
    "Aprendiz de curandero",
    "Reina",
    "Cachorro",
    "Cachorra",
    "Veterano",
    "Veterana",
    "Proscrito",
    "Solitario",
    "Minino doméstico",
    "Espíritu estelar",
];
pub const RAZAS: &[&str] = &[
    "Mestizo / Común europeo",
    "Abisinio",
    "American Curl",
    "Americano de pelo corto",
    "Angora turco",
    "Azul ruso",
    "Balinés",
    "Bengalí",
    "Bobtail japonés",
    "Bombay",
    "Burmés",
    "Burmilla",
    "Cornish Rex",
    "Devon Rex",
    "Esfinge (Sphynx)",
    "Exótico de pelo corto",
    "Fold escocés",
    "Habana marrón",
    "Himalayo",
    "Korat",
    "LaPerm",
    "Manx",
    "Mau egipcio",
    "Munchkin",
    "Nebelung",
    "Ocicat",
    "Oriental de pelo corto",
    "Persa",
    "Sagrado de Birmania",
    "Selkirk Rex",
    "Siamés",
    "Singapura",
    "Snowshoe",
    "Somalí",
    "Tonkinés",
    "Toyger",
];
/// Se muestran al final de la lista, bajo su propio título.
pub const RAZAS_GRANDES: &[&str] = &[
    "Maine Coon",
    "Bosque de Noruega",
    "Siberiano",
    "Ragdoll",
    "Ragamuffin",
    "Savannah",
    "Chausie",
    "Bobtail americano",
    "Pixie-bob",
    "Highlander",
    "Van turco",
    "Británico de pelo corto",
    "Chartreux",
];
pub const TITULO_GRANDES: &str = "-- Razas grandes --";

pub fn buscar(id: &str) -> &'static Tema {
    TEMAS.iter().find(|t| t.id == id).unwrap_or(&TEMAS[0])
}

pub fn rgb(c: u32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

pub fn mezcla(a: u32, b: u32, t: f32) -> u32 {
    let m = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((x + (y - x) * t).round() as u32) << s
    };
    m(16) | m(8) | m(0)
}

/// Luminancia relativa (WCAG), 0 a 1.
pub fn luz(rgb: u32) -> f32 {
    let l = |s: u32| {
        let v = (rgb >> s & 255) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * l(16) + 0.7152 * l(8) + 0.0722 * l(0)
}

pub fn contraste(a: u32, b: u32) -> f32 {
    let (a, b) = (luz(a), luz(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Acerca `color` a blanco o negro hasta que se lea sobre `fondo`.
pub fn legible(color: u32, fondo: u32, minimo: f32) -> u32 {
    let destino = if contraste(0, fondo) > contraste(0xffffff, fondo) { 0x000000 } else { 0xffffff };
    (0..=10).map(|i| mezcla(color, destino, i as f32 / 10.0)).find(|&x| contraste(x, fondo) >= minimo).unwrap_or(destino)
}

/// Tono (0 a 1), saturación y brillo.
pub fn a_hsv(c: u32) -> [f32; 3] {
    let [r, g, b] = [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0);
    let (v, m) = (r.max(g).max(b), r.min(g).min(b));
    let d = v - m;
    let h = if d == 0.0 {
        0.0
    } else if v == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if v == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if v == 0.0 { 0.0 } else { d / v }, v]
}

pub fn de_hsv([h, s, v]: [f32; 3]) -> u32 {
    let canal = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    canal(5.0) << 16 | canal(3.0) << 8 | canal(1.0)
}

/// Lee «#RRGGBB», «RRGGBB» o «RGB».
pub fn de_hex(t: &str) -> Option<u32> {
    let t = t.trim().trim_start_matches('#');
    if !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match t.len() {
        6 => u32::from_str_radix(t, 16).ok(),
        3 => u32::from_str_radix(&t.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}

/// Lector de trazados tipo SVG reducido a M, L, C y Z absolutos.
pub fn trazado(d: &str) -> Path {
    let mut pb = PathBuilder::new();
    let mut n: Vec<f32> = Vec::new();
    let mut orden = ' ';
    for t in d.split_whitespace() {
        let (letra, num) = match t.chars().next() {
            Some(c) if c.is_ascii_alphabetic() => (Some(c), &t[1..]),
            _ => (None, t),
        };
        if let Some(c) = letra {
            orden = c;
            n.clear();
            if c == 'Z' {
                pb.close();
            }
        }
        n.extend(num.parse::<f32>());
        match (orden, n.len()) {
            ('M', 2) => pb.move_to(n[0], n[1]),
            ('L', 2) => pb.line_to(n[0], n[1]),
            ('C', 6) => pb.cubic_to(n[0], n[1], n[2], n[3], n[4], n[5]),
            _ => continue,
        }
        n.clear();
    }
    pb.finish().expect("trazado constante válido")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn colores_ida_y_vuelta() {
        for c in [0, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xd9992b, 0x16261a, 0x808080, 0x9a6bc0, 0x010203] {
            assert_eq!(de_hsv(a_hsv(c)), c, "{c:06x}");
            assert_eq!(de_hex(&format!("#{c:06X}")), Some(c));
        }
        assert_eq!(de_hex("f80"), Some(0xff8800));
        assert!(de_hex("").is_none() && de_hex("ñandú").is_none() && de_hex("+12345").is_none());
    }
}
