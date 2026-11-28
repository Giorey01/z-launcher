#!/usr/bin/env python3
"""Regenerates fixtures/hash/: small synthetic ROM files and expected.json with their digests.

The digests come from Python's own hashlib and zlib, so the Rust tests check zl-hash against an
independent implementation. Needs the `7z` command for the .7z case. Run from the repo root.

`--rar-only` keeps everything else and rewrites only the RAR cases (`set.rar`, written here, and
references to the archives of `fixtures/archive/rar/` made by the official RAR): no external
program needed.
"""
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "hash")


def pattern(n, step):
    """Deterministic bytes."""
    return bytes((i * step + 3) % 256 for i in range(n))


def digests(data):
    """CRC32, MD5 and SHA1 as lower-case hex."""
    return {
        "crc32": f"{zlib.crc32(data) & 0xFFFFFFFF:08x}",
        "md5": hashlib.md5(data).hexdigest(),
        "sha1": hashlib.sha1(data).hexdigest(),
    }


def entry(name, data, header=0):
    """Expected item for content with an optional header to leave out."""
    item = {"entry": name, "size": len(data), **digests(data), "headerless": None}
    if header:
        item["headerless"] = {"header_bytes": header, **digests(data[header:])}
    return item


def chd(version, label, logical):
    """A CHD header only (the layout the parser reads), with the SHA1 of `label` as raw SHA1."""
    sha1 = hashlib.sha1(label).digest()
    layouts = {3: (120, 28, 80), 4: (108, 28, 88), 5: (124, 32, 64)}
    length, logical_at, sha_at = layouts[version]
    head = bytearray(length)
    head[0:8] = b"MComprHD"
    head[8:12] = struct.pack(">I", length)
    head[12:16] = struct.pack(">I", version)
    head[logical_at : logical_at + 8] = struct.pack(">Q", logical)
    head[sha_at : sha_at + 20] = sha1
    md5 = None
    if version == 3:
        md5 = hashlib.md5(label).digest()
        head[44:60] = md5
    return bytes(head), {
        "entry": "",
        "size": logical,
        "crc32": None,
        "md5": md5.hex() if md5 else None,
        "sha1": sha1.hex(),
        "headerless": None,
    }


def stored_rar4(files):
    """A RAR 4 archive with the files stored (method 0x30, no compression), written by hand.

    `files` is a list of (name, data) with `data` None for a folder. The names use `\\` like
    an archive made on Windows, to check they are read with `/`. Headers carry their CRC16 (the
    low half of the CRC32) and every file its CRC32, which the reader verifies.
    """
    def block(kind, flags, body):
        head = struct.pack("<BHH", kind, flags, 7 + len(body)) + body
        return struct.pack("<H", zlib.crc32(head) & 0xFFFF) + head

    out = b"Rar!\x1a\x07\x00" + block(0x73, 0, bytes(6))
    for name, data in files:
        raw = name.encode()
        payload = data or b""
        flags = 0x8000 | (0xE0 if data is None else 0)
        body = struct.pack("<IIBIIBBHI", len(payload), len(payload), 2,
                           zlib.crc32(payload) & 0xFFFFFFFF, 0x5A210000, 29, 0x30,
                           len(raw), 0x10 if data is None else 0x20) + raw
        out += block(0x74, flags, body) + payload
    return out + bytes.fromhex("c43d7b00400700")


def rar_cases(out_dir):
    """Writes set.rar and returns the expected cases of the RAR files."""
    nes = b"NES\x1a" + bytes(12) + pattern(64, 5)
    fds = b"FDS\x1a" + bytes(12) + pattern(80, 9)
    smc = bytes(512) + pattern(1024, 3)
    lnx = b"LYNX" + bytes(60) + pattern(100, 11)
    a78 = b"\x01ATARI7800" + bytes(117) + pattern(100, 13)
    plain = pattern(200, 7)
    files = [("roms\\", None), ("roms\\a.nes", nes), ("roms\\disk.fds", fds),
             ("snes\\g.smc", smc), ("lynx.lnx", lnx), ("a.a78", a78), ("b.bin", plain)]
    with open(os.path.join(out_dir, "set.rar"), "wb") as f:
        f.write(stored_rar4(files))
    items = [entry("roms/a.nes", nes, 16), entry("roms/disk.fds", fds, 16),
             entry("snes/g.smc", smc, 512), entry("lynx.lnx", lnx, 64),
             entry("a.a78", a78, 128), entry("b.bin", plain)]
    cases = [{"file": "set.rar", "container": "rar", "entries": items}]
    cases += real_rar_cases()
    return cases


def real_rar_cases():
    """Cases over the archives of fixtures/archive/rar/ (made with the official RAR 7.23).

    The content comes from the deterministic recipe next to them, and is checked against the
    SHA-256 that UnRAR printed for each file, so the digests here are independent of the reader.
    """
    base = os.path.join(OUT, "..", "archive")
    with open(os.path.join(base, "rar.json")) as f:
        known = {c["name"]: c["files"] for c in json.load(f)["cases"]}
    work = tempfile.mkdtemp()
    subprocess.run([sys.executable, "-I", os.path.join(base, "rar", "content.py"), work], check=True)
    items = []
    for dirpath, _, names in os.walk(os.path.join(work, "game")):
        for name in names:
            path = os.path.join(dirpath, name)
            with open(path, "rb") as f:
                data = f.read()
            rel = os.path.relpath(path, work).replace(os.sep, "/")
            for case in ("rar5-single", "rar5-solid-volumes"):
                assert known[case][rel] == hashlib.sha256(data).hexdigest(), (case, rel)
            items.append(entry(rel, data))
    shutil.rmtree(work)
    first = {"rar5-single": "set.rar", "rar5-solid-volumes": "set.part1.rar"}
    return [{"file": f"../archive/rar/{case}/{first[case]}", "container": "rar", "entries": items}
            for case in first]


def main():
    """Writes the files and the expected digests."""
    if "--rar-only" in sys.argv:
        with open(os.path.join(OUT, "expected.json")) as f:
            cases = [c for c in json.load(f)["cases"] if c.get("container") != "rar"]
        cases += rar_cases(OUT)
        with open(os.path.join(OUT, "expected.json"), "w") as f:
            json.dump({"cases": cases}, f, indent=2)
            f.write("\n")
        return
    shutil.rmtree(OUT, ignore_errors=True)
    os.makedirs(OUT)
    cases = []

    def put(name, data, container, items):
        with open(os.path.join(OUT, name), "wb") as f:
            f.write(data)
        cases.append({"file": name, "container": container, "entries": items})

    plain = pattern(200, 7)
    nes = b"NES\x1a" + bytes(12) + pattern(64, 5)
    smc = bytes(512) + pattern(1024, 3)
    sfc = pattern(1024, 3)
    lnx = b"LYNX" + bytes(60) + pattern(100, 11)
    a78 = b"\x01ATARI7800" + bytes(117) + pattern(100, 13)
    put("plain.bin", plain, "raw", [entry("", plain)])
    put("mario.nes", nes, "raw", [entry("", nes, 16)])
    put("game.smc", smc, "raw", [entry("", smc, 512)])
    put("game.sfc", sfc, "raw", [entry("", sfc)])
    put("game.lnx", lnx, "raw", [entry("", lnx, 64)])
    put("game.a78", a78, "raw", [entry("", a78, 128)])

    zip_path = os.path.join(OUT, "set.zip")
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("roms/", b"")
        z.writestr("roms/a.nes", nes)
        z.writestr("b.bin", plain)
    cases.append({"file": "set.zip", "container": "zip",
                  "entries": [entry("roms/a.nes", nes, 16), entry("b.bin", plain)]})

    work = tempfile.mkdtemp()
    os.makedirs(os.path.join(work, "roms"))
    with open(os.path.join(work, "roms", "a.nes"), "wb") as f:
        f.write(nes)
    with open(os.path.join(work, "b.bin"), "wb") as f:
        f.write(plain)
    subprocess.run(["7z", "a", "-bd", os.path.join(OUT, "set.7z"), "roms", "b.bin"],
                   cwd=work, check=True, stdout=subprocess.DEVNULL)
    for name, args in (("locked.zip", ["-tzip", "-psecret"]), ("locked.7z", ["-psecret", "-mhe=on"])):
        subprocess.run(["7z", "a", "-bd", *args, os.path.join(OUT, name), "b.bin"],
                       cwd=work, check=True, stdout=subprocess.DEVNULL)
        cases.append({"file": name, "error": "password"})
    shutil.rmtree(work)
    cases.append({"file": "set.7z", "container": "7z",
                  "entries": [entry("roms/a.nes", nes, 16), entry("b.bin", plain)]})

    for version in (3, 4, 5):
        data, item = chd(version, f"disc-v{version}".encode(), 700 * 1024 * 1024)
        put(f"disc-v{version}.chd", data, "chd", [item])

    with open(os.path.join(OUT, "not-a-chd.chd"), "wb") as f:
        f.write(b"this is not a CHD at all, just text")
    cases.append({"file": "not-a-chd.chd", "error": "damaged"})
    with zipfile.ZipFile(os.path.join(OUT, "empty.zip"), "w"):
        pass
    cases.append({"file": "empty.zip", "error": "empty"})

    cases += rar_cases(OUT)
    with open(os.path.join(OUT, "expected.json"), "w") as f:
        json.dump({"cases": cases}, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
