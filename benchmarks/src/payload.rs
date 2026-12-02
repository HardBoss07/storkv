//! Key and value payload generation.

use crate::cli::Entropy;
use crate::rng::Rng;

/// Fixed key and value sizes plus a value entropy mode.
#[derive(Debug, Clone, Copy)]
pub struct PayloadProfile {
    /// Key size in bytes.
    pub key_size: usize,
    /// Value size in bytes.
    pub value_size: usize,
    /// Value entropy mode.
    pub entropy: Entropy,
}

impl PayloadProfile {
    /// Build a deterministic key from a numeric index.
    pub fn key(&self, index: u64) -> Vec<u8> {
        let digits = index.to_string();
        let mut key = vec![b'k'; self.key_size];
        let bytes = digits.as_bytes();
        if bytes.len() >= self.key_size {
            let start = bytes.len() - self.key_size;
            key.copy_from_slice(&bytes[start..]);
            return key;
        }
        let start = self.key_size - bytes.len();
        key[start..].copy_from_slice(bytes);
        key
    }

    /// Build a value with the configured size and entropy.
    pub fn value(&self, rng: &mut Rng) -> Vec<u8> {
        let mut value = vec![0u8; self.value_size];
        match self.entropy {
            Entropy::Random => rng.fill(&mut value),
            Entropy::Json => {
                let template = b"{\"id\":\"bench\",\"payload\":\"";
                let copy = value.len().min(template.len());
                value[..copy].copy_from_slice(&template[..copy]);
                for byte in value.iter_mut().skip(copy) {
                    *byte = if *byte == 0 { b'a' } else { *byte };
                }
                if let Some(last) = value.last_mut() {
                    *last = b'}';
                }
            }
        }
        value
    }
}
