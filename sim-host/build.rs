//! One schema for the native writer and the NumPy reader. No sim-core dependency.
use serde_json::Value;
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    let path = "../protocol/schema.json";
    println!("cargo:rerun-if-changed={path}");
    let spec: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(spec["major"], 3);
    assert_eq!(spec["minor"], 0);
    let tables = spec["sections"].as_object().unwrap();
    let mut out = String::new();
    let mut widths = vec![0; tables.len() + 1];
    assert!(widths.len() <= 64);
    for (name, table) in tables {
        let tag = table["id"].as_u64().unwrap() as usize;
        let width = table["stride"].as_u64().unwrap();
        assert!(tag > 0 && width > 0 && widths[tag] == 0);
        widths[tag] = width;
        writeln!(out, "pub const {}:u32={tag};", name.to_uppercase()).unwrap();
        if let Some(cols) = table["columns"].as_array() {
            let typ = table["enum"].as_str().unwrap();
            assert_eq!(cols.len() as u64 * 4, width);
            writeln!(out, "#[allow(non_snake_case, dead_code)] pub mod {typ} {{").unwrap();
            writeln!(out, "pub const LEN:usize={};", cols.len()).unwrap();
            for (index, key) in cols.iter().enumerate() {
                writeln!(out, "pub const {}:usize={index};", key.as_str().unwrap()).unwrap();
            }
            writeln!(out, "}}").unwrap();
        }
        if name == "meta_teams" {
            let mut offset = 0;
            for field in table["fields"].as_array().unwrap() {
                let key = field[0].as_str().unwrap();
                if key.ends_with("_start") {
                    writeln!(out, "pub const {}:usize={offset};", key.to_uppercase()).unwrap();
                }
                offset += field[2].as_u64().unwrap()
                    * match field[1].as_str().unwrap() {
                        "Q" => 8,
                        "I" | "f" => 4,
                        _ => panic!("unknown team field"),
                    };
            }
            assert_eq!(offset, width);
        }
    }
    writeln!(out, "pub const TABLES:usize={};", widths.len()).unwrap();
    writeln!(out, "pub const STRIDES:[usize;TABLES]={widths:?};").unwrap();
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("native_schema.rs");
    fs::write(dest, out).unwrap();
}
