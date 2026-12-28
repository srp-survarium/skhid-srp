#!/usr/bin/env python3
"""make_mission_pack.py: the content pack of 0.69d's three PvE tracks, for a mission's `music` step
(../../docs/notes/music.md, "A mission's music").

usage: python3 -I make_mission_pack.py --donor <folder> --stock <folder> --out <packs folder>/mission-music-<version>

--donor  retail 0.69d's files at their game paths: sounds/single/music/pve_01/<track>.high.ogg and .high.rms
         of every track below (resources.02.db of the 0.69d build: `vostok-port extract --db
         <resources.02.db> --path <path> --output <folder>/<path>`)
--stock  the stock 0.26g resources.db's sounds/single/scapes/lobby/lobby_background.raw_options at its
         game path (`vostok-port extract`)
--out    the pack's folder (a new one): pack.json and files/

Needs ffmpeg on PATH, to measure the tracks.

The tracks are retail's own, byte for byte: Vorbis, 44.1 kHz stereo, 112 kb/s nominal, each with its RMS
cache. 0.69d gives them no `.raw_options`: each takes the one that make_pack.py gives the menus' and the
maps' themes, at the same -24 LUFS. The outdoor track is quieter than that as recorded, so its `volume_k`
is above 1.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

_spec = importlib.util.spec_from_file_location("music_pack", Path(__file__).resolve().parent / "make_pack.py")
music_pack = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(music_pack)

PACK_ID = "mission-music"
VERSION = "1"
TRACKS_AT = f"{music_pack.MUSIC}pve_01/"
# track: (its .high.ogg sha256, its .high.rms sha256, its integrated loudness in LUFS)
TRACKS = {
    "pve_01_outdoor_ambient": ("847578f632c9b32cffe30b072de2c0eecddfb2575d92552b6993c39c456add89",
                               "ba26ba2f21c71444ae67c5d82bcd24acbf036873cb4b1f03cd15f1857b809c55", -26.2),
    "pve_01_laboratory": ("cdf0d3b27660a55834b0e11cb29d011f983e23c111dddc92cad9b043cd0fcfdd",
                          "a9bef0b515571619cdd84b2e8a202431aaf6df58086f29fe51984704ca77cf2e", -20.5),
    "pve_01_battle": ("54b767f8d50e17bbdfaa8415748f1609a9ca1816300546cb5e040a67110a0bd0",
                      "4b4afda1341b084a818468a0c852dd49160c19e4bc9c969716de5cd79c95f240", -10.3),
}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--donor", required=True, type=Path)
    ap.add_argument("--stock", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    a = ap.parse_args()
    if a.out.exists():
        sys.exit(f"{a.out}: a new folder")
    stock = music_pack.read(a.stock, music_pack.STOCK_OPTIONS, music_pack.STOCK_OPTIONS_SHA)
    files = {}
    for track, (ogg, rms, loudness) in TRACKS.items():
        at = f"{TRACKS_AT}{track}"
        files[f"{at}.high.ogg"] = music_pack.read(a.donor, f"{at}.high.ogg", ogg)
        files[f"{at}.high.rms"] = music_pack.read(a.donor, f"{at}.high.rms", rms)
        measured = music_pack.measured_loudness(files[f"{at}.high.ogg"])
        if measured != loudness:
            sys.exit(f"{track}: {measured} LUFS, not the pinned {loudness} (another ffmpeg?)")
        files[f"{at}.raw_options"] = music_pack.options(stock, loudness)
    for path, data in files.items():
        (a.out / "files" / path).parent.mkdir(parents=True, exist_ok=True)
        (a.out / "files" / path).write_bytes(data)
    pack = {
        "format_version": 1, "id": PACK_ID, "version": VERSION, "target_build": "0.26g",
        "description": "retail 0.69d's three PvE tracks (sounds/single/music/pve_01: outdoor ambient, laboratory, "
                       "battle; Vorbis 112 kb/s with their RMS, byte for byte), each with a .raw_options "
                       "(-24 LUFS, no HDR, not 3D, never displaced), for a mission's music step (exe patch 88)",
        "operations": [{"op": "add_file", "path": path} for path in sorted(files)],
        "notes": ["made by srp-026g/scripts/music/make_mission_pack.py from retail 0.69d's resources.02.db and the "
                  "stock resources.db's lobby_background.raw_options (docs/notes/music.md)"],
    }
    (a.out / "pack.json").write_text(json.dumps(pack, indent=2) + "\n", newline="\n")
    pack_manifest.seal(a.out)
    size = sum(len(d) for d in files.values())
    print(f"{a.out}: {len(files)} files, {size} bytes; pack.json sha256 "
          f"{music_pack.sha256((a.out / 'pack.json').read_bytes())}")


if __name__ == "__main__":
    main()
