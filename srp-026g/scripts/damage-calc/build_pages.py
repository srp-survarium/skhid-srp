#!/usr/bin/env python3
"""Build all game-data pages from a single fresh extraction for release/build-site."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_site as calculator  # noqa: E402
from game_maps import BATTERY_MESH, WANTED as MAP_INPUTS  # noqa: E402
from released import extract, leave_out, offered  # noqa: E402


def main():
    args = calculator.arguments().parse_args()
    rows = offered(args.list, args.with_patch)
    leave = leave_out(args.list)
    # Skills use the same dictionaries, lobby movie and gameplay/skills
    # configs already extracted for the calculator.
    wanted = list(calculator.WANTED)
    for path in [*MAP_INPUTS, BATTERY_MESH]:
        if not any(path.startswith(prefix) for prefix in wanted):
            wanted.append(path)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        raw = work / "raw"
        print("Extracting the calculator, maps and skills inputs together", flush=True)
        extract(args.dbgrab, args.stock, rows, args.patches, wanted, raw, leave)

        def tab(name, *extra):
            # Only the read-only raw files are shared. FFDec writes to a
            # separate temporary directory for each tab.
            folder = work / name
            folder.mkdir()
            (folder / "raw").symlink_to(raw, target_is_directory=True)
            calculator.run(calculator.HERE.parent / name / "build.py", *sys.argv[1:], "--work", folder, *extra)

        print("Building the skills and the calculator assets in parallel", flush=True)
        with ThreadPoolExecutor(max_workers=1) as pool:
            skills = pool.submit(tab, "skills-tab")
            calculator.prepare(args, work)
            # Maps need the new wiki pictures and item icons. The final
            # calculator and wiki need the new maps and skill icons.
            tab("maps-tab", "--icons", work / "icons" / "icons")
            skills.result()
        calculator.publish(work, rows, leave)


if __name__ == "__main__":
    main()
