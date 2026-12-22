use std::{env, fmt::Write, fs, path::Path, process::Command};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    let here = env::var("CARGO_MANIFEST_DIR").unwrap();
    let dirs = [Path::new(&here).join("shaders")];
    let mut table = String::new();
    let mut names = String::from("pub fn by_name(name: &str) -> Option<&'static [u8]> {\n    Some(match name {\n");
    // Effects that are drawn over a plain rectangle: their code is all that they need.
    let mut plain = String::from("pub const PLAIN: &[(&str, &[u8])] = &[\n");
    for dir in &dirs {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext != "frag" && ext != "vert" {
                continue;
            }
            let name = path.file_name().unwrap().to_str().unwrap();
            let target = Path::new(&out).join(format!("{name}.spv"));
            let status = Command::new(env::var("GLSLC").unwrap_or_else(|_| "glslc".into()))
                .args(["--target-env=vulkan1.3", "-O", "-I"])
                .arg(dir)
                .arg(&path)
                .arg("-o")
                .arg(&target)
                .status()
                .expect("glslc from shaderc is needed to build the shaders");
            assert!(status.success(), "cannot compile {}", path.display());
            let ident = name.replace('.', "_").to_uppercase();
            writeln!(
                table,
                "pub const {ident}: &[u8] = include_bytes!({:?});",
                target.display().to_string()
            )
            .unwrap();
            writeln!(names, "        {name:?} => {ident},").unwrap();
            let stem = path.file_stem().unwrap().to_str().unwrap();
            if ext == "frag" && !path.with_extension("vert").exists() {
                writeln!(plain, "    ({stem:?}, {ident}),").unwrap();
            }
        }
    }
    names.push_str("        _ => return None,\n    })\n}\n");
    table.push_str(&names);
    plain.push_str("];\n");
    table.push_str(&plain);
    fs::write(Path::new(&out).join("shaders.rs"), table).unwrap();
}
