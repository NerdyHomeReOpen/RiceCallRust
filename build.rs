//! Embeds every file of `assets/`: the pictures with the lookup table that `src/assets.rs` includes,
//! and the texts of each language as one compressed file.

use std::{env, fs, path::Path};

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, root, out);
        } else if path.extension().is_some_and(|e| ["png", "PNG", "gif", "jpg", "webp"].iter().any(|kind| e == *kind)) {
            let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            out.push((name, path.to_string_lossy().into_owned()));
        }
    }
}

/// `{"app": {…}, "message": {…}, …}` of one language.
fn merge(folder: &Path) -> String {
    let mut files: Vec<_> = fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()).collect();
    files.sort();
    let parts: Vec<String> = files
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| format!("{:?}:{}", path.file_stem().unwrap().to_string_lossy(), fs::read_to_string(path).unwrap()))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn main() {
    let assets = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let out = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);

    let root = assets.join("img");
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    let rows: String = files.iter().map(|(name, path)| format!("    ({name:?}, include_bytes!({path:?})),\n")).collect();
    fs::write(out.join("files.rs"), format!("pub static FILES: &[(&str, &[u8])] = &[\n{rows}];\n")).unwrap();
    println!("cargo:rerun-if-changed=assets/img");

    let mut folders: Vec<_> = fs::read_dir(assets.join("locales")).unwrap().flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    folders.sort();
    let mut rows = String::new();
    for folder in folders {
        let code = folder.file_name().unwrap().to_string_lossy().into_owned();
        let packed = out.join(format!("{code}.bin"));
        fs::write(&packed, miniz_oxide::deflate::compress_to_vec(merge(&folder).as_bytes(), 9)).unwrap();
        rows += &format!("    ({code:?}, include_bytes!({:?})),\n", packed.to_string_lossy());
    }
    fs::write(out.join("locales.rs"), format!("static PACKED: &[(&str, &[u8])] = &[\n{rows}];\n")).unwrap();
    println!("cargo:rerun-if-changed=assets/locales");
}
