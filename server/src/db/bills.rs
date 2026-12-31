use super::*;

pub fn create_bill(conn: &mut Connection, req: &CreateBillRequest) -> Result<BillDetail, String> {
    let bill_no = req.bill_no.trim();
    if bill_no.is_empty() {
        return Err("Bill Number is required.".to_string());
    }
    let bill_type = req.bill_type.trim().to_uppercase();
    let vbgramg_bill_type = normalize_vbgramg_bill_type(&req.vbgramg_bill_type)?;
    let (deduction_mode, clean_ftos, effective_deds) =
        resolve_ftos_and_deductions(req, &vbgramg_bill_type)?;
    let mut normalized_req = req.clone();
    normalized_req.it_deduction = effective_deds[0];
    normalized_req.cess_deduction = effective_deds[1];
    normalized_req.cgst_deduction = effective_deds[2];
    normalized_req.sgst_deduction = effective_deds[3];
    normalized_req.sd_deduction = effective_deds[4];
    validate_bill_amounts(&normalized_req)?;
    let hoa = sanitize_hoa(&req.hoa_accounting);
    if hoa.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    if req.beneficiaries.is_empty() && !(req.gross_amount_override.is_finite() && req.gross_amount_override > 0.0) {
        return Err("At least one beneficiary / description row is required.".to_string());
    }

    // Exact integer paise checks to eliminate floating point drift
    let ben_total_paise: i64 = if req.beneficiaries.is_empty() {
        (req.gross_amount_override * 100.0).round() as i64
    } else {
        req.beneficiaries
            .iter()
            .map(|b| (b.amount * 100.0).round() as i64)
            .sum()
    };

    let active_charges: Vec<_> = req
        .allotment_charges
        .iter()
        .filter(|c| !c.allotment_key.trim().is_empty() && c.amount_charged > 0.0)
        .collect();

    let charge_total_paise: i64 = active_charges
        .iter()
        .map(|c| (c.amount_charged * 100.0).round() as i64)
        .sum();

    if ben_total_paise <= 0 {
        return Err("Total beneficiary amount must be greater than ₹0.".to_string());
    }
    if charge_total_paise > 0 && ben_total_paise != charge_total_paise {
        return Err(format!(
            "Mismatch: Beneficiary total (₹{:.2}) does not equal Allotment charge total (₹{:.2}).",
            ben_total_paise as f64 / 100.0,
            charge_total_paise as f64 / 100.0
        ));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let active_type: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![bill_type],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if active_type == 0 {
        return Err(format!(
            "Bill type '{}' does not exist or is inactive.",
            bill_type
        ));
    }

    // Ensure HOA exists in hoa_master before inserting bill FK
    tx.execute(
        "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, '')",
        params![hoa],
    )
    .map_err(|e| format!("Failed registering HOA '{}': {}", hoa, e))?;

    // A bill number may be reused in another financial year, but not within the same year.
    let exists: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_no = ?1 AND financial_year = ?2",
            params![bill_no, req.financial_year.trim()],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Err(format!(
            "Bill No '{}' already exists for financial year '{}'.",
            bill_no,
            req.financial_year.trim()
        ));
    }

    // Overdraft check against live balances when allotment charges are provided
    if charge_total_paise > 0 && !req.allow_overdraft {
        let mut requested_by_key: std::collections::BTreeMap<String, i64> =
            std::collections::BTreeMap::new();
        for charge in &active_charges {
            let key = charge.allotment_key.trim().to_string();
            let req_paise = (charge.amount_charged * 100.0).round() as i64;
            if req_paise > 0 {
                *requested_by_key.entry(key).or_insert(0) += req_paise;
            }
        }
        for (key, req_paise) in requested_by_key {
            let rem: Option<f64> = tx
                .query_row(
                    "SELECT remaining_balance FROM v_allotment_balances WHERE allotment_key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let rem_val = rem.ok_or_else(|| format!("Allotment key '{}' not found.", key))?;
            let rem_paise = (rem_val * 100.0).round() as i64;
            if req_paise > rem_paise {
                return Err(format!(
                    "OVERDRAFT BLOCKED: Allotment '{}' has only ₹{:.2} remaining, cannot charge ₹{:.2}.",
                    key,
                    rem_paise as f64 / 100.0,
                    req_paise as f64 / 100.0
                ));
            }
        }
    }

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let uses_status = supports_bill_and_file_status(&bill_type);
    let (bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at) =
        if uses_status {
            (
                normalize_bill_status(&req.bill_status)?,
                normalize_file_prep_status(&req.file_prep_status)?,
                now_ts.clone(),
                now_ts,
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
    let gross_override = if req.beneficiaries.is_empty() {
        round_money(req.gross_amount_override.max(0.0))
    } else {
        0.0
    };
    let clean_bts: Vec<(f64, String)> = req
        .by_transfers
        .iter()
        .filter(|b| b.amount.is_finite() && b.amount > 0.0)
        .map(|b| (round_money(b.amount), b.transfer_to.trim().to_string()))
        .collect();
    let by_transfer = if !clean_bts.is_empty() {
        round_money(clean_bts.iter().map(|(a, _)| *a).sum())
    } else {
        round_money(req.by_transfer.max(0.0))
    };
    // Insert bill header
    tx.execute(
        "INSERT INTO bills (
            bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
            hoa_accounting, financial_year, purpose_text, gp_name, vbgramg_bill_type,
            deduction_mode, bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at,
            it_deduction, cess_deduction, cgst_deduction, sgst_deduction, sd_deduction,
            by_transfer, gross_amount_override
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
        params![
            bill_no,
            req.bill_date.trim(),
            bill_type,
            req.sanction_order_no.trim(),
            req.sanction_date.trim(),
            hoa,
            req.financial_year.trim(),
            req.purpose_text.trim(),
            req.gp_name.trim(),
            vbgramg_bill_type,
            deduction_mode,
            bill_status,
            file_prep_status,
            bill_status_updated_at,
            file_prep_status_updated_at,
            effective_deds[0],
            effective_deds[1],
            effective_deds[2],
            effective_deds[3],
            effective_deds[4],
            by_transfer,
            gross_override
        ],
    )
    .map_err(|e| format!("Failed creating bill: {}", e))?;
    let bill_id = tx.last_insert_rowid();

    // Insert multiple By Transfer entries when supplied
    for (bt_amt, bt_to) in &clean_bts {
        tx.execute(
            "INSERT INTO bill_by_transfers (bill_id, amount, transfer_to) VALUES (?1, ?2, ?3)",
            params![bill_id, bt_amt, bt_to],
        )
        .map_err(|e| format!("Failed inserting By Transfer entry: {}", e))?;
    }

    // Insert FTOs
    for f in &clean_ftos {
        tx.execute(
            "INSERT INTO bill_ftos (
                bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                cgst_deduction, sgst_deduction, sd_deduction
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                bill_id,
                f.fto_no,
                f.fto_amount,
                f.it_deduction,
                f.cess_deduction,
                f.cgst_deduction,
                f.sgst_deduction,
                f.sd_deduction
            ],
        )
        .map_err(|e| format!("Failed inserting FTO {}: {}", f.fto_no, e))?;
    }

    // Insert beneficiaries
    for b in &req.beneficiaries {
        if b.beneficiary_name.trim().is_empty() {
            return Err("Beneficiary name cannot be blank.".to_string());
        }
        tx.execute(
            "INSERT INTO beneficiaries (
                bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                bill_id,
                bill_no,
                b.beneficiary_name.trim(),
                (b.amount * 100.0).round() / 100.0,
                b.grn_number.trim(),
                b.challan_no.trim(),
                b.challan_date.trim()
            ],
        )
        .map_err(|e| format!("Failed inserting beneficiary: {}", e))?;
    }

    // Insert optional allotment deductions
    for c in &active_charges {
        tx.execute(
            "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                bill_id,
                bill_no,
                c.allotment_key.trim(),
                (c.amount_charged * 100.0).round() / 100.0
            ],
        )
        .map_err(|e| format!("Failed linking allotment {}: {}", c.allotment_key, e))?;
    }

    let created_detail = get_bill_detail(&tx, bill_id)?;
    insert_bill_audit_history(
        &tx,
        "bill_created",
        current_audit_actor(),
        None,
        Some(&created_detail),
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(created_detail)
}

pub(super) fn round_money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) fn current_audit_actor() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Local user".to_string())
}

pub(crate) fn insert_bill_audit_history(
    conn: &Connection,
    action: &str,
    actor: String,
    before: Option<&BillDetail>,
    after: Option<&BillDetail>,
) -> Result<(), String> {
    let subject = after
        .or(before)
        .ok_or("Bill history needs a bill snapshot.")?;
    conn.execute(
        "INSERT INTO bill_audit_history (
            bill_id, bill_no, financial_year, action, actor, before_json, after_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            subject.bill_id,
            subject.bill_no,
            subject.financial_year,
            action,
            actor,
            before
                .map(serde_json::to_string)
                .transpose()
                .map_err(|error| error.to_string())?,
            after
                .map(serde_json::to_string)
                .transpose()
                .map_err(|error| error.to_string())?
        ],
    )
    .map_err(|error| format!("Failed recording bill audit history: {}", error))?;
    Ok(())
}

pub fn list_bill_audit_history(
    conn: &Connection,
    bill_id: i64,
) -> Result<Vec<BillAuditEvent>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, bill_id, bill_no, financial_year, action, actor,
                    before_json, after_json, created_at, undone_at
             FROM bill_audit_history
             WHERE bill_id = ?1
             ORDER BY created_at DESC, id DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![bill_id], |row| {
            let before: Option<String> = row.get(6)?;
            let after: Option<String> = row.get(7)?;
            let parse = |json: Option<String>| -> rusqlite::Result<Option<BillDetail>> {
                json.map(|value| {
                    serde_json::from_str(&value).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            value.len(),
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                })
                .transpose()
            };
            Ok(BillAuditEvent {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                bill_no: row.get(2)?,
                financial_year: row.get(3)?,
                action: row.get(4)?,
                actor: row.get(5)?,
                before: parse(before)?,
                after: parse(after)?,
                created_at: row.get(8)?,
                undone_at: row.get(9)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Failed reading bill audit history: {}", error))?;
    Ok(rows)
}

pub fn undo_bill_audit_history(
    conn: &mut Connection,
    bill_id: i64,
    event_id: i64,
) -> Result<BillDetail, String> {
    let (action, before_json, after_json, undone_at): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT action, before_json, after_json, undone_at
             FROM bill_audit_history WHERE id = ?1 AND bill_id = ?2",
            params![event_id, bill_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| format!("Bill audit event not found: {}", error))?;
    if undone_at.is_some() {
        return Err("This bill change has already been undone.".into());
    }
    if action == "bill_type_deactivation_reassigned" {
        return Err(
            "A deactivated bill type remains archived. Create a new bill type with a new code instead of reactivating it."
                .into(),
        );
    }
    let before: BillDetail = serde_json::from_str(
        before_json
            .as_deref()
            .ok_or("This history event does not contain a restorable before snapshot.")?,
    )
    .map_err(|error| format!("Invalid before snapshot in bill history: {}", error))?;
    let after: BillDetail = serde_json::from_str(
        after_json
            .as_deref()
            .ok_or("This history event does not contain an after snapshot.")?,
    )
    .map_err(|error| format!("Invalid after snapshot in bill history: {}", error))?;
    let current = get_bill_detail(conn, bill_id)?;
    let current_json = serde_json::to_value(&current).map_err(|error| error.to_string())?;
    let expected_json = serde_json::to_value(&after).map_err(|error| error.to_string())?;
    if current_json != expected_json {
        return Err("This bill has newer changes. Undo the latest change first.".into());
    }

    let request = UpdateBillRequest {
        original_bill_id: bill_id,
        bill: CreateBillRequest {
            bill_no: before.bill_no.clone(),
            bill_date: before.bill_date.clone(),
            bill_type: before.bill_type.clone(),
            sanction_order_no: before.sanction_order_no.clone(),
            sanction_date: before.sanction_date.clone(),
            hoa_accounting: before.hoa_accounting.clone(),
            financial_year: before.financial_year.clone(),
            purpose_text: before.purpose_text.clone(),
            gp_name: before.gp_name.clone(),
            vbgramg_bill_type: before.vbgramg_bill_type.clone(),
            deduction_mode: before.deduction_mode.clone(),
            bill_status: before.bill_status.clone(),
            file_prep_status: before.file_prep_status.clone(),
            it_deduction: before.it_deduction,
            cess_deduction: before.cess_deduction,
            cgst_deduction: before.cgst_deduction,
            sgst_deduction: before.sgst_deduction,
            sd_deduction: before.sd_deduction,
            by_transfer: before.by_transfer,
            by_transfers: Vec::new(),
            gross_amount_override: before.gross_amount_override,
            beneficiaries: before
                .beneficiaries
                .iter()
                .map(|beneficiary| crate::models::BeneficiaryInput {
                    beneficiary_name: beneficiary.beneficiary_name.clone(),
                    amount: beneficiary.amount,
                    grn_number: beneficiary.grn_number.clone(),
                    challan_no: beneficiary.challan_no.clone(),
                    challan_date: beneficiary.challan_date.clone(),
                })
                .collect(),
            ftos: before
                .ftos
                .iter()
                .map(|fto| BillFtoInput {
                    fto_no: fto.fto_no.clone(),
                    fto_amount: fto.fto_amount,
                    it_deduction: fto.it_deduction,
                    cess_deduction: fto.cess_deduction,
                    cgst_deduction: fto.cgst_deduction,
                    sgst_deduction: fto.sgst_deduction,
                    sd_deduction: fto.sd_deduction,
                })
                .collect(),
            allotment_charges: before
                .allotment_charges
                .iter()
                .map(|charge| crate::models::BillAllotmentChargeInput {
                    allotment_key: charge.allotment_key.clone(),
                    amount_charged: charge.amount_charged,
                })
                .collect(),
            allow_overdraft: false,
        },
    };
    let restored = update_bill_with_policy(conn, &request, Some("bill_restored"))?;
    conn.execute(
        "UPDATE bill_audit_history
         SET undone_at = datetime('now', 'localtime')
         WHERE id = ?1 AND bill_id = ?2 AND undone_at IS NULL",
        params![event_id, bill_id],
    )
    .map_err(|error| format!("Failed marking bill change as undone: {}", error))?;
    Ok(restored)
}

pub fn is_material_or_admin_vbgramg(vbgramg_bill_type: &str) -> bool {
    matches!(
        vbgramg_bill_type.trim().to_ascii_lowercase().as_str(),
        "materials bill" | "admin bill"
    )
}

pub(super) fn resolve_ftos_and_deductions(
    req: &CreateBillRequest,
    vbgramg_bill_type: &str,
) -> Result<(String, Vec<BillFtoInput>, [f64; 5]), String> {
    let is_wbjit = matches!(
        req.bill_type.trim().to_ascii_uppercase().as_str(),
        "WBJIT_BILLS" | "WBJIT"
    );
    let allow_fto_wise = is_material_or_admin_vbgramg(vbgramg_bill_type) || is_wbjit;
    let requested_fto_wise = req.deduction_mode.trim().eq_ignore_ascii_case("FTO_WISE");

    let mut clean_ftos: Vec<BillFtoInput> = Vec::new();
    for f in &req.ftos {
        let has_ded = f.it_deduction > 0.0
            || f.cess_deduction > 0.0
            || f.cgst_deduction > 0.0
            || f.sgst_deduction > 0.0
            || f.sd_deduction > 0.0;
        if f.fto_no.trim().is_empty() && f.fto_amount <= 0.0 && !has_ded {
            continue;
        }
        let no = f.fto_no.trim().to_string();
        if no.is_empty() {
            return Err("FTO Number cannot be blank when FTO Amount is provided.".into());
        }
        if !f.fto_amount.is_finite() || f.fto_amount < 0.0 {
            return Err("FTO amounts must be finite and non-negative.".into());
        }
        let mut item = BillFtoInput {
            fto_no: no,
            fto_amount: round_money(f.fto_amount),
            it_deduction: round_money(f.it_deduction),
            cess_deduction: round_money(f.cess_deduction),
            cgst_deduction: round_money(f.cgst_deduction),
            sgst_deduction: round_money(f.sgst_deduction),
            sd_deduction: round_money(f.sd_deduction),
        };
        for (lbl, val) in [
            ("IT", item.it_deduction),
            ("CESS", item.cess_deduction),
            ("CGST", item.cgst_deduction),
            ("SGST", item.sgst_deduction),
            ("SD", item.sd_deduction),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("FTO {} deduction must be finite and non-negative.", lbl));
            }
        }
        if !requested_fto_wise || !allow_fto_wise {
            if has_ded && vbgramg_bill_type.eq_ignore_ascii_case("Wage Bill") {
                return Err("Wage Bill cannot have any deductions.".into());
            }
            if has_ded && requested_fto_wise && !allow_fto_wise {
                return Err(
                    "FTO-wise deductions are only supported for Materials Bill and Admin Bill."
                        .into(),
                );
            }
            item.it_deduction = 0.0;
            item.cess_deduction = 0.0;
            item.cgst_deduction = 0.0;
            item.sgst_deduction = 0.0;
            item.sd_deduction = 0.0;
        } else {
            let ded_sum = round_money(
                item.it_deduction
                    + item.cess_deduction
                    + item.cgst_deduction
                    + item.sgst_deduction
                    + item.sd_deduction,
            );
            if (ded_sum * 100.0).round() as i64 > (item.fto_amount * 100.0).round() as i64 {
                return Err(format!(
                    "FTO '{}': deductions (₹{:.2}) cannot exceed FTO gross amount (₹{:.2}).",
                    item.fto_no, ded_sum, item.fto_amount
                ));
            }
        }
        clean_ftos.push(item);
    }

    if requested_fto_wise && allow_fto_wise {
        let sum_it = round_money(clean_ftos.iter().map(|f| f.it_deduction).sum());
        let sum_cess = round_money(clean_ftos.iter().map(|f| f.cess_deduction).sum());
        let sum_cgst = round_money(clean_ftos.iter().map(|f| f.cgst_deduction).sum());
        let sum_sgst = round_money(clean_ftos.iter().map(|f| f.sgst_deduction).sum());
        let sum_sd = round_money(clean_ftos.iter().map(|f| f.sd_deduction).sum());
        Ok((
            "FTO_WISE".to_string(),
            clean_ftos,
            [sum_it, sum_cess, sum_cgst, sum_sgst, sum_sd],
        ))
    } else {
        Ok((
            "BILL_WISE".to_string(),
            clean_ftos,
            [
                round_money(req.it_deduction),
                round_money(req.cess_deduction),
                round_money(req.cgst_deduction),
                round_money(req.sgst_deduction),
                round_money(req.sd_deduction),
            ],
        ))
    }
}

pub fn supports_bill_and_file_status(bill_type: &str) -> bool {
    matches!(
        bill_type.trim().to_ascii_uppercase().as_str(),
        "MGNREGA" | "WBJIT_BILLS" | "WBJIT" | "VBGRAMG"
    )
}

pub fn normalize_bill_status(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "prepared" => Ok("Prepared".to_string()),
        "submitted" => Ok("Submitted".to_string()),
        "passed" => Ok("Passed".to_string()),
        other => Err(format!(
            "Invalid bill status '{}'. Expected Prepared, Submitted, or Passed.",
            other
        )),
    }
}

pub fn normalize_file_prep_status(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "pending" => Ok("Pending".to_string()),
        "send today" | "send_today" | "sendtoday" => Ok("Send Today".to_string()),
        "done" => Ok("Done".to_string()),
        other => Err(format!(
            "Invalid file preparation status '{}'. Expected Pending, Send Today, or Done.",
            other
        )),
    }
}

pub fn normalize_vbgramg_bill_type(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" => Ok(String::new()),
        "wage bill" | "wage" => Ok("Wage Bill".to_string()),
        "ssk bill" | "ssk" => Ok("SSK Bill".to_string()),
        "skilled labour bill" | "skilled labour" | "skilled labor bill" | "skilled labor" => {
            Ok("Skilled Labour Bill".to_string())
        }
        "materials bill" | "materials" | "material bill" | "material" => {
            Ok("Materials Bill".to_string())
        }
        "admin bill" | "admin" => Ok("Admin Bill".to_string()),
        other => Err(format!("Invalid VB-G RAM-G bill type '{}'.", other)),
    }
}

pub(crate) fn parse_bill_date_sort_key(raw: &str) -> Option<chrono::NaiveDate> {
    let trimmed = raw.trim();
    for fmt in ["%d/%m/%Y", "%d-%m-%Y", "%Y-%m-%d", "%d.%m.%Y", "%Y/%m/%d"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(trimmed, fmt) {
            return Some(d);
        }
    }
    None
}

pub(super) fn validate_bill_amounts(req: &CreateBillRequest) -> Result<(i64, Vec<usize>, i64), String> {
    let mut total = 0_i64;
    if req.beneficiaries.is_empty() {
        if !req.gross_amount_override.is_finite() || req.gross_amount_override <= 0.0 {
            return Err("At least one beneficiary / description row is required.".into());
        }
        total = (req.gross_amount_override * 100.0).round() as i64;
    } else {
        for (index, beneficiary) in req.beneficiaries.iter().enumerate() {
            if beneficiary.beneficiary_name.trim().is_empty() {
                return Err("Beneficiary name cannot be blank.".into());
            }
            if !beneficiary.amount.is_finite() || beneficiary.amount < 0.0 {
                return Err("Beneficiary amounts must be finite and non-negative.".into());
            }
            total += (beneficiary.amount * 100.0).round() as i64;
            if index > 10000 {
                return Err("A bill cannot contain more than 10,000 beneficiary rows.".into());
            }
        }
    }
    if total <= 0 {
        return Err("Total beneficiary amount must be greater than ₹0.".into());
    }

    let deductions = [
        ("IT", req.it_deduction),
        ("CESS", req.cess_deduction),
        ("CGST", req.cgst_deduction),
        ("SGST", req.sgst_deduction),
        ("SD", req.sd_deduction),
    ];
    let mut deduction_paise = 0_i64;
    for (label, amount) in deductions {
        if !amount.is_finite() || amount < 0.0 {
            return Err(format!(
                "{} deduction must be finite and non-negative.",
                label
            ));
        }
        deduction_paise += (amount * 100.0).round() as i64;
    }
    if !req.by_transfer.is_finite() || req.by_transfer < 0.0 {
        return Err("By Transfer amount must be finite and non-negative.".into());
    }
    let bt_effective = if !req.by_transfers.is_empty() {
        let mut s = 0.0;
        for b in &req.by_transfers {
            if !b.amount.is_finite() || b.amount < 0.0 {
                return Err("Every By Transfer entry amount must be finite and non-negative.".into());
            }
            s += b.amount;
        }
        s
    } else {
        req.by_transfer
    };
    let by_transfer_paise = (bt_effective * 100.0).round() as i64;
    if deduction_paise + by_transfer_paise > total {
        return Err("Total deductions + By Transfer cannot exceed the gross bill amount.".into());
    }
    if req.vbgramg_bill_type.trim().eq_ignore_ascii_case("Wage Bill") && deduction_paise > 0 {
        return Err("Wage Bill cannot have any deductions.".into());
    }

    let mut active_charges = Vec::new();
    let mut charge_total = 0_i64;
    for (index, charge) in req.allotment_charges.iter().enumerate() {
        if !charge.amount_charged.is_finite() || charge.amount_charged < 0.0 {
            return Err("Allotment charges must be finite and non-negative.".into());
        }
        if charge.amount_charged > 0.0 && charge.allotment_key.trim().is_empty() {
            return Err("Each positive allotment charge must select an allotment.".into());
        }
        if !charge.allotment_key.trim().is_empty() && charge.amount_charged > 0.0 {
            active_charges.push(index);
            charge_total += (charge.amount_charged * 100.0).round() as i64;
        }
    }
    if charge_total > 0 && total != charge_total {
        return Err(format!(
            "Mismatch: Beneficiary total (₹{:.2}) does not equal Allotment charge total (₹{:.2}).",
            total as f64 / 100.0,
            charge_total as f64 / 100.0
        ));
    }
    Ok((total, active_charges, charge_total))
}

pub fn update_bill(conn: &mut Connection, req: &UpdateBillRequest) -> Result<BillDetail, String> {
    update_bill_with_policy(conn, req, None)
}

fn update_bill_with_policy(
    conn: &mut Connection,
    req: &UpdateBillRequest,
    action_override: Option<&str>,
) -> Result<BillDetail, String> {
    let old_bill_id = req.original_bill_id;
    let bill = &req.bill;
    let new_bill_no = bill.bill_no.trim();
    if old_bill_id <= 0 || new_bill_no.is_empty() {
        return Err("Original bill and current bill number are required.".into());
    }
    let bill_type = bill.bill_type.trim().to_ascii_uppercase();
    let vbgramg_bill_type = normalize_vbgramg_bill_type(&bill.vbgramg_bill_type)?;
    let (deduction_mode, clean_ftos, effective_deds) =
        resolve_ftos_and_deductions(bill, &vbgramg_bill_type)?;
    let mut normalized_bill = bill.clone();
    normalized_bill.it_deduction = effective_deds[0];
    normalized_bill.cess_deduction = effective_deds[1];
    normalized_bill.cgst_deduction = effective_deds[2];
    normalized_bill.sgst_deduction = effective_deds[3];
    normalized_bill.sd_deduction = effective_deds[4];
    let (_, active_charge_indices, charge_total_paise) = validate_bill_amounts(&normalized_bill)?;
    let hoa = sanitize_hoa(&bill.hoa_accounting);
    if hoa.is_empty() {
        return Err("Head of Account is required.".into());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;
    let old_detail = get_bill_detail(&tx, old_bill_id)?;
    let active_type: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![bill_type],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if active_type == 0 {
        return Err(format!(
            "Bill type '{}' does not exist or is inactive.",
            bill_type
        ));
    }
    let duplicate: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills
             WHERE bill_no = ?1 AND financial_year = ?2 AND bill_id != ?3",
            params![new_bill_no, bill.financial_year.trim(), old_bill_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if duplicate > 0 {
        return Err(format!(
            "Bill No '{}' already exists for financial year '{}'.",
            new_bill_no,
            bill.financial_year.trim()
        ));
    }
    tx.execute(
        "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, '')",
        params![hoa],
    )
    .map_err(|e| format!("Failed registering HOA '{}': {}", hoa, e))?;

    tx.execute(
        "DELETE FROM bill_allotment_map WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill allotment charges: {}", e))?;
    if charge_total_paise > 0 && !bill.allow_overdraft {
        let mut requested_by_key: std::collections::BTreeMap<&str, i64> =
            std::collections::BTreeMap::new();
        for &index in &active_charge_indices {
            let charge = &bill.allotment_charges[index];
            *requested_by_key
                .entry(charge.allotment_key.trim())
                .or_default() += (charge.amount_charged * 100.0).round() as i64;
        }
        for (allotment_key, requested) in requested_by_key {
            let remaining: Option<f64> = tx
                .query_row(
                    "SELECT remaining_balance FROM v_allotment_balances WHERE allotment_key = ?1",
                    params![allotment_key],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let remaining =
                remaining.ok_or_else(|| format!("Allotment key '{}' not found.", allotment_key))?;
            if requested > (remaining * 100.0).round() as i64 {
                return Err(format!(
                    "OVERDRAFT BLOCKED: Allotment '{}' has only ₹{:.2} remaining, cannot charge ₹{:.2}.",
                    allotment_key,
                    remaining,
                    requested as f64 / 100.0
                ));
            }
        }
    }

    let uses_status = supports_bill_and_file_status(&bill_type);
    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let (bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at) =
        if uses_status {
            let bs = if bill.bill_status.trim().is_empty() {
                if old_detail.bill_status.trim().is_empty() {
                    "Prepared".to_string()
                } else {
                    old_detail.bill_status.clone()
                }
            } else {
                normalize_bill_status(&bill.bill_status)?
            };
            let fs = if bill.file_prep_status.trim().is_empty() {
                if old_detail.file_prep_status.trim().is_empty() {
                    "Pending".to_string()
                } else {
                    old_detail.file_prep_status.clone()
                }
            } else {
                normalize_file_prep_status(&bill.file_prep_status)?
            };
            let b_ts = if bs != old_detail.bill_status {
                now_ts.clone()
            } else {
                old_detail.bill_status_updated_at.clone()
            };
            let f_ts = if fs != old_detail.file_prep_status {
                now_ts.clone()
            } else {
                old_detail.file_prep_status_updated_at.clone()
            };
            (bs, fs, b_ts, f_ts)
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };

    let gross_override = if bill.beneficiaries.is_empty() {
        round_money(bill.gross_amount_override.max(0.0))
    } else {
        0.0
    };
    let clean_bts: Vec<(f64, String)> = bill
        .by_transfers
        .iter()
        .filter(|b| b.amount.is_finite() && b.amount > 0.0)
        .map(|b| (round_money(b.amount), b.transfer_to.trim().to_string()))
        .collect();
    let by_transfer = if !clean_bts.is_empty() {
        round_money(clean_bts.iter().map(|(a, _)| *a).sum())
    } else {
        round_money(bill.by_transfer.max(0.0))
    };
    tx.execute(
        "UPDATE bills SET
           bill_no = ?1, bill_date = ?2, bill_type = ?3, sanction_order_no = ?4,
           sanction_date = ?5, hoa_accounting = ?6, financial_year = ?7,
           purpose_text = ?8, gp_name = ?9, vbgramg_bill_type = ?10,
           deduction_mode = ?11,
           bill_status = ?12, file_prep_status = ?13,
           bill_status_updated_at = ?14, file_prep_status_updated_at = ?15,
           it_deduction = ?16, cess_deduction = ?17,
           cgst_deduction = ?18, sgst_deduction = ?19, sd_deduction = ?20,
           by_transfer = ?21, gross_amount_override = ?22
         WHERE bill_id = ?23",
        params![
            new_bill_no,
            bill.bill_date.trim(),
            bill_type,
            bill.sanction_order_no.trim(),
            bill.sanction_date.trim(),
            hoa,
            bill.financial_year.trim(),
            bill.purpose_text.trim(),
            bill.gp_name.trim(),
            vbgramg_bill_type,
            deduction_mode,
            bill_status,
            file_prep_status,
            bill_status_updated_at,
            file_prep_status_updated_at,
            effective_deds[0],
            effective_deds[1],
            effective_deds[2],
            effective_deds[3],
            effective_deds[4],
            by_transfer,
            gross_override,
            old_bill_id
        ],
    )
    .map_err(|e| format!("Failed updating bill: {}", e))?;
    tx.execute(
        "DELETE FROM bill_by_transfers WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill By Transfer rows: {}", e))?;
    for (bt_amt, bt_to) in &clean_bts {
        tx.execute(
            "INSERT INTO bill_by_transfers (bill_id, amount, transfer_to) VALUES (?1, ?2, ?3)",
            params![old_bill_id, bt_amt, bt_to],
        )
        .map_err(|e| format!("Failed updating By Transfer rows: {}", e))?;
    }
    tx.execute(
        "DELETE FROM bill_ftos WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill FTOs: {}", e))?;
    for fto in &clean_ftos {
        tx.execute(
            "INSERT INTO bill_ftos (
                bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                cgst_deduction, sgst_deduction, sd_deduction
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                old_bill_id,
                fto.fto_no,
                fto.fto_amount,
                fto.it_deduction,
                fto.cess_deduction,
                fto.cgst_deduction,
                fto.sgst_deduction,
                fto.sd_deduction
            ],
        )
        .map_err(|e| format!("Failed updating FTO rows: {}", e))?;
    }
    tx.execute(
        "DELETE FROM beneficiaries WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill beneficiaries: {}", e))?;
    for beneficiary in &bill.beneficiaries {
        tx.execute(
            "INSERT INTO beneficiaries (bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                old_bill_id,
                new_bill_no,
                beneficiary.beneficiary_name.trim(),
                round_money(beneficiary.amount),
                beneficiary.grn_number.trim(),
                beneficiary.challan_no.trim(),
                beneficiary.challan_date.trim()
            ],
        )
        .map_err(|e| format!("Failed updating beneficiary rows: {}", e))?;
    }
    for index in active_charge_indices {
        let charge = &bill.allotment_charges[index];
        tx.execute(
            "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                old_bill_id,
                new_bill_no,
                charge.allotment_key.trim(),
                round_money(charge.amount_charged)
            ],
        )
        .map_err(|e| format!("Failed updating allotment charges: {}", e))?;
    }
    let updated_detail = get_bill_detail(&tx, old_bill_id)?;
    let action = action_override.unwrap_or(if old_detail.bill_type != updated_detail.bill_type {
        "bill_type_reassigned"
    } else {
        "bill_updated"
    });
    insert_bill_audit_history(
        &tx,
        action,
        current_audit_actor(),
        Some(&old_detail),
        Some(&updated_detail),
    )?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_updated', ?1, ?2)",
        params![
            old_bill_id.to_string(),
            serde_json::to_string(&old_detail).map_err(|e| e.to_string())?
        ],
    )
    .map_err(|e| format!("Failed recording bill edit: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    get_bill_detail(conn, old_bill_id)
}


pub fn list_bills(
    conn: &Connection,
    financial_year: Option<&str>,
) -> Result<Vec<BillSummary>, String> {
    let mut sql = String::from(
        "SELECT
            b.bill_id,
            b.bill_no,
            b.bill_date,
            b.bill_type,
            b.sanction_order_no,
            b.sanction_date,
            b.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            b.financial_year,
            b.purpose_text,
            b.gp_name,
            b.vbgramg_bill_type,
            b.deduction_mode,
            b.bill_status,
            b.file_prep_status,
            b.bill_status_updated_at,
            b.file_prep_status_updated_at,
            ROUND(CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END, 2) AS total_amount,
            ROUND(b.it_deduction, 2),
            ROUND(b.cess_deduction, 2),
            ROUND(b.cgst_deduction, 2),
            ROUND(b.sgst_deduction, 2),
            ROUND(b.sd_deduction, 2),
            ROUND((CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END) - b.it_deduction - b.cess_deduction - b.cgst_deduction - b.sgst_deduction - b.sd_deduction - b.by_transfer, 2),
            COALESCE(ben.ben_count, 0) AS beneficiary_count,
            COALESCE(fto_agg.fto_count, 0) AS fto_count,
            COALESCE(fto_agg.fto_csv, '') AS fto_numbers_csv,
            COALESCE(amap.allot_csv, '') AS allotment_keys_csv,
            b.created_at,
            ROUND(b.by_transfer, 2),
            COALESCE(bt_agg.bt_details, ''),
            COALESCE(b.reference_no, ''),
            COALESCE(b.tr_form_no, ''),
            COALESCE(b.treasury_module, ''),
            COALESCE(b.token_no, ''),
            COALESCE(b.token_date, ''),
            COALESCE(b.tv_no, ''),
            COALESCE(b.tv_date, ''),
            COALESCE(b.cheque_no, ''),
            COALESCE(b.treasury_passed_date, '')
         FROM bills b
         LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
         LEFT JOIN (
             SELECT bill_id, SUM(amount) AS total_amt, COUNT(*) AS ben_count
             FROM beneficiaries
             GROUP BY bill_id
         ) ben ON ben.bill_id = b.bill_id
         LEFT JOIN (
             SELECT bill_id, COUNT(*) AS fto_count, GROUP_CONCAT(fto_no, ', ') AS fto_csv
             FROM bill_ftos
             GROUP BY bill_id
         ) fto_agg ON fto_agg.bill_id = b.bill_id
         LEFT JOIN (
             SELECT bill_id,
                    GROUP_CONCAT(
                        CASE WHEN TRIM(transfer_to) != '' THEN printf('%.0f', amount) || ' -> ' || TRIM(transfer_to)
                             ELSE printf('%.0f', amount) END,
                        '; '
                    ) AS bt_details
             FROM bill_by_transfers
             GROUP BY bill_id
         ) bt_agg ON bt_agg.bill_id = b.bill_id
         LEFT JOIN (
             SELECT m.bill_id, GROUP_CONCAT(a.wbifms_allotment_id, ', ') AS allot_csv
             FROM bill_allotment_map m
             LEFT JOIN allotments a ON a.allotment_key = m.allotment_key
             GROUP BY m.bill_id
         ) amap ON amap.bill_id = b.bill_id",
    );

    let filter_fy = financial_year
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "ALL");

    if filter_fy.is_some() {
        sql.push_str(" WHERE COALESCE(b.is_rejected, 0) = 0 AND b.financial_year = ?1");
    } else {
        sql.push_str(" WHERE COALESCE(b.is_rejected, 0) = 0");
    }

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<BillSummary> {
        Ok(BillSummary {
            bill_id: row.get(0)?,
            bill_no: row.get(1)?,
            bill_date: row.get(2)?,
            bill_type: row.get(3)?,
            sanction_order_no: row.get(4)?,
            sanction_date: row.get(5)?,
            hoa_accounting: row.get(6)?,
            hoa_description: row.get(7)?,
            financial_year: row.get(8)?,
            purpose_text: row.get(9)?,
            gp_name: row.get(10)?,
            vbgramg_bill_type: row.get(11)?,
            deduction_mode: row.get(12)?,
            bill_status: row.get(13)?,
            file_prep_status: row.get(14)?,
            bill_status_updated_at: row.get(15)?,
            file_prep_status_updated_at: row.get(16)?,
            total_amount: row.get(17)?,
            it_deduction: row.get(18)?,
            cess_deduction: row.get(19)?,
            cgst_deduction: row.get(20)?,
            sgst_deduction: row.get(21)?,
            sd_deduction: row.get(22)?,
            by_transfer: row.get(29)?,
            by_transfer_details: row.get(30)?,
            reference_no: row.get(31)?,
            tr_form_no: row.get(32)?,
            treasury_module: row.get(33)?,
            token_no: row.get(34)?,
            token_date: row.get(35)?,
            tv_no: row.get(36)?,
            tv_date: row.get(37)?,
            cheque_no: row.get(38)?,
            treasury_passed_date: row.get(39)?,
            net_amount: row.get(23)?,
            beneficiary_count: row.get(24)?,
            fto_count: row.get(25)?,
            fto_numbers_csv: row.get(26)?,
            allotment_keys_csv: row.get(27)?,
            created_at: row.get(28)?,
        })
    };

    let mut rows = if let Some(fy) = filter_fy {
        stmt.query_map(params![fy], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    // Default sort: by bill date (newest bill date first, not creation order)
    rows.sort_by(|a, b| {
        let da = parse_bill_date_sort_key(&a.bill_date);
        let db = parse_bill_date_sort_key(&b.bill_date);
        db.cmp(&da).then_with(|| b.bill_id.cmp(&a.bill_id))
    });

    Ok(rows)
}

pub fn get_bill_detail(conn: &Connection, bill_id: i64) -> Result<BillDetail, String> {
    let header = conn
        .query_row(
            "SELECT b.bill_no, b.bill_date, b.bill_type, b.sanction_order_no, b.sanction_date,
                    b.hoa_accounting, COALESCE(h.description, ''), b.financial_year,
                    b.purpose_text, b.it_deduction, b.cess_deduction, b.cgst_deduction,
                    b.sgst_deduction, b.sd_deduction, b.created_at, b.bill_id,
                    b.gp_name, b.vbgramg_bill_type, b.deduction_mode, b.bill_status, b.file_prep_status,
                    b.bill_status_updated_at, b.file_prep_status_updated_at,
                    b.by_transfer, b.gross_amount_override
             FROM bills b
             LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
             WHERE b.bill_id = ?1",
            params![bill_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, f64>(9)?,
                    row.get::<_, f64>(10)?,
                    row.get::<_, f64>(11)?,
                    row.get::<_, f64>(12)?,
                    row.get::<_, f64>(13)?,
                    row.get::<_, String>(14)?,
                    row.get::<_, i64>(15)?,
                    row.get::<_, String>(16)?,
                    row.get::<_, String>(17)?,
                    row.get::<_, String>(18)?,
                    row.get::<_, String>(19)?,
                    row.get::<_, String>(20)?,
                    row.get::<_, String>(21)?,
                    row.get::<_, String>(22)?,
                    row.get::<_, f64>(23)?,
                    row.get::<_, f64>(24)?,
                ))
            },
        )
        .map_err(|e| format!("Bill ID '{}' not found: {}", bill_id, e))?;

    let mut ben_stmt = conn
        .prepare(
            "SELECT id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             FROM beneficiaries WHERE bill_id = ?1 ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let beneficiaries = ben_stmt
        .query_map(params![bill_id], |row| {
            Ok(BeneficiaryRow {
                id: row.get(0)?,
                bill_no: row.get(1)?,
                beneficiary_name: row.get(2)?,
                amount: row.get(3)?,
                grn_number: row.get(4)?,
                challan_no: row.get(5)?,
                challan_date: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut fto_stmt = conn
        .prepare(
            "SELECT id, bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                    cgst_deduction, sgst_deduction, sd_deduction
             FROM bill_ftos WHERE bill_id = ?1 ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let ftos = fto_stmt
        .query_map(params![bill_id], |row| {
            let amt: f64 = row.get(3)?;
            let it: f64 = row.get(4)?;
            let cess: f64 = row.get(5)?;
            let cgst: f64 = row.get(6)?;
            let sgst: f64 = row.get(7)?;
            let sd: f64 = row.get(8)?;
            Ok(BillFtoRow {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                fto_no: row.get(2)?,
                fto_amount: amt,
                it_deduction: it,
                cess_deduction: cess,
                cgst_deduction: cgst,
                sgst_deduction: sgst,
                sd_deduction: sd,
                net_amount: round_money((amt - it - cess - cgst - sgst - sd).max(0.0)),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut ch_stmt = conn
        .prepare(
            "SELECT m.id, m.bill_no, m.allotment_key, COALESCE(a.wbifms_allotment_id, ''),
                    COALESCE(a.memo_no, ''), COALESCE(a.allotment_date, ''), m.amount_charged
             FROM bill_allotment_map m
             LEFT JOIN allotments a ON a.allotment_key = m.allotment_key
             WHERE m.bill_id = ?1
             ORDER BY m.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let allotment_charges = ch_stmt
        .query_map(params![bill_id], |row| {
            Ok(BillAllotmentChargeRow {
                id: row.get(0)?,
                bill_no: row.get(1)?,
                allotment_key: row.get(2)?,
                wbifms_allotment_id: row.get(3)?,
                memo_no: row.get(4)?,
                allotment_date: row.get(5)?,
                amount_charged: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut bt_stmt = conn
        .prepare("SELECT id, bill_id, amount, transfer_to FROM bill_by_transfers WHERE bill_id = ?1 ORDER BY id ASC")
        .map_err(|e| e.to_string())?;
    let by_transfers = bt_stmt
        .query_map(params![bill_id], |row| {
            Ok(crate::models::BillByTransferRow {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                amount: row.get(2)?,
                transfer_to: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let treasury = conn
        .query_row(
            "SELECT COALESCE(reference_no, ''), COALESCE(tr_form_no, ''), COALESCE(treasury_module, ''),
                    COALESCE(token_no, ''), COALESCE(token_date, ''), COALESCE(tv_no, ''),
                    COALESCE(tv_date, ''), COALESCE(cheque_no, ''), COALESCE(treasury_passed_date, '')
             FROM bills WHERE bill_id = ?1",
            params![bill_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                ))
            },
        )
        .unwrap_or_default();

    let total_amount: f64 = if beneficiaries.is_empty() {
        header.24
    } else {
        beneficiaries.iter().map(|b| b.amount).sum()
    };
    let total_amount = (total_amount * 100.0).round() / 100.0;
    let by_transfer = if !by_transfers.is_empty() {
        round_money(by_transfers.iter().map(|b| b.amount).sum())
    } else {
        round_money(header.23)
    };
    let net_amount = round_money(
        total_amount - header.9 - header.10 - header.11 - header.12 - header.13 - by_transfer,
    );

    Ok(BillDetail {
        bill_id: header.15,
        bill_no: header.0,
        bill_date: header.1,
        bill_type: header.2,
        sanction_order_no: header.3,
        sanction_date: header.4,
        hoa_accounting: header.5,
        hoa_description: header.6,
        financial_year: header.7,
        purpose_text: header.8,
        gp_name: header.16,
        vbgramg_bill_type: header.17,
        deduction_mode: header.18,
        bill_status: header.19,
        file_prep_status: header.20,
        bill_status_updated_at: header.21,
        file_prep_status_updated_at: header.22,
        total_amount,
        it_deduction: header.9,
        cess_deduction: header.10,
        cgst_deduction: header.11,
        sgst_deduction: header.12,
        sd_deduction: header.13,
        by_transfer,
        by_transfers,
        reference_no: treasury.0,
        tr_form_no: treasury.1,
        treasury_module: treasury.2,
        token_no: treasury.3,
        token_date: treasury.4,
        tv_no: treasury.5,
        tv_date: treasury.6,
        cheque_no: treasury.7,
        treasury_passed_date: treasury.8,
        gross_amount_override: round_money(header.24),
        net_amount,
        total_amount_words: rupees_to_words(total_amount),
        beneficiaries,
        ftos,
        allotment_charges,
        created_at: header.14,
    })
}

pub fn commit_eb02_bills(
    conn: &mut Connection,
    req: &crate::models::Eb02CommitRequest,
) -> Result<crate::models::Eb02CommitSummary, String> {
    let mut inserted_count = 0usize;
    let mut skipped_existing_count = 0usize;
    let mut inserted_bill_nos = Vec::new();
    let mut errors = Vec::new();

    for item in &req.bills {
        let bill_no = item.bill_no.trim();
        let fy = item.financial_year.trim();
        if bill_no.is_empty() || fy.is_empty() {
            errors.push("Skipped bill with empty bill number or financial year.".into());
            continue;
        }
        if let Some(num) = crate::eb02_parser::extract_numeric_bill_no(bill_no) {
            if let Ok(Some((existing_no, _))) =
                crate::eb02_parser::db_bill_exists_by_numeric(conn, fy, &num)
            {
                skipped_existing_count += 1;
                errors.push(format!(
                    "Skipped '{}' (numeric '{}' already exists as '{}' in FY {}).",
                    bill_no, num, existing_no, fy
                ));
                continue;
            }
        }
        let bill_type = item.bill_type.trim().to_ascii_uppercase();
        let gross = round_money(item.gross_amount.max(0.0));
        let bt = round_money(item.by_transfer.max(0.0));
        if gross <= 0.0 {
            errors.push(format!("Skipped '{}': gross amount must be > 0.", bill_no));
            continue;
        }
        let without_ben = item.without_beneficiary || bill_type == "BENEFICIARY";
        let beneficiaries = if without_ben {
            Vec::new()
        } else {
            let desc = if item.description.trim().is_empty() {
                if item.purpose_text.trim().is_empty() {
                    "UNKNOWN".to_string()
                } else {
                    item.purpose_text.trim().to_string()
                }
            } else {
                item.description.trim().to_string()
            };
            vec![crate::models::BeneficiaryInput {
                beneficiary_name: desc,
                amount: gross,
                grn_number: String::new(),
                challan_no: String::new(),
                challan_date: String::new(),
            }]
        };
        let create_req = CreateBillRequest {
            bill_no: bill_no.to_string(),
            bill_date: item.bill_date.trim().to_string(),
            bill_type,
            sanction_order_no: item.reference_no.trim().to_string(),
            sanction_date: item.bill_date.trim().to_string(),
            hoa_accounting: item.hoa_accounting.trim().to_string(),
            financial_year: fy.to_string(),
            purpose_text: item.purpose_text.trim().to_string(),
            by_transfer: bt,
            by_transfers: Vec::new(),
            gross_amount_override: if without_ben { gross } else { 0.0 },
            beneficiaries,
            allotment_charges: Vec::new(),
            allow_overdraft: true,
            ..Default::default()
        };
        match create_bill(conn, &create_req) {
            Ok(detail) => {
                let passed_dt = if !item.tv_date.trim().is_empty() {
                    item.tv_date.trim()
                } else if !item.token_date.trim().is_empty() {
                    item.token_date.trim()
                } else {
                    ""
                };
                let _ = conn.execute(
                    "UPDATE bills
                     SET reference_no = ?1,
                         tr_form_no = ?2,
                         treasury_module = ?3,
                         token_no = ?4,
                         token_date = ?5,
                         tv_no = ?6,
                         tv_date = ?7,
                         cheque_no = ?8,
                         treasury_passed_date = ?9
                     WHERE bill_id = ?10",
                    params![
                        item.reference_no.trim(),
                        item.tr_form_no.trim(),
                        item.module.trim(),
                        item.token_no.trim(),
                        item.token_date.trim(),
                        item.tv_no.trim(),
                        item.tv_date.trim(),
                        item.cheque_no.trim(),
                        passed_dt,
                        detail.bill_id
                    ],
                );
                inserted_count += 1;
                inserted_bill_nos.push(detail.bill_no);
            }
            Err(err) => {
                errors.push(format!("Failed '{}': {}", bill_no, err));
            }
        }
    }

    Ok(crate::models::Eb02CommitSummary {
        inserted_count,
        skipped_existing_count,
        inserted_bill_nos,
        errors,
    })
}

pub fn reconcile_eb02_treasury_metadata(
    conn: &mut Connection,
    req: &crate::models::Eb02ReconcileRequest,
) -> Result<crate::models::Eb02ReconcileSummary, String> {
    let mut updated_count = 0usize;
    let mut errors = Vec::new();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now_ts = chrono::Local::now().format("%d/%m/%Y %H:%M").to_string();

    for item in &req.items {
        if item.bill_id <= 0 {
            continue;
        }
        let passed_dt = if !item.tv_date.trim().is_empty() {
            item.tv_date.trim()
        } else if !item.token_date.trim().is_empty() {
            item.token_date.trim()
        } else {
            ""
        };
        let res = if item.mark_passed {
            tx.execute(
                "UPDATE bills
                 SET reference_no = CASE WHEN ?1 != '' THEN ?1 ELSE reference_no END,
                     tr_form_no = CASE WHEN ?2 != '' THEN ?2 ELSE tr_form_no END,
                     treasury_module = CASE WHEN ?3 != '' THEN ?3 ELSE treasury_module END,
                     token_no = CASE WHEN ?4 != '' THEN ?4 ELSE token_no END,
                     token_date = CASE WHEN ?5 != '' THEN ?5 ELSE token_date END,
                     tv_no = CASE WHEN ?6 != '' THEN ?6 ELSE tv_no END,
                     tv_date = CASE WHEN ?7 != '' THEN ?7 ELSE tv_date END,
                     cheque_no = CASE WHEN ?8 != '' THEN ?8 ELSE cheque_no END,
                     treasury_passed_date = CASE WHEN ?9 != '' THEN ?9 ELSE treasury_passed_date END,
                     bill_status = CASE WHEN TRIM(bill_status) IN ('', 'Prepared', 'Submitted') THEN 'Passed' ELSE bill_status END,
                     bill_status_updated_at = ?10
                 WHERE bill_id = ?11",
                params![
                    item.reference_no.trim(),
                    item.tr_form_no.trim(),
                    item.module.trim(),
                    item.token_no.trim(),
                    item.token_date.trim(),
                    item.tv_no.trim(),
                    item.tv_date.trim(),
                    item.cheque_no.trim(),
                    passed_dt,
                    now_ts,
                    item.bill_id
                ],
            )
        } else {
            tx.execute(
                "UPDATE bills
                 SET reference_no = CASE WHEN ?1 != '' THEN ?1 ELSE reference_no END,
                     tr_form_no = CASE WHEN ?2 != '' THEN ?2 ELSE tr_form_no END,
                     treasury_module = CASE WHEN ?3 != '' THEN ?3 ELSE treasury_module END,
                     token_no = CASE WHEN ?4 != '' THEN ?4 ELSE token_no END,
                     token_date = CASE WHEN ?5 != '' THEN ?5 ELSE token_date END,
                     tv_no = CASE WHEN ?6 != '' THEN ?6 ELSE tv_no END,
                     tv_date = CASE WHEN ?7 != '' THEN ?7 ELSE tv_date END,
                     cheque_no = CASE WHEN ?8 != '' THEN ?8 ELSE cheque_no END,
                     treasury_passed_date = CASE WHEN ?9 != '' THEN ?9 ELSE treasury_passed_date END
                 WHERE bill_id = ?10",
                params![
                    item.reference_no.trim(),
                    item.tr_form_no.trim(),
                    item.module.trim(),
                    item.token_no.trim(),
                    item.token_date.trim(),
                    item.tv_no.trim(),
                    item.tv_date.trim(),
                    item.cheque_no.trim(),
                    passed_dt,
                    item.bill_id
                ],
            )
        };
        match res {
            Ok(n) if n > 0 => updated_count += 1,
            Ok(_) => errors.push(format!("Bill ID {} not found.", item.bill_id)),
            Err(e) => errors.push(format!("Bill ID {}: {}", item.bill_id, e)),
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(crate::models::Eb02ReconcileSummary {
        updated_count,
        errors,
    })
}

pub fn update_bill_treasury_manual(
    conn: &mut Connection,
    bill_id: i64,
    req: &crate::models::ManualTreasuryUpdateRequest,
) -> Result<BillDetail, String> {
    if bill_id <= 0 {
        return Err("Invalid bill ID.".into());
    }
    let before_detail = get_bill_detail(conn, bill_id).ok();
    let passed_dt = if !req.treasury_passed_date.trim().is_empty() {
        req.treasury_passed_date.trim().to_string()
    } else if req.mark_passed && !req.tv_date.trim().is_empty() {
        req.tv_date.trim().to_string()
    } else {
        String::new()
    };
    let n = if req.mark_passed {
        conn.execute(
            "UPDATE bills
             SET reference_no = ?1,
                 tr_form_no = ?2,
                 treasury_module = ?3,
                 token_no = ?4,
                 token_date = ?5,
                 tv_no = ?6,
                 tv_date = ?7,
                 cheque_no = ?8,
                 treasury_passed_date = ?9,
                 bill_status = CASE WHEN UPPER(TRIM(bill_type)) IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG') THEN 'Passed' ELSE bill_status END
             WHERE bill_id = ?10",
            params![
                req.reference_no.trim(),
                req.tr_form_no.trim(),
                req.treasury_module.trim(),
                req.token_no.trim(),
                req.token_date.trim(),
                req.tv_no.trim(),
                req.tv_date.trim(),
                req.cheque_no.trim(),
                passed_dt,
                bill_id,
            ],
        )
    } else {
        conn.execute(
            "UPDATE bills
             SET reference_no = ?1,
                 tr_form_no = ?2,
                 treasury_module = ?3,
                 token_no = ?4,
                 token_date = ?5,
                 tv_no = ?6,
                 tv_date = ?7,
                 cheque_no = ?8,
                 treasury_passed_date = ?9
             WHERE bill_id = ?10",
            params![
                req.reference_no.trim(),
                req.tr_form_no.trim(),
                req.treasury_module.trim(),
                req.token_no.trim(),
                req.token_date.trim(),
                req.tv_no.trim(),
                req.tv_date.trim(),
                req.cheque_no.trim(),
                passed_dt,
                bill_id,
            ],
        )
    }
    .map_err(|e| format!("Failed updating treasury details: {}", e))?;
    if n == 0 {
        return Err(format!("Bill ID {} not found.", bill_id));
    }
    let after_detail = get_bill_detail(conn, bill_id)?;
    let _ = insert_bill_audit_history(
        conn,
        "TREASURY_UPDATED",
        current_audit_actor(),
        before_detail.as_ref(),
        Some(&after_detail),
    );
    Ok(after_detail)
}

pub fn list_attention_resolutions(
    conn: &Connection,
    category: Option<&str>,
) -> Result<Vec<crate::models::AttentionResolutionRow>, String> {
    let cat = category.unwrap_or("").trim();
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(crate::models::AttentionResolutionRow {
            id: r.get(0)?,
            category: r.get(1)?,
            entity_key: r.get(2)?,
            resolution: r.get(3)?,
            note: r.get(4)?,
            resolved_at: r.get(5)?,
        })
    };
    if cat.is_empty() {
        let mut st = conn
            .prepare(
                "SELECT id, category, entity_key, resolution, note, resolved_at
                 FROM attention_resolutions ORDER BY resolved_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    } else {
        let mut st = conn
            .prepare(
                "SELECT id, category, entity_key, resolution, note, resolved_at
                 FROM attention_resolutions WHERE category = ?1 ORDER BY resolved_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map(params![cat], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
}

pub fn upsert_attention_resolution(
    conn: &Connection,
    req: &crate::models::UpsertAttentionResolutionRequest,
) -> Result<crate::models::AttentionResolutionRow, String> {
    let category = req.category.trim();
    let entity_key = req.entity_key.trim();
    let resolution = req.resolution.trim();
    if category.is_empty() || entity_key.is_empty() || resolution.is_empty() {
        return Err("category, entity_key, and resolution are required.".into());
    }
    conn.execute(
        "INSERT INTO attention_resolutions (category, entity_key, resolution, note, resolved_at)
         VALUES (?1, ?2, ?3, ?4, datetime('now', 'localtime'))
         ON CONFLICT(category, entity_key) DO UPDATE SET
           resolution = excluded.resolution,
           note = excluded.note,
           resolved_at = datetime('now', 'localtime')",
        params![category, entity_key, resolution, req.note.trim()],
    )
    .map_err(|e| format!("Failed saving attention resolution: {}", e))?;
    conn.query_row(
        "SELECT id, category, entity_key, resolution, note, resolved_at
         FROM attention_resolutions WHERE category = ?1 AND entity_key = ?2",
        params![category, entity_key],
        |r| {
            Ok(crate::models::AttentionResolutionRow {
                id: r.get(0)?,
                category: r.get(1)?,
                entity_key: r.get(2)?,
                resolution: r.get(3)?,
                note: r.get(4)?,
                resolved_at: r.get(5)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn delete_attention_resolution(
    conn: &Connection,
    category: &str,
    entity_key: &str,
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM attention_resolutions WHERE category = ?1 AND entity_key = ?2",
        params![category.trim(), entity_key.trim()],
    )
    .map_err(|e| format!("Failed deleting attention resolution: {}", e))?;
    Ok(())
}


pub fn bulk_update_bill_statuses(
    conn: &mut Connection,
    req: &BulkUpdateBillStatusRequest,
) -> Result<usize, String> {
    if req.bill_ids.is_empty() {
        return Err("Select at least one bill to update status.".into());
    }
    if req.bill_ids.len() > 5000 {
        return Err("Bulk status update is limited to 5,000 bills at once.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = req.bill_ids.iter().copied().collect();
    if unique_ids.len() != req.bill_ids.len() || unique_ids.iter().any(|id| *id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let next_bill_status = req
        .bill_status
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(normalize_bill_status)
        .transpose()?;
    let next_file_status = req
        .file_prep_status
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(normalize_file_prep_status)
        .transpose()?;

    if next_bill_status.is_none() && next_file_status.is_none() {
        return Err("Choose a Bill Status and/or File Preparation Status to apply.".into());
    }

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut updated_count = 0usize;

    for &bill_id in &req.bill_ids {
        let before = get_bill_detail(&tx, bill_id)?;
        if !supports_bill_and_file_status(&before.bill_type) {
            return Err(format!(
                "Bill and file status only apply to VB-G RAM-G and WBJIT bills (bill '{}' is '{}').",
                before.bill_no, before.bill_type
            ));
        }
        let bill_changed = next_bill_status
            .as_ref()
            .is_some_and(|s| s != &before.bill_status);
        let file_changed = next_file_status
            .as_ref()
            .is_some_and(|s| s != &before.file_prep_status);

        if !bill_changed && !file_changed {
            continue;
        }

        let final_bill_status = next_bill_status
            .as_ref()
            .cloned()
            .unwrap_or_else(|| before.bill_status.clone());
        let final_file_status = next_file_status
            .as_ref()
            .cloned()
            .unwrap_or_else(|| before.file_prep_status.clone());
        let final_bill_ts = if bill_changed {
            now_ts.clone()
        } else {
            before.bill_status_updated_at.clone()
        };
        let final_file_ts = if file_changed {
            now_ts.clone()
        } else {
            before.file_prep_status_updated_at.clone()
        };

        tx.execute(
            "UPDATE bills SET
                bill_status = ?1,
                file_prep_status = ?2,
                bill_status_updated_at = ?3,
                file_prep_status_updated_at = ?4
             WHERE bill_id = ?5",
            params![
                final_bill_status,
                final_file_status,
                final_bill_ts,
                final_file_ts,
                bill_id
            ],
        )
        .map_err(|e| format!("Failed updating statuses for bill '{}': {}", before.bill_no, e))?;

        let after = get_bill_detail(&tx, bill_id)?;
        let action = match (bill_changed, file_changed) {
            (true, true) => "bill_statuses_updated",
            (true, false) => "bill_status_updated",
            (false, true) => "file_prep_status_updated",
            (false, false) => unreachable!(),
        };
        insert_bill_audit_history(
            &tx,
            action,
            current_audit_actor(),
            Some(&before),
            Some(&after),
        )?;

        let mut changes = Vec::new();
        if bill_changed {
            changes.push(format!(
                "Bill Status: {} -> {}",
                before.bill_status, after.bill_status
            ));
        }
        if file_changed {
            changes.push(format!(
                "File Prep Status: {} -> {}",
                before.file_prep_status, after.file_prep_status
            ));
        }
        tx.execute(
            "INSERT INTO audit_events (event_type, entity_key, details)
             VALUES (?1, ?2, ?3)",
            params![action, before.bill_no, changes.join("; ")],
        )
        .map_err(|e| format!("Failed logging status change: {}", e))?;

        updated_count += 1;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(updated_count)
}

/// Atomically deletes a bill after recording a full snapshot in `bill_audit_history`
/// and `audit_events`; ON DELETE CASCADE deletes child rows in `beneficiaries` and
/// `bill_allotment_map`, restoring balances.
pub fn delete_bill(conn: &mut Connection, bill_id: i64) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let before = get_bill_detail(&tx, bill_id)?;
    insert_bill_audit_history(
        &tx,
        "bill_deleted",
        current_audit_actor(),
        Some(&before),
        None,
    )?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_deleted', ?1, ?2)",
        params![
            before.bill_no,
            format!(
                "Deleted bill #{} ({}, FY {}, ₹{:.2})",
                before.bill_id, before.bill_type, before.financial_year, before.total_amount
            )
        ],
    )
    .map_err(|e| format!("Failed logging bill deletion: {}", e))?;
    let affected = tx
        .execute("DELETE FROM bills WHERE bill_id = ?1", params![bill_id])
        .map_err(|e| format!("Failed deleting bill ID '{}': {}", bill_id, e))?;
    if affected == 0 {
        return Err(format!("Bill ID '{}' does not exist.", bill_id));
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Bulk-links (or re-links) selected bills so each bill's gross amount is charged
/// against `allotment_key`, recording `bill_allotment_assigned` in `bill_audit_history`.
pub fn assign_allotment_to_bills(
    conn: &mut Connection,
    bill_ids: &[i64],
    allotment_key: &str,
    allow_overdraft: bool,
) -> Result<usize, String> {
    let target_key = allotment_key.trim().to_string();
    if bill_ids.is_empty() {
        return Err("Select at least one bill to link an allotment.".into());
    }
    if bill_ids.len() > 5000 {
        return Err("Bulk allotment assignment is limited to 5,000 bills at once.".into());
    }
    if target_key.is_empty() {
        return Err("Allotment key is required.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = bill_ids.iter().copied().collect();
    if unique_ids.len() != bill_ids.len() || unique_ids.iter().any(|id| *id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let allot_row: Option<(String, f64)> = tx
        .query_row(
            "SELECT hoa_accounting, remaining_balance
             FROM v_allotment_balances
             WHERE allotment_key = ?1",
            params![target_key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (allot_hoa, rem_balance) =
        allot_row.ok_or_else(|| format!("Allotment key '{}' not found.", target_key))?;

    let mut before_details = Vec::with_capacity(bill_ids.len());
    let mut additional_paise: i64 = 0;
    for bill_id in bill_ids {
        let detail = get_bill_detail(&tx, *bill_id)?;
        if detail.hoa_accounting != allot_hoa {
            return Err(format!(
                "Bill '{}' uses HOA {}, which does not match allotment HOA {}.",
                detail.bill_no, detail.hoa_accounting, allot_hoa
            ));
        }
        let already_on_target_paise: i64 = detail
            .allotment_charges
            .iter()
            .filter(|c| c.allotment_key == target_key)
            .map(|c| (c.amount_charged * 100.0).round() as i64)
            .sum();
        let needed_paise = (detail.total_amount * 100.0).round() as i64;
        additional_paise += needed_paise - already_on_target_paise;
        before_details.push(detail);
    }

    let rem_paise = (rem_balance * 100.0).round() as i64;
    if !allow_overdraft && additional_paise > rem_paise {
        return Err(format!(
            "OVERDRAFT BLOCKED: Allotment '{}' has ₹{:.2} remaining, cannot charge an additional ₹{:.2}.",
            target_key,
            rem_paise as f64 / 100.0,
            additional_paise as f64 / 100.0
        ));
    }

    for before in &before_details {
        tx.execute(
            "DELETE FROM bill_allotment_map WHERE bill_id = ?1",
            params![before.bill_id],
        )
        .map_err(|e| {
            format!(
                "Failed clearing existing allotment charges for '{}': {}",
                before.bill_no, e
            )
        })?;
        let charge_amt = round_money(before.total_amount);
        if charge_amt > 0.0 {
            tx.execute(
                "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
                 VALUES (?1, ?2, ?3, ?4)",
                params![before.bill_id, before.bill_no, target_key, charge_amt],
            )
            .map_err(|e| {
                format!(
                    "Failed linking allotment '{}' to bill '{}': {}",
                    target_key, before.bill_no, e
                )
            })?;
        }
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_allotment_assigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(before_details.len())
}

