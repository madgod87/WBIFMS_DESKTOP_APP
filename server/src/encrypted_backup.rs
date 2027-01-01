//! Opt-in authenticated password-encrypted backup format (`.wbenc`):
//! - **Current write format (`WBENC2\0\0`)**:
//!   - Magic: `WBENC2\0\0` (8 bytes)
//!   - Salt: 16 bytes (OS CSPRNG via `getrandom`)
//!   - Nonce: 12 bytes (OS CSPRNG via `getrandom`)
//!   - Key derivation: PBKDF2-HMAC-SHA256 (600,000 rounds) -> 32-byte AES-256 key
//!   - Cipher: AES-256-GCM AEAD (ciphertext + 16-byte authentication tag)
//! - **Legacy read-only format (`WBENC1\0\0`)**:
//!   - Supported strictly for decrypting older backups created before v1.4.15.

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use sha2::{Digest, Sha256};

const MAGIC_V1: &[u8; 8] = b"WBENC1\0\0";
const MAGIC_V2: &[u8; 8] = b"WBENC2\0\0";
const PBKDF2_ROUNDS_V1: u32 = 50_000;
const PBKDF2_ROUNDS_V2: u32 = 600_000;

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

pub(crate) fn pbkdf2_block(password: &[u8], salt: &[u8], rounds: u32, block_index: u32) -> [u8; 32] {
    let mut seed = Vec::with_capacity(salt.len() + 4);
    seed.extend_from_slice(salt);
    seed.extend_from_slice(&block_index.to_be_bytes());
    let mut u = hmac_sha256(password, &seed);
    let mut acc = u;
    for _ in 1..rounds {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            acc[i] ^= u[i];
        }
    }
    acc
}

fn os_random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf)
        .map_err(|e| format!("Failed generating cryptographically secure random bytes: {}", e))?;
    Ok(buf)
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

fn encrypt_with_rounds(plaintext: &[u8], password: &str, rounds: u32) -> Result<Vec<u8>, String> {
    if password.chars().count() < 6 {
        return Err("Backup password must be at least 6 characters long.".into());
    }
    let salt: [u8; 16] = os_random_bytes()?;
    let nonce_bytes: [u8; 12] = os_random_bytes()?;
    let key = pbkdf2_block(password.as_bytes(), &salt, rounds, 1);

    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Failed initializing AES-256-GCM cipher: {}", e))?;
    let mut aad = Vec::with_capacity(8 + 16 + 12);
    aad.extend_from_slice(MAGIC_V2);
    aad.extend_from_slice(&salt);
    aad.extend_from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|e| format!("Encryption failed: {}", e))?;

    let mut payload = Vec::with_capacity(aad.len() + ciphertext.len());
    payload.extend_from_slice(&aad);
    payload.extend_from_slice(&ciphertext);
    Ok(payload)
}

pub fn encrypt_backup(plaintext: &[u8], password: &str) -> Result<Vec<u8>, String> {
    encrypt_with_rounds(plaintext, password, PBKDF2_ROUNDS_V2)
}

fn decrypt_v2(blob: &[u8], password: &str, rounds: u32) -> Result<Vec<u8>, String> {
    // magic (8) + salt (16) + nonce (12) + gcm tag (16)
    if blob.len() < 8 + 16 + 12 + 16 {
        return Err("Encrypted backup (.wbenc) file is truncated or corrupted.".into());
    }
    let salt = &blob[8..24];
    let nonce_bytes = &blob[24..36];
    let aad = &blob[..36];
    let ciphertext = &blob[36..];

    let key = pbkdf2_block(password.as_bytes(), salt, rounds, 1);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Failed initializing AES-256-GCM cipher: {}", e))?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce_bytes),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| "Wrong password or corrupted encrypted backup file.".to_string())
}

fn decrypt_v1_legacy(blob: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if blob.len() < 8 + 16 + 16 + 32 {
        return Err("Legacy encrypted backup (.wbenc) file is truncated or corrupted.".into());
    }
    let salt = &blob[8..24];
    let nonce: [u8; 16] = blob[24..40].try_into().map_err(|_| "Invalid nonce.")?;
    let mac_offset = blob.len() - 32;
    let body = &blob[..mac_offset];
    let expected_mac = &blob[mac_offset..];
    let ciphertext = &blob[40..mac_offset];

    let enc_key = pbkdf2_block(password.as_bytes(), salt, PBKDF2_ROUNDS_V1, 1);
    let mac_key = pbkdf2_block(password.as_bytes(), salt, PBKDF2_ROUNDS_V1, 2);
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

pub fn decrypt_backup(blob: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if blob.len() < 8 {
        return Err("File is not a valid WBIFMS encrypted backup (.wbenc).".into());
    }
    if &blob[..8] == MAGIC_V2 {
        decrypt_v2(blob, password, PBKDF2_ROUNDS_V2)
    } else if &blob[..8] == MAGIC_V1 {
        decrypt_v1_legacy(blob, password)
    } else {
        Err("File is not a valid WBIFMS encrypted backup (.wbenc).".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_backup_v2_roundtrip_and_tamper_rejected() {
        let data = b"SQLite format 3\0sample_wbifms_payload_123456";
        let enc = encrypt_with_rounds(data, "StrongPass!23", 1_000).unwrap();
        assert_eq!(&enc[..8], MAGIC_V2);
        assert_ne!(&enc[36..], data);
        let dec = decrypt_v2(&enc, "StrongPass!23", 1_000).unwrap();
        assert_eq!(dec, data);
        assert!(decrypt_v2(&enc, "WrongPassword", 1_000).is_err());

        // Flip a ciphertext bit -> GCM auth must reject
        let mut tampered = enc.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(decrypt_v2(&tampered, "StrongPass!23", 1_000).is_err());
    }

    #[test]
    fn encrypted_backup_v2_random_salts_and_nonces_differ() {
        let data = b"same plaintext";
        let a = encrypt_with_rounds(data, "StrongPass!23", 1_000).unwrap();
        let b = encrypt_with_rounds(data, "StrongPass!23", 1_000).unwrap();
        assert_ne!(&a[8..24], &b[8..24]); // salt
        assert_ne!(&a[24..36], &b[24..36]); // nonce
    }

    #[test]
    fn legacy_v1_backup_can_still_be_decrypted() {
        let data = b"SQLite format 3\0legacy_backup";
        let salt = [0x11u8; 16];
        let nonce = [0x22u8; 16];
        let enc_key = pbkdf2_block(b"LegacyPass!99", &salt, PBKDF2_ROUNDS_V1, 1);
        let mac_key = pbkdf2_block(b"LegacyPass!99", &salt, PBKDF2_ROUNDS_V1, 2);
        let ct = xor_sha256_ctr(&enc_key, &nonce, data);
        let mut payload = Vec::new();
        payload.extend_from_slice(MAGIC_V1);
        payload.extend_from_slice(&salt);
        payload.extend_from_slice(&nonce);
        payload.extend_from_slice(&ct);
        let tag = hmac_sha256(&mac_key, &payload);
        payload.extend_from_slice(&tag);

        let dec = decrypt_backup(&payload, "LegacyPass!99").unwrap();
        assert_eq!(dec, data);
        assert!(decrypt_backup(&payload, "BadPass!99").is_err());
    }
}
