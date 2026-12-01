fn main() {
    if let Err(error) = chxstudio::interfaces::installer::run() {
        eprintln!("No se pudo abrir el instalador de ChxStudio: {error}");
        std::process::exit(1);
    }
}
