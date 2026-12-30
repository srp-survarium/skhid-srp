//! Compile data and picture references, independently of any movie compiler.
//! Only the published projection and the repository's source tables are
//! accepted. No table of maps, parts or item types lives in the UI.
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::build_items::{self, Sources};
use serde_json::Value;

/// A table's name, its text and the columns it must have.
type Text<'a> = (String, String, Option<&'a Value>);

fn read(path: &Path) -> String {
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fields(line: &str) -> Vec<&str> {
    line.split('\t').collect()
}

fn table(code: &mut String, name: &str, data: &str, schema: Option<&Value>) {
    let class = name.replace('/', ".");
    let mut lines = data
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'));
    let header = fields(lines.next().expect("table header"));
    let rows = lines.map(fields).collect::<Vec<_>>();
    assert!(
        rows.iter().all(|row| row.len() == header.len()),
        "{class} row width"
    );
    writeln!(code, "({class:?}, &[").unwrap();
    if header[0] == "list" {
        let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        if let Some(schema) = schema {
            for (list, columns) in schema.as_object().expect("list schema") {
                assert!(
                    columns
                        .as_array()
                        .unwrap()
                        .iter()
                        .eq(header[1..].iter().copied()),
                    "{class} columns"
                );
                groups.entry(list.as_str()).or_default();
            }
        }
        let columns = header[1..]
            .iter()
            .map(|c| c.split_once(':').expect("field:type"))
            .collect::<Vec<_>>();
        for row in rows {
            let mut item = String::from("&[");
            for ((field, kind), cell) in columns.iter().copied().zip(&row[1..]) {
                let value = match kind {
                    "String" => format!("Item::String({cell:?})"),
                    "int" => format!("Item::Int({})", cell.parse::<i32>().expect("integer cell")),
                    typ if typ.contains('.') => format!("Item::Constant({typ:?},{cell:?})"),
                    _ => panic!("{class} column {field} has unknown type {kind}"),
                };
                write!(item, "({field:?},{value}),").unwrap();
            }
            item.push(']');
            groups.entry(row[0]).or_default().push(item);
        }
        for (group, items) in groups {
            writeln!(code, "({group:?}, Series::Rows(&[{}])),", items.join(",")).unwrap();
        }
    } else {
        if let Some(schema) = schema {
            assert!(
                schema.as_array().unwrap().iter().eq(header.iter().copied()),
                "{class} columns"
            );
        }
        let mut keys = BTreeSet::new();
        for row in &rows {
            assert!(keys.insert(row[0]), "{class} repeats a row");
        }
        for (i, column) in header.iter().enumerate().skip(1) {
            writeln!(code, "({column:?}, Series::Column(&[").unwrap();
            for row in &rows {
                writeln!(code, "({:?},{:?}),", row[0], row[i]).unwrap();
            }
            writeln!(code, "])),").unwrap();
        }
    }
    writeln!(code, "]),").unwrap();
}

fn paths(folder: &Path) -> Vec<PathBuf> {
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn table_tree(tables: &mut Vec<Text<'_>>, root: &Path, folder: &Path) {
    for path in paths(folder) {
        if path.is_dir() {
            table_tree(tables, root, &path);
        } else if path.extension().is_some_and(|ext| ext == "tsv") {
            let class = path.strip_prefix(root).unwrap().with_extension("");
            tables.push((class.to_str().unwrap().to_owned(), read(&path), None));
        }
    }
}

pub fn compile() {
    println!("cargo:rerun-if-env-changed=SKHID_UI_TABLES");
    let derived = env::var_os("SKHID_UI_TABLES").map(PathBuf::from);
    let lobby = Path::new("../flash/lobby_menu");
    let spec: Value = serde_json::from_str(&read(&lobby.join("movie.json"))).unwrap();
    let mut tables = Vec::new();
    let root = lobby.join("tables");
    table_tree(&mut tables, &root, &root);
    for (name, path) in spec["data"].as_object().unwrap() {
        let path = Path::new("../..").join(path.as_str().unwrap());
        tables.push((name.clone(), read(&path), None));
    }
    for dependency in [
        "../scripts/weapon-modules/ids.tsv",
        "../scripts/content-edit/items.tsv",
    ] {
        println!("cargo:rerun-if-changed={dependency}");
    }
    for (name, script) in spec["made"].as_object().unwrap() {
        let script = Path::new("../..").join(script.as_str().unwrap());
        println!("cargo:rerun-if-changed={}", script.display());
        let output = Command::new("python3")
            .arg("-I")
            .arg(script)
            .arg(name.rsplit('/').next().unwrap())
            .output()
            .expect("generate repository data");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).unwrap();
        tables.push((name.clone(), text, None));
    }
    if let Some(derived) = &derived {
        for (name, schema) in spec["derived"].as_object().unwrap() {
            let file = Path::new(name).file_name().unwrap();
            let text = read(&derived.join(file).with_extension("tsv"));
            tables.push((name.clone(), text, Some(schema)));
        }
    }
    let texts = tables.iter().map(|(name, text, _)| {
        let name = name.rsplit('/').next().unwrap();
        (name, text.as_str())
    });
    build_items::compile(&Sources {
        tables: texts.collect(),
        game_data: derived.is_some(),
    });

    let mut code = String::from("static TABLES: &[Table] = &[\n");
    for (name, text, schema) in &tables {
        table(&mut code, name, text, *schema);
    }
    writeln!(
        code,
        "];\npub(super) const MOUNTED: bool = {};",
        derived.is_some()
    )
    .unwrap();
    writeln!(code, "static PICTURES: &[Picture] = &[").unwrap();
    for menu in ["lobby_menu", "main_menu"] {
        let pictures = Path::new("../flash").join(menu).join("pictures");
        for jpg in paths(&pictures) {
            if jpg.extension().is_none_or(|ext| ext != "jpg") {
                continue;
            }
            let name = jpg.file_stem().unwrap().to_str().unwrap();
            let include = |path: &Path| {
                format!(
                    "include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", {:?}))",
                    path.to_str().unwrap()
                )
            };
            let mask = jpg.with_extension("alpha.png");
            let mask = if mask.is_file() {
                format!("Some({})", include(&mask))
            } else {
                "None".into()
            };
            writeln!(
                code,
                "Picture {{ name: {name:?}, jpeg: {}, alpha: {mask} }},",
                include(&jpg)
            )
            .unwrap();
        }
    }
    code.push_str("];\n");
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ui_data.rs");
    fs::write(dest, code).unwrap();
}
