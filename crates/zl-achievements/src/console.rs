//! Which RetroAchievements console a platform of the launcher hashes as (RF-53).
//!
//! The numbers are the console ids of RetroAchievements (`rc_consoles.h` in rcheevos). A
//! platform that is missing here has no achievements to match by hash.

/// Platform id and the RetroAchievements console id, sorted by platform id.
const CONSOLES: &[(&str, u32)] = &[
    ("3do", 43),
    ("amiga", 35),
    ("amstradcpc", 37),
    ("apple2", 38),
    ("arcadia", 73),
    ("arduboy", 71),
    ("atari2600", 25),
    ("atari5200", 50),
    ("atari7800", 51),
    ("atarijaguar", 17),
    ("atarijaguarcd", 77),
    ("atarilynx", 13),
    ("atarist", 36),
    ("c64", 30),
    ("cdimono1", 42),
    ("channelf", 57),
    ("colecovision", 44),
    ("cps1", 27),
    ("cps2", 27),
    ("cps3", 27),
    ("dos", 26),
    ("dreamcast", 40),
    ("fbneo", 27),
    ("fds", 7),
    ("fmtowns", 58),
    ("gameandwatch", 60),
    ("gamegear", 15),
    ("gb", 4),
    ("gba", 5),
    ("gbc", 6),
    ("gc", 16),
    ("genesis", 1),
    ("intellivision", 45),
    ("mame", 27),
    ("mastersystem", 11),
    ("megaduck", 69),
    ("msx", 29),
    ("n3ds", 62),
    ("n64", 2),
    ("nds", 18),
    ("neogeo", 27),
    ("neogeocd", 56),
    ("nes", 7),
    ("ngage", 61),
    ("ngp", 14),
    ("ngpc", 14),
    ("odyssey2", 23),
    ("oric", 32),
    ("pc88", 47),
    ("pc98", 48),
    ("pcfx", 49),
    ("pico8", 68),
    ("pokemini", 24),
    ("psp", 41),
    ("psx", 12),
    ("ps2", 21),
    ("saturn", 39),
    ("scv", 55),
    ("sega32x", 10),
    ("segacd", 9),
    ("sg-1000", 33),
    ("snes", 3),
    ("supergrafx", 8),
    ("supervision", 63),
    ("tg-cd", 76),
    ("tg16", 8),
    ("tic80", 65),
    ("to8", 66),
    ("uzebox", 80),
    ("vectrex", 46),
    ("vic20", 34),
    ("videopac", 23),
    ("virtualboy", 28),
    ("wasm4", 72),
    ("wii", 19),
    ("wiiu", 20),
    ("wonderswan", 53),
    ("wonderswancolor", 53),
    ("x1", 64),
    ("x68000", 52),
    ("xbox", 22),
    ("zx81", 31),
    ("zxspectrum", 59),
];

/// The RetroAchievements console of the platform `platform_id`, if it has one.
pub fn console_of(platform_id: &str) -> Option<u32> {
    CONSOLES
        .iter()
        .find(|(id, _)| *id == platform_id)
        .map(|(_, console)| *console)
}

/// The ids of the platforms that have a RetroAchievements console.
pub fn platforms() -> impl Iterator<Item = &'static str> {
    CONSOLES.iter().map(|(id, _)| *id)
}
