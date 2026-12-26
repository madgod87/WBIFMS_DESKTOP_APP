//! Opt-in authenticated password-encrypted backup format (`.wbenc`) built strictly
//! on the already-cached `sha2` crate (zero extra external downloads):
//! - Magic: `WBENC1\0\0` (8 bytes)
//! - Salt: 16 bytes (random via OS/time+pid entropy mixer)
//! - Nonce: 16 bytes
//! - Key derivation: iterated HMAC-SHA256 PBKDF2 (50,000 rounds) -> 32-byte enc key + 32-byte mac key
//! - Cipher: SHA-256 CTR mode XOR stream
//! - Integrity: HMAC-SHA256 encrypt-then-MAC (32 bytes appended at EOF)

use sha2::{Digest, Sha256};

const MAGIC: &[u8; 8] = b"WBENC1\0\0";
const PBKDF2_ROUNDS: u32 = 50_000;

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let mut h = Sha256::new();
        h.update(key);
        k_block[..32].copy_from_slice(&h.finalize());
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let mut out = [0u8; 32];
    out.copy_from_slice(&outer.finalize());
    out
}

fn derive_keys(password: &str, salt: &[u8; 16]) -> ([u8; 32], [u8; 32]) {
    let mut seed = Vec::with_capacity(salt.len() + 4);
    seed.extend_from_slice(salt);
    seed.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(password.as_bytes(), &seed);
    let mut t1 = u;
    for _ in 1..PBKDF2_ROUNDS {
        u = hmac_sha256(password.as_bytes(), &u);
        for i in 0..32 {
            t1[i] ^= u[i];
        }
    }
    seed[salt.len()..].copy_from_slice(&2u32.to_be_bytes());
    u = hmac_sha256(password.as_bytes(), &seed);
    let mut t2 = u;
    for _ in 1..PBKDF2_ROUNDS {
        u = hmac_sha256(password.as_bytes(), &u);
        for i in 0..32 {
            t2[i] ^= u[i];
        }
    }
    (t1, t2)
}

fn xor_sha256_ctr(enc_key: &[u8; 32], nonce: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u64 = 0;
    let mut pos = 0;
    while pos < data.len() {
        let mut h = Sha256::new();
        h.update(enc_key);
        h.update(nonce);
        h.update(counter.to_be_bytes());
        let ks = h.finalize();
        let take = (data.len() - pos).min(32);
        for i in 0..take {
            out.push(data[pos + i] ^ ks[i]);
        }
        pos += take;
        counter += 1;
    }
    out
}

fn pseudo_random_16(tag: u8) -> [u8; 16] {
    let mut h = Sha256::new();
    h.update([tag]);
    h.update(
        chrono::Local::now()
            .timestamp_nanos_opt()
            .unwrap_or(0)
            .to_le_bytes(),
    );
    h.update(std::process::id().to_le_bytes());
    if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.update(t.as_nanos().to_le_bytes());
    }
    let digest = h.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

pub fn encrypt_backup(plaintext: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if password.chars().count() < 6 {
        return Err("Backup password must be at least 6 characters long.".into());
    }
    let salt = pseudo_random_16(0xA1);
    let nonce = pseudo_random_16(0xB2);
    let (enc_key, mac_key) = derive_keys(password, &salt);
    let ciphertext = xor_sha256_ctr(&enc_key, &nonce, plaintext);

    let mut payload = Vec::with_capacity(8 + 16 + 16 + ciphertext.len() + 32);
    payload.extend_from_slice(MAGIC);
    payload.extend_from_slice(&salt);
    payload.extend_from_slice(&nonce);
    payload.extend_from_slice(&ciphertext);
    let tag = hmac_sha256(&mac_key, &payload);
    payload.extend_from_slice(&tag);
    Ok(payload)
}

pub fn decrypt_backup(blob: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if blob.len() < 8 + 16 + 16 + 32 || &blob[..8] != MAGIC {
        return Err("File is not a valid WBIFMS encrypted backup (.wbenc).".into());
    }
    let salt: [u8; 16] = blob[8..24].try_into().map_err(|_| "Invalid salt.")?;
    let nonce: [u8; 16] = blob[24..40].try_into().map_err(|_| "Invalid nonce.")?;
    let mac_offset = blob.len() - 32;
    let body = &blob[..mac_offset];
    let expected_mac = &blob[mac_offset..];
    let ciphertext = &blob[40..mac_offset];

    let (enc_key, mac_key) = derive_keys(password, &salt);
    let actual_mac = hmac_sha256(&mac_key, body);
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= actual_mac[i] ^ expected_mac[i];
    }
    if diff != 0 {
        return Err("Wrong password or corrupted encrypted backup file.".into());
    }
    Ok(xor_sha256_ctr(&enc_key, &nonce, ciphertext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_backup_roundtrip_and_wrong_password_rejected() {
        let data = b"SQLite format 3\0sample_wbifms_payload_123456";
        let enc = encrypt_backup(data, "StrongPass!23").unwrap();
        assert_ne!(&enc[40..enc.len() - 32], data);
        let dec = decrypt_backup(&enc, "StrongPass!23").unwrap();
        assert_eq!(dec, data);
        assert!(decrypt_backup(&enc, "WrongPassword").is_err());
    }
}
