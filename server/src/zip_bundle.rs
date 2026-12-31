//! Self-contained standard ZIP (method 0 / STORE) reader & writer for full database + PDF bundles.

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut j = 0;
        while j < 8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = build_crc32_table();

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        let idx = ((crc ^ (b as u32)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
    }
    !crc
}

/// Builds a valid uncompressed (STORE) ZIP archive readable by Windows Explorer, 7-Zip, and unzip.
pub fn build_zip_archive(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    if entries.len() > u16::MAX as usize {
        return Err("Too many files for ZIP archive.".into());
    }

    let mut out = Vec::new();
    let mut central_dir = Vec::new();
    let (dos_time, dos_date) = current_dos_datetime();

    for &(raw_name, data) in entries {
        let name = raw_name.trim_start_matches('/').replace('\\', "/");
        let name_bytes = name.as_bytes();
        if name_bytes.len() > u16::MAX as usize {
            return Err(format!("Filename '{}' too long for ZIP.", name));
        }
        if data.len() > u32::MAX as usize {
            return Err(format!("File '{}' exceeds 4 GiB ZIP limit.", name));
        }

        let offset = out.len() as u32;
        let sum = crc32(data);
        let size = data.len() as u32;
        let name_len = name_bytes.len() as u16;

        // Local file header
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&0u16.to_le_bytes()); // method 0 = STORE
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&sum.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central_dir.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central_dir.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central_dir.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central_dir.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // STORE
        central_dir.extend_from_slice(&dos_time.to_le_bytes());
        central_dir.extend_from_slice(&dos_date.to_le_bytes());
        central_dir.extend_from_slice(&sum.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&name_len.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central_dir.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central_dir.extend_from_slice(&offset.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central_dir.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central_dir);

    // End of Central Directory Record
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    Ok(out)
}

/// Extracts uncompressed (STORE) entries from a ZIP archive via End of Central Directory scan.
pub fn extract_zip_archive(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if data.len() < 22 {
        return Err("ZIP backup file is truncated or empty.".into());
    }
    let min_eocd = data.len().saturating_sub(22 + 65535);
    let eocd_pos = (min_eocd..=data.len() - 22)
        .rev()
        .find(|&pos| data[pos..pos + 4] == [0x50, 0x4B, 0x05, 0x06])
        .ok_or_else(|| "Invalid ZIP archive: End of Central Directory not found.".to_string())?;

    let total_entries = read_u16(data, eocd_pos + 10)? as usize;
    let cd_size = read_u32(data, eocd_pos + 12)? as usize;
    let cd_offset = read_u32(data, eocd_pos + 16)? as usize;
    if cd_offset + cd_size > data.len() {
        return Err("Invalid ZIP archive: central directory out of bounds.".into());
    }

    const MAX_ENTRY_UNCOMPRESSED_BYTES: usize = 256 * 1024 * 1024;
    const MAX_TOTAL_UNCOMPRESSED_BYTES: usize = 512 * 1024 * 1024;

    let mut pos = cd_offset;
    let mut total_uncompressed: usize = 0;
    let mut result = Vec::with_capacity(total_entries);
    for _ in 0..total_entries {
        if pos + 46 > data.len() || data[pos..pos + 4] != [0x50, 0x4B, 0x01, 0x02] {
            return Err("Invalid ZIP central directory entry.".into());
        }
        let method = read_u16(data, pos + 10)?;
        let expected_crc = read_u32(data, pos + 16)?;
        let comp_size = read_u32(data, pos + 20)? as usize;
        let uncomp_size = read_u32(data, pos + 24)? as usize;
        let name_len = read_u16(data, pos + 28)? as usize;
        let extra_len = read_u16(data, pos + 30)? as usize;
        let comment_len = read_u16(data, pos + 32)? as usize;
        let local_offset = read_u32(data, pos + 42)? as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end + extra_len + comment_len > data.len() {
            return Err("Corrupt ZIP filename entry.".into());
        }
        let raw_name = String::from_utf8_lossy(&data[name_start..name_end]).to_string();
        pos = name_end + extra_len + comment_len;

        if raw_name.ends_with('/') {
            continue;
        }
        if method != 0 && method != 8 {
            return Err(format!(
                "ZIP entry '{}' uses unsupported compression method {}. Supported methods: STORE (0) and DEFLATE (8).",
                raw_name, method
            ));
        }
        if uncomp_size > MAX_ENTRY_UNCOMPRESSED_BYTES {
            return Err(format!(
                "ZIP entry '{}' exceeds maximum allowed size (256 MiB).",
                raw_name
            ));
        }

        if local_offset + 30 > data.len()
            || data[local_offset..local_offset + 4] != [0x50, 0x4B, 0x03, 0x04]
        {
            return Err(format!("Corrupt local header for '{}'.", raw_name));
        }
        let l_name_len = read_u16(data, local_offset + 26)? as usize;
        let l_extra_len = read_u16(data, local_offset + 28)? as usize;
        let data_start = local_offset + 30 + l_name_len + l_extra_len;
        let data_end = data_start.checked_add(comp_size).ok_or_else(|| {
            format!("Invalid compressed size for ZIP entry '{}'.", raw_name)
        })?;
        if data_end > data.len() {
            return Err(format!("Truncated data for ZIP entry '{}'.", raw_name));
        }

        let remaining_budget = MAX_TOTAL_UNCOMPRESSED_BYTES.saturating_sub(total_uncompressed);
        let entry_limit = MAX_ENTRY_UNCOMPRESSED_BYTES.min(remaining_budget);

        let raw_payload = &data[data_start..data_end];
        let payload: Vec<u8> = if method == 0 {
            if comp_size != uncomp_size {
                return Err(format!("Truncated data for ZIP entry '{}'.", raw_name));
            }
            if raw_payload.len() > entry_limit {
                return Err(format!(
                    "ZIP archive exceeds maximum allowed extracted size (512 MiB) at '{}'.",
                    raw_name
                ));
            }
            raw_payload.to_vec()
        } else {
            use flate2::read::DeflateDecoder;
            use std::io::Read;
            let decoder = DeflateDecoder::new(raw_payload);
            let mut bounded = decoder.take((entry_limit + 1) as u64);
            let mut buf = Vec::with_capacity(uncomp_size.min(entry_limit).min(16 * 1024 * 1024));
            bounded
                .read_to_end(&mut buf)
                .map_err(|e| format!("Failed decompressing ZIP entry '{}': {}", raw_name, e))?;
            if buf.len() > entry_limit {
                return Err(format!(
                    "ZIP entry '{}' exceeds maximum allowed decompressed size.",
                    raw_name
                ));
            }
            buf
        };
        total_uncompressed = total_uncompressed.saturating_add(payload.len());

        if crc32(&payload) != expected_crc {
            return Err(format!("CRC mismatch in ZIP entry '{}'.", raw_name));
        }

        let safe_name = sanitize_zip_rel_path(&raw_name);
        if !safe_name.is_empty() {
            result.push((safe_name, payload));
        }
    }

    Ok(result)
}

fn sanitize_zip_rel_path(raw: &str) -> String {
    raw.replace('\\', "/")
        .split('/')
        .filter(|seg| !seg.is_empty() && *seg != "." && *seg != "..")
        .collect::<Vec<_>>()
        .join("/")
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, String> {
    data.get(offset..offset + 2)
        .and_then(|s| s.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| "Unexpected EOF reading ZIP header.".to_string())
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    data.get(offset..offset + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| "Unexpected EOF reading ZIP header.".to_string())
}

fn current_dos_datetime() -> (u16, u16) {
    use chrono::{Datelike, Timelike};
    let now = chrono::Local::now();
    let year = (now.year().clamp(1980, 2107) - 1980) as u16;
    let month = now.month() as u16;
    let day = now.day() as u16;
    let hour = now.hour() as u16;
    let minute = now.minute() as u16;
    let sec = (now.second() / 2) as u16;
    let time = (hour << 11) | (minute << 5) | sec;
    let date = (year << 9) | (month << 5) | day;
    (time, date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_store_write_and_extract_roundtrip() {
        let db = b"SQLite format 3\0testpayloaddata";
        let pdf = b"%PDF-1.4\nsample pdf bytes";
        let txt = b"Restore instructions";
        let archive = build_zip_archive(&[
            ("wbifms.db", db),
            ("allotment_pdfs/sample.pdf", pdf),
            ("RESTORE_INSTRUCTIONS.txt", txt),
        ])
        .unwrap();
        assert!(archive.starts_with(b"PK\x03\x04"));

        let extracted = extract_zip_archive(&archive).unwrap();
        assert_eq!(extracted.len(), 3);
        assert_eq!(extracted[0], ("wbifms.db".to_string(), db.to_vec()));
        assert_eq!(
            extracted[1],
            ("allotment_pdfs/sample.pdf".to_string(), pdf.to_vec())
        );
        assert_eq!(
            extracted[2],
            ("RESTORE_INSTRUCTIONS.txt".to_string(), txt.to_vec())
        );
    }

    #[test]
    fn oversized_zip_entry_is_rejected() {
        let mut archive = build_zip_archive(&[("big.bin", b"tiny")]).unwrap();
        // Patch uncompressed size in the central directory header to > 256 MiB.
        let cd_pos = archive
            .windows(4)
            .position(|w| w == [0x50, 0x4B, 0x01, 0x02])
            .unwrap();
        let huge_size: u32 = 300 * 1024 * 1024;
        archive[cd_pos + 24..cd_pos + 28].copy_from_slice(&huge_size.to_le_bytes());
        assert!(extract_zip_archive(&archive).is_err());
    }
}
