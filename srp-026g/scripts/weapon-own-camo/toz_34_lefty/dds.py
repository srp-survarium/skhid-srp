"""Write the paint's maps as the game's DDS files: DXT1 (colour, gloss, F0) and DXT5 (normal: X in
alpha, Y in green), ten mip levels, each under the plain texture's own header."""
import struct, sys
import numpy as np
from PIL import Image

def blocks(a):
    h, w, c = a.shape
    return a.reshape(h // 4, 4, w // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)

def to565(c):
    r = np.clip(np.round(c[:, 0] * 31 / 255), 0, 31).astype(np.uint32); g = np.clip(np.round(c[:, 1] * 63 / 255), 0, 63).astype(np.uint32)
    b = np.clip(np.round(c[:, 2] * 31 / 255), 0, 31).astype(np.uint32)
    return (r << 11) | (g << 5) | b

def from565(v):
    return np.stack([((v >> 11) & 31) * 255 // 31, ((v >> 5) & 63) * 255 // 63, (v & 31) * 255 // 31], 1).astype(np.float32)

def colour_blocks(rgb):
    px = blocks(rgb.astype(np.float32))                               # (n, 16, 3)
    mean = px.mean(1, keepdims=True); d = px - mean
    cov = np.einsum('nij,nik->njk', d, d)
    axis = np.ones((len(px), 3), np.float32)
    for _ in range(8):
        axis = np.einsum('njk,nk->nj', cov, axis); axis /= np.maximum(np.linalg.norm(axis, axis=1, keepdims=True), 1e-6)
    t = np.einsum('nij,nj->ni', d, axis)
    hi = mean[:, 0] + axis * t.max(1, keepdims=True); lo = mean[:, 0] + axis * t.min(1, keepdims=True)
    c0, c1 = to565(hi), to565(lo)
    swap = c0 < c1; c0, c1 = np.where(swap, c1, c0), np.where(swap, c0, c1)
    same = c0 == c1
    a, b = from565(c0), from565(c1)
    pal = np.stack([a, b, (2 * a + b) / 3, (a + 2 * b) / 3], 1)        # (n, 4, 3)
    err = ((px[:, :, None, :] - pal[:, None, :, :]) ** 2).sum(3)       # (n, 16, 4)
    idx = err.argmin(2).astype(np.uint32); idx[same] = 0
    bits = (idx << (2 * np.arange(16, dtype=np.uint32))).sum(1).astype(np.uint32)
    out = np.zeros((len(px), 8), np.uint8)
    out[:, 0:2] = c0.astype('<u2').view(np.uint8).reshape(-1, 2); out[:, 2:4] = c1.astype('<u2').view(np.uint8).reshape(-1, 2)
    out[:, 4:8] = bits.astype('<u4').view(np.uint8).reshape(-1, 4)
    return out

def alpha_blocks(a):
    px = blocks(a.astype(np.float32)[..., None])[:, :, 0]
    a0 = px.max(1); a1 = px.min(1)
    a0 = np.round(a0); a1 = np.round(a1); flat = a0 == a1
    w = np.arange(8, dtype=np.float32)
    pal = np.stack([a0, a1] + [((7 - i) * a0 + i * a1) / 7 for i in range(1, 7)], 1)   # codes 0..7
    idx = np.abs(px[:, :, None] - pal[:, None, :]).argmin(2).astype(np.uint64); idx[flat] = 0
    bits = (idx << (3 * np.arange(16, dtype=np.uint64))).sum(1)
    out = np.zeros((len(px), 8), np.uint8); out[:, 0] = a0; out[:, 1] = a1
    out[:, 2:8] = bits.astype('<u8').view(np.uint8).reshape(-1, 8)[:, :6]
    return out

def mips(a, levels):
    out = [a]
    for _ in range(levels - 1):
        a = a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2, a.shape[2]).mean((1, 3)); out.append(a)
    return out

def write(png, like, out, normal=False):
    head = like.read_bytes()[:128]
    h, w = struct.unpack_from("<II", head, 12); levels = struct.unpack_from("<I", head, 28)[0]
    assert head[84:88] == (b"DXT5" if normal else b"DXT1"), head[84:88]
    a = np.asarray(Image.open(png).convert("RGBA"), np.float32); assert a.shape[:2] == (h, w)
    body = b""
    for m in mips(a, levels):
        if m.shape[0] < 4: m = np.repeat(np.repeat(m, 4 // m.shape[0], 0), 4 // m.shape[1], 1)
        cb = colour_blocks(m[..., :3])
        body += (np.concatenate([alpha_blocks(m[..., 3]), cb], 1) if normal else cb).tobytes()
    tail = like.read_bytes()[128 + len(body):]                         # the plain file's own trailing byte, if any
    assert len(tail) <= 1, len(tail)
    out.write_bytes(head + body + tail)

if __name__ == "__main__":
    from common import *
    src, dst = WORK / "out", WORK / "maps"; dst.mkdir(exist_ok=True)
    for suffix, normal in (("", False), ("_smap", False), ("_fmap", False), ("_nmap", True)):
        write(src / f"lefty{suffix}.png", TEX / f"toz_34{suffix}.dds", dst / f"levsha{suffix}.dds", normal)
        back = np.asarray(Image.open(dst / f"levsha{suffix}.dds").convert("RGBA"), np.float32)
        ref = np.asarray(Image.open(src / f"lefty{suffix}.png").convert("RGBA"), np.float32)
        ch = [1, 3] if normal else [0, 1, 2]
        print(f"levsha{suffix}.dds", (dst / f"levsha{suffix}.dds").stat().st_size, "bytes; mean abs error after compression", np.abs(back[..., ch] - ref[..., ch]).mean().round(2), "of 255")
