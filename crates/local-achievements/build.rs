//! A private build may carry its own files (icons, sounds, names): with
//! `LOCAL_ACHIEVEMENTS_BUNDLE` set to a folder, every file under it is built
//! into the DLL and put into the mod's folder on the first start (where one
//! of the same name is already there, that one is kept). Without it the DLL
//! carries nothing.

use std::path::{Path, PathBuf};

fn files(dir: &Path, all: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, all);
        } else {
            all.push(path);
        }
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=LOCAL_ACHIEVEMENTS_BUNDLE");
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    if let Some(dir) = std::env::var_os("LOCAL_ACHIEVEMENTS_BUNDLE").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut all = Vec::new();
        files(&dir, &mut all);
        for path in all {
            println!("cargo:rerun-if-changed={}", path.display());
            let name = path
                .strip_prefix(&dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            code += &format!(
                "    ({name:?}, include_bytes!({:?})),\n",
                path.display().to_string()
            );
        }
    }
    code += "];\n";
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("bundle.rs");
    std::fs::write(out, code).unwrap();
}
