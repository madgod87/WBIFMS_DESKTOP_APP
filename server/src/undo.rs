//! Persistent 5-step LIFO Undo Stack (`undo_stack` table, schema v8).
//!
//! Records user mutations across Bills, Allotments, HOAs, Vendors, Challans, and SD Releases.
//! Exposes the latest 5 non-undone actions and enforces strict 1-by-1 (most-recent-first) undo
//! so dependent changes are always reversed cleanly.

use crate::accounting::SdReleaseRow;
use crate::challans::DeductionChallanRow;
use crate::models::{AllotmentRecord, BillDetail, HoaMaster};
use crate::vendors::VendorRecord;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const MAX_UNDO_STEPS: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoStackItem {
    pub id: i64,
    pub action_type: String,
    pub entity_type: String,
    pub entity_key: String,
    pub summary: String,
    pub created_at: String,
    pub step_number: usize,
    pub can_undo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoListResponse {
    pub items: Vec<UndoStackItem>,
    pub max_steps: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoExecuteResponse {
    pub undone: UndoStackItem,
    pub message: String,
    pub remaining: Vec<UndoStackItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillRejectStateSnapshot {
    pub bill_id: i64,
    pub is_rejected: i64,
    pub rejected_reason: String,
    pub rejected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillTreasurySnapshot {
    pub bill_id: i64,
    pub reference_no: String,
    pub tr_form_no: String,
    pub treasury_module: String,
    pub token_no: String,
    pub token_date: String,
    pub tv_no: String,
    pub tv_date: String,
    pub cheque_no: String,
    pub treasury_passed_date: String,
    pub bill_status: String,
    pub bill_status_updated_at: String,
}

pub fn capture_bill_treasury(conn: &Connection, bill_id: i64) -> Option<BillTreasurySnapshot> {
    conn.query_row(
        "SELECT bill_id, COALESCE(reference_no, ''), COALESCE(tr_form_no, ''),
                COALESCE(treasury_module, ''), COALESCE(token_no, ''), COALESCE(token_date, ''),
                COALESCE(tv_no, ''), COALESCE(tv_date, ''), COALESCE(cheque_no, ''),
                COALESCE(treasury_passed_date, ''), COALESCE(bill_status, ''),
                COALESCE(bill_status_updated_at, '')
         FROM bills WHERE bill_id = ?1",
        params![bill_id],
        |r| {
            Ok(BillTreasurySnapshot {
                bill_id: r.get(0)?,
                reference_no: r.get(1)?,
                tr_form_no: r.get(2)?,
                treasury_module: r.get(3)?,
                token_no: r.get(4)?,
                token_date: r.get(5)?,
                tv_no: r.get(6)?,
                tv_date: r.get(7)?,
                cheque_no: r.get(8)?,
                treasury_passed_date: r.get(9)?,
                bill_status: r.get(10)?,
                bill_status_updated_at: r.get(11)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn capture_bill_reject_state(conn: &Connection, bill_id: i64) -> Option<BillRejectStateSnapshot> {
    conn.query_row(
        "SELECT bill_id, COALESCE(is_rejected, 0), COALESCE(rejected_reason, ''), COALESCE(rejected_at, '')
         FROM bills WHERE bill_id = ?1",
        params![bill_id],
        |r| {
            Ok(BillRejectStateSnapshot {
                bill_id: r.get(0)?,
                is_rejected: r.get(1)?,
                rejected_reason: r.get(2)?,
                rejected_at: r.get(3)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn capture_hoa(conn: &Connection, hoa_accounting: &str) -> Option<HoaMaster> {
    conn.query_row(
        "SELECT hoa_accounting, hoa_wbifms_raw, description
         FROM hoa_master WHERE hoa_accounting = ?1",
        params![hoa_accounting.trim()],
        |r| {
            Ok(HoaMaster {
                hoa_accounting: r.get(0)?,
                hoa_wbifms_raw: r.get(1)?,
                description: r.get(2)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn capture_vendor(conn: &Connection, id: i64) -> Option<VendorRecord> {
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
    .optional()
    .ok()
    .flatten()
}

pub fn capture_vendor_by_name(conn: &Connection, name: &str) -> Option<VendorRecord> {
    conn.query_row(
        "SELECT id, vendor_name, gstin, pan, bank_account, ifsc, phone, notes, created_at
         FROM vendors WHERE vendor_name = ?1",
        params![name.trim()],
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
    .optional()
    .ok()
    .flatten()
}

pub fn capture_challan(conn: &Connection, id: i64) -> Option<DeductionChallanRow> {
    conn.query_row(
        "SELECT id, financial_year, quarter, head_type, grn_no, challan_no, challan_date, amount, remarks, created_at
         FROM deduction_challans WHERE id = ?1",
        params![id],
        |r| {
            Ok(DeductionChallanRow {
                id: r.get(0)?,
                financial_year: r.get(1)?,
                quarter: r.get(2)?,
                head_type: r.get(3)?,
                grn_no: r.get(4)?,
                challan_no: r.get(5)?,
                challan_date: r.get(6)?,
                amount: r.get(7)?,
                remarks: r.get(8)?,
                created_at: r.get(9)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn capture_sd_release(conn: &Connection, id: i64) -> Option<SdReleaseRow> {
    conn.query_row(
        "SELECT id, bill_id, release_ref_no, release_date, released_amount, remarks, created_at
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
    .optional()
    .ok()
    .flatten()
}

pub fn capture_allotment(conn: &Connection, allotment_key: &str) -> Option<AllotmentRecord> {
    crate::db::list_allotments(conn, None, None)
        .ok()
        .and_then(|rows| rows.into_iter().find(|r| r.allotment_key == allotment_key))
}

/// Inserts an undoable action entry into `undo_stack`. Best-effort so it never fails a primary write.
pub fn record_undo<B: Serialize, A: Serialize>(
    conn: &Connection,
    action_type: &str,
    entity_type: &str,
    entity_key: &str,
    summary: &str,
    before: Option<&B>,
    after: Option<&A>,
) {
    let before_json = before.and_then(|v| serde_json::to_string(v).ok());
    let after_json = after.and_then(|v| serde_json::to_string(v).ok());
    let _ = conn.execute(
        "INSERT INTO undo_stack (action_type, entity_type, entity_key, summary, before_json, after_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![action_type, entity_type, entity_key, summary, before_json, after_json],
    );
    // Keep table compact (retain last 50 rows total for safety/audit).
    let _ = conn.execute(
        "DELETE FROM undo_stack WHERE id NOT IN (SELECT id FROM undo_stack ORDER BY id DESC LIMIT 50)",
        [],
    );
}

pub fn list_recent_undo_items(conn: &Connection) -> Result<UndoListResponse, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, action_type, entity_type, entity_key, summary, created_at
             FROM undo_stack
             WHERE undone_at IS NULL
             ORDER BY id DESC
             LIMIT ?1",
        )
        .map_err(|e| format!("Failed querying undo stack: {}", e))?;

    let raw_rows = stmt
        .query_map(params![MAX_UNDO_STEPS as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| format!("Failed reading undo stack: {}", e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Failed collecting undo stack: {}", e))?;

    let items = raw_rows
        .into_iter()
        .enumerate()
        .map(|(idx, (id, action_type, entity_type, entity_key, summary, created_at))| {
            UndoStackItem {
                id,
                action_type,
                entity_type,
                entity_key,
                summary,
                created_at,
                step_number: idx + 1,
                can_undo: idx == 0,
            }
        })
        .collect();

    Ok(UndoListResponse {
        items,
        max_steps: MAX_UNDO_STEPS,
    })
}

fn restore_bill_full_snapshot(conn: &mut Connection, snap: &BillDetail, insert_mode: bool) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    if insert_mode {
        tx.execute(
            "INSERT INTO bills (
                bill_id, bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                hoa_accounting, financial_year, purpose_text, gp_name, vbgramg_bill_type,
                deduction_mode, bill_status, file_prep_status, bill_status_updated_at,
                file_prep_status_updated_at, it_deduction, cess_deduction, cgst_deduction,
                sgst_deduction, sd_deduction, by_transfer, reference_no, tr_form_no,
                treasury_module, token_no, token_date, tv_no, tv_date, cheque_no,
                treasury_passed_date, gross_amount_override, created_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10, ?11,
                ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19,
                ?20, ?21, ?22, ?23, ?24,
                ?25, ?26, ?27, ?28, ?29, ?30,
                ?31, ?32, ?33
             )",
            params![
                snap.bill_id,
                snap.bill_no,
                snap.bill_date,
                snap.bill_type,
                snap.sanction_order_no,
                snap.sanction_date,
                snap.hoa_accounting,
                snap.financial_year,
                snap.purpose_text,
                snap.gp_name,
                snap.vbgramg_bill_type,
                snap.deduction_mode,
                snap.bill_status,
                snap.file_prep_status,
                snap.bill_status_updated_at,
                snap.file_prep_status_updated_at,
                snap.it_deduction,
                snap.cess_deduction,
                snap.cgst_deduction,
                snap.sgst_deduction,
                snap.sd_deduction,
                snap.by_transfer,
                snap.reference_no,
                snap.tr_form_no,
                snap.treasury_module,
                snap.token_no,
                snap.token_date,
                snap.tv_no,
                snap.tv_date,
                snap.cheque_no,
                snap.treasury_passed_date,
                snap.gross_amount_override,
                snap.created_at,
            ],
        )
        .map_err(|e| format!("Failed restoring deleted bill: {}", e))?;
    } else {
        let updated = tx
            .execute(
                "UPDATE bills SET
                    bill_no = ?2, bill_date = ?3, bill_type = ?4, sanction_order_no = ?5,
                    sanction_date = ?6, hoa_accounting = ?7, financial_year = ?8,
                    purpose_text = ?9, gp_name = ?10, vbgramg_bill_type = ?11,
                    deduction_mode = ?12, bill_status = ?13, file_prep_status = ?14,
                    bill_status_updated_at = ?15, file_prep_status_updated_at = ?16,
                    it_deduction = ?17, cess_deduction = ?18, cgst_deduction = ?19,
                    sgst_deduction = ?20, sd_deduction = ?21, by_transfer = ?22,
                    reference_no = ?23, tr_form_no = ?24, treasury_module = ?25,
                    token_no = ?26, token_date = ?27, tv_no = ?28, tv_date = ?29,
                    cheque_no = ?30, treasury_passed_date = ?31, gross_amount_override = ?32
                 WHERE bill_id = ?1",
                params![
                    snap.bill_id,
                    snap.bill_no,
                    snap.bill_date,
                    snap.bill_type,
                    snap.sanction_order_no,
                    snap.sanction_date,
                    snap.hoa_accounting,
                    snap.financial_year,
                    snap.purpose_text,
                    snap.gp_name,
                    snap.vbgramg_bill_type,
                    snap.deduction_mode,
                    snap.bill_status,
                    snap.file_prep_status,
                    snap.bill_status_updated_at,
                    snap.file_prep_status_updated_at,
                    snap.it_deduction,
                    snap.cess_deduction,
                    snap.cgst_deduction,
                    snap.sgst_deduction,
                    snap.sd_deduction,
                    snap.by_transfer,
                    snap.reference_no,
                    snap.tr_form_no,
                    snap.treasury_module,
                    snap.token_no,
                    snap.token_date,
                    snap.tv_no,
                    snap.tv_date,
                    snap.cheque_no,
                    snap.treasury_passed_date,
                    snap.gross_amount_override,
                ],
            )
            .map_err(|e| format!("Failed restoring bill fields: {}", e))?;
        if updated == 0 {
            return Err("Bill no longer exists in database.".into());
        }
        tx.execute("DELETE FROM beneficiaries WHERE bill_id = ?1", params![snap.bill_id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM bill_ftos WHERE bill_id = ?1", params![snap.bill_id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM bill_allotment_map WHERE bill_id = ?1", params![snap.bill_id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM bill_by_transfers WHERE bill_id = ?1", params![snap.bill_id])
            .map_err(|e| e.to_string())?;
    }

    for b in &snap.beneficiaries {
        tx.execute(
            "INSERT INTO beneficiaries (bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                snap.bill_id,
                snap.bill_no,
                b.beneficiary_name,
                b.amount,
                b.grn_number,
                b.challan_no,
                b.challan_date,
            ],
        )
        .map_err(|e| format!("Failed restoring beneficiary: {}", e))?;
    }
    for f in &snap.ftos {
        tx.execute(
            "INSERT INTO bill_ftos (bill_id, fto_no, fto_amount, it_deduction, cess_deduction, cgst_deduction, sgst_deduction, sd_deduction)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                snap.bill_id,
                f.fto_no,
                f.fto_amount,
                f.it_deduction,
                f.cess_deduction,
                f.cgst_deduction,
                f.sgst_deduction,
                f.sd_deduction,
            ],
        )
        .map_err(|e| format!("Failed restoring FTO row: {}", e))?;
    }
    for c in &snap.allotment_charges {
        tx.execute(
            "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3, ?4)",
            params![snap.bill_id, snap.bill_no, c.allotment_key, c.amount_charged],
        )
        .map_err(|e| format!("Failed restoring allotment charge: {}", e))?;
    }
    for bt in &snap.by_transfers {
        tx.execute(
            "INSERT INTO bill_by_transfers (bill_id, amount, transfer_to)
             VALUES (?1, ?2, ?3)",
            params![snap.bill_id, bt.amount, bt.transfer_to],
        )
        .map_err(|e| format!("Failed restoring by-transfer row: {}", e))?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Executes undo strictly for the latest active action (1-by-1 LIFO, up to 5 steps deep).
pub fn execute_undo(conn: &mut Connection, target_id: i64) -> Result<UndoExecuteResponse, String> {
    let latest: Option<(i64, String, String, String, String, Option<String>, Option<String>, String)> = conn
        .query_row(
            "SELECT id, action_type, entity_type, entity_key, summary, before_json, after_json, created_at
             FROM undo_stack
             WHERE undone_at IS NULL
             ORDER BY id DESC
             LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("Failed loading latest undo step: {}", e))?;

    let Some((id, action_type, entity_type, entity_key, summary, before_json, after_json, created_at)) = latest else {
        return Err("Nothing left to undo.".into());
    };
    if id != target_id {
        return Err("Please undo actions 1 by 1 starting from the most recent action (#1).".into());
    }

    match action_type.as_str() {
        "BILL_CREATED" => {
            let bill_id: i64 = entity_key
                .parse()
                .map_err(|_| "Invalid bill ID in undo stack.".to_string())?;
            conn.execute("DELETE FROM bills WHERE bill_id = ?1", params![bill_id])
                .map_err(|e| format!("Failed undoing bill creation: {}", e))?;
        }
        "BILL_UPDATED" => {
            let before: BillDetail = serde_json::from_str(
                before_json.as_deref().ok_or("Missing before snapshot for bill update.")?,
            )
            .map_err(|e| format!("Corrupt before snapshot: {}", e))?;
            restore_bill_full_snapshot(conn, &before, false)?;
        }
        "BILL_DELETED" => {
            let before: BillDetail = serde_json::from_str(
                before_json.as_deref().ok_or("Missing snapshot for deleted bill.")?,
            )
            .map_err(|e| format!("Corrupt deleted bill snapshot: {}", e))?;
            restore_bill_full_snapshot(conn, &before, true)?;
        }
        "BILL_TREASURY_UPDATED" => {
            let before: BillTreasurySnapshot = serde_json::from_str(
                before_json.as_deref().ok_or("Missing treasury before snapshot.")?,
            )
            .map_err(|e| format!("Corrupt treasury snapshot: {}", e))?;
            conn.execute(
                "UPDATE bills SET
                    reference_no = ?2, tr_form_no = ?3, treasury_module = ?4,
                    token_no = ?5, token_date = ?6, tv_no = ?7, tv_date = ?8,
                    cheque_no = ?9, treasury_passed_date = ?10, bill_status = ?11,
                    bill_status_updated_at = ?12
                 WHERE bill_id = ?1",
                params![
                    before.bill_id,
                    before.reference_no,
                    before.tr_form_no,
                    before.treasury_module,
                    before.token_no,
                    before.token_date,
                    before.tv_no,
                    before.tv_date,
                    before.cheque_no,
                    before.treasury_passed_date,
                    before.bill_status,
                    before.bill_status_updated_at,
                ],
            )
            .map_err(|e| format!("Failed undoing treasury update: {}", e))?;
        }
        "BILL_REJECTED" | "BILL_RESTORED" => {
            let before: BillRejectStateSnapshot = serde_json::from_str(
                before_json.as_deref().ok_or("Missing bill status snapshot.")?,
            )
            .map_err(|e| format!("Corrupt bill reject snapshot: {}", e))?;
            conn.execute(
                "UPDATE bills SET is_rejected = ?2, rejected_reason = ?3, rejected_at = ?4 WHERE bill_id = ?1",
                params![
                    before.bill_id,
                    before.is_rejected,
                    before.rejected_reason,
                    before.rejected_at,
                ],
            )
            .map_err(|e| format!("Failed undoing bill rejection toggle: {}", e))?;
        }
        "ALLOTMENT_CREATED" => {
            let charged: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM bill_allotment_map WHERE allotment_key = ?1",
                    params![entity_key],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if charged > 0 {
                return Err("Cannot undo allotment creation because bills are already charged against it.".into());
            }
            conn.execute("DELETE FROM allotments WHERE allotment_key = ?1", params![entity_key])
                .map_err(|e| format!("Failed undoing allotment creation: {}", e))?;
        }
        "ALLOTMENT_UPDATED" => {
            let before: AllotmentRecord = serde_json::from_str(
                before_json.as_deref().ok_or("Missing allotment before snapshot.")?,
            )
            .map_err(|e| format!("Corrupt allotment snapshot: {}", e))?;
            let after_key = after_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<AllotmentRecord>(s).ok())
                .map(|r| r.allotment_key)
                .unwrap_or_else(|| entity_key.clone());
            conn.execute(
                "UPDATE allotments SET
                    allotment_key = ?2, wbifms_allotment_id = ?3, hoa_accounting = ?4,
                    financial_year = ?5, allotment_date = ?6, memo_no = ?7,
                    agency_name = ?8, remarks = ?9, allotment_type = ?10,
                    allotted_amount = ?11, withdrawal = ?12
                 WHERE allotment_key = ?1",
                params![
                    after_key,
                    before.allotment_key,
                    before.wbifms_allotment_id,
                    before.hoa_accounting,
                    before.financial_year,
                    before.allotment_date,
                    before.memo_no,
                    before.agency_name,
                    before.remarks,
                    before.allotment_type,
                    before.allotted_amount,
                    before.withdrawal,
                ],
            )
            .map_err(|e| format!("Failed undoing allotment update: {}", e))?;
        }
        "HOA_CREATED" => {
            conn.execute("DELETE FROM hoa_master WHERE hoa_accounting = ?1", params![entity_key])
                .map_err(|e| format!("Failed undoing HOA creation (may be referenced by allotments/bills): {}", e))?;
        }
        "HOA_UPDATED" | "HOA_DELETED" => {
            let before: HoaMaster = serde_json::from_str(
                before_json.as_deref().ok_or("Missing HOA snapshot.")?,
            )
            .map_err(|e| format!("Corrupt HOA snapshot: {}", e))?;
            conn.execute(
                "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(hoa_accounting) DO UPDATE SET
                    hoa_wbifms_raw = excluded.hoa_wbifms_raw,
                    description = excluded.description",
                params![before.hoa_accounting, before.hoa_wbifms_raw, before.description],
            )
            .map_err(|e| format!("Failed restoring HOA: {}", e))?;
        }
        "VENDOR_CREATED" => {
            let vid: i64 = entity_key
                .parse()
                .map_err(|_| "Invalid vendor ID in undo stack.".to_string())?;
            conn.execute("DELETE FROM vendors WHERE id = ?1", params![vid])
                .map_err(|e| format!("Failed undoing vendor creation: {}", e))?;
        }
        "VENDOR_UPDATED" | "VENDOR_DELETED" => {
            let before: VendorRecord = serde_json::from_str(
                before_json.as_deref().ok_or("Missing vendor snapshot.")?,
            )
            .map_err(|e| format!("Corrupt vendor snapshot: {}", e))?;
            conn.execute(
                "INSERT INTO vendors (id, vendor_name, gstin, pan, bank_account, ifsc, phone, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    vendor_name = excluded.vendor_name,
                    gstin = excluded.gstin,
                    pan = excluded.pan,
                    bank_account = excluded.bank_account,
                    ifsc = excluded.ifsc,
                    phone = excluded.phone,
                    notes = excluded.notes",
                params![
                    before.id,
                    before.vendor_name,
                    before.gstin,
                    before.pan,
                    before.bank_account,
                    before.ifsc,
                    before.phone,
                    before.notes,
                    before.created_at,
                ],
            )
            .map_err(|e| format!("Failed restoring vendor: {}", e))?;
        }
        "CHALLAN_CREATED" => {
            let cid: i64 = entity_key
                .parse()
                .map_err(|_| "Invalid challan ID in undo stack.".to_string())?;
            conn.execute("DELETE FROM deduction_challans WHERE id = ?1", params![cid])
                .map_err(|e| format!("Failed undoing challan creation: {}", e))?;
        }
        "CHALLAN_DELETED" => {
            let before: DeductionChallanRow = serde_json::from_str(
                before_json.as_deref().ok_or("Missing challan snapshot.")?,
            )
            .map_err(|e| format!("Corrupt challan snapshot: {}", e))?;
            conn.execute(
                "INSERT INTO deduction_challans (id, financial_year, quarter, head_type, grn_no, challan_no, challan_date, amount, remarks, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    before.id,
                    before.financial_year,
                    before.quarter,
                    before.head_type,
                    before.grn_no,
                    before.challan_no,
                    before.challan_date,
                    before.amount,
                    before.remarks,
                    before.created_at,
                ],
            )
            .map_err(|e| format!("Failed restoring challan: {}", e))?;
        }
        "SD_RELEASE_CREATED" => {
            let sid: i64 = entity_key
                .parse()
                .map_err(|_| "Invalid SD release ID in undo stack.".to_string())?;
            conn.execute("DELETE FROM sd_releases WHERE id = ?1", params![sid])
                .map_err(|e| format!("Failed undoing SD release: {}", e))?;
        }
        "SD_RELEASE_DELETED" => {
            let before: SdReleaseRow = serde_json::from_str(
                before_json.as_deref().ok_or("Missing SD release snapshot.")?,
            )
            .map_err(|e| format!("Corrupt SD release snapshot: {}", e))?;
            conn.execute(
                "INSERT INTO sd_releases (id, bill_id, release_ref_no, release_date, released_amount, remarks, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    before.id,
                    before.bill_id,
                    before.release_ref_no,
                    before.release_date,
                    before.released_amount,
                    before.remarks,
                    before.created_at,
                ],
            )
            .map_err(|e| format!("Failed restoring SD release: {}", e))?;
        }
        other => {
            return Err(format!("Undo is not supported for action '{}'.", other));
        }
    }

    conn.execute(
        "UPDATE undo_stack SET undone_at = datetime('now', 'localtime') WHERE id = ?1",
        params![id],
    )
    .map_err(|e| format!("Failed marking undo action complete: {}", e))?;

    let remaining = list_recent_undo_items(conn)?.items;
    Ok(UndoExecuteResponse {
        undone: UndoStackItem {
            id,
            action_type,
            entity_type,
            entity_key,
            summary: summary.clone(),
            created_at,
            step_number: 1,
            can_undo: false,
        },
        message: format!("Undone: {}", summary),
        remaining,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn undo_stack_caps_at_5_and_undoes_lifo_strictly() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_undo_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("undo.db");
        let mut conn = db::open_and_init_db(&db_path).unwrap();

        for i in 1..=6 {
            let hoa = HoaMaster {
                hoa_accounting: format!("2059-01-001-00-001-0{}-00-V", i),
                hoa_wbifms_raw: format!("19-2059-01-001-00-001-0{}-00-V", i),
                description: format!("Head {}", i),
            };
            let saved = db::upsert_hoa(&mut conn, &hoa).unwrap();
            record_undo(
                &conn,
                "HOA_CREATED",
                "hoa",
                &saved.hoa_accounting,
                &format!("Added HOA {}", i),
                None::<&HoaMaster>,
                Some(&saved),
            );
        }

        let list = list_recent_undo_items(&conn).unwrap();
        assert_eq!(list.items.len(), 5);
        assert_eq!(list.items[0].summary, "Added HOA 6");
        assert!(list.items[0].can_undo);
        assert!(!list.items[1].can_undo);

        // Attempting to undo item #2 out of order must fail
        assert!(execute_undo(&mut conn, list.items[1].id).is_err());

        // Undo 5 items 1 by 1
        for expected in (2..=6).rev() {
            let cur = list_recent_undo_items(&conn).unwrap();
            assert_eq!(cur.items[0].summary, format!("Added HOA {}", expected));
            execute_undo(&mut conn, cur.items[0].id).unwrap();
        }
        assert_eq!(list_recent_undo_items(&conn).unwrap().items.len(), 1); // #1 was 6th back, now revealed!

        let _ = std::fs::remove_dir_all(&dir);
    }
}
