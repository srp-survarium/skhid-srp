// dbgrab <resources.db> list [substring]          -> path<TAB>size<TAB>kind
// dbgrab <resources.db> get <substring> <out_dir> -> writes matching files (path '/' -> '__')
// dbgrab <resources.db> get-many <out_dir> <substring>... -> the same gets in order, opening the archive once
use resources_db::{Archive, NodeKind};
use std::{env, fs, path::Path};

fn contains(path: &[u8], filter: &str) -> bool {
    filter.is_empty() || path.windows(filter.len()).any(|w| w == filter.as_bytes())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [file, command, rest @ ..] = args.as_slice() else {
        return Err("usage: dbgrab <archive> list|get|get-many ...".into());
    };
    let mut archive = Archive::open(file)?;
    let entries = archive.list();
    let (out, filters) = match (command.as_str(), rest) {
        ("list", [] | [_]) => {
            let filter = rest.first().map_or("", String::as_str);
            for e in entries.iter().filter(|e| contains(&e.path, filter)) {
                println!("{}\t{}\t{:?}", String::from_utf8_lossy(&e.path), e.uncompressed_size, e.kind);
            }
            return Ok(());
        }
        ("get", [_, out]) => (out, &rest[..1]),
        ("get-many", [out, filters @ ..]) if !filters.is_empty() => (out, filters),
        _ => return Err("expected list [substring], get <substring> <out>, or get-many <out> <substring>...".into()),
    };
    let out = Path::new(out);
    fs::create_dir_all(out)?;
    for filter in filters {
        for e in &entries {
            if matches!(e.kind, NodeKind::File { .. }) && contains(&e.path, filter) {
                let name = String::from_utf8_lossy(&e.path).replace(['/', '\\'], "__");
                fs::write(out.join(&name), archive.read_file(e)?)?;
                println!("{name}");
            }
        }
    }
    Ok(())
}
