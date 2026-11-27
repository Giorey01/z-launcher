//! The name HowLongToBeat gives to each of our platforms, a fact of the site's listings.

use super::platform_name;

/// Our platform ids and the name the site lists the platform under, as far as it lists it. The
/// platform only breaks ties between entries of the same name, so a spelling the site does not
/// use costs a tie-break, never a wrong match. Where
/// the site's spelling is one of the short names [`platform_name`] knows, the short name is
/// given and expanded there.
const SITE_NAMES: [(&str, &str); 48] = [
    ("3do", "3DO"),
    ("amiga", "Amiga"),
    ("atari2600", "Atari 2600"),
    ("atari5200", "Atari 5200"),
    ("atari7800", "Atari 7800"),
    ("atarijaguar", "Atari Jaguar"),
    ("atarilynx", "Atari Lynx"),
    ("c64", "Commodore 64"),
    ("colecovision", "ColecoVision"),
    ("dos", "PC"),
    ("dreamcast", "Dreamcast"),
    ("fbneo", "Arcade"),
    ("gamegear", "Game Gear"),
    ("gb", "Game Boy"),
    ("gba", "Game Boy Advance"),
    ("gbc", "Game Boy Color"),
    ("gc", "GameCube"),
    ("genesis", "Genesis"),
    ("intellivision", "Intellivision"),
    ("mame", "Arcade"),
    ("mastersystem", "Sega Master System"),
    ("n3ds", "3DS"),
    ("n64", "Nintendo 64"),
    ("nds", "DS"),
    ("neogeo", "Neo Geo"),
    ("nes", "NES"),
    ("ngp", "Neo Geo Pocket"),
    ("ngpc", "Neo Geo Pocket"),
    ("ps2", "PlayStation 2"),
    ("ps3", "PlayStation 3"),
    ("psp", "PSP"),
    ("psvita", "PlayStation Vita"),
    ("psx", "PlayStation"),
    ("saturn", "Saturn"),
    ("sega32x", "Sega 32X"),
    ("segacd", "Sega CD"),
    ("snes", "Super Nintendo"),
    ("switch", "Nintendo Switch"),
    ("tg16", "TurboGrafx-16"),
    ("virtualboy", "Virtual Boy"),
    ("wii", "Wii"),
    ("wiiu", "Wii U"),
    ("steam", "PC"),
    ("windows", "PC"),
    ("wonderswan", "WonderSwan"),
    ("xbox", "Xbox"),
    ("xbox360", "Xbox 360"),
    ("zxspectrum", "ZX Spectrum"),
];

/// The platform name to prefer when searching for a game of the platform with this id, `None`
/// when the site has no such platform (the title alone then decides).
pub fn site_platform(platform_id: &str) -> Option<String> {
    SITE_NAMES
        .iter()
        .find(|(id, _)| *id == platform_id)
        .map(|(_, short)| platform_name(short))
}
