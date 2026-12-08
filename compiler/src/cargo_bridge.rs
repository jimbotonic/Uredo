//! Build-script integration. Cargo owns one OUT_DIR per package and serializes its build script.
use super::{Map, Translator, module_of, package_name, run_cargo, usage};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const MAPS: &str = "uredo/maps.json";

fn env_dir(name: &str) -> io::Result<PathBuf> {
    let dir = std::env::var_os(name).ok_or_else(|| {
        io::Error::other(format!("uredo emit needs {name} from a Cargo build script"))
    })?;
    std::path::absolute(dir)
}

fn write_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).ok().as_deref() != Some(bytes) {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

// The generated tree belongs to the build script. Do not follow links when pruning old modules.
fn prune(dir: &Path, current: &BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            prune(&path, current)?;
        } else if path.extension().is_some_and(|e| e == "rs") && !current.contains(&path) {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

pub(super) fn emit() -> io::Result<()> {
    let pkg = env_dir("CARGO_MANIFEST_DIR")?;
    let out = env_dir("OUT_DIR")?;
    let generated = out.join("uredo");
    let src = pkg.join("src");
    let manifest = pkg.join("Cargo.toml");
    let crate_name = package_name(&fs::read_to_string(&manifest)?).replace('-', "_");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!(
        "cargo:rerun-if-changed={}",
        std::env::current_exe()?.display()
    );

    let mut paths = Vec::new();
    super::try_collect(&src, &mut paths)?;
    paths.retain(|p| p.extension().is_some_and(|e| e == "ure"));
    paths.sort();
    let mut index = uredo::lower::CrateIndex::default();
    let mut inputs = Vec::new();
    for path in paths {
        let relative = path.strip_prefix(&src).unwrap();
        let module = module_of(relative).0;
        let source = fs::read_to_string(&path)?;
        index.merge(uredo::index_source(&source, &module));
        inputs.push((
            generated.join(relative).with_extension("rs"),
            path,
            module,
            source,
        ));
    }

    let mut maps = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    for (dest, path, module, source) in inputs {
        let output = uredo::compile_in_crate(&source, true, &index, &crate_name, &module);
        for d in &output.diags {
            eprint!("{}", d.render(&path.to_string_lossy(), &source));
        }
        if output.has_errors() {
            return Err(io::Error::other(format!(
                "could not lower {}",
                path.display()
            )));
        }
        let mut map = output.map;
        map.ure = path.to_string_lossy().into_owned();
        map.rs = dest.to_string_lossy().into_owned();
        maps.insert(map.rs.clone(), map);
        outputs.insert(dest, output.rust);
    }
    // A language error leaves the previously completed output intact. An I/O error fails the
    // build script; Cargo only proceeds to rustc once every file and the map have been written.
    for (dest, rust) in &outputs {
        write_changed(dest, rust.as_bytes())?;
    }
    write_changed(&out.join(MAPS), &serde_json::to_vec(&maps)?)?;
    prune(&generated, &outputs.into_keys().collect())
}

// A workspace can build the same package for both host and target. Keep their distinct
// generated paths. Open maps on the first diagnostic, so clean builds do no map I/O.
#[derive(Default)]
struct CargoMaps {
    pending: Vec<PathBuf>,
    translator: Translator,
}

impl CargoMaps {
    fn translate(&mut self, msg: &Value) -> String {
        for out in self.pending.drain(..) {
            let Ok(bytes) = fs::read(out.join(MAPS)) else {
                continue;
            };
            let Ok(maps) = serde_json::from_slice::<BTreeMap<String, Map>>(&bytes) else {
                continue;
            };
            for (rs, map) in maps {
                if let Ok(src) = fs::read_to_string(&map.ure) {
                    self.translator
                        .ure_sources
                        .insert(map.ure.clone(), src.lines().map(str::to_owned).collect());
                    self.translator.maps.insert(rs, map);
                }
            }
        }
        if self.translator.maps.is_empty() {
            msg["rendered"].as_str().unwrap_or("").to_owned()
        } else {
            self.translator.translate(msg)
        }
    }
}

pub(super) fn cargo(args: &[String]) -> ! {
    let Some((subcmd, flags)) = args.split_first() else {
        usage()
    };
    if !matches!(subcmd.as_str(), "check" | "build" | "test" | "clippy") {
        usage();
    }
    let mut cmd = Command::new("cargo");
    cmd.arg(subcmd)
        .arg("--message-format=json-diagnostic-rendered-ansi")
        .args(flags);
    let mut translators = BTreeMap::<String, CargoMaps>::new();
    run_cargo(cmd, |event| {
        let Some(pkg) = event["package_id"].as_str() else {
            return;
        };
        match event["reason"].as_str() {
            Some("build-script-executed") => {
                if let Some(out) = event["out_dir"].as_str() {
                    translators
                        .entry(pkg.to_owned())
                        .or_default()
                        .pending
                        .push(PathBuf::from(out));
                }
            }
            Some("compiler-message") => {
                let msg: &Value = &event["message"];
                if let Some(t) = translators.get_mut(pkg) {
                    eprint!("{}", t.translate(msg));
                } else if let Some(rendered) = msg["rendered"].as_str() {
                    eprint!("{}", rendered);
                }
            }
            _ => {}
        }
    })
}
