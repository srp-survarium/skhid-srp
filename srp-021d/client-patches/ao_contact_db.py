"""Adds patch 6's two shader blobs (README.md, 6) to the 0.21d resources.db, as new files.

    python ao_contact_db.py <resources.db> <ssao_contact.ps> <ssao_contact_hq.ps>   apply
    python ao_contact_db.py <resources.db> --restore                               put the original back

The blobs are what ao_contact.sh builds; they become
shaders/sm_4_0/ssao_contact.ps/<67 underscores> and shaders/sm_4_0/ssao_contact_hq.ps/<the same>,
the pixel shaders the exe of `patch.py --ao-contact` names. No file of the game is changed or
taken away: two folders and two files are added to the file table, and 0.21d's own ssao blobs
stay where they are.

The 0.21d client mounts one archive, ../../resources.db (mount_by_config_helper::query_db
0xB2CE8): there is no patch archive to put new files in, as 0.26g's resources.db.patch_<n>. So
the file table grows in place:

    [fat_header 24][file table 7 270 952][29 zero bytes][startup.cfg 3 073][material.pairs ...]

- startup.cfg's 3 073 bytes are copied to the end of the file and its node points there; the two
  blobs follow it. The data from material.pairs on are not moved.
- The new nodes are written after the file table's last one (8-byte aligned, the archive's PC
  layout of 0.21d's own nodes: a folder and its file copied from ssao_accumulation_hq.ps's, the
  names, sizes, positions and hashes their own) and put first in shaders/sm_4_0's children;
  fat_header.num_nodes grows by 4 and buffer_size by their bytes. The table then ends before
  where startup.cfg was. A file node's hash is the engine's crc32 of its bytes (boost
  crc_optimal<32, 0x04C11DB7, 0, 0, true, false>), as in every node of the archive.
- The mount (archive_mounter::mount_fat 0x37DB4) reads buffer_size bytes after the header and
  fixes the nodes up by walking the tree from the root (recursive_fixup_node 0x3B0BB), so the
  new nodes are found as any other.

The original first 7 274 078 bytes (the header, the table and startup.cfg) are saved beside the
db first, as ao_contact_original_head.bin; --restore writes them back and cuts the file to its
original size. Anything but the known original (its table's sha256 and size) is refused, so a
db is never patched twice; to put new blobs in, --restore first.
"""

import hashlib
import os
import struct
import sys

ORIGINAL_SIZE = 3601973776
HEADER = 24
# The table of the original db: num_nodes, buffer_size, and the sha256 of its first HEAD bytes.
ORIGINAL_NODES, ORIGINAL_TABLE = 64345, 7270952
ORIGINAL_HEAD_SHA = "0715eba39f33807d6867318ddd7b8873eb4fa6a0323bbcdbc7a6b961b39aa043"
# startup.cfg, the first file of the data: its node (the class start) and its bytes.
STARTUP_NODE, STARTUP_POS, STARTUP_SIZE = 0x4F8, 7271005, 3073
HEAD = STARTUP_POS + STARTUP_SIZE                 # material.pairs, the second file, starts here
# shaders/sm_4_0 (a folder's base_node; m_first_child is 16 bytes before it) and the template
# nodes: ssao_accumulation_hq.ps (folder) and its one file.
SM_4_0 = 0x41E6C0
TEMPLATE_FOLDER, TEMPLATE_FILE = 0x4261A0, 0x426200      # class starts
PERMUTATION = b"_" * 67
FAMILIES = (b"ssao_contact.ps", b"ssao_contact_hq.ps")
SAVED = "ao_contact_original_head.bin"

FOLDER_BASE, FILE_BASE = 16, 24          # base_node within each class
NEXT, NAME = 24, 51                      # within base_node
FIRST_CHILD = -16                        # a folder's m_first_child, from its base_node


def sha(data):
    return hashlib.sha256(data).hexdigest()


def engine_crc32(data):
    """boost::crc_optimal<32, 0x04C11DB7, 0, 0, true, false>: the reflected CRC-32 from 0 with no
    final xor, its result bit-reversed."""
    table = []
    for i in range(256):
        r = i
        for _ in range(8):
            r = (r >> 1) ^ (0xEDB88320 if r & 1 else 0)
        table.append(r)
    crc = 0
    for b in data:
        crc = (crc >> 8) ^ table[(crc ^ b) & 0xFF]
    return int(f"{crc:032b}"[::-1], 2)


def u64(buf, at):
    return struct.unpack_from("<Q", buf, at)[0]


def node_bytes(table, start, base_off):
    """A node's class bytes up to its name's NUL, from its class start."""
    name = start + base_off + NAME
    return bytes(table[start:table.index(b"\0", name) + 1])


def new_node(template, base_off, name, next_node):
    node = bytearray(template[:base_off + NAME]) + name + b"\0"
    struct.pack_into("<Q", node, base_off + NEXT, next_node)
    return node


def build(head, blobs, end):
    """The new head (header + table, padded to HEAD) and the bytes to append at `end`."""
    nodes, size = struct.unpack_from("<II", head, 16)
    table = bytearray(head[HEADER:HEADER + size])
    folder_t = node_bytes(table, TEMPLATE_FOLDER, FOLDER_BASE)
    file_t = node_bytes(table, TEMPLATE_FILE, FILE_BASE)
    if not folder_t.endswith(b"ssao_accumulation_hq.ps\0") or not file_t.endswith(PERMUTATION + b"\0"):
        sys.exit("the template nodes are not ssao_accumulation_hq.ps and its file")
    if node_bytes(table, STARTUP_NODE, FILE_BASE)[FILE_BASE + NAME:] != b"startup.cfg\0":
        sys.exit("startup.cfg's node is not where it was")
    if struct.unpack_from("<IxxxxQ", table, STARTUP_NODE) != (STARTUP_SIZE, STARTUP_POS):
        sys.exit("startup.cfg is not where it was")

    appended = bytearray(head[STARTUP_POS:HEAD])
    struct.pack_into("<Q", table, STARTUP_NODE + 8, end)
    first = u64(table, SM_4_0 + FIRST_CHILD)
    for family, blob in zip(FAMILIES, blobs):
        if blob[4 + 264 * struct.unpack_from("<I", blob)[0]:][:4] != b"DXBC":
            sys.exit(f"{family.decode()}: not include records and DXBC")
        pos = end + len(appended)
        appended += blob
        table += bytes(-len(table) % 8)
        file_at = len(table)
        node = new_node(file_t, FILE_BASE, PERMUTATION, 0)
        struct.pack_into("<IxxxxQI", node, 0, len(blob), pos, engine_crc32(blob))
        table += node
        table += bytes(-len(table) % 8)
        folder_at = len(table)
        node = new_node(folder_t, FOLDER_BASE, family, first)
        struct.pack_into("<Q", node, 0, file_at + FILE_BASE)
        table += node
        first = folder_at + FOLDER_BASE
    struct.pack_into("<Q", table, SM_4_0 + FIRST_CHILD, first)
    table += bytes(-len(table) % 8)
    new_head = bytearray(head[:HEADER])
    struct.pack_into("<II", new_head, 16, nodes + 2 * len(FAMILIES), len(table))
    new_head += table
    if len(new_head) > HEAD:
        sys.exit(f"the table grew to {len(new_head)} bytes; {HEAD} fit")
    new_head += bytes(HEAD - len(new_head))
    return bytes(new_head), bytes(appended)


def original_head(db):
    with open(db, "rb") as f:
        head = f.read(HEAD)
        f.seek(0, os.SEEK_END)
        size = f.tell()
    if size != ORIGINAL_SIZE:
        return None
    nodes, table = struct.unpack_from("<II", head, 16)
    if (nodes, table) != (ORIGINAL_NODES, ORIGINAL_TABLE) or sha(head) != ORIGINAL_HEAD_SHA:
        return None
    return head


def apply(db, blob_paths):
    head = original_head(db)
    if head is None:
        sys.exit(f"{db} is not the original 0.21d resources.db (patched already? --restore first)")
    blobs = [open(p, "rb").read() for p in blob_paths]
    new_head, appended = build(head, blobs, ORIGINAL_SIZE)
    saved = os.path.join(os.path.dirname(os.path.abspath(db)), SAVED)
    with open(saved, "wb") as f:
        f.write(head)
    with open(db, "r+b") as f:
        f.seek(ORIGINAL_SIZE)
        f.write(appended)
        f.flush()
        os.fsync(f.fileno())
        f.seek(0)
        f.write(new_head)
    print(f"{db}: {', '.join(b.decode() for b in FAMILIES)} added ({len(appended)} bytes at the end); "
          f"the original head is in {saved}")


def restore(db):
    saved = os.path.join(os.path.dirname(os.path.abspath(db)), SAVED)
    head = open(saved, "rb").read()
    if len(head) != HEAD or sha(head) != ORIGINAL_HEAD_SHA:
        sys.exit(f"{saved} is not the original head")
    with open(db, "r+b") as f:
        f.write(head)
        f.truncate(ORIGINAL_SIZE)
    print(f"{db}: the original")


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[1] == "--restore":
        restore(args[0])
    elif len(args) == 3:
        apply(args[0], args[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
