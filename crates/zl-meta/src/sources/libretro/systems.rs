//! Which libretro-database files describe each platform of the launcher.
//!
//! A fact of the libretro-database layout, kept next to its parser: for a platform id of
//! `data/platforms.json`, the dat files that list its games with their digests (`no-intro` for
//! cartridges, `redump` for discs; paths relative to the repository root, without `.dat`), and
//! the system name under which the per-field files (`metadat/genre/<name>.dat`, `developer`,
//! `publisher`, `releaseyear`) are published, when there are any. The field files only carry the
//! CRC32 of a game, so they are joined to the hash files by it.

/// The per-field folders of `metadat/` that are read.
pub const FIELD_FOLDERS: [&str; 4] = ["genre", "developer", "publisher", "releaseyear"];

/// A platform and where libretro-database describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct System {
    /// Platform id of the launcher.
    pub platform: &'static str,
    /// Dat files with names and digests, without the `.dat` extension.
    pub hash_dats: &'static [&'static str],
    /// Name of the per-field dat files; empty when libretro has none for this system.
    pub field_name: &'static str,
}

impl System {
    /// The name of the folder this system has in libretro-thumbnails: the name of its first
    /// digest list, without the `(Digital)` mark of the download catalogues.
    pub fn thumbnails_name(&self) -> &'static str {
        let path = self.hash_dats.first().copied().unwrap_or_default();
        let name = path.rsplit('/').next().unwrap_or_default();
        name.strip_suffix(" (Digital)").unwrap_or(name)
    }
}

/// Every platform libretro-database has a digest list for.
const SYSTEMS: &[(&str, &[&str], &str)] = &[
    ("3do", &["metadat/redump/The 3DO Company - 3DO"], ""),
    ("amiga", &["metadat/no-intro/Commodore - Amiga"], ""),
    ("amigacd32", &["metadat/redump/Commodore - CD32"], ""),
    ("arduboy", &["metadat/no-intro/Arduboy Inc - Arduboy"], ""),
    (
        "atari2600",
        &["metadat/no-intro/Atari - 2600"],
        "Atari - 2600",
    ),
    (
        "atari5200",
        &["metadat/no-intro/Atari - 5200"],
        "Atari - 5200",
    ),
    (
        "atari7800",
        &["metadat/no-intro/Atari - 7800"],
        "Atari - 7800",
    ),
    ("atari800", &["metadat/no-intro/Atari - 8-bit Family"], ""),
    (
        "atarijaguar",
        &["metadat/no-intro/Atari - Jaguar"],
        "Atari - Jaguar",
    ),
    ("atarijaguarcd", &["metadat/redump/Atari - Jaguar CD"], ""),
    (
        "atarilynx",
        &["metadat/no-intro/Atari - Lynx"],
        "Atari - Lynx",
    ),
    ("atarist", &["metadat/no-intro/Atari - ST"], ""),
    ("c64", &["metadat/no-intro/Commodore - 64"], ""),
    ("cdimono1", &["metadat/redump/Philips - CD-i"], ""),
    ("cdtv", &["metadat/redump/Commodore - CDTV"], ""),
    (
        "channelf",
        &["metadat/no-intro/Fairchild - Channel F"],
        "Fairchild - Channel F",
    ),
    (
        "colecovision",
        &["metadat/no-intro/Coleco - ColecoVision"],
        "Coleco - ColecoVision",
    ),
    (
        "dreamcast",
        &["metadat/redump/Sega - Dreamcast"],
        "Sega - Dreamcast",
    ),
    (
        "fds",
        &["metadat/no-intro/Nintendo - Family Computer Disk System"],
        "Nintendo - Family Computer Disk System",
    ),
    ("fmtowns", &["metadat/redump/Fujitsu - FM Towns"], ""),
    (
        "gamecom",
        &["metadat/no-intro/Tiger - Game.com"],
        "Tiger - Game.com",
    ),
    (
        "gamegear",
        &["metadat/no-intro/Sega - Game Gear"],
        "Sega - Game Gear",
    ),
    (
        "gb",
        &["metadat/no-intro/Nintendo - Game Boy"],
        "Nintendo - Game Boy",
    ),
    (
        "gba",
        &["metadat/no-intro/Nintendo - Game Boy Advance"],
        "Nintendo - Game Boy Advance",
    ),
    (
        "gbc",
        &["metadat/no-intro/Nintendo - Game Boy Color"],
        "Nintendo - Game Boy Color",
    ),
    ("gc", &["metadat/redump/Nintendo - GameCube"], ""),
    (
        "genesis",
        &["metadat/no-intro/Sega - Mega Drive - Genesis"],
        "Sega - Mega Drive - Genesis",
    ),
    ("gmaster", &["metadat/no-intro/Hartung - Game Master"], ""),
    (
        "intellivision",
        &["metadat/no-intro/Mattel - Intellivision"],
        "Mattel - Intellivision",
    ),
    ("j2me", &["metadat/no-intro/Mobile - J2ME"], ""),
    (
        "mastersystem",
        &["metadat/no-intro/Sega - Master System - Mark III"],
        "Sega - Master System - Mark III",
    ),
    (
        "msx",
        &[
            "metadat/no-intro/Microsoft - MSX",
            "metadat/no-intro/Microsoft - MSX2",
        ],
        "Microsoft - MSX",
    ),
    (
        "n3ds",
        &[
            "metadat/no-intro/Nintendo - Nintendo 3DS",
            "metadat/no-intro/Nintendo - New Nintendo 3DS",
        ],
        "Nintendo - Nintendo 3DS",
    ),
    (
        "n64",
        &["metadat/no-intro/Nintendo - Nintendo 64"],
        "Nintendo - Nintendo 64",
    ),
    (
        "naomi",
        &[
            "metadat/redump/Sega - Naomi",
            "metadat/redump/Sega - Naomi 2",
        ],
        "",
    ),
    (
        "nds",
        &[
            "metadat/no-intro/Nintendo - Nintendo DS",
            "metadat/no-intro/Nintendo - Nintendo DSi",
        ],
        "Nintendo - Nintendo DS",
    ),
    ("neogeocd", &["metadat/redump/SNK - Neo Geo CD"], ""),
    (
        "nes",
        &["metadat/no-intro/Nintendo - Nintendo Entertainment System"],
        "Nintendo - Nintendo Entertainment System",
    ),
    (
        "ngp",
        &["metadat/no-intro/SNK - Neo Geo Pocket"],
        "SNK - Neo Geo Pocket",
    ),
    (
        "ngpc",
        &["metadat/no-intro/SNK - Neo Geo Pocket Color"],
        "SNK - Neo Geo Pocket Color",
    ),
    (
        "odyssey2",
        &["metadat/no-intro/Magnavox - Odyssey2"],
        "Magnavox - Odyssey2",
    ),
    ("palm", &["metadat/no-intro/Mobile - Palm OS"], ""),
    ("pc98", &["metadat/redump/NEC - PC-98"], ""),
    ("pcfx", &["metadat/redump/NEC - PC-FX"], ""),
    ("plus4", &["metadat/no-intro/Commodore - Plus-4"], ""),
    (
        "pokemini",
        &["metadat/no-intro/Nintendo - Pokemon Mini"],
        "",
    ),
    ("ps2", &["metadat/redump/Sony - PlayStation 2"], ""),
    ("ps3", &["metadat/redump/Sony - PlayStation 3"], ""),
    (
        "psp",
        &[
            "metadat/no-intro/Sony - PlayStation Portable",
            "metadat/redump/Sony - PlayStation Portable",
        ],
        "Sony - PlayStation Portable",
    ),
    ("psvita", &["metadat/no-intro/Sony - PlayStation Vita"], ""),
    ("psx", &["metadat/redump/Sony - PlayStation"], ""),
    ("pv1000", &["metadat/no-intro/Casio - PV-1000"], ""),
    (
        "satellaview",
        &["metadat/no-intro/Nintendo - Satellaview"],
        "Nintendo - Satellaview",
    ),
    ("saturn", &["metadat/redump/Sega - Saturn"], ""),
    (
        "scv",
        &["metadat/no-intro/Epoch - Super Cassette Vision"],
        "Epoch - Super Cassette Vision",
    ),
    ("sega32x", &["metadat/no-intro/Sega - 32X"], "Sega - 32X"),
    ("segacd", &["metadat/redump/Sega - Mega-CD - Sega CD"], ""),
    (
        "sg-1000",
        &["metadat/no-intro/Sega - SG-1000"],
        "Sega - SG-1000",
    ),
    (
        "snes",
        &[
            "metadat/no-intro/Nintendo - Super Nintendo Entertainment System",
            "metadat/no-intro/Nintendo - Sufami Turbo",
        ],
        "Nintendo - Super Nintendo Entertainment System",
    ),
    (
        "supergrafx",
        &["metadat/no-intro/NEC - PC Engine SuperGrafx"],
        "NEC - PC Engine SuperGrafx",
    ),
    (
        "supervision",
        &["metadat/no-intro/Watara - Supervision"],
        "Watara - Supervision",
    ),
    ("supracan", &["metadat/no-intro/Funtech - Super Acan"], ""),
    ("symbian", &["metadat/no-intro/Mobile - Symbian"], ""),
    (
        "tg-cd",
        &["metadat/redump/NEC - PC Engine CD - TurboGrafx-CD"],
        "NEC - PC Engine CD - TurboGrafx-CD",
    ),
    (
        "tg16",
        &["metadat/no-intro/NEC - PC Engine - TurboGrafx 16"],
        "NEC - PC Engine - TurboGrafx 16",
    ),
    (
        "vectrex",
        &["metadat/no-intro/GCE - Vectrex"],
        "GCE - Vectrex",
    ),
    ("vic20", &["metadat/no-intro/Commodore - VIC-20"], ""),
    ("videopac", &["metadat/no-intro/Philips - Videopac+"], ""),
    (
        "virtualboy",
        &["metadat/no-intro/Nintendo - Virtual Boy"],
        "Nintendo - Virtual Boy",
    ),
    ("vsmile", &["metadat/no-intro/VTech - V.Smile"], ""),
    (
        "wii",
        &[
            "metadat/redump/Nintendo - Wii",
            "metadat/no-intro/Nintendo - Wii (Digital)",
        ],
        "",
    ),
    ("wiiu", &["metadat/no-intro/Nintendo - Wii U (Digital)"], ""),
    (
        "wonderswan",
        &["metadat/no-intro/Bandai - WonderSwan"],
        "Bandai - WonderSwan",
    ),
    (
        "wonderswancolor",
        &["metadat/no-intro/Bandai - WonderSwan Color"],
        "Bandai - WonderSwan Color",
    ),
    ("x1", &["metadat/no-intro/Sharp - X1"], ""),
    ("x68000", &["metadat/no-intro/Sharp - X68000"], ""),
    ("xbox", &["metadat/redump/Microsoft - Xbox"], ""),
    (
        "xbox360",
        &[
            "metadat/redump/Microsoft - Xbox 360",
            "metadat/no-intro/Microsoft - Xbox 360 (Digital)",
        ],
        "",
    ),
    (
        "zxspectrum",
        &["metadat/no-intro/Sinclair - ZX Spectrum +3"],
        "Sinclair - ZX Spectrum +3",
    ),
    (
        "arcadia",
        &["metadat/no-intro/Emerson - Arcadia 2001"],
        "Emerson - Arcadia 2001",
    ),
];

/// The libretro-database description of a platform (canonical id), if it has one.
pub fn system_of(platform: &str) -> Option<System> {
    SYSTEMS
        .iter()
        .find(|(id, _, _)| *id == platform)
        .map(|&(platform, hash_dats, field_name)| System {
            platform,
            hash_dats,
            field_name,
        })
}

/// Every platform id that has a description.
pub fn known_platforms() -> impl Iterator<Item = &'static str> {
    SYSTEMS.iter().map(|(id, _, _)| *id)
}
