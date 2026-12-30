"""The game as Skhid's players have it, for the site's builds (the Maps tab,
the calculator): the stock resources.db with exactly the patches of
release/patches.tsv mounted over it, in their order, each checked by its size
and sha256; and the record of what a build read (built-from.tsv), which
release/build-server and a web-server test compare with what players have.
A players' list over a base (release/lib.sh players_list) also names what the base leaves out
of those patches (`leave-out <rule>` rows): those files are not the players', extract drops them,
and the record names the rules (a base that leaves more out is other game data of the same patches).

    rows, leave = offered(list_path, with_patch), leave_out(list_path)   # [(name, sha256, size, path)], [rule]
    extract(dbgrab, stock, rows, patches_dir, wanted, raw_dir, leave)
    write_built_from(out_dir / "built-from.tsv", rows, leave, "srp-026g/scripts/...")
"""
import hashlib
import os
import subprocess
import sys
from pathlib import Path

LIST = Path(__file__).resolve().parents[3] / "release" / "patches.tsv"


def die(message):
    sys.exit(f"{Path(sys.argv[0]).name}: {message}")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def offered(list_path=LIST, with_patch=None):
    """The list's patches as (name, sha256, size, path or None), in order;
    with_patch: the next release's own patch file, not listed yet."""
    rows = []
    for line in Path(list_path).read_text().splitlines():
        if not line.strip() or line.startswith("#") or line.startswith("leave-out\t"):
            continue
        name, sha, size, *_ = line.split("\t")
        rows.append((name, sha, int(size), None))
    if with_patch:
        extra = Path(with_patch)
        sha, size = sha256_file(extra), extra.stat().st_size
        listed = [row for row in rows if row[0] == extra.name]
        if listed and listed[0][1:3] != (sha, size):
            die(f"--with {extra.name}: {list_path} lists other bytes under that name")
        # A release lists its patch while staging, as this runs beside it: the same bytes are that row.
        rows = [row for row in rows if row[0] != extra.name]
        rows.append((extra.name, sha, size, extra))
    return rows


def leave_out(list_path=LIST):
    """The rules of a players' list's `leave-out` rows: a path, or a folder with its `/`."""
    return [line.split("\t", 1)[1] for line in Path(list_path).read_text().splitlines()
            if line.startswith("leave-out\t")]


def revision(rows):
    """The newest patch's number: the revision the build shows."""
    return max((int(name.rsplit("_", 1)[1]) for name, *_ in rows), default=0)


def matches_archive(path, sha, size):
    """Keep a successful SHA check of each installed archive across site builds.

    The inode and change time also catch replacements and restored mtimes.
    A missing or unreadable cache just costs a fresh read of the archive.
    """
    info = path.stat()
    if info.st_size != size:
        return False
    directory = os.getenv("SKHID_SITE_ARCHIVE_CACHE")
    if not directory:
        return sha256_file(path) == sha
    def fingerprint(st):
        return f"{st.st_dev} {st.st_ino} {st.st_size} {st.st_mtime_ns} {st.st_ctime_ns} {sha}".encode()

    marker = Path(directory) / hashlib.sha256(os.fsencode(path.resolve())).hexdigest()
    stamp = fingerprint(info)
    try:
        if marker.read_bytes() == stamp:
            return True
    except OSError:
        pass
    if sha256_file(path) != sha:
        return False
    if fingerprint(path.stat()) != stamp:
        die(f"{path}: archive changed during verification")
    try:
        marker.parent.mkdir(parents=True, exist_ok=True)
        marker.write_bytes(stamp)
    except OSError:
        pass
    return True


def archives(stock, rows, patches_dir):
    """The archives in the game's order, each patch checked against its row."""
    out = [Path(stock)]
    for name, sha, size, path in rows:
        path = Path(path or Path(patches_dir) / name)
        if not path.is_file():
            die(f"{path}: no such file (resources.db.patch rows of {LIST})")
        if not matches_archive(path, sha, size):
            die(f"{path}: not the file the list names (size or sha256)")
        out.append(path)
    return out


def extract(dbgrab, stock, rows, patches_dir, wanted, raw, leave=()):
    """Every file under each of `wanted` (path prefixes) into `raw` ('/' as
    '__'), the stock db first and each patch over it: the newest wins; then
    none that `leave` (leave_out's rules) covers."""
    Path(raw).mkdir(parents=True, exist_ok=True)
    many = len(wanted) > 1
    for archive in archives(stock, rows, patches_dir):
        if many:
            result = subprocess.run([dbgrab, str(archive), "get-many", str(raw), *wanted],
                                    check=True, capture_output=True)
            # A prebuilt dbgrab from before get-many reports an unknown
            # command on stderr with status zero. Keep supporting those.
            if result.stderr.strip() != b"unknown command":
                continue
            many = False
        for what in wanted:
            subprocess.run([dbgrab, str(archive), "get", what, str(raw)], check=True, capture_output=True)
    if leave:
        flat = [(rule.replace("/", "__"), rule.endswith("/")) for rule in leave]
        for file in Path(raw).iterdir():
            if any(file.name == rule or (folder and file.name.startswith(rule)) for rule, folder in flat):
                file.unlink()


def write_built_from(path, rows, leave, tool):
    Path(path).write_text(f"# The patches {tool} was built from (name, sha256), then what their base leaves out of them.\n"
                          + "".join(f"{name}\t{sha}\n" for name, sha, *_ in rows)
                          + "".join(f"leave-out\t{rule}\n" for rule in leave))
