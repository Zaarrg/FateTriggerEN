// AES-256-ECB as used by the game for the save file and the pak files.
// Save files are lowercase hex text with PKCS7 padding applied twice.
use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes256, Block};
use anyhow::{Result, ensure};

pub type Key = [u8; 32];

/// Encrypts or decrypts `data` in place. Any tail shorter than a block is left untouched.
pub fn ecb(key: &Key, data: &mut [u8], encrypt: bool) {
    let cipher = Aes256::new(key.into());
    let (blocks, _) = Block::slice_as_chunks_mut(data);
    if encrypt {
        cipher.encrypt_blocks(blocks);
    } else {
        cipher.decrypt_blocks(blocks);
    }
}

pub fn from_hex(text: &str) -> Result<Vec<u8>> {
    ensure!(
        !text.is_empty() && text.len() % 32 == 0 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "Unrecognized save format."
    );
    Ok(hex::decode(text)?)
}

pub fn decode(ciphertext: &[u8], key: &Key) -> Result<String> {
    ensure!(!ciphertext.is_empty() && ciphertext.len() % 16 == 0, "Unrecognized save format.");
    let mut data = ciphertext.to_vec();
    ecb(key, &mut data, false);
    unpad(&mut data)?;
    unpad(&mut data)?;
    Ok(String::from_utf8(data)?)
}

pub fn encode(plain: &str, key: &Key) -> String {
    let mut data = plain.as_bytes().to_vec();
    pad(&mut data);
    pad(&mut data);
    ecb(key, &mut data, true);
    hex::encode(data)
}

fn pad(data: &mut Vec<u8>) {
    let padding = 16 - data.len() % 16;
    data.resize(data.len() + padding, padding as u8);
}

fn unpad(data: &mut Vec<u8>) -> Result<()> {
    let padding = *data.last().unwrap_or(&0) as usize;
    ensure!(
        data.len() % 16 == 0 && (1..=16).contains(&padding) && data[data.len() - padding..].iter().all(|&b| b as usize == padding),
        "Invalid save padding."
    );
    data.truncate(data.len() - padding);
    Ok(())
}
