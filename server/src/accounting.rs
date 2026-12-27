//! Accounting controls:
//! - Rejected bills database (audit-safe, zero impact on HOA/allotment balances)
//! - Duplicate GRN / Challan No (EMD) and Duplicate FTO No (VB-G RAM-G / WBJIT) guards
//! - Security Deposit (SD) Held vs. Refund Ledger
//! - Vendor Payment Ledger & Statutory Threshold Alerts (Sec 194C / GST TDS @ 2%)
//! - Allotment Audit History

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn r2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

fn fy_opt(fy: Option<&str>) -> Option<&str> {
    fy.map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"))
}

// ---------------------------------------------------------------------------
// 1. Rejected Bills Database
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectedBillRow {
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub bill_type: String,
    pub sanction_order_no: String,
    pub sanction_date: String,
    pub hoa_accounting: String,
    pub financial_year: String,
    pub purpose_text: String,
    pub gp_name: String,
    pub total_amount: f64,
    pub net_amount: f64,
    pub rejected_reason: String,
    pub rejected_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RejectBillRequest {
    #[serde(default)]
    pub reason: String,
}

pub fn list_rejected_bills(
    conn: &Connection,
    fy: Option<&str>,
) -> Result<Vec<RejectedBillRow>, String> {
    let mut sql = String::from(
        "SELECT
            b.bill_id, b.bill_no, b.bill_date, b.bill_type,
            b.sanction_order_no, b.sanction_date, b.hoa_accounting, b.financial_year,
            b.purpose_text, b.gp_name,
            ROUND(CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END, 2),
            ROUND((CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END)
                  - b.it_deduction - b.cess_deduction - b.cgst_deduction - b.sgst_deduction - b.sd_deduction - b.by_transfer, 2),
            COALESCE(b.rejected_reason, ''),
            COALESCE(b.rejected_at, '')
         FROM bills b
         LEFT JOIN (
             SELECT bill_id, SUM(amount) AS total_amt, COUNT(*) AS ben_count
             FROM beneficiaries GROUP BY bill_id
         ) ben ON ben.bill_id = b.bill_id
         WHERE COALESCE(b.is_rejected, 0) = 1",
    );
    let fy_val = fy_opt(fy);
    if fy_val.is_some() {
        sql.push_str(" AND b.financial_year = ?1");
    }
    sql.push_str(" ORDER BY b.rejected_at DESC, b.bill_id DESC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(RejectedBillRow {
            bill_id: r.get(0)?,
            bill_no: r.get(1)?,
            bill_date: r.get(2)?,
            bill_type: r.get(3)?,
            sanction_order_no: r.get(4)?,
            sanction_date: r.get(5)?,
            hoa_accounting: r.get(6)?,
            financial_year: r.get(7)?,
            purpose_text: r.get(8)?,
            gp_name: r.get(9)?,
            total_amount: r.get(10)?,
            net_amount: r.get(11)?,
            rejected_reason: r.get(12)?,
            rejected_at: r.get(13)?,
        })
    };
    let rows = if let Some(f) = fy_val {
        stmt.query_map(params![f], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    Ok(rows)
}

pub fn reject_bill(
    conn: &mut Connection,
    bill_id: i64,
    reason: &str,
) -> Result<RejectedBillRow, String> {
    if bill_id <= 0 {
        return Err("Invalid bill ID.".into());
    }
    let before = crate::db::get_bill_detail(conn, bill_id)?;
    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let clean_reason = reason.trim();
    conn.execute(
        "UPDATE bills SET is_rejected = 1, rejected_reason = ?1, rejected_at = ?2 WHERE bill_id = ?3",
        params![clean_reason, now_ts, bill_id],
    )
    .map_err(|e| format!("Failed rejecting bill: {}", e))?;

    let actor = crate::db::current_audit_actor();
    let _ = conn.execute(
        "INSERT INTO audit_events (event_type, entity_key, details) VALUES ('BILL_REJECTED', ?1, ?2)",
        params![
            before.bill_id.to_string(),
            serde_json::json!({
                "bill_no": before.bill_no,
                "financial_year": before.financial_year,
                "actor": actor,
                "rejected_reason": clean_reason,
                "rejected_at": now_ts,
            })
            .to_string()
        ],
    );

    list_rejected_bills(conn, None)?
        .into_iter()
        .find(|r| r.bill_id == bill_id)
        .ok_or_else(|| "Rejected bill not found after update.".into())
}

pub fn restore_rejected_bill(conn: &mut Connection, bill_id: i64) -> Result<(), String> {
    if bill_id <= 0 {
        return Err("Invalid bill ID.".into());
    }
    let before: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT bill_no, financial_year, COALESCE(rejected_reason, ''), COALESCE(rejected_at, '')
             FROM bills WHERE bill_id = ?1",
            params![bill_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();
    let Some((bill_no, fy, prev_reason, prev_at)) = before else {
        return Err(format!("Bill ID {} not found.", bill_id));
    };

    conn.execute(
        "UPDATE bills SET is_rejected = 0, rejected_reason = '', rejected_at = '' WHERE bill_id = ?1",
        params![bill_id],
    )
    .map_err(|e| format!("Failed restoring bill: {}", e))?;

    let actor = crate::db::current_audit_actor();
    let _ = conn.execute(
        "INSERT INTO audit_events (event_type, entity_key, details) VALUES ('BILL_RESTORED_FROM_REJECTED', ?1, ?2)",
        params![
            bill_id.to_string(),
            serde_json::json!({
                "bill_no": bill_no,
                "financial_year": fy,
                "actor": actor,
                "previous_reason": prev_reason,
                "previous_rejected_at": prev_at,
            })
            .to_string(),
        ],
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. Duplicate GRN / Challan No (EMD) & Duplicate FTO No Guards
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DuplicateCheckRequest {
    #[serde(default)]
    pub exclude_bill_id: Option<i64>,
    #[serde(default)]
    pub grn_numbers: Vec<String>,
    #[serde(default)]
    pub challan_nos: Vec<String>,
    #[serde(default)]
    pub fto_nos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateCheckHit {
    pub kind: String, // "GRN" | "CHALLAN" | "FTO"
    pub value: String,
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub financial_year: String,
    pub amount: f64,
}

pub fn check_bill_duplicates(
    conn: &Connection,
    req: &DuplicateCheckRequest,
) -> Result<Vec<DuplicateCheckHit>, String> {
    let excl = req.exclude_bill_id.unwrap_or(-1);
    let mut hits: Vec<DuplicateCheckHit> = Vec::new();

    for raw in &req.grn_numbers {
        let v = raw.trim();
        if v.is_empty() {
            continue;
        }
        let mut stmt = conn
            .prepare(
                "SELECT bn.grn_number, b.bill_id, b.bill_no, b.bill_date, b.financial_year, bn.amount
                 FROM beneficiaries bn
                 JOIN bills b ON b.bill_id = bn.bill_id
                 WHERE COALESCE(b.is_rejected, 0) = 0
                   AND b.bill_id != ?1
                   AND UPPER(TRIM(bn.grn_number)) = UPPER(?2)",
            )
            .map_err(|e| e.to_string())?;
        let found = stmt
            .query_map(params![excl, v], |r| {
                Ok(DuplicateCheckHit {
                    kind: "GRN".into(),
                    value: r.get(0)?,
                    bill_id: r.get(1)?,
                    bill_no: r.get(2)?,
                    bill_date: r.get(3)?,
                    financial_year: r.get(4)?,
                    amount: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten();
        hits.extend(found);
    }

    for raw in &req.challan_nos {
        let v = raw.trim();
        if v.is_empty() {
            continue;
        }
        let mut stmt = conn
            .prepare(
                "SELECT bn.challan_no, b.bill_id, b.bill_no, b.bill_date, b.financial_year, bn.amount
                 FROM beneficiaries bn
                 JOIN bills b ON b.bill_id = bn.bill_id
                 WHERE COALESCE(b.is_rejected, 0) = 0
                   AND b.bill_id != ?1
                   AND UPPER(TRIM(bn.challan_no)) = UPPER(?2)",
            )
            .map_err(|e| e.to_string())?;
        let found = stmt
            .query_map(params![excl, v], |r| {
                Ok(DuplicateCheckHit {
                    kind: "CHALLAN".into(),
                    value: r.get(0)?,
                    bill_id: r.get(1)?,
                    bill_no: r.get(2)?,
                    bill_date: r.get(3)?,
                    financial_year: r.get(4)?,
                    amount: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten();
        hits.extend(found);
    }

    for raw in &req.fto_nos {
        let v = raw.trim();
        if v.is_empty() {
            continue;
        }
        let mut stmt = conn
            .prepare(
                "SELECT f.fto_no, b.bill_id, b.bill_no, b.bill_date, b.financial_year, f.fto_amount
                 FROM bill_ftos f
                 JOIN bills b ON b.bill_id = f.bill_id
                 WHERE COALESCE(b.is_rejected, 0) = 0
                   AND b.bill_id != ?1
                   AND UPPER(TRIM(f.fto_no)) = UPPER(?2)",
            )
            .map_err(|e| e.to_string())?;
        let found = stmt
            .query_map(params![excl, v], |r| {
                Ok(DuplicateCheckHit {
                    kind: "FTO".into(),
                    value: r.get(0)?,
                    bill_id: r.get(1)?,
                    bill_no: r.get(2)?,
                    bill_date: r.get(3)?,
                    financial_year: r.get(4)?,
                    amount: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten();
        hits.extend(found);
    }

    Ok(hits)
}

// ---------------------------------------------------------------------------
// 3. Security Deposit (SD) Held vs. Refund Ledger
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdLedgerVendorSummary {
    pub party_name: String,
    pub sd_held: f64,
    pub sd_refunded: f64,
    pub sd_pending: f64,
    pub held_count: usize,
    pub refund_count: usize,
    pub over_refunded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdReleaseRow {
    pub id: i64,
    pub bill_id: i64,
    pub release_ref_no: String,
    pub release_date: String,
    pub released_amount: f64,
    pub remarks: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateSdReleaseRequest {
    pub bill_id: i64,
    #[serde(default)]
    pub release_ref_no: String,
    #[serde(default)]
    pub release_date: String,
    pub released_amount: f64,
    #[serde(default)]
    pub remarks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdLedgerTxnRow {
    pub direction: String, // "HELD"
    pub party_name: String,
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub financial_year: String,
    pub hoa_accounting: String,
    pub grn_number: String,
    pub challan_no: String,
    pub amount: f64,
    #[serde(default)]
    pub released_amount: f64,
    #[serde(default)]
    pub pending_amount: f64,
    #[serde(default)]
    pub age_days: i64,
    #[serde(default)]
    pub releases: Vec<SdReleaseRow>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdLedgerReport {
    pub financial_year: String,
    pub total_sd_held: f64,
    pub total_sd_refunded: f64,
    pub total_sd_pending: f64,
    pub over_refunded_vendors: usize,
    #[serde(default)]
    pub pending_bill_count: usize,
    pub vendors: Vec<SdLedgerVendorSummary>,
    pub transactions: Vec<SdLedgerTxnRow>,
}

pub fn report_sd_ledger(conn: &Connection, fy: Option<&str>) -> Result<SdLedgerReport, String> {
    let fy_val = fy_opt(fy);
    let mut by_party: BTreeMap<String, SdLedgerVendorSummary> = BTreeMap::new();
    let mut txns: Vec<SdLedgerTxnRow> = Vec::new();
    let today = chrono::Local::now().date_naive();

    // Load all explicit SD releases (strictly separate from Earnest Money / EMD!)
    let mut releases_by_bill: BTreeMap<i64, Vec<SdReleaseRow>> = BTreeMap::new();
    if let Ok(mut rst) = conn.prepare(
        "SELECT id, bill_id, release_ref_no, release_date, ROUND(released_amount, 2), remarks, created_at
         FROM sd_releases ORDER BY id ASC",
    ) {
        if let Ok(rows) = rst.query_map([], |r| {
            Ok(SdReleaseRow {
                id: r.get(0)?,
                bill_id: r.get(1)?,
                release_ref_no: r.get(2)?,
                release_date: r.get(3)?,
                released_amount: r.get(4)?,
                remarks: r.get(5)?,
                created_at: r.get(6)?,
            })
        }) {
            for rel in rows.flatten() {
                releases_by_bill.entry(rel.bill_id).or_default().push(rel);
            }
        }
    }

    // SD Held (deducted on active bills — strictly excludes EMD bills!)
    let mut held_sql = String::from(
        "SELECT b.bill_id, b.bill_no, b.bill_date, b.financial_year, b.hoa_accounting,
                ROUND(b.sd_deduction, 2),
                COALESCE(NULLIF(TRIM((SELECT bn.beneficiary_name FROM beneficiaries bn WHERE bn.bill_id = b.bill_id ORDER BY bn.id ASC LIMIT 1)), ''),
                         NULLIF(TRIM(b.gp_name), ''),
                         NULLIF(TRIM(b.purpose_text), ''),
                         'Unspecified Party'),
                COALESCE(b.purpose_text, '')
         FROM bills b
         WHERE COALESCE(b.is_rejected, 0) = 0 AND b.sd_deduction > 0",
    );
    if fy_val.is_some() {
        held_sql.push_str(" AND b.financial_year = ?1");
    }
    let mut st_held = conn.prepare(&held_sql).map_err(|e| e.to_string())?;
    let held_map = |r: &rusqlite::Row<'_>| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, f64>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
        ))
    };
    let held_rows: Vec<_> = if let Some(f) = fy_val {
        st_held
            .query_map(params![f], held_map)
            .map_err(|e| e.to_string())?
            .flatten()
            .collect()
    } else {
        st_held
            .query_map([], held_map)
            .map_err(|e| e.to_string())?
            .flatten()
            .collect()
    };
    for (bid, bno, bdt, bfy, hoa, amt, party, purpose) in held_rows {
        let rels = releases_by_bill.remove(&bid).unwrap_or_default();
        let rel_sum = r2(rels.iter().map(|x| x.released_amount).sum());
        let pend = r2((amt - rel_sum).max(0.0));
        let age_days = crate::allotment_pdf_matcher::parse_ddmmyyyy_naive(&bdt)
            .map(|nd| (today - nd).num_days().max(0))
            .unwrap_or(0);

        let key = party.trim().to_ascii_uppercase();
        let entry = by_party.entry(key).or_insert(SdLedgerVendorSummary {
            party_name: party.trim().to_string(),
            sd_held: 0.0,
            sd_refunded: 0.0,
            sd_pending: 0.0,
            held_count: 0,
            refund_count: 0,
            over_refunded: false,
        });
        entry.sd_held = r2(entry.sd_held + amt);
        entry.sd_refunded = r2(entry.sd_refunded + rel_sum);
        entry.sd_pending = r2((entry.sd_held - entry.sd_refunded).max(0.0));
        entry.held_count += 1;
        if !rels.is_empty() {
            entry.refund_count += rels.len();
        }
        txns.push(SdLedgerTxnRow {
            direction: "HELD".into(),
            party_name: party.trim().to_string(),
            bill_id: bid,
            bill_no: bno,
            bill_date: bdt,
            financial_year: bfy,
            hoa_accounting: hoa,
            grn_number: String::new(),
            challan_no: String::new(),
            amount: amt,
            released_amount: rel_sum,
            pending_amount: pend,
            age_days,
            releases: rels,
            note: purpose,
        });
    }

    let mut vendors: Vec<SdLedgerVendorSummary> = by_party.into_values().collect();
    vendors.sort_by(|a, b| b.sd_pending.total_cmp(&a.sd_pending).then_with(|| b.sd_held.total_cmp(&a.sd_held)));
    txns.sort_by(|a, b| b.pending_amount.total_cmp(&a.pending_amount).then_with(|| b.age_days.cmp(&a.age_days)));

    let total_sd_held = r2(vendors.iter().map(|v| v.sd_held).sum());
    let total_sd_refunded = r2(vendors.iter().map(|v| v.sd_refunded).sum());
    let total_sd_pending = r2(vendors.iter().map(|v| v.sd_pending).sum());
    let pending_bill_count = txns.iter().filter(|t| t.pending_amount > 0.01).count();

    Ok(SdLedgerReport {
        financial_year: fy_val.unwrap_or("ALL").to_string(),
        total_sd_held,
        total_sd_refunded,
        total_sd_pending,
        over_refunded_vendors: 0,
        pending_bill_count,
        vendors,
        transactions: txns,
    })
}

pub fn create_sd_release(
    conn: &mut Connection,
    req: &CreateSdReleaseRequest,
) -> Result<SdReleaseRow, String> {
    if req.bill_id <= 0 {
        return Err("Invalid bill ID.".into());
    }
    if !req.released_amount.is_finite() || req.released_amount <= 0.0 {
        return Err("Released / surrendered SD amount must be greater than ₹0.".into());
    }
    let (bill_no, fy, sd_held): (String, String, f64) = conn
        .query_row(
            "SELECT bill_no, financial_year, ROUND(sd_deduction, 2) FROM bills
             WHERE bill_id = ?1 AND COALESCE(is_rejected, 0) = 0",
            params![req.bill_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| format!("Active bill ID {} not found.", req.bill_id))?;
    if sd_held <= 0.0 {
        return Err(format!("Bill '{}' has no Security Deposit (SD) deduction.", bill_no));
    }
    let already_released: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(released_amount), 0.0) FROM sd_releases WHERE bill_id = ?1",
            params![req.bill_id],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let pending = r2(sd_held - already_released);
    if req.released_amount > pending + 0.01 {
        return Err(format!(
            "Cannot release ₹{:.2}: only ₹{:.2} SD is pending to surrender on bill '{}'.",
            req.released_amount, pending, bill_no
        ));
    }
    let amt = r2(req.released_amount);
    conn.execute(
        "INSERT INTO sd_releases (bill_id, release_ref_no, release_date, released_amount, remarks)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            req.bill_id,
            req.release_ref_no.trim(),
            req.release_date.trim(),
            amt,
            req.remarks.trim(),
        ],
    )
    .map_err(|e| format!("Failed recording SD release: {}", e))?;
    let id = conn.last_insert_rowid();
    let actor = crate::db::current_audit_actor();
    let _ = conn.execute(
        "INSERT INTO audit_events (event_type, entity_key, details) VALUES ('SD_RELEASED', ?1, ?2)",
        params![
            req.bill_id.to_string(),
            serde_json::json!({
                "bill_no": bill_no,
                "financial_year": fy,
                "actor": actor,
                "release_id": id,
                "release_ref_no": req.release_ref_no.trim(),
                "release_date": req.release_date.trim(),
                "released_amount": amt,
                "remarks": req.remarks.trim(),
            })
            .to_string()
        ],
    );
    conn.query_row(
        "SELECT id, bill_id, release_ref_no, release_date, ROUND(released_amount, 2), remarks, created_at
         FROM sd_releases WHERE id = ?1",
        params![id],
        |r| {
            Ok(SdReleaseRow {
                id: r.get(0)?,
                bill_id: r.get(1)?,
                release_ref_no: r.get(2)?,
                release_date: r.get(3)?,
                released_amount: r.get(4)?,
                remarks: r.get(5)?,
                created_at: r.get(6)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn delete_sd_release(conn: &mut Connection, release_id: i64) -> Result<(), String> {
    let meta: Option<(i64, String, String, f64)> = conn
        .query_row(
            "SELECT r.bill_id, b.bill_no, b.financial_year, r.released_amount
             FROM sd_releases r JOIN bills b ON b.bill_id = r.bill_id
             WHERE r.id = ?1",
            params![release_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();
    let Some((bill_id, bill_no, fy, amt)) = meta else {
        return Err(format!("SD release ID {} not found.", release_id));
    };
    conn.execute("DELETE FROM sd_releases WHERE id = ?1", params![release_id])
        .map_err(|e| e.to_string())?;
    let actor = crate::db::current_audit_actor();
    let _ = conn.execute(
        "INSERT INTO audit_events (event_type, entity_key, details) VALUES ('SD_RELEASE_DELETED', ?1, ?2)",
        params![
            bill_id.to_string(),
            serde_json::json!({
                "bill_no": bill_no,
                "financial_year": fy,
                "actor": actor,
                "release_id": release_id,
                "released_amount": amt,
            })
            .to_string(),
        ],
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// 4. Vendor Payment Ledger & Statutory Threshold Alerts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorPaymentSummary {
    pub vendor_name: String,
    pub bill_count: usize,
    pub total_gross: f64,
    pub max_single_bill: f64,
    pub total_it: f64,
    pub total_cgst: f64,
    pub total_sgst: f64,
    pub total_cess: f64,
    pub total_sd: f64,
    pub total_by_transfer: f64,
    pub total_net: f64,
    pub alert_194c_single: bool,  // > ₹30,000 single bill
    pub alert_194c_annual: bool,  // > ₹1,00,000 annual cumulative
    pub alert_gst_tds_2pct: bool, // > ₹2,50,000 annual cumulative
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorLedgerBillRow {
    pub bill_id: i64,
    pub bill_no: String,
    pub bill_date: String,
    pub financial_year: String,
    pub bill_type: String,
    pub hoa_accounting: String,
    pub purpose_text: String,
    pub vendor_amount: f64,
    pub bill_gross: f64,
    pub it_deduction: f64,
    pub cgst_deduction: f64,
    pub sgst_deduction: f64,
    pub cess_deduction: f64,
    pub sd_deduction: f64,
    pub by_transfer: f64,
    pub net_amount: f64,
    pub tv_no: String,
    pub tv_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorLedgerResponse {
    pub vendor_name: String,
    pub financial_year: String,
    pub summary: VendorPaymentSummary,
    pub bills: Vec<VendorLedgerBillRow>,
}

pub fn get_vendor_payment_ledger(
    conn: &Connection,
    vendor_name: &str,
    fy: Option<&str>,
) -> Result<VendorLedgerResponse, String> {
    let name = vendor_name.trim();
    if name.is_empty() {
        return Err("Vendor name is required.".into());
    }
    let fy_val = fy_opt(fy);
    let mut sql = String::from(
        "SELECT
            b.bill_id, b.bill_no, b.bill_date, b.financial_year, b.bill_type,
            b.hoa_accounting, COALESCE(b.purpose_text, ''),
            ROUND(SUM(bn.amount), 2),
            ROUND((SELECT SUM(x.amount) FROM beneficiaries x WHERE x.bill_id = b.bill_id), 2),
            ROUND(b.it_deduction, 2), ROUND(b.cgst_deduction, 2), ROUND(b.sgst_deduction, 2),
            ROUND(b.cess_deduction, 2), ROUND(b.sd_deduction, 2), ROUND(b.by_transfer, 2),
            COALESCE(b.tv_no, ''), COALESCE(b.tv_date, '')
         FROM beneficiaries bn
         JOIN bills b ON b.bill_id = bn.bill_id
         WHERE COALESCE(b.is_rejected, 0) = 0
           AND UPPER(TRIM(bn.beneficiary_name)) = UPPER(TRIM(?1))",
    );
    if fy_val.is_some() {
        sql.push_str(" AND b.financial_year = ?2");
    }
    sql.push_str(" GROUP BY b.bill_id ORDER BY b.bill_date ASC, b.bill_id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |r: &rusqlite::Row<'_>| {
        let vendor_amt: f64 = r.get(7)?;
        let bill_gross: f64 = r.get(8)?;
        let it: f64 = r.get(9)?;
        let cgst: f64 = r.get(10)?;
        let sgst: f64 = r.get(11)?;
        let cess: f64 = r.get(12)?;
        let sd: f64 = r.get(13)?;
        let bt: f64 = r.get(14)?;
        Ok(VendorLedgerBillRow {
            bill_id: r.get(0)?,
            bill_no: r.get(1)?,
            bill_date: r.get(2)?,
            financial_year: r.get(3)?,
            bill_type: r.get(4)?,
            hoa_accounting: r.get(5)?,
            purpose_text: r.get(6)?,
            vendor_amount: vendor_amt,
            bill_gross,
            it_deduction: it,
            cgst_deduction: cgst,
            sgst_deduction: sgst,
            cess_deduction: cess,
            sd_deduction: sd,
            by_transfer: bt,
            net_amount: r2(bill_gross - it - cgst - sgst - cess - sd - bt),
            tv_no: r.get(15)?,
            tv_date: r.get(16)?,
        })
    };
    let bills: Vec<VendorLedgerBillRow> = if let Some(f) = fy_val {
        stmt.query_map(params![name, f], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map(params![name], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    let total_gross = r2(bills.iter().map(|b| b.vendor_amount).sum());
    let max_single = bills
        .iter()
        .map(|b| b.vendor_amount)
        .fold(0.0_f64, f64::max);
    let summary = VendorPaymentSummary {
        vendor_name: name.to_string(),
        bill_count: bills.len(),
        total_gross,
        max_single_bill: r2(max_single),
        total_it: r2(bills.iter().map(|b| b.it_deduction).sum()),
        total_cgst: r2(bills.iter().map(|b| b.cgst_deduction).sum()),
        total_sgst: r2(bills.iter().map(|b| b.sgst_deduction).sum()),
        total_cess: r2(bills.iter().map(|b| b.cess_deduction).sum()),
        total_sd: r2(bills.iter().map(|b| b.sd_deduction).sum()),
        total_by_transfer: r2(bills.iter().map(|b| b.by_transfer).sum()),
        total_net: r2(bills.iter().map(|b| b.net_amount).sum()),
        alert_194c_single: max_single > 30_000.0,
        alert_194c_annual: total_gross > 100_000.0,
        alert_gst_tds_2pct: total_gross > 250_000.0,
    };

    Ok(VendorLedgerResponse {
        vendor_name: name.to_string(),
        financial_year: fy_val.unwrap_or("ALL").to_string(),
        summary,
        bills,
    })
}

pub fn list_vendor_payment_summaries(
    conn: &Connection,
    fy: Option<&str>,
) -> Result<Vec<VendorPaymentSummary>, String> {
    let vendors = crate::vendors::list_vendors(conn)?;
    let mut out = Vec::with_capacity(vendors.len());
    for v in vendors {
        if let Ok(ledger) = get_vendor_payment_ledger(conn, &v.vendor_name, fy) {
            out.push(ledger.summary);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 5. Allotment Audit History
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllotmentAuditEvent {
    pub id: i64,
    pub allotment_key: String,
    pub wbifms_allotment_id: String,
    pub action: String,
    pub summary: String,
    pub actor: String,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
    pub created_at: String,
}

pub fn insert_allotment_audit_history(
    conn: &Connection,
    allotment_key: &str,
    wbifms_allotment_id: &str,
    action: &str,
    summary: &str,
    before_json: Option<String>,
    after_json: Option<String>,
) {
    let actor = crate::db::current_audit_actor();
    let _ = conn.execute(
        "INSERT INTO allotment_audit_history (
            allotment_key, wbifms_allotment_id, action, summary, actor, before_json, after_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            allotment_key,
            wbifms_allotment_id,
            action,
            summary,
            actor,
            before_json,
            after_json,
        ],
    );
}

pub fn list_allotment_audit_history(
    conn: &Connection,
    allotment_key: Option<&str>,
) -> Result<Vec<AllotmentAuditEvent>, String> {
    let k = allotment_key.unwrap_or("").trim();
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(AllotmentAuditEvent {
            id: r.get(0)?,
            allotment_key: r.get(1)?,
            wbifms_allotment_id: r.get(2)?,
            action: r.get(3)?,
            summary: r.get(4)?,
            actor: r.get(5)?,
            before_json: r.get(6)?,
            after_json: r.get(7)?,
            created_at: r.get(8)?,
        })
    };
    if k.is_empty() {
        let mut stmt = conn
            .prepare(
                "SELECT id, allotment_key, wbifms_allotment_id, action, summary, actor, before_json, after_json, created_at
                 FROM allotment_audit_history
                 ORDER BY created_at DESC, id DESC LIMIT 200",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT id, allotment_key, wbifms_allotment_id, action, summary, actor, before_json, after_json, created_at
                 FROM allotment_audit_history
                 WHERE allotment_key = ?1
                 ORDER BY created_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![k], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        BeneficiaryInput, BillAllotmentChargeInput, BillFtoInput, CreateBillRequest, HoaMaster,
        ManualAllotmentInput, ManualTreasuryUpdateRequest,
    };

    #[test]
    fn test_v140_rejected_bills_duplicates_sd_ledger_vendor_ledger_and_audit() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_v140_test_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("wbifms.db");
        let mut conn = crate::db::open_and_init_db(&db_path).unwrap();

        crate::db::upsert_hoa(
            &conn,
            &HoaMaster {
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_wbifms_raw: "40-2505-02-101-011-00-31-02-V".into(),
                description: "Test HOA".into(),
            },
        )
        .unwrap();

        let allot = crate::db::add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "A-100".into(),
                hoa_raw_or_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_description: None,
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-1".into(),
                agency_name: "Dept".into(),
                remarks: "".into(),
                allotment_type: "E-BILLING".into(),
                allotted_amount: 500000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();
        let allot_audit = list_allotment_audit_history(&conn, Some(&allot.allotment_key)).unwrap();
        assert_eq!(allot_audit.len(), 1);
        assert_eq!(allot_audit[0].action, "MANUAL_UPSERT");

        let b1 = crate::db::create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "V140-1".into(),
                bill_date: "10/06/2026".into(),
                bill_type: "STANDARD".into(),
                sanction_order_no: "S1".into(),
                sanction_date: "10/06/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "Supply".into(),
                sd_deduction: 20000.0,
                it_deduction: 5200.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "ABC Traders".into(),
                    amount: 260000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                allotment_charges: vec![BillAllotmentChargeInput {
                    allotment_key: allot.allotment_key.clone(),
                    amount_charged: 260000.0,
                }],
                ..Default::default()
            },
        )
        .unwrap();

        let _emd = crate::db::create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "EMD-1".into(),
                bill_date: "12/06/2026".into(),
                bill_type: "EMD".into(),
                sanction_order_no: "S2".into(),
                sanction_date: "12/06/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "SD Refund".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "ABC Traders".into(),
                    amount: 25000.0,
                    grn_number: "GRN-12345".into(),
                    challan_no: "CH-99".into(),
                    challan_date: "01/05/2026".into(),
                }],
                ..Default::default()
            },
        )
        .unwrap();

        let _wbj = crate::db::create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "WBJ-1".into(),
                bill_date: "15/06/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "S3".into(),
                sanction_date: "15/06/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "FTO Test".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "XYZ Works".into(),
                    amount: 10000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                ftos: vec![BillFtoInput {
                    fto_no: "FTO-DUP-001".into(),
                    fto_amount: 10000.0,
                    ..Default::default()
                }],
                ..Default::default()
            },
        )
        .unwrap();

        // Duplicate GRN / Challan / FTO hits
        let hits = check_bill_duplicates(
            &conn,
            &DuplicateCheckRequest {
                exclude_bill_id: None,
                grn_numbers: vec!["grn-12345".into()],
                challan_nos: vec!["CH-99".into()],
                fto_nos: vec!["fto-dup-001".into()],
            },
        )
        .unwrap();
        assert_eq!(hits.len(), 3);

        // SD Deduction Ledger MUST exclude EMD (Earnest Money) bills completely!
        let sd = report_sd_ledger(&conn, Some("2026-2027")).unwrap();
        let abc_sd = sd.vendors.iter().find(|v| v.party_name == "ABC Traders").unwrap();
        assert_eq!(abc_sd.sd_held, 20000.0);
        assert_eq!(abc_sd.sd_refunded, 0.0);
        assert_eq!(abc_sd.sd_pending, 20000.0);
        assert_eq!(sd.pending_bill_count, 1);
        assert!(!abc_sd.over_refunded);

        // Explicit SD release reduces Pending to Surrender accurately (still zero EMD mixing)
        let rel = create_sd_release(
            &mut conn,
            &CreateSdReleaseRequest {
                bill_id: b1.bill_id,
                release_ref_no: "SD-REL-01".into(),
                release_date: "20/06/2026".into(),
                released_amount: 12000.0,
                remarks: "Partial release".into(),
            },
        )
        .unwrap();
        let sd_after = report_sd_ledger(&conn, Some("2026-2027")).unwrap();
        assert_eq!(sd_after.total_sd_refunded, 12000.0);
        assert_eq!(sd_after.total_sd_pending, 8000.0);
        delete_sd_release(&mut conn, rel.id).unwrap();
        let sd_undo = report_sd_ledger(&conn, Some("2026-2027")).unwrap();
        assert_eq!(sd_undo.total_sd_pending, 20000.0);

        // Vendor payment ledger threshold alerts (260k + 25k = 285k > 250k!)
        let vl = get_vendor_payment_ledger(&conn, "ABC Traders", Some("2026-2027")).unwrap();
        assert!(vl.summary.alert_194c_single);
        assert!(vl.summary.alert_194c_annual);
        assert!(vl.summary.alert_gst_tds_2pct);

        // Treasury update writes audit history
        crate::db::update_bill_treasury_manual(
            &mut conn,
            b1.bill_id,
            &ManualTreasuryUpdateRequest {
                reference_no: "REF-1".into(),
                tv_no: "TV-10".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let b_hist = crate::db::list_bill_audit_history(&conn, b1.bill_id).unwrap();
        assert!(b_hist.iter().any(|e| e.action == "TREASURY_UPDATED"));

        // Reject bill -> excluded from closing balance & allotment remaining balance!
        let stats_before = crate::db::get_dashboard_stats(&conn, "2026-2027").unwrap();
        assert_eq!(stats_before.total_expenditure, 295000.0);
        reject_bill(&mut conn, b1.bill_id, "Treasury objected signature").unwrap();
        let stats_after = crate::db::get_dashboard_stats(&conn, "2026-2027").unwrap();
        assert_eq!(stats_after.total_expenditure, 35000.0);
        assert_eq!(list_rejected_bills(&conn, Some("2026-2027")).unwrap().len(), 1);

        // Restore bill -> balance immediately restored!
        restore_rejected_bill(&mut conn, b1.bill_id).unwrap();
        let stats_restored = crate::db::get_dashboard_stats(&conn, "2026-2027").unwrap();
        assert_eq!(stats_restored.total_expenditure, 295000.0);
        assert_eq!(list_rejected_bills(&conn, Some("2026-2027")).unwrap().len(), 0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
