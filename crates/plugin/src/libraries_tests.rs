//! `permissions.libraries` (#2752): a plugin may name only `.figz` files of its own assets, from
//! API 8 and with write access, and a bundle must ship every library it names.

use serde_json::{Value, json};

use crate::Manifest;
use crate::bundle::{Asset, Bundle};

fn manifest(api: u32, access: &str, libraries: Value) -> Value {
    json!({"id": "org.example.kit", "name": "Kit", "version": "1.0.0", "main": "kit.wasm", "api": api,
           "permissions": {"access": access, "libraries": libraries}})
}

fn refusal(m: Value) -> String {
    Manifest::from_value(&m).expect_err("refused")
}

#[test]
fn only_plain_figz_names_from_api_8_with_write_access() {
    let m = Manifest::from_value(&manifest(8, "write", json!(["Icons.figz", "ui-kit.FIGZ"]))).unwrap();
    assert_eq!(m.permissions.libraries, ["Icons.figz", "ui-kit.FIGZ"]);
    assert!(refusal(manifest(7, "write", json!(["Icons.figz"]))).contains("API 8"));
    assert!(refusal(manifest(8, "read", json!(["Icons.figz"]))).contains("write"));
    for name in ["../Icons.figz", "assets/Icons.figz", r"C:\Icons.figz", "/tmp/Icons.figz", "Icons.fig", "notes.txt", ""] {
        assert!(refusal(manifest(8, "write", json!([name]))).contains("permissions.libraries"), "{name}");
    }
    assert!(refusal(manifest(8, "write", json!(["a.figz", "a.figz"]))).contains("twice"));
    let many: Vec<String> = (0..=crate::bundle::MAX_ASSETS).map(|i| format!("l{i}.figz")).collect();
    assert!(refusal(manifest(8, "write", json!(many))).contains("more than"));
}

#[test]
fn a_bundle_ships_every_library_it_names() {
    let wasm =
        wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "figz_run") (param i32) (result i32) i32.const 0))"#).unwrap();
    let bundle = |assets: &[&str]| Bundle {
        manifest: manifest(8, "write", json!(["Icons.figz"])).to_string(),
        wasm: wasm.clone(),
        assets: assets.iter().map(|n| Asset { name: (*n).into(), data: vec![1] }).collect(),
    };
    assert!(bundle(&["Icons.figz", "icon.png"]).check().is_ok());
    assert!(bundle(&["icon.png"]).check().unwrap_err().contains("Icons.figz"));
}

/// `permissions.teamLibraries` (API 11): links or server addresses, trimmed; a read-only plugin may
/// name them too (to check them for updates; enabling them is the engine's to refuse).
#[test]
fn team_libraries_need_api_11() {
    let team = |api: u32, access: &str, links: Value| {
        Manifest::from_value(&json!({"id": "org.example.kit", "name": "Kit", "main": "kit.wasm", "api": api,
                                     "permissions": {"access": access, "teamLibraries": links}}))
    };
    let m = team(11, "write", json!([" 127.0.0.1:7878 "])).unwrap();
    assert_eq!(m.permissions.team_libraries, ["127.0.0.1:7878"]);
    assert!(m.permissions.needs_approval());
    assert!(team(10, "write", json!(["127.0.0.1:7878"])).unwrap_err().contains("API 11"));
    assert!(team(11, "read", json!(["127.0.0.1:7878"])).unwrap().permissions.needs_approval());
    for bad in [json!([""]), json!(["a b"]), json!(["h:1", "h:1"]), json!((0..17).map(|i| format!("h:{}", i + 1)).collect::<Vec<_>>())] {
        assert!(team(11, "write", bad.clone()).is_err(), "{bad}");
    }
}
