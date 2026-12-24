//! Встраивает assets/art (готовит tools/art.cjs) в бинарник. В WASM — только список файлов:
//! браузер качает их отдельно (Trunk.toml кладёт их в корень сайта) и сам распаковывает. Рядом с именем —
//! сумма содержимого для `?v=`: картинка не изменилась — после выкладки она берётся из кэша.
use std::{env, fs, path::Path};

fn main() {
    // путь берём при запуске, а не через `env!`: кэш сборки общий на все копии репозитория, и `env!` вшил бы картинки чужой
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/art");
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
    let mut out = format!("pub static FILES: &[(&str, {})] = &[\n", if web { "&str" } else { "&[u8]" });
    for p in files {
        let key = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let bytes = if web { format!("\"{}\"", cksum(&fs::read(&p).unwrap())) } else { format!("include_bytes!({:?})", p.display().to_string()) };
        out += &format!("    ({key:?}, {bytes}),\n");
    }
    out += "];\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("art_files.rs"), out).unwrap();
}

/// Как команда `cksum` (POSIX): ею же хук в Trunk.toml подписывает картинки в index.html.
fn cksum(data: &[u8]) -> u32 {
    let len = data.len().to_le_bytes();
    let used = len.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    !data.iter().chain(&len[..used]).fold(0u32, |crc, &b| {
        (0..8).fold(crc ^ (b as u32) << 24, |c, _| if c >> 31 == 1 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 })
    })
}
