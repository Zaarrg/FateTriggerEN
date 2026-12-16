// Little-endian reader and FString encoding shared by the pak and LocRes formats.
use anyhow::{Context, Result, ensure};

pub struct Reader<'a> {
    data: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn at(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8]> {
        let slice = self.data.get(self.pos..self.pos + len).context("Unexpected end of data")?;
        self.pos += len;
        Ok(slice)
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into()?))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into()?))
    }

    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into()?))
    }

    /// FString: positive length = 8-bit chars, negative = UTF-16 code units; both include the terminator.
    pub fn fstring(&mut self) -> Result<String> {
        let len = self.i32()?;
        ensure!(len.unsigned_abs() < 1 << 20, "Invalid string length");
        Ok(match len {
            0 => String::new(),
            1.. => String::from_utf8_lossy(&self.bytes(len as usize)?[..len as usize - 1]).into_owned(),
            _ => {
                let units: Vec<u16> = self.bytes(len.unsigned_abs() as usize * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                String::from_utf16_lossy(&units[..units.len() - 1])
            }
        })
    }
}

/// Writes an FString: ASCII as 8-bit, anything else as UTF-16.
pub fn write_fstring(out: &mut Vec<u8>, text: &str) {
    if text.is_empty() {
        out.extend(0i32.to_le_bytes());
    } else if text.is_ascii() {
        out.extend((text.len() as i32 + 1).to_le_bytes());
        out.extend(text.as_bytes());
        out.push(0);
    } else {
        let units: Vec<u16> = text.encode_utf16().collect();
        out.extend((-(units.len() as i32 + 1)).to_le_bytes());
        units.iter().for_each(|u| out.extend(u.to_le_bytes()));
        out.extend([0, 0]);
    }
}
