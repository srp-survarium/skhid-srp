//! The command `texts`: the tables of translations, written anew.

use std::fs;

use mission_content::rewritten;

use crate::folder::Unusable;
use crate::given::Given;
use crate::refusal::Refusal;

/// Writes each table that has changed, and tells which, with every row that it lost.
pub fn write(given: &Given) -> Result<String, Refusal> {
    let files = given.read_with_texts()?;
    let mut said = Vec::new();
    for table in rewritten(&files.sources, &files.texts) {
        if files.texts[&table.path] == table.text {
            continue;
        }
        let path = files.root.join(&table.path);
        fs::write(&path, &table.text).map_err(Unusable::new(&path))?;
        said.push(format!("written: {}", table.path));
        said.extend(table.dropped.iter().map(|row| format!("{}: no line says this any more: {row}", table.path)));
    }
    if said.is_empty() {
        said.push("every table has a row for each line, and nothing else".to_owned());
    }
    Ok(said.join("\n"))
}
