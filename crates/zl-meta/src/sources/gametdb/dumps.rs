//! Which GameTDB dump describes each platform of the launcher.
//!
//! A fact of the GameTDB layout, kept next to its parser: five XML dumps, each zipped as
//! `<name>.zip` with one `<name>.xml` inside. `wiitdb` holds the Wii and the GameCube together.

use zl_config::gametdb as cfg;

/// One of the five dumps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dump {
    /// Wii and GameCube (`wiitdb`), ids of six characters.
    Wii,
    /// Wii U (`wiiutdb`), ids of six characters (product code and publisher).
    WiiU,
    /// Nintendo DS (`dstdb`), ids of four characters.
    Ds,
    /// Nintendo 3DS (`3dstdb`), ids of four characters.
    N3ds,
    /// PlayStation 3 (`ps3tdb`), serials of nine characters.
    Ps3,
}

impl Dump {
    /// Every dump.
    pub const ALL: [Dump; 5] = [Dump::Wii, Dump::WiiU, Dump::Ds, Dump::N3ds, Dump::Ps3];

    /// The dump that describes a platform id of the launcher, `None` when GameTDB has none.
    pub fn of_platform(platform: &str) -> Option<Dump> {
        match platform {
            "gc" | "wii" => Some(Dump::Wii),
            "wiiu" => Some(Dump::WiiU),
            "nds" => Some(Dump::Ds),
            "n3ds" => Some(Dump::N3ds),
            "ps3" => Some(Dump::Ps3),
            _ => None,
        }
    }

    /// The name of the dump, also the stem of its zip, its XML and its index file.
    pub fn stem(self) -> &'static str {
        match self {
            Dump::Wii => "wiitdb",
            Dump::WiiU => "wiiutdb",
            Dump::Ds => "dstdb",
            Dump::N3ds => "3dstdb",
            Dump::Ps3 => "ps3tdb",
        }
    }

    /// The address of the zip.
    pub fn url(self) -> String {
        format!("{}/{}.zip", cfg::GAMETDB_BASE, self.stem())
    }
}
