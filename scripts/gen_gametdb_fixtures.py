#!/usr/bin/env python3
"""Regenerates fixtures/gametdb/headers.json: tiny synthetic disc, cartridge and container
headers (sparse byte segments on a zero-filled buffer) with the game id each must give.

Layouts follow the public format documentation, written here independently of the Rust reader.
Run from the repo root: python3 scripts/gen_gametdb_fixtures.py
"""
import json
import os
import struct
import zlib

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "gametdb")


def seg(at, data):
    """One segment: bytes at an offset."""
    return {"at": at, "hex": data.hex()}


def disc_header(game_id, wii):
    """The first 0x20 bytes of a GameCube or Wii disc."""
    head = bytearray(0x20)
    head[0:6] = game_id.encode()
    if wii:
        head[0x18:0x1C] = bytes.fromhex("5D1C9EA3")
    else:
        head[0x1C:0x20] = bytes.fromhex("C2339F3D")
    return bytes(head)


def case(name, system, game_id, segments, size=None):
    """One fixture case; `size` pads the buffer."""
    end = max(s["at"] + len(s["hex"]) // 2 for s in segments) if segments else 0
    return {"name": name, "system": system, "id": game_id, "size": size or end, "segments": segments}


def gcz_case(name, game_id, stored, blocks=2):
    """A GCZ whose block 0 holds the start of a GameCube disc."""
    raw = disc_header(game_id, False) + bytes(0x100)
    block = raw if stored else zlib.compress(raw)
    table_at = 0x20
    data_at = table_at + blocks * 12
    first = (1 << 63 if stored else 0) | 0
    offsets = [first, len(block)] + [len(block)] * (blocks - 2)
    header = struct.pack("<IIQQII", 0xB10BC001, 1, len(block), len(raw) * blocks, len(raw), blocks)
    table = b"".join(struct.pack("<Q", o) for o in offsets[:blocks])
    return case(name, "disc", game_id, [seg(0, header), seg(table_at, table), seg(data_at, block)])


def sfo(title_id):
    """A PARAM.SFO with a TITLE and a TITLE_ID."""
    entries = [("TITLE", b"Some Game\0"), ("TITLE_ID", title_id.encode() + b"\0")]
    keys = b"".join(k.encode() + b"\0" for k, _ in entries)
    key_start = 20 + 16 * len(entries)
    data_start = key_start + len(keys)
    data_start += (-data_start) % 4
    index, key_at, data_at, blob = b"", 0, 0, b""
    for key, value in entries:
        index += struct.pack("<HHIII", key_at, 0x0204, len(value), len(value), data_at)
        key_at += len(key) + 1
        data_at += len(value)
        blob += value
    head = struct.pack("<4sIIII", b"\0PSF", 0x101, key_start, data_start, len(entries))
    return head + index + keys + bytes(data_start - key_start - len(keys)) + blob


def iso_record(name, extent, size, is_dir):
    """An ISO 9660 directory record."""
    ident = name.encode()
    length = 33 + len(ident)
    length += length % 2
    rec = bytearray(length)
    rec[0] = length
    rec[2:6] = struct.pack("<I", extent)
    rec[10:14] = struct.pack("<I", size)
    rec[25] = 2 if is_dir else 0
    rec[32] = len(ident)
    rec[33:33 + len(ident)] = ident
    return bytes(rec)


def ps3_iso(title_id):
    """A PS3 ISO: PVD at sector 16, root at 17, PS3_GAME at 18, PARAM.SFO at 19."""
    param = sfo(title_id)
    pvd = bytearray(190)
    pvd[0] = 1
    pvd[1:6] = b"CD001"
    pvd[156:190] = iso_record("\0", 17, 2048, True)[:34].ljust(34, b"\0")
    return case("ps3 iso", "ps3", title_id, [
        seg(16 * 2048, bytes(pvd)),
        seg(17 * 2048, iso_record("PS3_GAME", 18, 2048, True) + iso_record("OTHER", 20, 2048, True)),
        seg(18 * 2048, iso_record("PARAM.SFO;1", 19, len(param), False)),
        seg(19 * 2048, param),
    ])


def nds_header(code, logo=True):
    """A DS header: title, game code at 0x0C, logo checksum at 0x15C."""
    head = bytearray(0x200)
    head[0:12] = b"TESTGAME".ljust(12, b"\0")
    head[0x0C:0x10] = code.encode()
    if logo:
        head[0x15C:0x15E] = bytes.fromhex("56CF")
    return bytes(head)


def ncch(code, at=0):
    """An NCCH header's magic and product code placed at `at`."""
    return [seg(at + 0x100, b"NCCH"), seg(at + 0x150, f"CTR-P-{code}".encode())]


def cases():
    """Every case."""
    out = []
    out.append(case("wii iso", "disc", "RMGE01", [seg(0, disc_header("RMGE01", True))]))
    out.append(case("gamecube iso", "disc", "GALE01", [seg(0, disc_header("GALE01", False))]))
    out.append(case("iso without disc magic", "disc", None, [seg(0, b"RMGE01" + bytes(0x40))]))
    out.append(case("iso with an unprintable id", "disc", None, [seg(0, disc_header("RMG\x01\x0201", True))]))
    out.append(case("too short", "disc", None, [seg(0, b"RMGE01")]))
    out.append(case("ciso", "disc", "RSBP01", [seg(0, b"CISO"), seg(4, struct.pack("<I", 0x200000)), seg(8, b"\x01"), seg(0x8000, disc_header("RSBP01", True))]))
    out.append(case("ciso without the first block", "disc", None, [seg(0, b"CISO"), seg(0x8000, disc_header("RSBP01", True))]))
    out.append(case("wbfs 512-byte sectors", "disc", "SB4E41", [seg(0, b"WBFS"), seg(4, struct.pack(">I", 1000)), seg(8, bytes([9, 15])), seg(12, b"\x01"), seg(512, disc_header("SB4E41", True))]))
    out.append(case("wbfs 2048-byte sectors", "disc", "RMCP01", [seg(0, b"WBFS"), seg(8, bytes([11, 15])), seg(12, b"\x01"), seg(2048, disc_header("RMCP01", True))]))
    out.append(case("wbfs with an empty slot", "disc", None, [seg(0, b"WBFS"), seg(8, bytes([9, 15])), seg(512, disc_header("RMCP01", True))]))
    out.append(case("wbfs with a bad sector size", "disc", None, [seg(0, b"WBFS"), seg(8, bytes([20, 15])), seg(12, b"\x01"), seg(1 << 20, disc_header("RMCP01", True))]))
    out.append(gcz_case("gcz deflated", "GM4E01", False))
    out.append(gcz_case("gcz stored", "GZLP01", True))
    out.append(gcz_case("gcz single block", "GALJ01", False, blocks=1))
    out.append(case("rvz", "disc", "RZDP01", [seg(0, b"RVZ\x01"), seg(0x58, disc_header("RZDP01", True))]))
    out.append(case("wia", "disc", "G8ME01", [seg(0, b"WIA\x01"), seg(0x58, disc_header("G8ME01", False))]))
    out.append(case("rvz without a disc header", "disc", None, [seg(0, b"RVZ\x01"), seg(0x58, bytes(0x20))]))
    out.append(case("nds", "ds", "ADME", [seg(0, nds_header("ADME"))]))
    out.append(case("nds without the logo checksum", "ds", None, [seg(0, nds_header("ADME", logo=False))]))
    out.append(case("nds with a blank code", "ds", None, [seg(0, nds_header("\0\0\0\0"))]))
    out.append(case("3ds cartridge image", "n3ds", "AXCE", [seg(0x100, b"NCSD"), seg(0x120, struct.pack("<I", 0x20))] + ncch("AXCE", 0x4000), size=0x4200))
    out.append(case("3ds cxi", "n3ds", "BPRJ", ncch("BPRJ"), size=0x200))
    out.append(case("3ds ncsd without an ncch", "n3ds", None, [seg(0x100, b"NCSD"), seg(0x120, struct.pack("<I", 0x20)), seg(0x4000, bytes(0x200))]))
    out.append(case("3ds cia", "n3ds", None, [seg(0, struct.pack("<IHHIIIIQ", 0x2020, 0, 0, 0xA00, 0x350, 0xB34, 0, 0x1000))]))
    out.append(case("wii u disc", "wiiu", "ASBE", [seg(0, b"WUP-P-ASBE")]))
    out.append(case("wii u eshop product code", "wiiu", "ALAP", [seg(0, b"WUP-N-ALAP")]))
    out.append(case("wii u not a disc", "wiiu", None, [seg(0, b"WUX0" + bytes(16))]))
    out.append(ps3_iso("BLES01234"))
    out.append(case("ps3 iso without ps3 game", "ps3", None, [seg(16 * 2048, b"\x01CD001" + bytes(184)), seg(17 * 2048, bytes(2048))]))
    return out


def main():
    """Writes the fixture."""
    os.makedirs(OUT, exist_ok=True)
    data = {
        "cases": cases(),
        "sfo": [
            {"name": "sfo", "hex": sfo("BCUS98123").hex(), "id": "BCUS98123"},
            {"name": "sfo with another magic", "hex": b"\0PSG".hex() + sfo("X").hex()[8:], "id": None},
            {"name": "truncated sfo", "hex": sfo("BLUS30001").hex()[:60], "id": None},
        ],
        "meta_xml": [
            {
                "name": "installed title",
                "xml": '<?xml version="1.0"?><menu><title_id type="hexBinary" length="8">0005000010101D00</title_id>'
                       '<product_code type="string" length="10">WUP-P-ASBE</product_code>'
                       '<company_code type="string" length="4">0041</company_code></menu>',
                "id": "ASBE41",
            },
            {"name": "no company", "xml": "<menu><product_code>WUP-P-ASBE</product_code></menu>", "id": None},
            {"name": "bad code", "xml": "<menu><product_code>nope</product_code><company_code>0001</company_code></menu>", "id": None},
        ],
        "names": [
            {"name": "Uncharted 3 [BCES01175].iso", "serial": "BCES01175"},
            {"name": "God of War III BLUS30001.ps3", "serial": "BLUS30001"},
            {"name": "Plain Game.iso", "serial": None},
            {"name": "Game 12345.iso", "serial": None},
            {"name": "xBLES012345.iso", "serial": None},
        ],
    }
    with open(os.path.join(OUT, "headers.json"), "w", encoding="utf-8") as f:
        json.dump(data, f, indent=1)
        f.write("\n")


if __name__ == "__main__":
    main()
