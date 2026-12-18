//! Osadza ikonę i metadane w plikach `.exe` (tylko przy budowaniu pod Windows).

fn main() {
    println!("cargo:rerun-if-changed=assets/notatnik.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // Sprawdzamy system *docelowy* (a nie ten, na którym działa kompilator),
    // dzięki czemu działa też kompilacja skrośna z Linuksa na Windows.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/notatnik.ico");
        res.set("ProductName", "Notatnik");
        res.set("FileDescription", "Notatnik");
        if let Err(e) = res.compile() {
            // Brak ikony nie powinien blokować budowania.
            println!("cargo:warning=Nie udało się osadzić zasobów Windows: {e}");
        }
    }
}
