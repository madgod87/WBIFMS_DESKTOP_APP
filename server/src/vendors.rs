//! Vendor / Payee Master directory for autocomplete during bill entry (keeps free-text legacy names untouched).

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorRecord {
    pub id: i64,
    pub vendor_name: String,
    pub gstin: String,
    pub pan: String,
    pub bank_account: String,
    pub ifsc: String,
    pub phone: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveVendorRequest {
    pub vendor_name: String,
    #[serde(default)]
    pub gstin: String,
    #[serde(default)]
    pub pan: String,
    #[serde(default)]
    pub bank_account: String,
    #[serde(default)]
    pub ifsc: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub notes: String,
}

pub fn list_vendors(conn: &Connection) -> Result<Vec<VendorRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, vendor_name, gstin, pan, bank_account, ifsc, phone, notes, created_at
             FROM vendors ORDER BY vendor_name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VendorRecord {
                id: r.get(0)?,
                vendor_name: r.get(1)?,
                gstin: r.get(2)?,
                pan: r.get(3)?,
                bank_account: r.get(4)?,
                ifsc: r.get(5)?,
                phone: r.get(6)?,
                notes: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn upsert_vendor(conn: &Connection, req: &SaveVendorRequest) -> Result<VendorRecord, String> {
    let name = req.vendor_name.trim();
    if name.is_empty() {
        return Err("Vendor / Payee name is required.".into());
    }
    conn.execute(
        "INSERT INTO vendors (vendor_name, gstin, pan, bank_account, ifsc, phone, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(vendor_name) DO UPDATE SET
            gstin = excluded.gstin,
            pan = excluded.pan,
            bank_account = excluded.bank_account,
            ifsc = excluded.ifsc,
            phone = excluded.phone,
            notes = excluded.notes",
        params![
            name,
            req.gstin.trim().to_ascii_uppercase(),
            req.pan.trim().to_ascii_uppercase(),
            req.bank_account.trim(),
            req.ifsc.trim().to_ascii_uppercase(),
            req.phone.trim(),
            req.notes.trim(),
        ],
    )
    .map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT id, vendor_name, gstin, pan, bank_account, ifsc, phone, notes, created_at
         FROM vendors WHERE vendor_name = ?1",
        params![name],
        |r| {
            Ok(VendorRecord {
                id: r.get(0)?,
                vendor_name: r.get(1)?,
                gstin: r.get(2)?,
                pan: r.get(3)?,
                bank_account: r.get(4)?,
                ifsc: r.get(5)?,
                phone: r.get(6)?,
                notes: r.get(7)?,
                created_at: r.get(8)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn update_vendor(
    conn: &Connection,
    id: i64,
    req: &SaveVendorRequest,
) -> Result<VendorRecord, String> {
    let name = req.vendor_name.trim();
    if name.is_empty() {
        return Err("Vendor / Payee name is required.".into());
    }
    let updated = conn
        .execute(
            "UPDATE vendors
             SET vendor_name = ?1, gstin = ?2, pan = ?3, bank_account = ?4, ifsc = ?5, phone = ?6, notes = ?7
             WHERE id = ?8",
            params![
                name,
                req.gstin.trim().to_ascii_uppercase(),
                req.pan.trim().to_ascii_uppercase(),
                req.bank_account.trim(),
                req.ifsc.trim().to_ascii_uppercase(),
                req.phone.trim(),
                req.notes.trim(),
                id,
            ],
        )
        .map_err(|e| format!("Failed updating vendor: {}", e))?;
    if updated == 0 {
        return Err(format!("Vendor ID {} not found.", id));
    }
    conn.query_row(
        "SELECT id, vendor_name, gstin, pan, bank_account, ifsc, phone, notes, created_at
         FROM vendors WHERE id = ?1",
        params![id],
        |r| {
            Ok(VendorRecord {
                id: r.get(0)?,
                vendor_name: r.get(1)?,
                gstin: r.get(2)?,
                pan: r.get(3)?,
                bank_account: r.get(4)?,
                ifsc: r.get(5)?,
                phone: r.get(6)?,
                notes: r.get(7)?,
                created_at: r.get(8)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn delete_vendor(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM vendors WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
