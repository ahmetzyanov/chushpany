//! Встраивает assets/art (готовит tools/art.cjs) в бинарник. В WASM — только список файлов:
//! браузер качает их отдельно (Trunk.toml кладёт их в корень сайта) и сам распаковывает.
use std::{env, fs, path::Path};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/art");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = vec![];
    let mut dirs = vec![root.clone()];
    while let Some(d) = dirs.pop() {
        println!("cargo:rerun-if-changed={}", d.display());
        for e in fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if matches!(p.extension().and_then(|x| x.to_str()), Some("webp" | "png")) {
                files.push(p);
            }
        }
    }
    files.sort();
    let web = env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32");
    let mut out = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for p in files {
        let key = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let bytes = if web { "&[]".to_string() } else { format!("include_bytes!({:?})", p.display().to_string()) };
        out += &format!("    ({key:?}, {bytes}),\n");
    }
    out += "];\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("art_files.rs"), out).unwrap();
}
