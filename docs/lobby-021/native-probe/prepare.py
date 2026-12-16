"""Prepare an empty scratch copy of the isolated, offline experiment."""
from hashlib import sha256
from pathlib import Path
import sys

sources = {
    "swf": ("assets", "29b3e2fcc0fbf56114d4736e5f3dad3d16a97e5c3aff1a62459fdcfc4f7c2b8f"),
    "hud_fit": ("game", "b82f47ab70f8aac3121c42bd4a21147e661b8dee29448c9a7bfbca10d9aff6be"),
    "hud_draw": ("game", "60b54c1961cb615b2f134f79f5838e55eaaf297542cf310b1b0e2e4ddec5cdeb"),
}
if len(sys.argv) != 2:
    raise SystemExit("Pass the local path of vostok-rs at f1f3c6baad207e78ba41bcc02f40c725dbdf1aff.")
root = Path(sys.argv[1])


def standalone(name, cut, skip):
    crate, digest = sources[name]
    source = root / 'crates' / crate / 'src' / (name + '.rs')
    data = source.read_bytes().replace(b'\r\n', b'\n')
    if sha256(data).hexdigest() != digest:
        raise SystemExit(f'Unexpected source {source}, check the checkout revision.')
    lines = data.decode().splitlines()
    text = '\n'.join(
        line for i, line in enumerate(lines, 1)
        if i < cut and not any(first <= i <= last for first, last in skip)
    )
    return text.replace('vostok_assets::swf', 'crate::swf')


# Only adapt these exact source revisions. Keep the upstream files untouched.
swf = standalone('swf', 1701, [(20, 20), (440, 449)])
fit = standalone('hud_fit', 341, [])
draw = standalone('hud_draw', 2286, [(18, 19), (74, 93), (905, 912), (2204, 2235), (2257, 2266)])
draw = draw.replace('let mut rows = &mut out.pixels[y0 * width..y1 * width];',
                    'draw(0, &mut out.pixels[y0 * width..y1 * width]);')
draw = draw.replace('let data = image.data?;', """let opt = zune_jpeg::zune_core::options::DecoderOptions::default()
                .jpeg_set_out_colorspace(zune_jpeg::zune_core::colorspace::ColorSpace::RGBA);
            let data = zune_jpeg::JpegDecoder::new_with_options(jpeg.as_slice(), opt)
                .decode().expect("jpeg decoded");""")
draw = draw.replace('let lines = values.len() / inner.max(1);', 'blur(values);\n}')
draw = draw.replace('fn blur_lines(mut values:', 'fn blur_lines(values:')

for name, text in [('swf', swf), ('hud_fit', fit), ('hud_draw', draw)]:
    with Path(name + '.rs').open('x') as out:
        out.write(text)
