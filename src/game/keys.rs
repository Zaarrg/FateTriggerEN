// Finding the save key and the pak key inside S1Game-Win64-Shipping.exe.
// Both move with every game update, so they are found by testing candidates:
// - save key: a 32-char UTF-16 string; right when the save's first block decrypts to `{"`
// - pak key: a 44-char base64 string; right when a pak index decrypts to the mount point `../`
use crate::formats::crypto::{self, Key};
use anyhow::{Result, bail};
use base64::Engine;

/// Searches the exe bytes for the save key.
pub fn find_save_key(exe: &[u8], ciphertext: &[u8]) -> Result<Key> {
    let Some(first) = ciphertext.get(..16) else { bail!("Save file too short.") };
    for align in 0..2 {
        let mut run = 0;
        let mut i = align;
        while i + 1 < exe.len() {
            if exe[i + 1] == 0 && is_key_char(exe[i]) {
                run += 1;
            } else {
                if run == 32 {
                    let mut key = [0u8; 32];
                    exe[i - 64..i].iter().step_by(2).zip(key.iter_mut()).for_each(|(b, k)| *k = *b);
                    if decrypts_to(&key, first, b"{\"") {
                        return Ok(key);
                    }
                }
                run = 0;
            }
            i += 2;
        }
    }
    bail!("Could not find the save key in this game version.")
}

/// Searches the exe bytes for the pak key. `index_block` is the first 16 bytes of any pak index.
pub fn find_pak_key(exe: &[u8], index_block: &[u8]) -> Result<Key> {
    let mut start = 0;
    for (i, &b) in exe.iter().enumerate() {
        if is_base64(b) {
            continue;
        }
        if i - start == 44 && exe[i - 1] == b'=' {
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&exe[start..i]) {
                if let Ok(key) = <Key>::try_from(bytes.as_slice()) {
                    let mut block = [0u8; 16];
                    block.copy_from_slice(&index_block[..16]);
                    crypto::ecb(&key, &mut block, false);
                    if block[4..7] == *b"../" && (1..512).contains(&i32::from_le_bytes(block[..4].try_into()?)) {
                        return Ok(key);
                    }
                }
            }
        }
        start = i + 1;
    }
    bail!("Could not find the pak key in this game version.")
}

fn is_key_char(b: u8) -> bool {
    (0x20..=0x7e).contains(&b)
}

fn is_base64(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')
}

fn decrypts_to(key: &Key, block: &[u8], prefix: &[u8]) -> bool {
    let mut data = [0u8; 16];
    data.copy_from_slice(block);
    crypto::ecb(key, &mut data, false);
    data.starts_with(prefix)
}
