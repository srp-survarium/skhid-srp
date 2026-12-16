"""Exercise the original checkerboard regression on the 20 optics from weapon-modules@75."""
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
EDITS = HERE.parent / 'content-edit'
sys.path.insert(0, str(EDITS))
import content_edit as ce


def settings(path):
    return {key: (kind, value) for key, kind, value in ce.walk(bytearray(path.read_bytes()))}


def main():
    common = subprocess.check_output(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
                                     cwd=HERE, text=True).strip()
    files = Path(common).parent / 'private/content-packs/weapon-modules-75/files'
    models = sorted(files.glob('models/weapons/modules_069/**/*_aim.model/settings'))
    grid = '/material_settings/scope_aimgrid_s/material_name'
    grids = []
    with tempfile.TemporaryDirectory() as work:
        out = Path(work) / 'edited'
        subprocess.run([sys.executable, '-I', EDITS / 'content_edit.py',
                        EDITS / 'scope-grid-1.json', files, out], check=True)
        for model in models:
            expected = settings(model)
            if grid in expected:
                expected[grid] = (ce.T_STR, b'weapons/loc2/scope_aimgrid')
                grids.append(model.parent.name)
            edited = out / model.relative_to(files)
            if settings(edited if edited.exists() else model) != expected:
                raise SystemExit(f'{model.parent.name}: unexpected scope material bindings')
    if len(models) != 20 or len(grids) != 10 or 'aperture_scope_aim.model' not in grids:
        raise SystemExit(f'Incomplete scope fixture: {len(models)} models, grids {grids}')
    print(f'{len(grids)} solid grids, all other settings unchanged across {len(models)} aimed models')


if __name__ == '__main__':
    main()
