#!/usr/bin/env python3
"""Posizioni dei salvataggi per emulatore (RF-57, RF-81): fonte dei campi `saves` di
data/emulators.json. Il formato e' in docs/spec/saves.md.

Uso:  python3 -I scripts/saves_data.py data/emulators.json   (unisce i dati, idempotente)
convert_esde.py importa `add_saves` e lo applica dopo avere composto gli emulatori.

`verified` e' vero solo dove il percorso e' stato visto su un dispositivo reale; il resto viene
dalla struttura documentata dall'emulatore e va confermato (`note`).
"""
import json
import sys


def per_game(id, label, dir, include, platforms, **kw):
    """Una posizione per gioco: i file si riconoscono dal nome del gioco o dal suo id."""
    return {"id": id, "kind": "per_game", "label": label, "dir": dir, "include": include,
            "platforms": platforms, **kw}


def shared(id, label, dir, include, platforms, **kw):
    """Una posizione condivisa (memory card, cartella intera): un solo blocco, non di un gioco."""
    return {"id": id, "kind": "shared", "label": label, "dir": dir, "include": include,
            "platforms": platforms, **kw}


APP = "{app_data}/files"

SAVES = {
    "retroarch": {
        "bases": ["{storage}/RetroArch", APP],
        "verified": True,
        "locations": [
            per_game("saves", "Saves", "saves", ["**/{stem}.srm", "**/{stem}.rtc", "**/{stem}.sav"], []),
            per_game("states", "Save states", "states", ["**/{stem}.state*"], []),
        ],
    },
    "melonds": {
        "bases": ["{storage}/Game Saves"],
        "verified": True,
        "note": "Folder chosen in the emulator's settings; the default of a device is not fixed.",
        "locations": [
            per_game("saves", "Saves", "", ["{stem}.sav"], ["nds"]),
            per_game("states", "Save states", "", ["{stem}.ml*"], ["nds"]),
        ],
    },
    "dolphin": {
        "bases": [APP],
        "verified": True,
        "locations": [
            shared("gc", "GameCube memory cards and saves", "GC", ["**/*.raw", "**/*.gci", "**/*.sav"], ["gc"]),
            shared("wii", "Wii saves", "Wii", ["title/**"], ["wii"]),
            shared("states", "Save states", "StateSaves", ["*.s*"], ["gc", "wii"]),
        ],
    },
    "eden": {
        "bases": [APP],
        "verified": True,
        "locations": [
            per_game("save", "Game save", "nand/user/save", ["**/{title_id}/**"], ["switch"]),
            shared("all-saves", "All Switch saves", "nand/user/save", [], ["switch"]),
        ],
    },
    "cemu": {
        "bases": [APP],
        "verified": True,
        "locations": [shared("save", "All Wii U saves", "mlc01/usr/save", [], ["wiiu"])],
    },
    "vita3k": {
        "bases": [APP],
        "verified": True,
        "locations": [shared("savedata", "All Vita saves", "vita/ux0/user/00/savedata", [], ["psvita"])],
    },
    "nethersx2": {
        "bases": [APP],
        "verified": True,
        "locations": [
            shared("memcards", "PS2 memory cards", "memcards", ["*.ps2", "*.mcd"], ["ps2"]),
            shared("states", "Save states", "sstates", ["*.p2s"], ["ps2"]),
        ],
    },
    "armsx2": {
        "bases": ["{storage}/Game Saves/ps2", APP],
        "verified": False,
        "note": "Same layout as the emulator it descends from; the folder may be moved in its settings.",
        "locations": [
            shared("memcards", "PS2 memory cards", "memcards", ["*.ps2", "*.mcd"], ["ps2"]),
            shared("states", "Save states", "sstates", ["*.p2s"], ["ps2"]),
        ],
    },
    "ppsspp": {
        "bases": ["{storage}/PSP"],
        "verified": False,
        "note": "The memory stick folder is chosen by the user: set it if it is not the default.",
        "locations": [
            shared("savedata", "PSP saves", "SAVEDATA", [], ["psp"]),
            shared("states", "Save states", "PPSSPP_STATE", ["*.ppst"], ["psp"]),
        ],
    },
    "lime3ds": {
        "bases": [APP],
        "verified": False,
        "note": "The user folder is chosen by the user in some builds: set it if it is not the default.",
        "locations": [
            per_game("title-save", "Game save", "sdmc/Nintendo 3DS",
                     ["*/*/title/{title_high}/{title_low}/data/**"], ["n3ds"]),
            per_game("title-states", "Save states", "states", ["{title_id}.*.cst"], ["n3ds"]),
        ],
    },
    "duckstation": {
        "bases": [APP, "{storage}/duckstation"],
        "verified": False,
        "locations": [
            shared("memcards", "PS1 memory cards", "memcards", ["*.mcd", "*.mcr"], ["psx"]),
            shared("states", "Save states", "savestates", ["*.sav"], ["psx"]),
        ],
    },
    "flycast": {
        "bases": ["{storage}/Flycast", APP],
        "verified": False,
        "locations": [shared("vmu", "Dreamcast memory units", "data", ["vmu_save_*.bin"], ["dreamcast"])],
    },
    "drastic": {
        "bases": ["{storage}/DraStic", APP],
        "verified": False,
        "locations": [
            per_game("saves", "Saves", "backup", ["{stem}.dsv"], ["nds"]),
            per_game("states", "Save states", "savestates", ["{stem}*"], ["nds"]),
        ],
    },
}

# Forks and variants that keep the layout of another emulator.
INHERIT = {
    "melonds-nightly": "melonds", "dolphin-mmjr": "dolphin", "dolphin-mmjr2": "dolphin",
    "eden-nightly": "eden", "nethersx2-turnip": "nethersx2", "nethersx2-turnip-classic": "nethersx2",
    "azahar": "lime3ds", "azaharplus": "lime3ds", "citra": "lime3ds", "citra-canary": "lime3ds",
    "citra-mmj": "lime3ds",
}


def add_saves(emulators):
    """Aggiunge `saves` agli emulatori (lista di dict) che il database ha."""
    by_id = {e["id"]: e for e in emulators}
    for emu_id, data in SAVES.items():
        if emu_id in by_id:
            by_id[emu_id]["saves"] = data
    for emu_id, parent in INHERIT.items():
        if emu_id in by_id and parent in by_id:
            by_id[emu_id]["saves"] = {"inherit": parent}


if __name__ == "__main__":
    path = sys.argv[1]
    with open(path, encoding="utf-8") as f:
        doc = json.load(f)
    add_saves(doc["emulators"])
    doc["version"] = max(doc["version"], 8)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(doc, f, indent=1, ensure_ascii=False)
        f.write("\n")
