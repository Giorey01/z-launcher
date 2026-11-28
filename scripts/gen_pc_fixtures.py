#!/usr/bin/env python3
"""Regenerates fixtures/pc_games/folders/: game folders with tiny Windows executables.

Each "executable" is only a DOS header, a PE signature, a COFF header and the first bytes of the
optional header (about 200 bytes): enough for the header reader of the core, not runnable. They
are made from the public PE format description (the `MZ` header whose offset 0x3C points at
`PE\\0\\0`, a COFF header starting with the machine type, an optional header starting with the
magic 0x10B for PE32 or 0x20B for PE32+), so no Microsoft or third-party binary is involved.
The expectations of the tests are in fixtures/pc_games/expected.json (hand-written).
Run from the repo root.
"""
import os
import shutil
import struct

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "pc_games", "folders")

MACHINE_X86 = 0x14C
MACHINE_X64 = 0x8664
MAGIC_PE32 = 0x10B
MAGIC_PE32_PLUS = 0x20B
PE_OFFSET = 0x80


def pe(machine, magic):
    """A minimal PE image: DOS header, PE signature, COFF header, optional header magic."""
    dos = bytearray(PE_OFFSET)
    dos[0:2] = b"MZ"
    struct.pack_into("<I", dos, 0x3C, PE_OFFSET)
    coff = struct.pack("<HHIIIHH", machine, 0, 0, 0, 0, 0xE0 if magic == MAGIC_PE32 else 0xF0, 0)
    optional = struct.pack("<H", magic) + bytes(94)
    return bytes(dos) + b"PE\0\0" + coff + optional


PE32 = pe(MACHINE_X86, MAGIC_PE32)
PE64 = pe(MACHINE_X64, MAGIC_PE32_PLUS)

# folder -> {relative file: bytes}
CASES = {
    # One game exe, an uninstaller next to it: the single candidate is Game.exe (64 bit).
    "single/Super_Meat_Boy": {"Game.exe": PE64, "unins000.exe": PE32, "data/readme.txt": b"data\n"},
    # The exe in a sub-folder, 32 bit, with a tag-like name in the folder.
    "nested/Old Game (v1.0)": {"bin/Old.exe": PE32, "bin/old.dll": b"dll\n"},
    # Two games in the folder: the user has to choose.
    "several/Two Exes": {"Game.exe": PE32, "bin/Game64.exe": PE64, "setup.exe": PE32},
    # Only installers and a redistributable: nothing to run.
    "installers_only/Setup Only": {"setup.exe": PE32, "vc_redist.x64.exe": PE64, "unins000.exe": PE32},
    # An exe that is only text: not a Windows image.
    "not_pe/Fake Game": {"Game.exe": b"this is not an executable\n"},
    # No exe at all.
    "empty/No Exe": {"readme.txt": b"nothing here\n"},
}


def main():
    """Rewrites the folders."""
    shutil.rmtree(OUT, ignore_errors=True)
    for folder, files in CASES.items():
        for rel, data in files.items():
            path = os.path.join(OUT, folder, rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)


if __name__ == "__main__":
    main()
