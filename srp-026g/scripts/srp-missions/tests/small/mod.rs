//! The smallest mission that is played, on the disk, and the tool run on it.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Every letter in the lines of the mission.
const LETTERS: &str = "# number\twidth\tletter
0020\t500\t
002e\t500\t.
0041\t1000\tA
0046\t1000\tF
0066\t500\tf
0069\t500\ti
0072\t900\tr
0073\t900\ts
0074\t900\tt
0065\t900\te
0070\t900\tp
";

/// The smallest mission that is played. It is about people and places that no real mission has.
const FILES: &[(&str, &str)] = &[
    (
        "names.tsv",
        "emblem\tloner\ndress\tloner\nproject\tvalley/day\n",
    ),
    ("letters.tsv", LETTERS),
    (
        "missions/shared/factions.kdl",
        "format 1\nfaction loners emblem=\"loner\" dress=\"loner\"\n",
    ),
    (
        "missions/shared/difficulty.kdl",
        "format 1\ndifficulty normal {\n    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0\n    humans respawn=10\n}\n",
    ),
    (
        "missions/maps/meadow/points.kdl",
        "format 1\nmap \"meadow\"\npoint tree_1 x=0 y=0 z=0\nrespawn-group meadow_start {\n    tree_1\n}\nproject \"valley/day\"\n",
    ),
    (
        "missions/maps/meadow/areas.kdl",
        "format 1\nmap \"meadow\"\narea bridge_end circle at=tree_1 r=5\n",
    ),
    (
        "missions/first/cast.kdl",
        "format 1\nside locals with-players=#true\n",
    ),
    (
        "missions/first/mission.kdl",
        "format 1
mission first version=1 {
    title \"First\"
    about \"A first step.\"
    map \"meadow\"
    humans 1 1
    time-limit 60
    restarts 0
    start at=meadow_start
    difficulties normal
    stages crossing
}
",
    ),
    (
        "missions/first/stages/crossing.kdl",
        "format 1\nstage crossing {\n    on enter=bridge_end {\n        win\n    }\n}\n",
    ),
];

/// A new folder with the small mission. A `change` is a file, a text in it and the text that stands there instead.
pub fn missions(test: &str, change: Option<[&str; 3]>) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    for (path, text) in FILES {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    if let Some([path, old, new]) = change {
        let file = root.join(path);
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches(old).count(), 1, "{old}");
        fs::write(file, text.replace(old, new)).unwrap();
    }
    root
}

/// What a `command` of the tool with these `arguments` says of the mission `name`, on its standard output or, when
/// it refuses, on the other one.
pub fn told<A: AsRef<OsStr>>(
    root: &Path,
    name: &str,
    command: &str,
    arguments: &[A],
) -> Result<String, String> {
    let ran = ran(root, name, command, arguments);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    if ran.status.success() {
        assert_eq!(text(ran.stderr), "");
        Ok(text(ran.stdout))
    } else {
        assert_eq!(text(ran.stdout), "");
        Err(text(ran.stderr))
    }
}

/// The same run as it ended, with all that it says on both outputs.
pub fn ran<A: AsRef<OsStr>>(root: &Path, name: &str, command: &str, arguments: &[A]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_srp-missions"))
        .arg(command)
        .arg(root.join("missions").join(name))
        .arg("--game-names")
        .arg(root.join("names.tsv"))
        .arg("--letters")
        .arg(root.join("letters.tsv"))
        .args(arguments)
        .output()
        .unwrap()
}
