//! Lo que trajo cada versión. Se muestra una vez al actualizar y siempre en
//! Configuración → Notas de parche. Al publicar una versión se agrega arriba.

use crate::actualizar::es_mas_nueva;

/// De la más nueva a la más vieja. Los textos van en castellano; el inglés está en el .po.
pub const VERSIONES: &[(&str, &[&str])] = &[
    (
        "0.9.8",
        &[
            "Tema Año nuevo 2027: una ciudad de noche bajo los fuegos artificiales y una guirnalda de luces. Puedes ponerlo aquí mismo o en Configuración.",
            "Animación de Año nuevo al abrir la app: los fuegos artificiales dibujan el logo y el 2027 en el cielo.",
        ],
    ),
    (
        "0.9.7",
        &["Compartir un personaje con un enlace vuelve a funcionar, y los enlaces son más cortos. Para abrirlos hace falta esta versión."],
    ),
    (
        "0.9.6",
        &[
            "Reglas de servidor con un enlace: «Exportar reglas del servidor» te da un enlace para pasárselo a tu grupo, y con «Importar reglas de servidor» cada uno lo pega y le aparece el servidor. No vence y sirve sin internet.",
            "Gráfico con notas hasta la S: una estadística al máximo saca S, y baja una letra por estrella: A, B, C… hasta I con 10 estrellas.",
        ],
    ),
    (
        "0.9.5",
        &[
            "Exportar reglas del servidor: guarda las reglas en un archivo y pásaselo a tu grupo; cada uno lo abre con «Importar» y le aparece el servidor. Está en Personajes, en «Añadir servidor».",
            "Enfermedades: en Apariencia puedes agregar las de tu gato, con su nombre y la explicación de sus síntomas. Salen en la ficha y en el texto para Discord.",
            "Habilidad de cada clan: en la base de un servidor puedes escribir una habilidad para cada clan, y los gatos de ese clan la reciben ya puesta.",
            "Los personajes nuevos empiezan con 6 estrellas por estadística y con dos estadísticas más: Escalada y Nado. Los que ya tenías no cambian.",
        ],
    ),
    (
        "0.9.4",
        &[
            "Servidores: crea una base con sus reglas (estrellas, puntos, habilidades, y mínimos y máximos según el clan) y haz personajes con ella. Está en Personajes, en «Añadir servidor».",
            "Un candado en la ficha bloquea o desbloquea las reglas del servidor cuando quieras.",
            "Las estadísticas pueden tener hasta 10 estrellas, y también ninguna.",
            "Exporta sólo las estadísticas en una imagen, con sus estrellas y su gráfico.",
            "«Mis personajes» está más ordenado: compartir y respaldar quedan juntos en un desplegable.",
        ],
    ),
    (
        "0.9.3",
        &["Sexo: elige si tu gato es macho o hembra (o Tom y She-cat, en inglés) y sale en la ficha, al lado de las lunas. Está en Identidad."],
    ),
    (
        "0.9.2",
        &["Lunas: anota la edad de tu gato en Identidad y elige si se ve en la ficha, al lado de su clan."],
    ),
    (
        "0.9.1",
        &[
            "Frase icónica: escribe la frase que define a tu gato y aparece en la ficha, debajo del rango y el clan. Está en Identidad.",
            "En el celular, los textos largos se deslizan bien también después de pegarlos.",
        ],
    ),
    (
        "0.9.0",
        &[
            "Tema Navidad: un bosque nevado bajo las estrellas y una guirnalda de luces de colores. Puedes ponerlo aquí mismo o en Configuración.",
            "Animación navideña al abrir la app: un cometa enciende un árbol de estrellas bajo la nieve.",
            "Cada tema de la ventana tiene su dibujo de fondo: constelaciones, ramas y hojas, un arrecife de coral, dunas y cactus, ciruelas, una noche de luna llena o montañas de tiza.",
            "El acabado Cristal es más sobrio: esquinas rectas como las de Mate y vidrio teñido con el color del tema.",
        ],
    ),
    (
        "0.8.5",
        &[
            "Al abrir la app por primera vez, una bienvenida en español e inglés te deja elegir el idioma. Después se cambia en Configuración.",
            "La búsqueda automática de versiones nuevas es más confiable: si no hay señal vuelve a intentarlo, y busca más seguido mientras usas la app o al volver a ella.",
        ],
    ),
    (
        "0.8.4",
        &[
            "Exportar todos: guarda todos tus personajes y stickers en un solo archivo, para recuperarlos si reinstalas la app o cambias de dispositivo.",
        ],
    ),
    (
        "0.8.3",
        &[
            "El fondo del árbol genealógico se decora: elige su color y un patrón de estrellas, hojas, ramas, flores, lunas, plumas o copos de nieve.",
            "En el celular, agrega gatos al árbol y ponles nombre desde la misma pantalla donde los mueves.",
            "Los padres de un gato del árbol pueden ser dos machos, dos hembras o uno de cada uno, y se puede marcar cuál es adoptivo.",
            "Marca de agua opcional: pon el nombre del dueño del gato en una esquina de las imágenes. Se activa en Estilo.",
        ],
    ),
    (
        "0.8.2",
        &[
            "El acabado Cristal es nuevo: paneles y botones de vidrio sobre un fondo de colores, en claro y en oscuro.",
            "El acabado Mate tiene colores más sobrios y agradables a la vista.",
            "En el árbol vacío, el texto de ayuda se lee bien.",
            "En Windows ya no aparece a veces una línea blanca al pie de la ventana.",
        ],
    ),
    (
        "0.8.1",
        &["La app también avisa de las versiones nuevas al volver a ella, sin tener que cerrarla."],
    ),
    (
        "0.8.0",
        &[
            "Inicio: una pestaña nueva con tu último gato, dónde lo dejaste y tus personajes recientes.",
            "Charactermancer: crea un personaje paso a paso, con una guía de principio a fin.",
            "En Configuración puedes dejar Inicio como un menú simple, sin lo último que hiciste.",
            "En la computadora, quita gatos del árbol con Suprimir y devuélvelos con Ctrl+Z.",
            "Una animación corta al abrir la app.",
            "Letra nueva en los títulos, más fácil de leer.",
        ],
    ),
    (
        "0.7.5",
        &[
            "Al actualizar, una ventana te cuenta las novedades.",
            "Notas de parche en Configuración, para ver los cambios de cada versión cuando quieras.",
        ],
    ),
    (
        "0.7.4",
        &[
            "Reporta errores o manda sugerencias desde Configuración, con hasta 3 capturas y sin crear cuentas.",
        ],
    ),
    (
        "0.7.3",
        &[
            "Personalidad: un recuadro opcional en la pestaña «Gustos y personalidad».",
            "Los recuadros de texto se deslizan cuando escribes más de lo que cabe.",
            "Los proscritos tienen su propio banner, distinto al de los solitarios.",
            "Colores más serios para los mininos domésticos.",
            "En Android, una barra al costado para moverte más rápido por la página.",
        ],
    ),
    ("0.7.2", &["Los solitarios estrenan banner, con su granero en el campo."]),
    (
        "0.7.1",
        &[
            "La app pasa a llamarse Starlogs, con logo y tema nuevos.",
            "Árbol genealógico: une a tu gato con su familia y descárgalo como imagen.",
            "Línea temporal para contar los sucesos de tu gato en orden.",
        ],
    ),
    (
        "0.7.0",
        &[
            "Comparte personajes con un enlace que dura 3 días.",
            "Ordena las estadísticas y míralas en un gráfico.",
        ],
    ),
];

/// Las versiones que trajeron algo desde `vista`, la última cuyas novedades se mostraron.
pub fn desde(vista: &str) -> &'static [(&'static str, &'static [&'static str])] {
    // Antes de la 0.7.5 no se anotaba cuál era: se muestran las dos últimas.
    let vista = if vista.is_empty() { "0.7.3" } else { vista };
    &VERSIONES[..VERSIONES.iter().take_while(|v| es_mas_nueva(v.0, vista)).count()]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_version_actual_tiene_notas_y_van_en_orden() {
        assert_eq!(VERSIONES[0].0, crate::actualizar::ACTUAL);
        assert!(VERSIONES.windows(2).all(|p| es_mas_nueva(p[0].0, p[1].0)));
    }

    #[test]
    fn todas_estan_en_ingles() {
        for t in VERSIONES.iter().flat_map(|v| v.1) {
            assert!(crate::idioma::tiene_ingles(t), "sin traducir: {t}");
        }
    }

    #[test]
    fn muestra_solo_lo_que_falta() {
        assert_eq!(desde("").last().map(|v| v.0), Some("0.7.4"));
        assert_eq!(desde("0.7.5").last().map(|v| v.0), Some("0.8.0"));
        assert!(desde(crate::actualizar::ACTUAL).is_empty());
        assert!(desde("9.0.0").is_empty());
        assert_eq!(desde("0.6.0").len(), VERSIONES.len());
    }
}
