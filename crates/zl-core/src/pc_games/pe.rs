//! The header of a Windows executable (PE): enough to tell that a file is one and whether it is
//! 32 or 64 bit. Written from the public format description; nothing else of the file is read.
//!
//! Facts of the format used here:
//! - the file starts with `MZ` (the DOS header); the 32-bit field at offset `0x3C` is the offset
//!   of the PE header;
//! - there the bytes `PE\0\0` come first, then the COFF header, whose first field is the 16-bit
//!   machine type;
//! - the optional header follows the 20-byte COFF header and starts with a 16-bit magic:
//!   `0x10B` is PE32 (32 bit), `0x20B` is PE32+ (64 bit).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// First two bytes of the DOS header.
const DOS_MAGIC: &[u8; 2] = b"MZ";
/// Size of the part of the DOS header that holds the offset of the PE header.
const DOS_HEADER_LEN: usize = 0x40;
/// Offset, in the DOS header, of the 32-bit offset of the PE header.
const PE_OFFSET_FIELD: usize = 0x3C;
/// Signature that starts the PE header.
const PE_SIGNATURE: &[u8; 4] = b"PE\0\0";
/// Size of the COFF header that follows the signature.
const COFF_HEADER_LEN: usize = 20;
/// Bytes read at the PE header: signature, COFF header and the magic of the optional header.
const PE_READ_LEN: usize = 4 + COFF_HEADER_LEN + 2;
/// Optional header magic of a 32-bit image (PE32).
const MAGIC_PE32: u16 = 0x10B;
/// Optional header magic of a 64-bit image (PE32+).
const MAGIC_PE32_PLUS: u16 = 0x20B;
/// Machine type of x86.
const MACHINE_X86: u16 = 0x14C;
/// Machine type of x86-64.
const MACHINE_X64: u16 = 0x8664;
/// Machine type of ARM64.
const MACHINE_ARM64: u16 = 0xAA64;

/// The CPU an executable is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Machine {
    /// 32-bit x86.
    X86,
    /// 64-bit x86.
    X64,
    /// 64-bit ARM.
    Arm64,
    /// Any other machine type.
    Other,
}

impl Machine {
    /// Stable snake_case name, shared with the fixtures and the apps.
    pub fn as_str(self) -> &'static str {
        match self {
            Machine::X86 => "x86",
            Machine::X64 => "x64",
            Machine::Arm64 => "arm64",
            Machine::Other => "other",
        }
    }
}

/// What the header says about an executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeInfo {
    /// 32 or 64: the format of the image (PE32 or PE32+).
    pub bits: u8,
    /// The CPU it is built for.
    pub machine: Machine,
}

/// Reads the PE header of the file at `path`. `None` when the file cannot be read or is not a
/// PE image (no `MZ`, an offset outside the file, no `PE\0\0`, an unknown optional header magic).
pub fn read_pe_info(path: &Path) -> Option<PeInfo> {
    let mut file = File::open(path).ok()?;
    let mut dos = [0u8; DOS_HEADER_LEN];
    file.read_exact(&mut dos).ok()?;
    if !dos.starts_with(DOS_MAGIC) {
        return None;
    }
    let at = u32::from_le_bytes(dos[PE_OFFSET_FIELD..PE_OFFSET_FIELD + 4].try_into().ok()?);
    file.seek(SeekFrom::Start(u64::from(at))).ok()?;
    let mut header = [0u8; PE_READ_LEN];
    file.read_exact(&mut header).ok()?;
    parse_pe_header(&header)
}

/// Reads the signature, the machine type and the optional header magic from the bytes at the PE
/// header (`PE_READ_LEN` of them).
fn parse_pe_header(header: &[u8; PE_READ_LEN]) -> Option<PeInfo> {
    if !header.starts_with(PE_SIGNATURE) {
        return None;
    }
    let machine = u16::from_le_bytes([header[4], header[5]]);
    let magic_at = 4 + COFF_HEADER_LEN;
    let magic = u16::from_le_bytes([header[magic_at], header[magic_at + 1]]);
    let bits = match magic {
        MAGIC_PE32 => 32,
        MAGIC_PE32_PLUS => 64,
        _ => return None,
    };
    let machine = match machine {
        MACHINE_X86 => Machine::X86,
        MACHINE_X64 => Machine::X64,
        MACHINE_ARM64 => Machine::Arm64,
        _ => Machine::Other,
    };
    Some(PeInfo { bits, machine })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal image: DOS header pointing at a PE header at 0x80 with the given fields.
    fn image(machine: u16, magic: u16) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x80 + PE_READ_LEN];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[PE_OFFSET_FIELD..PE_OFFSET_FIELD + 4].copy_from_slice(&0x80u32.to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        bytes[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        let magic_at = 0x80 + 4 + COFF_HEADER_LEN;
        bytes[magic_at..magic_at + 2].copy_from_slice(&magic.to_le_bytes());
        bytes
    }

    /// Result type of the tests.
    type Res = Result<(), Box<dyn std::error::Error>>;

    /// Writes `bytes` to a temporary file and reads its header.
    fn info_of(bytes: &[u8]) -> Result<Option<PeInfo>, Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.exe");
        std::fs::write(&path, bytes)?;
        Ok(read_pe_info(&path))
    }

    /// PE32 is 32 bit and PE32+ is 64 bit, with the machine read from the COFF header.
    #[test]
    fn bitness_comes_from_the_optional_header_magic() -> Res {
        let x86 = info_of(&image(MACHINE_X86, MAGIC_PE32))?;
        let expected = PeInfo {
            bits: 32,
            machine: Machine::X86,
        };
        assert_eq!(x86, Some(expected));
        let x64 = info_of(&image(MACHINE_X64, MAGIC_PE32_PLUS))?;
        let expected = PeInfo {
            bits: 64,
            machine: Machine::X64,
        };
        assert_eq!(x64, Some(expected));
        let arm = info_of(&image(MACHINE_ARM64, MAGIC_PE32_PLUS))?;
        assert_eq!(arm.map(|i| i.machine), Some(Machine::Arm64));
        Ok(())
    }

    /// Anything that is not a PE image is refused, from a missing `MZ` to a cut file.
    #[test]
    fn broken_images_are_not_pe() -> Res {
        assert_eq!(info_of(b"hello")?, None);
        assert_eq!(
            info_of(&image(MACHINE_X86, 0x107))?,
            None,
            "ROM image magic"
        );
        let mut no_mz = image(MACHINE_X86, MAGIC_PE32);
        no_mz[0] = b'X';
        assert_eq!(info_of(&no_mz)?, None);
        let mut no_sig = image(MACHINE_X86, MAGIC_PE32);
        no_sig[0x80] = b'Q';
        assert_eq!(info_of(&no_sig)?, None);
        let cut = image(MACHINE_X86, MAGIC_PE32);
        assert_eq!(info_of(&cut[..0x85])?, None, "header cut short");
        Ok(())
    }
}
