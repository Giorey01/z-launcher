#!/usr/bin/env python3
"""Regenerates fixtures/achievements/disc/: a tiny PlayStation disc (cue sheet and a raw image of
2048-byte sectors) and disc.json with the RetroAchievements hash of it.

The expected hash is worked out here with Python's hashlib from the rule rcheevos documents for
PlayStation discs (the MD5 of the boot executable's name followed by its content; with no
SYSTEM.CNF the boot file is PSX.EXE), so the Rust tests check zl-achievements against an
independent computation. The archives (zip, 7z, RAR) that hold the disc are written by the tests.
Run from the repo root.
"""
import hashlib
import json
import os
import struct

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "achievements", "disc")
SECTOR = 2048
EXE_SECTOR = 19
ROOT_SECTOR = 18
EXE_SIZE = 3000


def both(value):
    """A number as ISO 9660 writes it: little endian, then big endian."""
    return struct.pack("<I", value) + struct.pack(">I", value)


def record(name, sector, size, flags):
    """A directory record (names padded to an even length)."""
    raw = name.encode()
    length = 33 + len(raw)
    length += length % 2
    rec = bytearray(length)
    rec[0] = length
    rec[2:10] = both(sector)
    rec[10:18] = both(size)
    rec[25] = flags
    rec[32] = len(raw)
    rec[33:33 + len(raw)] = raw
    return bytes(rec)


def main():
    """Writes the disc and its expectation."""
    exe = bytes((i * 29 + 7) % 251 for i in range(EXE_SIZE))
    image = bytearray(21 * SECTOR)
    pvd = bytearray(SECTOR)
    pvd[0] = 1
    pvd[1:6] = b"CD001"
    pvd[6] = 1
    pvd[128:132] = struct.pack("<H", SECTOR) + struct.pack(">H", SECTOR)
    pvd[156:156 + 34] = record("\0", ROOT_SECTOR, SECTOR, 2)[:34]
    image[16 * SECTOR:17 * SECTOR] = pvd
    root = record("PSX.EXE;1", EXE_SECTOR, EXE_SIZE, 0)
    image[ROOT_SECTOR * SECTOR:ROOT_SECTOR * SECTOR + len(root)] = root
    image[EXE_SECTOR * SECTOR:EXE_SECTOR * SECTOR + EXE_SIZE] = exe
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "psx.bin"), "wb") as f:
        f.write(image)
    with open(os.path.join(OUT, "psx.cue"), "w") as f:
        f.write('FILE "psx.bin" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\n')
    expect = hashlib.md5(b"PSX.EXE" + exe).hexdigest()
    with open(os.path.join(OUT, "disc.json"), "w") as f:
        json.dump({"platform": "psx", "console": 12, "cue": "psx.cue", "expect": expect}, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
