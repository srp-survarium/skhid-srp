#!/usr/bin/env python3
"""make_pack.py: the content pack of 0.20e's four long thunder lines in the rain's thunder.

usage: python3 -I make_pack.py --donor <folder> --stock <folder> --out <packs folder>/thunder-lines-020e-<version>

--donor  0.20e's files at their game paths (its resources.db, 3208350501 bytes:
         `srp-game-data get --db <0.20e resources.db> --out <folder> <path>...`), every path of
         DONOR below
--stock  the stock 0.26g collection extracted at COLLECTION below, with the same get command
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
         manifest's `pack` row (release/content.tsv)

Every weather with thunder places one sound object, `thunder`, that plays the collection
`scapes/weather/thunder_line` (live: the rain of Rudnya, School, Vostok, Chemical Plant,
Tarakanovsky Fort, Mamayev Kurgan, Vector Laboratory, their v0.21 and v0.11 versions, London and
Cologne's pre-rain). 0.20e has the same object at the same place on its five maps' rain, and its
collection is four long lines, `weather/thunder/thunder_big_line_01..04` (69 to 217 s of rolling
thunder each); 0.21d replaced them with the 18 short claps and their pauses that live plays. Here the
four lines join live's 18 in that collection, 0.20e's own:

- each line's three files byte for byte (Vorbis 44.1 kHz stereo, its RMS cache, its `.raw_options`:
  volume_k 0.65, add_rms 0.5, the `thunder` distance preset at 30), at 0.20e's paths, which live
  lacks; the format is live's (0.20e's tree creaks are in stock 0.26g byte for byte);
- each line's item as 0.20e's collection has it (enabled, start_offset 0 and start_offset_max 0, no
  end delay), appended to live's collection in 0.20e's order. The game reads an absent end_delay as
  0 and an absent end_delay_max as end_delay (tools/re-kit/v026g/inferred.tsv, 0x5FA10): a line is
  followed at once by the next draw, as in 0.20e.

The random collection draws entries uniformly, with replacement. Version 2 gives each short
clap five entries including its stock entry, each long line one (#4206). The 18 short clips
total 493.3 s plus 461.6 s of mean offsets and delays. The four lines total 567.5 s. The mean
time per long line therefore rises from (955 + 567) / 4 to (5 * 955 + 567) / 4 s, about 3.5x.
Only the collection changes. The extra entries refer to the same short sounds and timings.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "lobby-bulb"))
from make_pack import parse, get, T_BOOL, T_INT, T_NAMED, T_STR  # noqa: E402  (the binary config codec)

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PACK_ID = "thunder-lines-020e"
VERSION = "2"
CLAP_WEIGHT = 5
STOCK_SHA256 = "5fefe8df5cd5011939bdc4140ca67cd584c4e5efb647e0437f6d2a183062b52e"
COLLECTION = "sounds/collections/scapes/weather/thunder_line.sound_collection"
LINE = "weather/thunder/thunder_big_line_"
# 0.20e's files: their sha256
DONOR = {
    COLLECTION: "089e79c64cb3d41cddd2db139d42abe9156de5330597344e04b1f1e6912d8a7e",
    f"sounds/single/{LINE}01.high.ogg": "4d125d5372fbf807b280150c58e57afe1e9731d6ae80e574f46d20994e1c8601",
    f"sounds/single/{LINE}01.high.rms": "2090ed6f9dd5ed9cd3ada4e30919f6e4a29af9ebc6110e38555e85d8c6d7f010",
    f"sounds/single/{LINE}01.raw_options": "cdd91b39e07c787ab3822f1f6a7ad46287d4a728f1e27a0477ab33e68ee99b09",
    f"sounds/single/{LINE}02.high.ogg": "7329ed2078aec53367b313629aa5dcfaf849268c48443c2a14c2cac3627b1c4f",
    f"sounds/single/{LINE}02.high.rms": "9733e3e3221cc2fe5a6450f3e981f289590e5139094fbf6e189542445c663dd2",
    f"sounds/single/{LINE}02.raw_options": "cdd91b39e07c787ab3822f1f6a7ad46287d4a728f1e27a0477ab33e68ee99b09",
    f"sounds/single/{LINE}03.high.ogg": "73364e3bc31a289de6ac27cf34a39019c6e073e42a5ec25ab4746c8e4cf5425b",
    f"sounds/single/{LINE}03.high.rms": "f02235a8f97447501f497e7a02719ab94165fc27643cc4ba7103e694598b6bb9",
    f"sounds/single/{LINE}03.raw_options": "cdd91b39e07c787ab3822f1f6a7ad46287d4a728f1e27a0477ab33e68ee99b09",
    f"sounds/single/{LINE}04.high.ogg": "60f12a9d90a1a23e5736594899667cf97d81d43bc8781caa07ce5a3f8a3b3779",
    f"sounds/single/{LINE}04.high.rms": "dcdad06e904a12ee61038bd5757ed98c19fd9139bdfad87bcc71fde6598ed1b7",
    f"sounds/single/{LINE}04.raw_options": "cdd91b39e07c787ab3822f1f6a7ad46287d4a728f1e27a0477ab33e68ee99b09",
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def read(folder, path):
    data = (folder / path).read_bytes()
    if sha256(data) != DONOR[path]:
        sys.exit(f"{path}: sha256 {sha256(data)}, not the pinned {DONOR[path]}")
    return data


def item(node):
    """A collection item as the pack's config_append value: its fields with their types."""
    t, fields = node
    assert t == T_NAMED
    out = {}
    for name, (ft, v) in fields:
        if ft == T_STR:
            out[name] = v
        elif ft == T_BOOL:
            out[name] = bool(v & 0xff)
        elif ft == T_INT:
            out[name] = {"int": v - (1 << 32) if v & 0x80000000 else v}
        else:
            sys.exit(f"{COLLECTION}: item field {name} of type {ft}")
    return {"table": out}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--donor", required=True, type=Path)
    ap.add_argument("--stock", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    a = ap.parse_args()
    if a.out.exists():
        sys.exit(f"{a.out}: a new folder")
    items = [item(node) for node in get(parse(bytearray(read(a.donor, COLLECTION))), "collection/sound_items")[1]]
    lines = [i["table"]["filename"] for i in items]
    if sorted(lines) != [f"{LINE}{k:02d}" for k in range(1, 5)]:
        sys.exit(f"{COLLECTION}: items {lines}")
    stock = (a.stock / COLLECTION).read_bytes()
    if sha256(stock) != STOCK_SHA256:
        sys.exit(f"{a.stock / COLLECTION}: expected the stock 0.26g collection ({STOCK_SHA256})")
    claps = [item(node) for node in get(parse(bytearray(stock)), "collection/sound_items")[1]]
    # config_append leaves the first copy of each clap in place.
    items.extend(claps * (CLAP_WEIGHT - 1))
    files = {path: read(a.donor, path) for path in DONOR if path != COLLECTION}
    for path, data in files.items():
        (a.out / "files" / path).parent.mkdir(parents=True, exist_ok=True)
        (a.out / "files" / path).write_bytes(data)
    pack = {
        "format_version": 1, "id": PACK_ID, "version": VERSION, "target_build": "0.26g",
        "description": "0.20e's four long thunder lines (weather/thunder/thunder_big_line_01..04, its files "
                       "byte for byte) in the rain's thunder, scapes/weather/thunder_line, "
                       f"with each stock clap weighted {CLAP_WEIGHT} times and each long line once",
        "operations": [{"op": "add_file", "path": path} for path in sorted(files)] + [
            {"op": "config_append", "path": COLLECTION, "array_path": "collection.sound_items", "values": items}],
        "notes": ["made by srp-026g/scripts/thunder-lines-020e/make_pack.py from 0.20e's resources.db"],
    }
    (a.out / "pack.json").write_text(json.dumps(pack, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    pack_manifest.seal(a.out)
    size = sum(len(d) for d in files.values())
    print(f"{a.out}: {len(files)} files, {size} bytes; pack.json sha256 {sha256((a.out / 'pack.json').read_bytes())}")


if __name__ == "__main__":
    main()
