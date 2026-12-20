"""Check the combined lighting build against both the manifest and the old composition."""
import hashlib
import json
from pathlib import Path
import shutil
import sys
import tempfile

import lighting_pack
from point_light_pack import LIGHTING, listed_pack

# @29, point-light-faces@1, light-skip@1 and post-blend@2 in content order.
# Hash each path once, with its first operation and last file. The operation
# map includes every original base digest and the complete masks config_set.
PREVIOUS_FILES = 'f8e87e686b3cadce468c9d306e2e2b916e801f84d2bfd28b46a055be0d03504f'
PREVIOUS_OPS = 'a465a0541b26243cd6bf92b8d4602a28fcc7aa9455ad4704c063485ec6f62aec'


def test_wrong_adapter(work, source):
    def rejected(reason):
        try:
            lighting_pack.adapter(draft)
        except ValueError as error:
            if reason not in str(error):
                raise
            return
        raise AssertionError(f'accepted a different adapter {reason}')

    draft = work / 'draft'
    shutil.copytree(source, draft)
    manifest = draft / 'pack.json'
    original = manifest.read_bytes()
    manifest.write_bytes(original + b'\n')
    rejected('manifest')
    manifest.write_bytes(original)
    first = next(file for file in (draft / 'files').rglob('*') if file.is_file())
    first.write_bytes(first.read_bytes()[:-1])
    rejected('programs')


def check(stock, packs):
    source = packs / f'{LIGHTING}-29'
    installed = packs / f'{LIGHTING}-{lighting_pack.VERSION}'
    listed_pack(installed, LIGHTING)
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        test_wrong_adapter(work, source)
        out = work / 'rebuilt'
        lighting_pack.build(stock, source, out)
        listed_pack(out, LIGHTING)
        compare_trees(out, installed)
        operations = json.loads((out / 'pack.json').read_bytes())['operations']
        first = {op['path']: op for op in operations}
        if len(first) != len(operations):
            sys.exit('duplicate lighting operation')
        if lighting_pack.VERSION == '30':
            data = json.dumps(first, sort_keys=True, separators=(',', ':')).encode()
            if hashlib.sha256(data).hexdigest() != PREVIOUS_OPS:
                sys.exit('lighting operations differ from the original four packs')
            files = {path: (out / 'files' / path).read_bytes() for path, op in first.items()
                     if op['op'] in ('add_file', 'replace_file')}
            if lighting_pack.digest(files) != PREVIOUS_FILES:
                sys.exit('lighting program bytes differ from the original four packs')
            print(f'{len(files)} identical final programs, {len(first)} identical effective operations')


def compare_trees(built, installed):
    """Compare every file, including the complete manifest."""
    def paths(root):
        return {f.relative_to(root) for f in root.rglob('*') if f.is_file()}

    expected = paths(installed)
    if paths(built) != expected:
        sys.exit('lighting pack file list differs')
    for path in sorted(expected):
        if (built / path).read_bytes() != (installed / path).read_bytes():
            sys.exit(f'lighting pack differs at {path}')


if __name__ == '__main__':
    check(Path(sys.argv[1]), Path(sys.argv[2]))
