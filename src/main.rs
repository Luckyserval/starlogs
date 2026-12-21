#![windows_subsystem = "windows"]
//! Versión de escritorio; la de Android arranca en `plataforma::android_main`.

fn main() -> Result<(), slint::PlatformError> {
    wcsm::ejecutar()
}
