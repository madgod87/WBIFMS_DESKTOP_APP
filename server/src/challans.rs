//! Quarterly TDS / GST / CESS / SD / By-Transfer challan deposit tracking & reconciliation.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeductionChallanRow {
    pub id: i64,
    pub financial_year: String,
    pub quarter: String, // "Q1" | "Q2" | "Q3" | "Q4"
    pub head_type: String, // "IT" | "CESS" | "CGST" | "SGST" | "SD" | "BY_TRANSFER"
    pub grn_no: String,
    pub challan_no: String,
    pub challan_date: String,
    pub amount: f64,
    pub remarks: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveDeductionChallanRequest {
    pub financial_year: String,
    pub quarter: String,
    pub head_type: String,
    #[serde(default)]
    pub grn_no: String,
    #[serde(default)]
    pub challan_no: String,
    #[serde(default)]
    pub challan_date: String,
    pub amount: f64,
    #[serde(default)]
    pub remarks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarterlyDeductionBucket {
    pub quarter: String,
    pub head_type: String,
    pub deducted_amount: f64,
    pub deposited_amount: f64,
    pub pending_amount: f64,
    pub challan_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChallanQuarterlyReport {
    pub financial_year: String,
    pub summary: Vec<QuarterlyDeductionBucket>,
    pub challans: Vec<DeductionChallanRow>,
}

fn quarter_from_ddmmyyyy(date: &str) -> &'static str {
    let parts: Vec<&str> = date.trim().split('/').collect();
    if parts.len() != 3 {
        return "Q1";
    }
    match parts[1].parse::<u32>().unwrap_or(4) {
        4..=6 => "Q1",
        7..=9 => "Q2",
        10..=12 => "Q3",
        _ => "Q4",
    }
}

pub fn list_challans(
    conn: &Connection,
    fy: Option<&str>,
) -> Result<Vec<DeductionChallanRow>, String> {
    let fy_clean = fy.unwrap_or("").trim();
    let has_fy = !fy_clean.is_empty() && !fy_clean.eq_ignore_ascii_case("ALL");
    let sql = if has_fy {
        "SELECT id, financial_year, quarter, head_type, grn_no, challan_no, challan_date, amount, remarks, created_at
         FROM deduction_challans WHERE financial_year = ?1 ORDER BY quarter ASC, head_type ASC, id DESC"
    } else {
        "SELECT id, financial_year, quarter, head_type, grn_no, challan_no, challan_date, amount, remarks, created_at
         FROM deduction_challans ORDER BY financial_year DESC, quarter ASC, head_type ASC, id DESC"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let map = |r: &rusqlite::Row<'_>| -> rusqlite::Result<DeductionChallanRow> {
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
    };
    if has_fy {
        stmt.query_map(params![fy_clean], map)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    } else {
        stmt.query_map([], map)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
}

pub fn create_challan(
    conn: &Connection,
    req: &SaveDeductionChallanRequest,
) -> Result<DeductionChallanRow, String> {
    let fy = req.financial_year.trim();
    let q = req.quarter.trim().to_ascii_uppercase();
    let head = req.head_type.trim().to_ascii_uppercase();
    if fy.is_empty() {
        return Err("Financial year is required.".into());
    }
    if !matches!(q.as_str(), "Q1" | "Q2" | "Q3" | "Q4") {
        return Err("Quarter must be Q1, Q2, Q3, or Q4.".into());
    }
    if !matches!(head.as_str(), "IT" | "CESS" | "CGST" | "SGST" | "SD" | "BY_TRANSFER") {
        return Err("Invalid deduction head type.".into());
    }
    if !req.amount.is_finite() || req.amount <= 0.0 {
        return Err("Challan amount must be greater than zero.".into());
    }
    let rounded = (req.amount * 100.0).round() / 100.0;
    conn.execute(
        "INSERT INTO deduction_challans (financial_year, quarter, head_type, grn_no, challan_no, challan_date, amount, remarks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            fy,
            q,
            head,
            req.grn_no.trim(),
            req.challan_no.trim(),
            req.challan_date.trim(),
            rounded,
            req.remarks.trim()
        ],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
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
    .map_err(|e| e.to_string())
}

pub fn delete_challan(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM deduction_challans WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_quarterly_report(
    conn: &Connection,
    fy: Option<&str>,
) -> Result<ChallanQuarterlyReport, String> {
    let fy_clean = fy.unwrap_or("ALL").trim();
    let fy_opt = if fy_clean.is_empty() || fy_clean.eq_ignore_ascii_case("ALL") {
        None
    } else {
        Some(fy_clean)
    };

    let mut deducted: BTreeMap<(String, String), f64> = BTreeMap::new();
    let sql = if fy_opt.is_some() {
        "SELECT bill_date, it_deduction, cess_deduction, cgst_deduction, sgst_deduction, sd_deduction, by_transfer
         FROM bills WHERE financial_year = ?1"
    } else {
        "SELECT bill_date, it_deduction, cess_deduction, cgst_deduction, sgst_deduction, sd_deduction, by_transfer
         FROM bills"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let collect = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(String, [f64; 6])> {
        Ok((
            r.get(0)?,
            [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?],
        ))
    };
    let bill_rows: Vec<(String, [f64; 6])> = if let Some(f) = fy_opt {
        stmt.query_map(params![f], collect)
            .map_err(|e| e.to_string())?
            .flatten()
            .collect()
    } else {
        stmt.query_map([], collect)
            .map_err(|e| e.to_string())?
            .flatten()
            .collect()
    };
    let heads = ["IT", "CESS", "CGST", "SGST", "SD", "BY_TRANSFER"];
    for (dt, vals) in bill_rows {
        let q = quarter_from_ddmmyyyy(&dt).to_string();
        for (i, v) in vals.iter().enumerate() {
            if *v > 0.0 {
                *deducted.entry((q.clone(), heads[i].to_string())).or_insert(0.0) += *v;
            }
        }
    }

    let challans = list_challans(conn, fy_opt)?;
    let mut deposited: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();
    for ch in &challans {
        let entry = deposited
            .entry((ch.quarter.clone(), ch.head_type.clone()))
            .or_insert((0.0, 0));
        entry.0 += ch.amount;
        entry.1 += 1;
    }

    let mut summary = Vec::new();
    for q in ["Q1", "Q2", "Q3", "Q4"] {
        for h in heads {
            let key = (q.to_string(), h.to_string());
            let ded = (*deducted.get(&key).unwrap_or(&0.0) * 100.0).round() / 100.0;
            let (dep, cnt) = deposited.get(&key).copied().unwrap_or((0.0, 0));
            let dep_r = (dep * 100.0).round() / 100.0;
            if ded > 0.0 || dep_r > 0.0 {
                summary.push(QuarterlyDeductionBucket {
                    quarter: q.to_string(),
                    head_type: h.to_string(),
                    deducted_amount: ded,
                    deposited_amount: dep_r,
                    pending_amount: ((ded - dep_r) * 100.0).round() / 100.0,
                    challan_count: cnt,
                });
            }
        }
    }

    Ok(ChallanQuarterlyReport {
        financial_year: fy_opt.unwrap_or("ALL").to_string(),
        summary,
        challans,
    })
}
