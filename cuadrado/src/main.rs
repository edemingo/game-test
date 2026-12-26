fn main() {
    if let Err(error) = cuadrado::jugar() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
