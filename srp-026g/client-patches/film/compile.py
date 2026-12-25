"""Compiles film.hlsl (patch 634) with Windows's d3dcompiler_47.dll and writes rust/patches/src/vostok/film_shaders.rs.

    python compile.py
"""
import ctypes
import hashlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "rust" / "patches" / "src" / "vostok" / "film_shaders.rs"
SHADERS = (("WHOLE", "whole", "vs_4_0"), ("LAMP", "lamp", "ps_4_0"), ("SOFTEN", "soften", "ps_4_0"))


def method(blob, slot, kind, *args):
    table = ctypes.cast(blob, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    return ctypes.WINFUNCTYPE(kind, ctypes.c_void_p)(table[slot])(blob)


def compiled(source, entry, profile):
    d3d = ctypes.WinDLL("d3dcompiler_47.dll")
    code, errors = ctypes.c_void_p(), ctypes.c_void_p()
    optimise = 1 << 15                                  # D3DCOMPILE_OPTIMIZATION_LEVEL3
    result = d3d.D3DCompile(source, ctypes.c_size_t(len(source)), b"film.hlsl", None, None, entry.encode(),
                            profile.encode(), optimise, 0, ctypes.byref(code), ctypes.byref(errors))
    text = ctypes.string_at(method(errors, 3, ctypes.c_void_p)).decode() if errors else ""
    if result < 0 or not code:
        raise SystemExit(f"{entry}: {text}")
    if text:
        print(text)
    return ctypes.string_at(method(code, 3, ctypes.c_void_p), method(code, 4, ctypes.c_size_t))


def main():
    source = (HERE / "film.hlsl").read_bytes().replace(b"\r\n", b"\n")
    lines = ["//! The compiled shaders of patch 634: made by client-patches/film/compile.py from film.hlsl; do not edit.",
             f"//! Source SHA-256 {hashlib.sha256(source).hexdigest()}.", ""]
    for name, entry, profile in SHADERS:
        data = compiled(source, entry, profile)
        lines.append(f"pub static {name}: [u8; {len(data)}] = [")
        for at in range(0, len(data), 16):
            lines.append("    " + " ".join(f"0x{byte:02x}," for byte in data[at:at + 16]))
        lines.append("];")
        print(name, len(data))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="")


main()
