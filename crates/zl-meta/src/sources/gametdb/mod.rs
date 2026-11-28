//! GameTDB without an account: the game databases of Wii and GameCube, Wii U, DS, 3DS and
//! PlayStation 3, matched by the game id the disc or cartridge carries (`header`, `ps3`), else by
//! an unambiguous name. The dumps are XML zips downloaded once and kept as compact indexes
//! (`cache`, `index`); the texts come in Italian when the dump has them, then the app's language,
//! then English (`entry`).

pub mod cache;
pub mod dumps;
pub mod entry;
pub mod header;
pub mod index;
pub mod parse;
pub mod ps3;
