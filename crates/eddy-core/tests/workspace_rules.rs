use std::fs;
use std::path::Path;

/// Each eddy crate, and the eddy crates it may use.
const ALLOWED: &[(&str, &[&str])] = &[("eddy", &["eddy-core"]), ("eddy-core", &[])];

fn crate_manifests() -> Vec<toml::Table> {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    fs::read_dir(crates_dir)
        .expect("crates/ is a folder")
        .map(|entry| {
            entry
                .expect("crates/ is readable")
                .path()
                .join("Cargo.toml")
        })
        .filter(|path| path.exists())
        .map(|path| {
            let text = fs::read_to_string(path).expect("Cargo.toml is readable");
            text.parse().expect("Cargo.toml is valid TOML")
        })
        .collect()
}

#[test]
fn every_crate_uses_only_the_crates_it_is_allowed_to() {
    for manifest in crate_manifests() {
        let name = manifest["package"]["name"].as_str().unwrap();
        let (_, allowed) = ALLOWED
            .iter()
            .find(|(krate, _)| *krate == name)
            .unwrap_or_else(|| panic!("add {name} to ALLOWED"));

        let Some(dependencies) = manifest.get("dependencies") else {
            continue;
        };

        for used in dependencies.as_table().unwrap().keys() {
            assert!(
                !used.starts_with("eddy") || allowed.contains(&used.as_str()),
                "{name} may not use {used}"
            );
        }
    }
}

#[test]
fn every_crate_inherits_the_workspace_lints() {
    for manifest in crate_manifests() {
        let name = manifest["package"]["name"].as_str().unwrap();
        let inherits = manifest
            .get("lints")
            .and_then(|lints| lints.get("workspace"))
            .and_then(|value| value.as_bool());
        assert_eq!(
            inherits,
            Some(true),
            "{name} needs [lints] workspace = true"
        );
    }
}
