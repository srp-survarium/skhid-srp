"""The ciphers of the sign-in as their publications have them, for a check that needs a second
implementation beside srp's own: X25519 (RFC 7748), HKDF with SHA-256 (RFC 5869) and
ChaCha20-Poly1305 (RFC 8439). For checks alone: it takes no care of time or memory.

    python published_ciphers_026g.py          the publications' own examples
"""
import hashlib
import hmac
import secrets
import struct

P25519 = 2**255 - 19
A24 = 121665
BASE = bytes([9]) + bytes(31)
P1305 = 2**130 - 5


def x25519(secret, point):
    """The ladder of RFC 7748, section 5."""
    k = bytearray(secret)
    k[0] &= 248
    k[31] = k[31] & 127 | 64
    k = int.from_bytes(k, "little")
    x1 = int.from_bytes(point, "little") % 2**255 % P25519
    x2, z2, x3, z3 = 1, 0, x1, 1
    swapped = 0
    for t in reversed(range(255)):
        bit = k >> t & 1
        if bit != swapped:
            x2, x3, z2, z3 = x3, x2, z3, z2
        swapped = bit
        a, b, c, d = x2 + z2, x2 - z2, x3 + z3, x3 - z3
        aa, bb, da, cb = a * a % P25519, b * b % P25519, d * a % P25519, c * b % P25519
        e = aa - bb
        x3, z3 = (da + cb) ** 2 % P25519, x1 * (da - cb) ** 2 % P25519
        x2, z2 = aa * bb % P25519, e * (aa + A24 * e) % P25519
    if swapped:
        x2, z2 = x3, z3
    return (x2 * pow(z2, P25519 - 2, P25519) % P25519).to_bytes(32, "little")


class Key:
    """A new X25519 key."""

    def __init__(self):
        self.secret = secrets.token_bytes(32)
        self.public = x25519(self.secret, BASE)

    def exchange(self, public):
        return x25519(self.secret, public)


def hkdf(secret, salt, info, length):
    key = hmac.digest(salt, secret, hashlib.sha256)
    out = block = b""
    while len(out) < length:
        block = hmac.digest(key, block + info + bytes([len(out) // 32 + 1]), hashlib.sha256)
        out += block
    return out[:length]


def _block(key, counter, nonce):
    """ChaCha20's block of 64 bytes (RFC 8439, section 2.3)."""
    start = struct.unpack("<16I", b"expand 32-byte k" + key + struct.pack("<I", counter) + nonce)
    s = list(start)

    def quarter(a, b, c, d):
        for x, y, z, turn in ((a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)):
            s[x] = s[x] + s[y] & 0xFFFFFFFF
            mixed = s[z] ^ s[x]
            s[z] = (mixed << turn | mixed >> 32 - turn) & 0xFFFFFFFF

    for _ in range(10):
        for column in range(4):
            quarter(column, column + 4, column + 8, column + 12)
        for diagonal in range(4):
            quarter(diagonal, (diagonal + 1) % 4 + 4, (diagonal + 2) % 4 + 8, (diagonal + 3) % 4 + 12)
    return struct.pack("<16I", *(a + b & 0xFFFFFFFF for a, b in zip(s, start)))


class ChaCha20Poly1305:
    def __init__(self, key):
        self.key = key

    def _stream(self, nonce, data):
        out = b""
        for at in range(0, len(data), 64):
            piece = data[at:at + 64]
            out += bytes(a ^ b for a, b in zip(piece, _block(self.key, at // 64 + 1, nonce)))
        return out

    def _tag(self, nonce, sealed, beside):
        one_time = _block(self.key, 0, nonce)
        r = int.from_bytes(one_time[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
        padded = b"".join(part + bytes(-len(part) % 16) for part in (beside, sealed))
        padded += struct.pack("<QQ", len(beside), len(sealed))
        total = 0
        for at in range(0, len(padded), 16):
            total = (total + int.from_bytes(padded[at:at + 16] + b"\1", "little")) * r % P1305
        return (total + int.from_bytes(one_time[16:32], "little") & 2**128 - 1).to_bytes(16, "little")

    def encrypt(self, nonce, message, beside):
        sealed = self._stream(nonce, message)
        return sealed + self._tag(nonce, sealed, beside)

    def decrypt(self, nonce, body, beside):
        sealed, tag = body[:-16], body[-16:]
        assert tag == self._tag(nonce, sealed, beside), "a record that its key did not seal"
        return self._stream(nonce, sealed)


def examples():
    """The publications' own: RFC 7748 5.2, RFC 5869 A.1, RFC 8439 2.8.2."""
    of = bytes.fromhex
    assert x25519(of("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"),
                  of("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c")) \
        == of("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552")
    assert hkdf(b"\x0b" * 22, bytes(range(13)), bytes(range(0xF0, 0xFA)), 42) \
        == of("3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865")
    message = (b"Ladies and Gentlemen of the class of '99: If I could offer you "
               b"only one tip for the future, sunscreen would be it.")
    cipher, nonce, beside = ChaCha20Poly1305(bytes(range(0x80, 0xA0))), of("070000004041424344454647"), of("50515253c0c1c2c3c4c5c6c7")
    body = cipher.encrypt(nonce, message, beside)
    assert body[:16] == of("d31a8d34648e60db7b86afbc53ef7ec2") and body[-16:] == of("1ae10b594f09e26a7e902ecbd0600691")
    assert cipher.decrypt(nonce, body, beside) == message


if __name__ == "__main__":
    examples()
    print("ok: X25519, HKDF and ChaCha20-Poly1305 give the publications' examples")
