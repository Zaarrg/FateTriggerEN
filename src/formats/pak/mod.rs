// UE pak files: reading the game's paks and writing the translation override pak.
mod read;
mod write;

pub use read::{Pak, read_footer};
pub use write::write;

const MAGIC: u32 = 0x5A6F12E1;
/// Encryption GUID, encrypted flag, magic, version, index offset/size, index hash, 5 compression names.
const FOOTER_LEN: u64 = 16 + 1 + 4 + 4 + 8 + 8 + 20 + 5 * 32;

#[derive(Clone)]
pub struct Footer {
    pub encrypted_index: bool,
    pub version: i32,
    pub index_offset: u64,
    pub index_size: u64,
    /// The 5 x 32-byte compression method names, copied into written paks.
    pub compression: Vec<u8>,
    /// First 16 bytes of the (encrypted) index, used to test pak key candidates.
    pub first_block: [u8; 16],
}

impl Footer {
    /// Name of a 1-based compression method index.
    pub fn compression(&self, method: u32) -> String {
        let start = (method as usize - 1) * 32;
        let name = self.compression.get(start..start + 32).unwrap_or_default();
        String::from_utf8_lossy(name).trim_end_matches('\0').to_string()
    }
}
