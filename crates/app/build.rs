//! Puts every picture in `pictures/` into the app, by the id of its scene.

use std::fmt::Write;
use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=pictures");
    let folder = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("pictures");
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "png"));
    files.sort();
    let mut list = String::from("&[\n");
    for f in files {
        writeln!(list, "({:?}, include_bytes!({f:?})),", f.file_stem().unwrap()).unwrap();
    }
    list += "]";
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("pictures.rs"), list).unwrap();
}
