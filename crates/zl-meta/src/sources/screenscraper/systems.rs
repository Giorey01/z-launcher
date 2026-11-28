//! Which ScreenScraper system (`systemeid`) each platform of the launcher is.
//!
//! A fact of ScreenScraper's database, kept next to its parser: the numbers are the ids of its
//! `systemesListe.php`. A platform that is missing here is still looked up by digest and file
//! name, only without the hint of the system. Several of our platforms may share one system (the
//! arcade boards, the PC Engine family).

/// Platform id of the launcher and the ScreenScraper system id.
const SYSTEMS: &[(&str, u32)] = &[
    ("genesis", 1),
    ("mastersystem", 2),
    ("nes", 3),
    ("snes", 4),
    ("gb", 9),
    ("gbc", 10),
    ("virtualboy", 11),
    ("gba", 12),
    ("gc", 13),
    ("n64", 14),
    ("nds", 15),
    ("wii", 16),
    ("n3ds", 17),
    ("wiiu", 18),
    ("sega32x", 19),
    ("segacd", 20),
    ("gamegear", 21),
    ("saturn", 22),
    ("dreamcast", 23),
    ("ngp", 25),
    ("atari2600", 26),
    ("atarijaguar", 27),
    ("atarilynx", 28),
    ("3do", 29),
    ("tg16", 31),
    ("xbox", 32),
    ("xbox360", 33),
    ("atari5200", 40),
    ("atari7800", 41),
    ("atarist", 42),
    ("wonderswan", 45),
    ("wonderswancolor", 46),
    ("colecovision", 48),
    ("atomiswave", 53),
    ("naomi", 56),
    ("psx", 57),
    ("ps2", 58),
    ("ps3", 59),
    ("psp", 61),
    ("psvita", 62),
    ("amiga", 64),
    ("c64", 66),
    ("neogeocd", 70),
    ("mame", 75),
    ("fbneo", 75),
    ("cps1", 75),
    ("cps2", 75),
    ("cps3", 75),
    ("consolearcade", 75),
    ("pcarcade", 75),
    ("ngpc", 82),
    ("vectrex", 102),
    ("videopac", 104),
    ("supergrafx", 105),
    ("fds", 106),
    ("sg-1000", 109),
    ("msx", 113),
    ("tg-cd", 114),
    ("intellivision", 115),
    ("scummvm", 123),
    ("dos", 135),
    ("neogeo", 142),
    ("switch", 225),
];

/// The ScreenScraper system of a platform (canonical id), if its database has one we know.
pub fn system_id(platform: &str) -> Option<u32> {
    SYSTEMS
        .iter()
        .find(|(id, _)| *id == platform)
        .map(|(_, system)| *system)
}

/// Every platform of the table, for the tests that check it against the launcher's list.
pub fn platforms() -> impl Iterator<Item = &'static str> {
    SYSTEMS.iter().map(|(id, _)| *id)
}
