//! **Ajustes de quien desarrolla la app**: qué fiesta se celebra. No aparecen en Configuración; se
//! cambian acá y se publica una versión.
//!
//! La versión de prueba (`-Prueba`) muestra todos los temas y abre con la animación del elegido,
//! para poder verlas antes de activarlas.

/// La animación al abrir la app, con cualquier tema: `Normal`, `Navidad` o `AnioNuevo`.
pub const ANIMACION: Animacion = Animacion::AnioNuevo;

/// Temas de fiesta que se pueden elegir en Configuración: "navidad", "anionuevo". Si se quita uno,
/// quien lo tenía puesto vuelve al de Starlogs.
pub const TEMAS: &[&str] = &["navidad", "anionuevo"];

/// El tema que se puede poner con un botón desde las novedades de una versión, debajo de la primera.
/// Sólo aparece si está entre los de arriba.
pub const EN_NOVEDADES: &[(&str, &str)] = &[("0.9.8", "anionuevo"), ("0.9.0", "navidad")];

/// El año que forman los fuegos artificiales y que lleva el nombre del tema.
pub const ANIO: &str = "2027";

/// Todos los temas de fiesta que existen.
const TODOS: &[&str] = &["navidad", "anionuevo"];

#[allow(dead_code)] // Sólo se usa la elegida arriba.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Animacion {
    Normal,
    Navidad,
    AnioNuevo,
}

/// Si un tema de la ventana se puede elegir.
pub fn disponible(tema: &str) -> bool {
    crate::PRUEBA || !TODOS.contains(&tema) || TEMAS.contains(&tema)
}

/// El tema que ofrecen las novedades de esa versión.
pub fn de_novedades(version: &str) -> Option<&'static str> {
    EN_NOVEDADES.iter().find(|(v, _)| *v == version).map(|(_, t)| *t).filter(|t| disponible(t))
}

/// La animación que toca al abrir con ese tema.
pub fn animacion(tema: &str) -> Animacion {
    match tema {
        _ if !crate::PRUEBA => ANIMACION,
        "navidad" => Animacion::Navidad,
        "anionuevo" => Animacion::AnioNuevo,
        _ => Animacion::Normal,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_temas_de_fiesta_existen() {
        let existe = |id: &&str| crate::ventana::TEMAS.iter().any(|(t, _)| t == id);
        assert!(TODOS.iter().all(existe) && TEMAS.iter().all(|t| TODOS.contains(t)));
        assert!(disponible("starlogs"));
        // Cada tema ofrecido es de una versión con notas.
        assert!(EN_NOVEDADES.iter().all(|(v, t)| TODOS.contains(t) && crate::novedades::VERSIONES.iter().any(|n| n.0 == *v)));
        assert_eq!(de_novedades("0.8.5"), None);
        assert!(!ANIO.is_empty() && ANIO.chars().all(|c| c.is_ascii_digit()));
    }
}
