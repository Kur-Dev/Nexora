// Aplicación gráfica: en Windows nunca debe abrir una ventana de consola
// (ni en debug ni en release).
#![windows_subsystem = "windows"]

fn main() {
    nexora_desktop_lib::run();
}
