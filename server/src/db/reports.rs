use super::*;

pub fn report_emd_beneficiaries(
    conn: &Connection,
    financial_year: &str,
) -> Result<Vec<EmdBeneficiaryReportRow>, String> {
    let filter_fy = {
        let trimmed = financial_year.trim();
        if trimmed.is_empty() || trimmed == "ALL" {
            None
        } else {
            Some(trimmed.to_string())
        }
    };
    let mut sql = String::from(
        "SELECT b.bill_no, b.bill_date, b.sanction_order_no, b.sanction_date,
                b.hoa_accounting, b.financial_year,
                ben.beneficiary_name, ben.grn_number, ben.challan_no, ben.challan_date,
                ROUND(ben.amount, 2)
         FROM beneficiaries ben
         JOIN bills b ON b.bill_id = ben.bill_id
         WHERE b.bill_type = 'EMD'",
    );
    if filter_fy.is_some() {
        sql.push_str(" AND b.financial_year = ?1");
    }
    sql.push_str(" ORDER BY b.created_at DESC, b.bill_no ASC, ben.id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<EmdBeneficiaryReportRow> {
        Ok(EmdBeneficiaryReportRow {
            bill_no: row.get(0)?,
            bill_date: row.get(1)?,
            sanction_order_no: row.get(2)?,
            sanction_date: row.get(3)?,
            hoa_accounting: row.get(4)?,
            financial_year: row.get(5)?,
            beneficiary_name: row.get(6)?,
            grn_number: row.get(7)?,
            challan_no: row.get(8)?,
            challan_date: row.get(9)?,
            amount: row.get(10)?,
        })
    };

    if let Some(fy) = filter_fy {
        stmt.query_map(params![fy], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    } else {
        stmt.query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
}

pub fn report_pba_beneficiaries(
    conn: &Connection,
    financial_year: &str,
) -> Result<Vec<PbaBeneficiaryReportRow>, String> {
    let filter_fy = {
        let trimmed = financial_year.trim();
        if trimmed.is_empty() || trimmed == "ALL" {
            None
        } else {
            Some(trimmed.to_string())
        }
    };
    let mut sql = String::from(
        "SELECT b.bill_no, b.bill_date, b.sanction_order_no, b.sanction_date,
                b.hoa_accounting, b.financial_year, b.purpose_text,
                ben.beneficiary_name, ROUND(ben.amount, 2)
         FROM beneficiaries ben
         JOIN bills b ON b.bill_id = ben.bill_id
         WHERE b.bill_type = 'BENEFICIARY'",
    );
    if filter_fy.is_some() {
        sql.push_str(" AND b.financial_year = ?1");
    }
    sql.push_str(" ORDER BY b.created_at DESC, b.bill_no ASC, ben.id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<PbaBeneficiaryReportRow> {
        Ok(PbaBeneficiaryReportRow {
            bill_no: row.get(0)?,
            bill_date: row.get(1)?,
            sanction_order_no: row.get(2)?,
            sanction_date: row.get(3)?,
            hoa_accounting: row.get(4)?,
            financial_year: row.get(5)?,
            purpose_text: row.get(6)?,
            beneficiary_name: row.get(7)?,
            amount: row.get(8)?,
        })
    };

    if let Some(fy) = filter_fy {
        stmt.query_map(params![fy], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    } else {
        stmt.query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }
}

pub fn report_bill_deductions(
    conn: &Connection,
    financial_year: &str,
) -> Result<Vec<BillDeductionsReportRow>, String> {
    let filter_fy = {
        let trimmed = financial_year.trim();
        if trimmed.is_empty() || trimmed == "ALL" {
            None
        } else {
            Some(trimmed.to_string())
        }
    };
    let mut sql = String::from(
        "SELECT b.bill_id, b.bill_no, b.bill_date, b.bill_type,
                b.sanction_order_no, b.sanction_date, b.hoa_accounting,
                b.financial_year, b.purpose_text,
                ROUND(COALESCE(SUM(ben.amount), 0.0), 2) AS gross_amount,
                ROUND(b.it_deduction, 2), ROUND(b.cess_deduction, 2),
                ROUND(b.cgst_deduction, 2), ROUND(b.sgst_deduction, 2),
                ROUND(b.sd_deduction, 2),
                ROUND(COALESCE(SUM(ben.amount), 0.0) - b.it_deduction -
                    b.cess_deduction - b.cgst_deduction - b.sgst_deduction -
                    b.sd_deduction, 2) AS net_amount
         FROM bills b
         LEFT JOIN beneficiaries ben ON ben.bill_id = b.bill_id
         WHERE (b.it_deduction > 0 OR b.cess_deduction > 0 OR
                b.cgst_deduction > 0 OR b.sgst_deduction > 0 OR b.sd_deduction > 0)",
    );
    if filter_fy.is_some() {
        sql.push_str(" AND b.financial_year = ?1");
    }
    sql.push_str(
        " GROUP BY b.bill_id
          ORDER BY b.created_at DESC, b.bill_date DESC, b.bill_no ASC",
    );

    let mut stmt = conn.prepare(&sql).map_err(|error| error.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<BillDeductionsReportRow> {
        Ok(BillDeductionsReportRow {
            bill_id: row.get(0)?,
            bill_no: row.get(1)?,
            bill_date: row.get(2)?,
            bill_type: row.get(3)?,
            sanction_order_no: row.get(4)?,
            sanction_date: row.get(5)?,
            hoa_accounting: row.get(6)?,
            financial_year: row.get(7)?,
            purpose_text: row.get(8)?,
            gross_amount: row.get(9)?,
            it_deduction: row.get(10)?,
            cess_deduction: row.get(11)?,
            cgst_deduction: row.get(12)?,
            sgst_deduction: row.get(13)?,
            sd_deduction: row.get(14)?,
            net_amount: row.get(15)?,
        })
    };

    if let Some(fy) = filter_fy {
        stmt.query_map(params![fy], map_row)
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    } else {
        stmt.query_map([], map_row)
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }
}

pub fn extract_mgnrega_gp_name(agency_name: &str) -> Option<String> {
    let upper = agency_name.trim().to_ascii_uppercase();
    let stripped = if let Some(s) = upper.strip_suffix("MGNREGS") {
        s.trim()
    } else if let Some(s) = upper.strip_suffix("MGNREGA") {
        s.trim()
    } else {
        return None;
    };

    let mut tokens: Vec<&str> = stripped
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    while let Some(first) = tokens.first() {
        if *first == "GPO" || *first == "GP" {
            tokens.remove(0);
        } else {
            break;
        }
    }
    while let Some(last) = tokens.last() {
        if last.chars().all(|c| c.is_ascii_digit()) && tokens.len() > 1 {
            tokens.pop();
        } else {
            break;
        }
    }

    let gp = tokens.join(" ");
    if gp.is_empty() {
        Some(stripped.to_string())
    } else {
        Some(gp)
    }
}

fn norm_gp_match(s: &str) -> String {
    s.to_ascii_uppercase().replace("CHH", "CH")
}

fn match_gp_in_text(text: &str, gps_sorted_desc: &[(String, String)]) -> Option<String> {
    let tokens: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(norm_gp_match)
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let joined_words = format!(" {} ", tokens.join(" "));
    for (gp_norm, gp_orig) in gps_sorted_desc {
        let needle = format!(" {} ", gp_norm);
        if joined_words.contains(&needle) {
            return Some(gp_orig.clone());
        }
    }
    None
}

pub fn report_wbjit_mgnrega(
    conn: &Connection,
    financial_year: &str,
) -> Result<WbjitMgnregaReport, String> {
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

    let fy_label = if financial_year.trim().is_empty() {
        "ALL".to_string()
    } else {
        financial_year.trim().to_string()
    };
    let filter_fy = (fy_label != "ALL").then_some(fy_label.clone());

    let mut allot_sql = String::from(
        "SELECT a.allotment_key, a.hoa_accounting, COALESCE(h.description, ''),
                a.agency_name, ROUND(a.allotted_amount, 2), ROUND(a.withdrawal, 2)
         FROM allotments a
         LEFT JOIN hoa_master h ON h.hoa_accounting = a.hoa_accounting
         WHERE (UPPER(TRIM(a.agency_name)) LIKE '%MGNREGS'
                OR UPPER(TRIM(a.agency_name)) LIKE '%MGNREGA')",
    );
    if filter_fy.is_some() {
        allot_sql.push_str(" AND a.financial_year = ?1");
    }

    struct RawAllot {
        key: String,
        hoa: String,
        hoa_desc: String,
        gp_name: String,
        agency_name: String,
        allotted: f64,
        withdrawal: f64,
    }

    let raw_allots: Vec<RawAllot> = {
        let mut stmt = conn.prepare(&allot_sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Option<RawAllot>> {
            let agency_name: String = r.get(3)?;
            let Some(gp_name) = extract_mgnrega_gp_name(&agency_name) else {
                return Ok(None);
            };
            Ok(Some(RawAllot {
                key: r.get(0)?,
                hoa: r.get(1)?,
                hoa_desc: r.get(2)?,
                gp_name,
                agency_name,
                allotted: r.get(4)?,
                withdrawal: r.get(5)?,
            }))
        };
        let iter = if let Some(ref fy) = filter_fy {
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
        iter.into_iter().flatten().collect()
    };

    #[derive(Default)]
    struct GpAccum {
        hoa_desc: String,
        agencies: BTreeSet<String>,
        allotment_count: usize,
        total_allotted: f64,
        total_withdrawal: f64,
        bill_ids: HashSet<i64>,
        total_billed: f64,
    }

    let mut groups: BTreeMap<(String, String), GpAccum> = BTreeMap::new();
    let mut mgn_hoas: BTreeSet<String> = BTreeSet::new();
    let mut hoa_descs: HashMap<String, String> = HashMap::new();
    let mut allot_to_gp: HashMap<String, (String, String)> = HashMap::new();
    let mut all_gp_names: BTreeSet<String> = BTreeSet::new();

    for a in raw_allots {
        mgn_hoas.insert(a.hoa.clone());
        hoa_descs
            .entry(a.hoa.clone())
            .or_insert_with(|| a.hoa_desc.clone());
        all_gp_names.insert(a.gp_name.clone());
        allot_to_gp.insert(a.key.clone(), (a.hoa.clone(), a.gp_name.clone()));

        let entry = groups
            .entry((a.hoa.clone(), a.gp_name.clone()))
            .or_default();
        if entry.hoa_desc.is_empty() && !a.hoa_desc.is_empty() {
            entry.hoa_desc = a.hoa_desc.clone();
        }
        if !a.agency_name.trim().is_empty() {
            entry.agencies.insert(a.agency_name);
        }
        entry.allotment_count += 1;
        entry.total_allotted += a.allotted;
        entry.total_withdrawal += a.withdrawal;
    }

    let mut mapped_bill_totals: HashMap<i64, Vec<(String, String, f64)>> = HashMap::new();
    if !allot_to_gp.is_empty() {
        let mut stmt = conn
            .prepare(
                "SELECT bill_id, allotment_key, ROUND(amount_charged, 2) FROM bill_allotment_map",
            )
            .map_err(|e| e.to_string())?;
        let map_rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for (bill_id, akey, amt) in map_rows {
            if let Some((hoa, gp)) = allot_to_gp.get(&akey) {
                mapped_bill_totals
                    .entry(bill_id)
                    .or_default()
                    .push((hoa.clone(), gp.clone(), amt));
            }
        }
    }

    let mut gp_candidates: Vec<(String, String)> = all_gp_names
        .iter()
        .map(|g| (norm_gp_match(g), g.clone()))
        .collect();
    gp_candidates.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.1.cmp(&b.1)));

    let mut bill_sql = String::from(
        "SELECT b.bill_no, b.bill_date, b.sanction_order_no, b.hoa_accounting,
                COALESCE(h.description, ''), b.purpose_text,
                COALESCE(GROUP_CONCAT(ben.beneficiary_name, ' | '), ''),
                ROUND(COALESCE(SUM(ben.amount), 0.0), 2), b.bill_id,
                b.gp_name
         FROM bills b
         LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
         LEFT JOIN beneficiaries ben ON ben.bill_id = b.bill_id",
    );
    if filter_fy.is_some() {
        bill_sql.push_str(" WHERE b.financial_year = ?1");
    }
    bill_sql.push_str(" GROUP BY b.bill_id ORDER BY b.created_at DESC, b.bill_no ASC");

    struct RawBill {
        bill_id: i64,
        bill_no: String,
        bill_date: String,
        sanction_no: String,
        hoa: String,
        hoa_desc: String,
        purpose: String,
        ben_desc: String,
        amount: f64,
        gp_name: String,
    }

    let raw_bills: Vec<RawBill> = {
        let mut stmt = conn.prepare(&bill_sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<RawBill> {
            Ok(RawBill {
                bill_no: r.get(0)?,
                bill_date: r.get(1)?,
                sanction_no: r.get(2)?,
                hoa: r.get(3)?,
                hoa_desc: r.get(4)?,
                purpose: r.get(5)?,
                ben_desc: r.get(6)?,
                amount: r.get(7)?,
                bill_id: r.get(8)?,
                gp_name: r.get(9)?,
            })
        };
        if let Some(ref fy) = filter_fy {
            stmt.query_map(params![fy], map_row)
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        } else {
            stmt.query_map([], map_row)
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        }
    };

    let mut bill_rows: Vec<WbjitMgnregaBillRow> = Vec::new();
    const UNASSIGNED_GP: &str = "UNASSIGNED (NO GP IN DESC)";

    for b in raw_bills {
        let desc = if b.ben_desc.trim().is_empty() {
            b.purpose.trim().to_string()
        } else {
            b.ben_desc.trim().to_string()
        };

        if let Some(allocs) = mapped_bill_totals.get(&b.bill_id) {
            for (hoa, gp, amt) in allocs {
                hoa_descs
                    .entry(hoa.clone())
                    .or_insert_with(|| b.hoa_desc.clone());
                let entry = groups.entry((hoa.clone(), gp.clone())).or_default();
                if entry.hoa_desc.is_empty() && !b.hoa_desc.is_empty() {
                    entry.hoa_desc = b.hoa_desc.clone();
                }
                entry.bill_ids.insert(b.bill_id);
                entry.total_billed += *amt;
                bill_rows.push(WbjitMgnregaBillRow {
                    bill_no: b.bill_no.clone(),
                    bill_date: b.bill_date.clone(),
                    sanction_order_no: b.sanction_no.clone(),
                    hoa_accounting: hoa.clone(),
                    gp_name: gp.clone(),
                    description: desc.clone(),
                    amount: *amt,
                    match_source: "Allotment Link".to_string(),
                });
            }
            continue;
        }

        if !mgn_hoas.contains(&b.hoa) {
            continue;
        }

        let search_text = format!("{} {} {}", b.gp_name, desc, b.purpose);
        let (gp_name, match_source) = if !b.gp_name.trim().is_empty() {
            match match_gp_in_text(&b.gp_name, &gp_candidates) {
                Some(gp) => (gp, "Bill GP Field".to_string()),
                None => match match_gp_in_text(&search_text, &gp_candidates) {
                    Some(gp) => (gp, "GP Name Match".to_string()),
                    None => (UNASSIGNED_GP.to_string(), "Unassigned".to_string()),
                },
            }
        } else {
            match match_gp_in_text(&search_text, &gp_candidates) {
                Some(gp) => (gp, "GP Name Match".to_string()),
                None => (UNASSIGNED_GP.to_string(), "Unassigned".to_string()),
            }
        };

        let entry = groups.entry((b.hoa.clone(), gp_name.clone())).or_default();
        if entry.hoa_desc.is_empty() && !b.hoa_desc.is_empty() {
            entry.hoa_desc = b.hoa_desc.clone();
        }
        entry.bill_ids.insert(b.bill_id);
        entry.total_billed += b.amount;
        bill_rows.push(WbjitMgnregaBillRow {
            bill_no: b.bill_no,
            bill_date: b.bill_date,
            sanction_order_no: b.sanction_no,
            hoa_accounting: b.hoa,
            gp_name,
            description: desc,
            amount: b.amount,
            match_source,
        });
    }

    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    let mut gp_rows: Vec<WbjitMgnregaGpRow> = Vec::with_capacity(groups.len());
    #[derive(Default)]
    struct HeadAccum {
        hoa_desc: String,
        gps: BTreeSet<String>,
        allotment_count: usize,
        net_allotted: f64,
        bill_count: usize,
        total_billed: f64,
    }
    let mut heads: BTreeMap<String, HeadAccum> = BTreeMap::new();

    for ((hoa, gp_name), g) in groups {
        let net_allotted = round2(g.total_allotted - g.total_withdrawal);
        let total_billed = round2(g.total_billed);
        let available_balance = round2(net_allotted - total_billed);
        let agency_name = g.agencies.into_iter().collect::<Vec<_>>().join(", ");
        let bill_count = g.bill_ids.len();
        let hoa_desc = if !g.hoa_desc.is_empty() {
            g.hoa_desc
        } else {
            hoa_descs.get(&hoa).cloned().unwrap_or_default()
        };

        let h = heads.entry(hoa.clone()).or_default();
        if h.hoa_desc.is_empty() {
            h.hoa_desc = hoa_desc.clone();
        }
        if gp_name != UNASSIGNED_GP {
            h.gps.insert(gp_name.clone());
        }
        h.allotment_count += g.allotment_count;
        h.net_allotted = round2(h.net_allotted + net_allotted);
        h.bill_count += bill_count;
        h.total_billed = round2(h.total_billed + total_billed);

        gp_rows.push(WbjitMgnregaGpRow {
            hoa_accounting: hoa,
            hoa_description: hoa_desc,
            gp_name,
            agency_name,
            allotment_count: g.allotment_count,
            total_allotted: round2(g.total_allotted),
            total_withdrawal: round2(g.total_withdrawal),
            net_allotted,
            bill_count,
            total_billed,
            available_balance,
        });
    }

    gp_rows.sort_by(|a, b| {
        a.hoa_accounting
            .cmp(&b.hoa_accounting)
            .then_with(|| (a.gp_name == UNASSIGNED_GP).cmp(&(b.gp_name == UNASSIGNED_GP)))
            .then_with(|| a.gp_name.cmp(&b.gp_name))
    });

    let mut head_rows = Vec::with_capacity(heads.len());
    let mut grand_net = 0.0;
    let mut grand_billed = 0.0;
    for (hoa, h) in heads {
        let avail = round2(h.net_allotted - h.total_billed);
        grand_net = round2(grand_net + h.net_allotted);
        grand_billed = round2(grand_billed + h.total_billed);
        head_rows.push(WbjitMgnregaHeadRow {
            hoa_accounting: hoa,
            hoa_description: h.hoa_desc,
            gp_count: h.gps.len(),
            allotment_count: h.allotment_count,
            net_allotted: h.net_allotted,
            bill_count: h.bill_count,
            total_billed: h.total_billed,
            available_balance: avail,
        });
    }

    Ok(WbjitMgnregaReport {
        financial_year: fy_label,
        gp_rows,
        head_rows,
        bill_rows,
        total_net_allotted: grand_net,
        total_billed: grand_billed,
        total_available_balance: round2(grand_net - grand_billed),
    })
}

fn canonical_vbgramg_gp_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper == "KRISHNAGAR-I BDO OFFICE" || upper.contains("BDO OFFICE") {
        return "KRISHNAGAR-I BDO OFFICE".to_string();
    }
    let tokens: Vec<&str> = upper
        .split_whitespace()
        .filter(|t| *t != "GP" && *t != "GPO" && *t != "GRAM" && *t != "PANCHAYAT")
        .collect();
    let cleaned = if tokens.is_empty() {
        upper
    } else {
        tokens.join(" ")
    };
    if cleaned == "DOGACHI" || cleaned == "DOGACHHI" {
        return "DOGACHHI".to_string();
    }
    cleaned
}

fn classify_vbgramg_hoa(hoa: &str) -> Option<&'static str> {
    let clean = sanitize_hoa(hoa);
    // Restrict strictly to MGNREGS / VB-G RAM-G 2505 Heads of Account (101=OTHERS, 789=SC, 796=ST)
    if !clean.contains("-2505-") {
        return None;
    }
    if clean.contains("-101-") {
        Some("OTHERS")
    } else if clean.contains("-789-") {
        Some("SC")
    } else if clean.contains("-796-") {
        Some("ST")
    } else {
        None
    }
}

const KNOWN_VBGRAMG_GPS: [&str; 13] = [
    "ASANNAGAR",
    "BHALUKA",
    "BHANDERKHOLA",
    "BHATJUNGLA",
    "BHIMPUR",
    "CHAKDIGNAGAR",
    "DEYPARA",
    "DIGNAGAR",
    "DOGACHHI",
    "JOANIA",
    "PORAGACHHA",
    "RUIPUKUR",
    "KRISHNAGAR-I BDO OFFICE",
];

fn build_gp_match_candidates() -> Vec<(String, String)> {
    let mut cands: Vec<(String, String)> = KNOWN_VBGRAMG_GPS
        .iter()
        .map(|g| (norm_gp_match(g), (*g).to_string()))
        .collect();
    cands.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.1.cmp(&b.1)));
    cands
}

pub fn report_vbgramg_gp_allotment_exp(
    conn: &Connection,
    financial_year: &str,
) -> Result<VbgramgGpAllotmentExpReport, String> {
    use std::collections::{BTreeMap, HashMap};

    let fy_label = if financial_year.trim().is_empty() {
        "ALL".to_string()
    } else {
        financial_year.trim().to_string()
    };
    let filter_fy = (fy_label != "ALL").then_some(fy_label.clone());
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    let mut map: BTreeMap<String, VbgramgGpAllotmentExpRow> = BTreeMap::new();
    let empty_row = |gp: &str| VbgramgGpAllotmentExpRow {
        gp_name: gp.to_string(),
        others_allotted: 0.0,
        others_expenditure: 0.0,
        others_unspent: 0.0,
        sc_allotted: 0.0,
        sc_expenditure: 0.0,
        sc_unspent: 0.0,
        st_allotted: 0.0,
        st_expenditure: 0.0,
        st_unspent: 0.0,
        total_allotted: 0.0,
        total_expenditure: 0.0,
        total_unspent: 0.0,
        allotment_count: 0,
        bill_count: 0,
    };

    let mut allot_sql = String::from(
        "SELECT allotment_key, wbifms_allotment_id, hoa_accounting, allotment_date,
                memo_no, agency_name, ROUND(allotted_amount - withdrawal, 2) AS net_allotted
         FROM allotments",
    );
    if filter_fy.is_some() {
        allot_sql.push_str(" WHERE financial_year = ?1");
    }
    allot_sql.push_str(" ORDER BY allotment_date DESC, wbifms_allotment_id ASC");

    let mut drilldown_allotments = Vec::new();
    let mut allot_to_gp: HashMap<String, String> = HashMap::new();
    {
        let mut stmt = conn.prepare(&allot_sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, String, String, String, f64)> {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        };
        let raw_rows = if let Some(ref fy) = filter_fy {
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
        let gp_cands = build_gp_match_candidates();
        for (akey, id, hoa, date, memo, agency, net) in raw_rows {
            let Some(cat) = classify_vbgramg_hoa(&hoa) else {
                continue;
            };
            let extracted_gp = match_gp_in_text(&agency, &gp_cands)
                .or_else(|| extract_mgnrega_gp_name(&agency))
                .unwrap_or_else(|| "UNASSIGNED".to_string());
            let gp = canonical_vbgramg_gp_name(&extracted_gp);
            let gp = if gp.is_empty() { "UNASSIGNED".to_string() } else { gp };
            allot_to_gp.insert(akey.clone(), gp.clone());

            let entry = map.entry(gp.clone()).or_insert_with(|| empty_row(&gp));
            entry.allotment_count += 1;
            match cat {
                "OTHERS" => entry.others_allotted = round2(entry.others_allotted + net),
                "SC" => entry.sc_allotted = round2(entry.sc_allotted + net),
                "ST" => entry.st_allotted = round2(entry.st_allotted + net),
                _ => {}
            }
            drilldown_allotments.push(VbgramgGpAllotmentItem {
                gp_name: gp,
                category: cat.to_string(),
                allotment_key: akey,
                wbifms_allotment_id: id,
                hoa_accounting: hoa,
                allotment_date: date,
                memo_no: memo,
                agency_name: agency,
                net_allotted: net,
            });
        }
    }

    let gp_cands = build_gp_match_candidates();
    let mut bill_sql = String::from(
        "SELECT b.bill_id, b.bill_no, b.bill_date, b.bill_type, b.sanction_order_no,
                b.hoa_accounting, b.gp_name, b.vbgramg_bill_type, b.bill_status,
                b.file_prep_status,
                ROUND(COALESCE(ben.gross, 0.0), 2) AS gross_amt,
                ROUND(COALESCE(ben.gross, 0.0) - b.it_deduction - b.cess_deduction -
                      b.cgst_deduction - b.sgst_deduction - b.sd_deduction, 2) AS net_amt,
                b.purpose_text, COALESCE(ben.desc_txt, ''),
                COALESCE(fto_agg.cnt, 0), COALESCE(fto_agg.csv, '')
         FROM bills b
         LEFT JOIN (
             SELECT bill_id, SUM(amount) AS gross, GROUP_CONCAT(beneficiary_name, ' | ') AS desc_txt
             FROM beneficiaries GROUP BY bill_id
         ) ben ON ben.bill_id = b.bill_id
         LEFT JOIN (
             SELECT bill_id, COUNT(*) AS cnt, GROUP_CONCAT(fto_no, ', ') AS csv
             FROM bill_ftos GROUP BY bill_id
         ) fto_agg ON fto_agg.bill_id = b.bill_id
         WHERE 1=1",
    );
    if filter_fy.is_some() {
        bill_sql.push_str(" AND b.financial_year = ?1");
    }
    bill_sql.push_str(" ORDER BY b.bill_id DESC");

    let mut bill_to_allot_gp: HashMap<i64, String> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT bill_id, allotment_key FROM bill_allotment_map")
            .map_err(|e| e.to_string())?;
        let pairs = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for (bid, akey) in pairs {
            if let Some(gp) = allot_to_gp.get(&akey) {
                bill_to_allot_gp.entry(bid).or_insert_with(|| gp.clone());
            }
        }
    }

    let mut drilldown_bills = Vec::new();
    {
        let mut stmt = conn.prepare(&bill_sql).map_err(|e| e.to_string())?;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(i64, String, String, String, String, String, String, String, String, String, f64, f64, String, String, i64, String)> {
            Ok((
                r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?,
                r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?,
                r.get(10)?, r.get(11)?, r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?,
            ))
        };
        let rows = if let Some(ref fy) = filter_fy {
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

        for (bid, bno, bdate, btype, sanc, hoa, gp_raw, sub_type, b_stat, f_stat, gross, net, purpose, desc, fto_cnt, fto_csv) in rows {
            let Some(cat) = classify_vbgramg_hoa(&hoa) else {
                continue;
            };
            let is_vb_type = matches!(btype.to_ascii_uppercase().as_str(), "MGNREGA" | "VBGRAMG");
            if !is_vb_type {
                continue;
            }
            let gp = if !gp_raw.trim().is_empty() {
                canonical_vbgramg_gp_name(&gp_raw)
            } else if let Some(agp) = bill_to_allot_gp.get(&bid) {
                agp.clone()
            } else if let Some(m) = match_gp_in_text(&format!("{} {}", desc, purpose), &gp_cands) {
                canonical_vbgramg_gp_name(&m)
            } else {
                "UNASSIGNED".to_string()
            };

            let entry = map.entry(gp.clone()).or_insert_with(|| empty_row(&gp));
            entry.bill_count += 1;
            match cat {
                "OTHERS" => entry.others_expenditure = round2(entry.others_expenditure + gross),
                "SC" => entry.sc_expenditure = round2(entry.sc_expenditure + gross),
                "ST" => entry.st_expenditure = round2(entry.st_expenditure + gross),
                _ => {}
            }
            drilldown_bills.push(VbgramgGpBillItem {
                gp_name: gp,
                category: cat.to_string(),
                bill_id: bid,
                bill_no: bno,
                bill_date: bdate,
                sanction_order_no: sanc,
                hoa_accounting: hoa,
                vbgramg_bill_type: sub_type,
                bill_status: b_stat,
                file_prep_status: f_stat,
                fto_count: fto_cnt.max(0) as usize,
                fto_numbers_csv: fto_csv,
                total_amount: gross,
                net_amount: net,
            });
        }
    }

    let mut totals = empty_row("TOTAL");
    let mut rows: Vec<VbgramgGpAllotmentExpRow> = map
        .into_values()
        .map(|mut r| {
            r.others_unspent = round2(r.others_allotted - r.others_expenditure);
            r.sc_unspent = round2(r.sc_allotted - r.sc_expenditure);
            r.st_unspent = round2(r.st_allotted - r.st_expenditure);
            r.total_allotted = round2(r.others_allotted + r.sc_allotted + r.st_allotted);
            r.total_expenditure = round2(r.others_expenditure + r.sc_expenditure + r.st_expenditure);
            r.total_unspent = round2(r.total_allotted - r.total_expenditure);

            totals.others_allotted = round2(totals.others_allotted + r.others_allotted);
            totals.others_expenditure = round2(totals.others_expenditure + r.others_expenditure);
            totals.others_unspent = round2(totals.others_unspent + r.others_unspent);
            totals.sc_allotted = round2(totals.sc_allotted + r.sc_allotted);
            totals.sc_expenditure = round2(totals.sc_expenditure + r.sc_expenditure);
            totals.sc_unspent = round2(totals.sc_unspent + r.sc_unspent);
            totals.st_allotted = round2(totals.st_allotted + r.st_allotted);
            totals.st_expenditure = round2(totals.st_expenditure + r.st_expenditure);
            totals.st_unspent = round2(totals.st_unspent + r.st_unspent);
            totals.total_allotted = round2(totals.total_allotted + r.total_allotted);
            totals.total_expenditure = round2(totals.total_expenditure + r.total_expenditure);
            totals.total_unspent = round2(totals.total_unspent + r.total_unspent);
            totals.allotment_count += r.allotment_count;
            totals.bill_count += r.bill_count;
            r
        })
        .collect();

    rows.sort_by(|a, b| {
        (a.gp_name == "UNASSIGNED")
            .cmp(&(b.gp_name == "UNASSIGNED"))
            .then_with(|| a.gp_name.cmp(&b.gp_name))
    });

    Ok(VbgramgGpAllotmentExpReport {
        financial_year: fy_label,
        rows,
        totals,
        drilldown_allotments,
        drilldown_bills,
    })
}

pub fn report_vbgramg_gp_status(
    conn: &Connection,
    financial_year: &str,
) -> Result<VbgramgGpStatusReport, String> {
    use std::collections::{BTreeMap, HashMap};

    let fy_label = if financial_year.trim().is_empty() {
        "ALL".to_string()
    } else {
        financial_year.trim().to_string()
    };
    let filter_fy = (fy_label != "ALL").then_some(fy_label.clone());
    let round2 = |v: f64| (v * 100.0).round() / 100.0;

    let empty_row = |gp: &str| VbgramgGpStatusRow {
        gp_name: gp.to_string(),
        fto_count: 0,
        bill_count: 0,
        total_bill_amount: 0.0,
        submitted_bill_count: 0,
        submitted_bill_amount: 0.0,
        passed_bill_count: 0,
        passed_bill_amount: 0.0,
        fto_hard_copy_pending_count: 0,
        fto_hard_copy_pending_amount: 0.0,
        bill_hard_copy_pending_count: 0,
        bill_hard_copy_pending_amount: 0.0,
        bill_hard_copy_ready_count: 0,
        bill_hard_copy_ready_amount: 0.0,
        bill_send_today_count: 0,
        bill_send_today_amount: 0.0,
    };

    let mut map: BTreeMap<String, VbgramgGpStatusRow> = BTreeMap::new();
    let gp_cands = build_gp_match_candidates();

    let mut bill_sql = String::from(
        "SELECT b.bill_id, b.bill_no, b.bill_date, b.sanction_order_no, b.hoa_accounting,
                b.gp_name, b.vbgramg_bill_type, b.bill_status, b.file_prep_status,
                ROUND(COALESCE(ben.gross, 0.0), 2) AS gross_amt,
                ROUND(COALESCE(ben.gross, 0.0) - b.it_deduction - b.cess_deduction -
                      b.cgst_deduction - b.sgst_deduction - b.sd_deduction, 2) AS net_amt,
                b.purpose_text, COALESCE(ben.desc_txt, '')
         FROM bills b
         LEFT JOIN (
             SELECT bill_id, SUM(amount) AS gross, GROUP_CONCAT(beneficiary_name, ' | ') AS desc_txt
             FROM beneficiaries GROUP BY bill_id
         ) ben ON ben.bill_id = b.bill_id
         WHERE UPPER(TRIM(b.bill_type)) IN ('MGNREGA', 'VBGRAMG')
           AND COALESCE(b.is_rejected, 0) = 0",
    );
    if filter_fy.is_some() {
        bill_sql.push_str(" AND b.financial_year = ?1");
    }
    bill_sql.push_str(" ORDER BY b.bill_id DESC");

    let mut stmt = conn.prepare(&bill_sql).map_err(|e| e.to_string())?;
    let map_bill = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(i64, String, String, String, String, String, String, String, String, f64, f64, String, String)> {
        Ok((
            r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?,
            r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?,
            r.get(9)?, r.get(10)?, r.get(11)?, r.get(12)?,
        ))
    };
    let raw_bills = if let Some(ref fy) = filter_fy {
        stmt.query_map(params![fy], map_bill)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map([], map_bill)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    // Fetch all bill_ftos into memory once (single query)
    let mut ftos_by_bill: HashMap<i64, Vec<(String, f64, f64)>> = HashMap::new();
    {
        let mut fstmt = conn
            .prepare(
                "SELECT bill_id, fto_no, fto_amount,
                        ROUND(MAX(0.0, fto_amount - it_deduction - cess_deduction - cgst_deduction - sgst_deduction - sd_deduction), 2)
                 FROM bill_ftos ORDER BY id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = fstmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, f64>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for (bid, fno, famt, fnet) in rows {
            ftos_by_bill.entry(bid).or_default().push((fno, famt, fnet));
        }
    }

    let mut drilldown_bills = Vec::new();
    let mut drilldown_ftos = Vec::new();

    for (bid, bno, bdate, sanc, hoa, gp_raw, sub_type, b_stat, f_stat, gross, net, purpose, desc) in raw_bills {
        let gp = if !gp_raw.trim().is_empty() {
            canonical_vbgramg_gp_name(&gp_raw)
        } else if let Some(m) = match_gp_in_text(&format!("{} {}", desc, purpose), &gp_cands) {
            canonical_vbgramg_gp_name(&m)
        } else {
            "UNASSIGNED".to_string()
        };

        let norm_b_stat = if b_stat.trim().is_empty() { "Prepared" } else { b_stat.trim() };
        let norm_f_stat = if f_stat.trim().is_empty() { "Pending" } else { f_stat.trim() };
        let cat = classify_vbgramg_hoa(&hoa).unwrap_or("OTHER").to_string();
        let bill_ftos = ftos_by_bill.get(&bid);
        let fto_cnt = bill_ftos.map(|v| v.len()).unwrap_or(0);
        let fto_csv = bill_ftos
            .map(|v| v.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();

        let entry = map.entry(gp.clone()).or_insert_with(|| empty_row(&gp));
        entry.bill_count += 1;
        entry.total_bill_amount = round2(entry.total_bill_amount + gross);
        entry.fto_count += fto_cnt;

        if norm_b_stat.eq_ignore_ascii_case("Submitted") {
            entry.submitted_bill_count += 1;
            entry.submitted_bill_amount = round2(entry.submitted_bill_amount + gross);
        } else if norm_b_stat.eq_ignore_ascii_case("Passed") {
            entry.passed_bill_count += 1;
            entry.passed_bill_amount = round2(entry.passed_bill_amount + gross);
        }

        if norm_f_stat.eq_ignore_ascii_case("Pending") {
            entry.bill_hard_copy_pending_count += 1;
            entry.bill_hard_copy_pending_amount = round2(entry.bill_hard_copy_pending_amount + gross);
            if let Some(ftos) = bill_ftos {
                entry.fto_hard_copy_pending_count += ftos.len();
                let fto_sum: f64 = ftos.iter().map(|x| x.1).sum();
                entry.fto_hard_copy_pending_amount =
                    round2(entry.fto_hard_copy_pending_amount + fto_sum);
            }
        } else if norm_f_stat.eq_ignore_ascii_case("Done")
            && norm_b_stat.eq_ignore_ascii_case("Submitted")
        {
            entry.bill_hard_copy_ready_count += 1;
            entry.bill_hard_copy_ready_amount = round2(entry.bill_hard_copy_ready_amount + gross);
        } else if norm_f_stat.eq_ignore_ascii_case("Send Today")
            || norm_f_stat.eq_ignore_ascii_case("To Send Today")
        {
            entry.bill_send_today_count += 1;
            entry.bill_send_today_amount = round2(entry.bill_send_today_amount + gross);
        }

        drilldown_bills.push(VbgramgGpBillItem {
            gp_name: gp.clone(),
            category: cat,
            bill_id: bid,
            bill_no: bno.clone(),
            bill_date: bdate.clone(),
            sanction_order_no: sanc.clone(),
            hoa_accounting: hoa.clone(),
            vbgramg_bill_type: sub_type.clone(),
            bill_status: norm_b_stat.to_string(),
            file_prep_status: norm_f_stat.to_string(),
            fto_count: fto_cnt,
            fto_numbers_csv: fto_csv,
            total_amount: gross,
            net_amount: net,
        });

        if let Some(ftos) = bill_ftos {
            for (fno, famt, fnet) in ftos {
                drilldown_ftos.push(VbgramgGpFtoItem {
                    gp_name: gp.clone(),
                    bill_id: bid,
                    bill_no: bno.clone(),
                    bill_date: bdate.clone(),
                    sanction_order_no: sanc.clone(),
                    hoa_accounting: hoa.clone(),
                    vbgramg_bill_type: sub_type.clone(),
                    bill_status: norm_b_stat.to_string(),
                    file_prep_status: norm_f_stat.to_string(),
                    fto_no: fno.clone(),
                    fto_amount: *famt,
                    net_amount: *fnet,
                });
            }
        }
    }

    let mut totals = empty_row("TOTAL");
    let mut rows: Vec<VbgramgGpStatusRow> = map.into_values().collect();
    rows.sort_by(|a, b| {
        (a.gp_name == "UNASSIGNED")
            .cmp(&(b.gp_name == "UNASSIGNED"))
            .then_with(|| a.gp_name.cmp(&b.gp_name))
    });
    for r in &rows {
        totals.fto_count += r.fto_count;
        totals.bill_count += r.bill_count;
        totals.total_bill_amount = round2(totals.total_bill_amount + r.total_bill_amount);
        totals.submitted_bill_count += r.submitted_bill_count;
        totals.submitted_bill_amount = round2(totals.submitted_bill_amount + r.submitted_bill_amount);
        totals.passed_bill_count += r.passed_bill_count;
        totals.passed_bill_amount = round2(totals.passed_bill_amount + r.passed_bill_amount);
        totals.fto_hard_copy_pending_count += r.fto_hard_copy_pending_count;
        totals.fto_hard_copy_pending_amount =
            round2(totals.fto_hard_copy_pending_amount + r.fto_hard_copy_pending_amount);
        totals.bill_hard_copy_pending_count += r.bill_hard_copy_pending_count;
        totals.bill_hard_copy_pending_amount =
            round2(totals.bill_hard_copy_pending_amount + r.bill_hard_copy_pending_amount);
        totals.bill_hard_copy_ready_count += r.bill_hard_copy_ready_count;
        totals.bill_hard_copy_ready_amount =
            round2(totals.bill_hard_copy_ready_amount + r.bill_hard_copy_ready_amount);
        totals.bill_send_today_count += r.bill_send_today_count;
        totals.bill_send_today_amount = round2(totals.bill_send_today_amount + r.bill_send_today_amount);
    }

    Ok(VbgramgGpStatusReport {
        financial_year: fy_label,
        rows,
        totals,
        drilldown_bills,
        drilldown_ftos,
    })
}


pub fn get_dashboard_insights(
    conn: &Connection,
    fy: Option<&str>,
) -> Result<crate::models::DashboardInsightsResponse, String> {
    use std::collections::BTreeMap;
    let fy_clean = fy.unwrap_or("").trim();
    let fy_opt = if fy_clean.is_empty() || fy_clean.eq_ignore_ascii_case("ALL") {
        None
    } else {
        Some(fy_clean)
    };
    let fy_clause_b = if fy_opt.is_some() {
        " AND COALESCE(b.is_rejected, 0) = 0 AND b.financial_year = ?1"
    } else {
        " AND COALESCE(b.is_rejected, 0) = 0"
    };
    let fy_clause_a = if fy_opt.is_some() { " AND a.financial_year = ?1" } else { "" };

    let scalar_pair = |sql: &str| -> (usize, f64) {
        let Ok(mut st) = conn.prepare(sql) else {
            return (0, 0.0);
        };
        let mapper = |r: &rusqlite::Row<'_>| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, f64>(1)?));
        if let Some(f) = fy_opt {
            st.query_row(params![f], mapper).unwrap_or((0, 0.0))
        } else {
            st.query_row([], mapper).unwrap_or((0, 0.0))
        }
    };

    // 1. PBA bills without beneficiaries
    let pba_no_ben = scalar_pair(&format!(
        "SELECT COUNT(*), COALESCE(SUM(b.gross_amount_override), 0.0)
         FROM bills b
         WHERE UPPER(TRIM(b.bill_type)) = 'BENEFICIARY'
           AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id){}",
        fy_clause_b
    ));

    // 2. Bills with UNKNOWN purpose
    let unknown_purpose = scalar_pair(&format!(
        "SELECT COUNT(*), COALESCE(SUM(
            CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                 THEN b.gross_amount_override
                 ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
            END
         ), 0.0)
         FROM bills b
         WHERE (UPPER(TRIM(b.purpose_text)) = 'UNKNOWN' OR TRIM(b.purpose_text) = ''){}",
        fy_clause_b
    ));

    // 3. Bills not linked to any allotment
    let unlinked_bills = scalar_pair(&format!(
        "SELECT COUNT(*), COALESCE(SUM(
            CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                 THEN b.gross_amount_override
                 ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
            END
         ), 0.0)
         FROM bills b
         WHERE NOT EXISTS (SELECT 1 FROM bill_allotment_map m WHERE m.bill_id = b.bill_id){}",
        fy_clause_b
    ));

    // 4. Allotments missing attached PDF (WBJIT allotments do not have PDFs)
    let missing_pdf = scalar_pair(&format!(
        "SELECT COUNT(*), COALESCE(SUM(a.allotted_amount - a.withdrawal), 0.0)
         FROM allotments a
         WHERE UPPER(TRIM(COALESCE(a.allotment_type, ''))) != 'WBJIT'
           AND NOT EXISTS (SELECT 1 FROM allotment_pdfs p WHERE p.allotment_key = a.allotment_key){}",
        fy_clause_a
    ));

    // 5. Potential duplicate bills (same HOA + Gross + Date, >1 unresolved bill)
    let dup_bills = scalar_pair(&format!(
        "WITH bill_totals AS (
            SELECT b.bill_id, b.hoa_accounting, b.bill_date, b.financial_year,
                   ROUND(CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                              THEN b.gross_amount_override
                              ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                         END, 2) AS gross
            FROM bills b
            WHERE NOT EXISTS (
                SELECT 1 FROM attention_resolutions ar
                WHERE ar.category = 'duplicate-bills' AND ar.entity_key = CAST(b.bill_id AS TEXT)
            ){}
         )
         SELECT COALESCE(SUM(cnt), 0), COALESCE(SUM(cnt * gross), 0.0)
         FROM (
            SELECT hoa_accounting, bill_date, gross, COUNT(*) AS cnt
            FROM bill_totals
            WHERE gross > 0
            GROUP BY hoa_accounting, bill_date, gross
            HAVING COUNT(*) > 1
         )",
        fy_clause_b
    ));

    // 6. Bills missing EB-02 Treasury Reference No (non-WBJIT / non-MGNREGA)
    let pending_treasury = scalar_pair(&format!(
        "SELECT COUNT(*), COALESCE(SUM(
            CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                 THEN b.gross_amount_override
                 ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
            END
         ), 0.0)
         FROM bills b
         WHERE UPPER(TRIM(b.bill_type)) NOT IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG')
           AND TRIM(COALESCE(b.reference_no, '')) = ''{}",
        fy_clause_b
    ));

    let collect_ids = |sql: &str| -> Vec<String> {
        let Ok(mut st) = conn.prepare(sql) else {
            return Vec::new();
        };
        let mapper = |r: &rusqlite::Row<'_>| r.get::<_, String>(0);
        if let Some(f) = fy_opt {
            st.query_map(params![f], mapper)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        } else {
            st.query_map([], mapper)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        }
    };

    let pba_no_ben_ids = collect_ids(&format!(
        "SELECT CAST(b.bill_id AS TEXT) FROM bills b
         WHERE UPPER(TRIM(b.bill_type)) = 'BENEFICIARY'
           AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id){}",
        fy_clause_b
    ));
    let unknown_purpose_ids = collect_ids(&format!(
        "SELECT CAST(b.bill_id AS TEXT) FROM bills b
         WHERE (UPPER(TRIM(b.purpose_text)) = 'UNKNOWN' OR TRIM(b.purpose_text) = ''){}",
        fy_clause_b
    ));
    let unlinked_bill_ids = collect_ids(&format!(
        "SELECT CAST(b.bill_id AS TEXT) FROM bills b
         WHERE NOT EXISTS (SELECT 1 FROM bill_allotment_map m WHERE m.bill_id = b.bill_id){}",
        fy_clause_b
    ));
    let missing_pdf_keys = collect_ids(&format!(
        "SELECT a.allotment_key FROM allotments a
         WHERE UPPER(TRIM(COALESCE(a.allotment_type, ''))) != 'WBJIT'
           AND NOT EXISTS (SELECT 1 FROM allotment_pdfs p WHERE p.allotment_key = a.allotment_key){}",
        fy_clause_a
    ));
    let pending_treasury_ids = collect_ids(&format!(
        "SELECT CAST(b.bill_id AS TEXT) FROM bills b
         WHERE UPPER(TRIM(b.bill_type)) NOT IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG')
           AND TRIM(COALESCE(b.reference_no, '')) = ''{}",
        fy_clause_b
    ));
    let dup_bill_ids = collect_ids(&format!(
        "WITH bill_totals AS (
            SELECT b.bill_id, b.hoa_accounting, b.bill_date,
                   ROUND(CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                              THEN b.gross_amount_override
                              ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                         END, 2) AS gross
            FROM bills b
            WHERE NOT EXISTS (
                SELECT 1 FROM attention_resolutions ar
                WHERE ar.category = 'duplicate-bills' AND ar.entity_key = CAST(b.bill_id AS TEXT)
            ){}
         ),
         dups AS (
            SELECT hoa_accounting, bill_date, gross FROM bill_totals
            WHERE gross > 0 GROUP BY hoa_accounting, bill_date, gross HAVING COUNT(*) > 1
         )
         SELECT CAST(bt.bill_id AS TEXT) FROM bill_totals bt
         JOIN dups d ON d.hoa_accounting = bt.hoa_accounting AND d.bill_date = bt.bill_date AND d.gross = bt.gross",
        fy_clause_b
    ));

    let attention = vec![
        crate::models::DashboardAttentionItem {
            key: "pba-no-ben".into(),
            label: "PBA Bills Missing Beneficiaries".into(),
            count: pba_no_ben.0,
            amount: round_money(pba_no_ben.1),
            severity: if pba_no_ben.0 > 0 { "warning" } else { "info" }.into(),
            target_tab: "bills".into(),
            hint: "Imported PBA bills waiting for beneficiary rows".into(),
            filter_ids: pba_no_ben_ids,
        },
        crate::models::DashboardAttentionItem {
            key: "unknown-purpose".into(),
            label: "Bills with Blank / UNKNOWN Purpose".into(),
            count: unknown_purpose.0,
            amount: round_money(unknown_purpose.1),
            severity: if unknown_purpose.0 > 0 { "warning" } else { "info" }.into(),
            target_tab: "bills".into(),
            hint: "Tag purpose/description for clean audit reports".into(),
            filter_ids: unknown_purpose_ids,
        },
        crate::models::DashboardAttentionItem {
            key: "unlinked-bills".into(),
            label: "Bills Not Linked to Allotment".into(),
            count: unlinked_bills.0,
            amount: round_money(unlinked_bills.1),
            severity: if unlinked_bills.0 > 0 { "info" } else { "info" }.into(),
            target_tab: "bills".into(),
            hint: "Link bills to WBIFMS allotments to track remaining balance".into(),
            filter_ids: unlinked_bill_ids,
        },
        crate::models::DashboardAttentionItem {
            key: "missing-pdf".into(),
            label: "Allotments Without Order PDF".into(),
            count: missing_pdf.0,
            amount: round_money(missing_pdf.1),
            severity: if missing_pdf.0 > 0 { "info" } else { "info" }.into(),
            target_tab: "allotments".into(),
            hint: "Use Smart PDF Folder / ZIP Auto-Attach in F2".into(),
            filter_ids: missing_pdf_keys,
        },
        crate::models::DashboardAttentionItem {
            key: "pending-treasury".into(),
            label: "Bills Pending EB-02 Reconciliation".into(),
            count: pending_treasury.0,
            amount: round_money(pending_treasury.1),
            severity: if pending_treasury.0 > 0 { "info" } else { "info" }.into(),
            target_tab: "bills".into(),
            hint: "Filter bills missing EB-02 Treasury Reference No".into(),
            filter_ids: pending_treasury_ids,
        },
        crate::models::DashboardAttentionItem {
            key: "duplicate-bills".into(),
            label: "Possible Duplicate Bills".into(),
            count: dup_bills.0,
            amount: round_money(dup_bills.1),
            severity: if dup_bills.0 > 0 { "danger" } else { "info" }.into(),
            target_tab: "bills".into(),
            hint: "Same HOA + Date + Gross amount across multiple bill nos".into(),
            filter_ids: dup_bill_ids,
        },
    ];

    // Extra Aging (30/60/90+ days zero-expenditure) & FY vs Bill Date mismatch checks
    let mut aging_30: Vec<String> = Vec::new();
    let mut aging_30_amt = 0.0;
    let mut aging_60: Vec<String> = Vec::new();
    let mut aging_60_amt = 0.0;
    let mut aging_90: Vec<String> = Vec::new();
    let mut aging_90_amt = 0.0;
    let today_nd = chrono::Local::now().date_naive();
    let age_sql = format!(
        "SELECT a.allotment_key, a.allotment_date, (a.allotted_amount - a.withdrawal)
         FROM allotments a
         WHERE NOT EXISTS (SELECT 1 FROM bill_allotment_map m WHERE m.allotment_key = a.allotment_key)
           AND (a.allotted_amount - a.withdrawal) > 0{}",
        fy_clause_a
    );
    if let Ok(mut st) = conn.prepare(&age_sql) {
        let map = |r: &rusqlite::Row<'_>| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?));
        let rows: Vec<(String, String, f64)> = if let Some(f) = fy_opt {
            st.query_map(params![f], map).ok().map(|it| it.flatten().collect()).unwrap_or_default()
        } else {
            st.query_map([], map).ok().map(|it| it.flatten().collect()).unwrap_or_default()
        };
        for (key, dt, net) in rows {
            if let Some(nd) = crate::allotment_pdf_matcher::parse_ddmmyyyy_naive(&dt) {
                let days = (today_nd - nd).num_days();
                if days > 90 {
                    aging_90.push(key);
                    aging_90_amt += net;
                } else if days > 60 {
                    aging_60.push(key);
                    aging_60_amt += net;
                } else if days > 30 {
                    aging_30.push(key);
                    aging_30_amt += net;
                }
            }
        }
    }

    let mut fy_mismatch_ids: Vec<String> = Vec::new();
    let mut fy_mismatch_amt = 0.0;
    let mm_sql = format!(
        "SELECT CAST(b.bill_id AS TEXT), b.bill_date, b.financial_year,
                CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                     THEN b.gross_amount_override
                     ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                END
         FROM bills b
         WHERE NOT EXISTS (
             SELECT 1 FROM attention_resolutions ar
             WHERE ar.category = 'fy-date-mismatch' AND ar.entity_key = CAST(b.bill_id AS TEXT)
         ){}",
        fy_clause_b
    );
    if let Ok(mut st) = conn.prepare(&mm_sql) {
        let map = |r: &rusqlite::Row<'_>| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, f64>(3)?));
        let rows: Vec<(String, String, String, f64)> = if let Some(f) = fy_opt {
            st.query_map(params![f], map).ok().map(|it| it.flatten().collect()).unwrap_or_default()
        } else {
            st.query_map([], map).ok().map(|it| it.flatten().collect()).unwrap_or_default()
        };
        for (bid, dt, fy_s, gross) in rows {
            if let Some(nd) = crate::allotment_pdf_matcher::parse_ddmmyyyy_naive(&dt) {
                use chrono::Datelike;
                let expected = if nd.month() >= 4 {
                    format!("{}-{}", nd.year(), nd.year() + 1)
                } else {
                    format!("{}-{}", nd.year() - 1, nd.year())
                };
                if !fy_s.trim().is_empty() && expected != fy_s.trim() {
                    fy_mismatch_ids.push(bid);
                    fy_mismatch_amt += gross;
                }
            }
        }
    }

    let mut attention = attention;
    attention.push(crate::models::DashboardAttentionItem {
        key: "fy-date-mismatch".into(),
        label: "FY vs Bill Date Mismatches".into(),
        count: fy_mismatch_ids.len(),
        amount: round_money(fy_mismatch_amt),
        severity: if fy_mismatch_ids.is_empty() { "info" } else { "danger" }.into(),
        target_tab: "bills".into(),
        hint: "Bills whose Bill Date falls outside their tagged Financial Year".into(),
        filter_ids: fy_mismatch_ids,
    });
    attention.push(crate::models::DashboardAttentionItem {
        key: "aging-90".into(),
        label: "Unspent Allotments > 90 Days".into(),
        count: aging_90.len(),
        amount: round_money(aging_90_amt),
        severity: if aging_90.is_empty() { "info" } else { "danger" }.into(),
        target_tab: "allotments".into(),
        hint: "Zero-expenditure allotments older than 90 days".into(),
        filter_ids: aging_90,
    });
    attention.push(crate::models::DashboardAttentionItem {
        key: "aging-60".into(),
        label: "Unspent Allotments 61–90 Days".into(),
        count: aging_60.len(),
        amount: round_money(aging_60_amt),
        severity: if aging_60.is_empty() { "info" } else { "warning" }.into(),
        target_tab: "allotments".into(),
        hint: "Zero-expenditure allotments 61 to 90 days old".into(),
        filter_ids: aging_60,
    });
    attention.push(crate::models::DashboardAttentionItem {
        key: "aging-30".into(),
        label: "Unspent Allotments 31–60 Days".into(),
        count: aging_30.len(),
        amount: round_money(aging_30_amt),
        severity: if aging_30.is_empty() { "info" } else { "warning" }.into(),
        target_tab: "allotments".into(),
        hint: "Zero-expenditure allotments 31 to 60 days old".into(),
        filter_ids: aging_30,
    });

    // Monthly Trend: parse DD/MM/YYYY into YYYY-MM buckets
    let mut trend_map: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let to_ym = |d: &str| -> Option<String> {
        let p: Vec<&str> = d.trim().split('/').collect();
        if p.len() == 3 && p[2].len() == 4 && p[1].len() == 2 {
            Some(format!("{}-{}", p[2], p[1]))
        } else {
            None
        }
    };
    let a_sql = format!(
        "SELECT a.allotment_date, (a.allotted_amount - a.withdrawal) FROM allotments a WHERE 1=1{}",
        fy_clause_a
    );
    if let Ok(mut st) = conn.prepare(&a_sql) {
        let collect = |r: &rusqlite::Row<'_>| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?));
        let rows: Vec<(String, f64)> = if let Some(f) = fy_opt {
            st.query_map(params![f], collect)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        } else {
            st.query_map([], collect)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        };
        for (dt, net) in rows {
            if let Some(ym) = to_ym(&dt) {
                trend_map.entry(ym).or_insert((0.0, 0.0)).0 += net;
            }
        }
    }
    let b_sql = format!(
        "SELECT b.bill_date,
                CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                     THEN b.gross_amount_override
                     ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                END
         FROM bills b WHERE 1=1{}",
        fy_clause_b
    );
    if let Ok(mut st) = conn.prepare(&b_sql) {
        let collect = |r: &rusqlite::Row<'_>| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?));
        let rows: Vec<(String, f64)> = if let Some(f) = fy_opt {
            st.query_map(params![f], collect)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        } else {
            st.query_map([], collect)
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        };
        for (dt, gross) in rows {
            if let Some(ym) = to_ym(&dt) {
                trend_map.entry(ym).or_insert((0.0, 0.0)).1 += gross;
            }
        }
    }

    let month_names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let monthly_trend = trend_map
        .into_iter()
        .map(|(ym, (allotted, billed))| {
            let parts: Vec<&str> = ym.split('-').collect();
            let label = if parts.len() == 2 {
                let m_idx = parts[1].parse::<usize>().unwrap_or(1).clamp(1, 12) - 1;
                format!("{} {}", month_names[m_idx], &parts[0][2..])
            } else {
                ym.clone()
            };
            crate::models::MonthlyTrendPoint {
                month: label,
                ym,
                allotted: round_money(allotted),
                billed: round_money(billed),
            }
        })
        .collect();

    Ok(crate::models::DashboardInsightsResponse {
        attention,
        monthly_trend,
    })
}

pub fn global_search(
    conn: &Connection,
    query: &str,
    fy: Option<&str>,
) -> Result<Vec<crate::models::GlobalSearchResult>, String> {
    let q = query.trim();
    if q.len() < 2 {
        return Ok(Vec::new());
    }
    let pattern = format!("%{}%", q);
    let fy_clean = fy.unwrap_or("").trim();
    let fy_opt = if fy_clean.is_empty() || fy_clean.eq_ignore_ascii_case("ALL") {
        None
    } else {
        Some(fy_clean)
    };
    let mut out = Vec::new();

    // Bills (Bill No, Sanction No, Purpose, Ref No, TV No, HOA)
    if let Ok(mut st) = conn.prepare(
        "SELECT b.bill_id, b.bill_no, b.bill_type, b.bill_date, b.hoa_accounting, b.financial_year,
                CASE WHEN b.gross_amount_override > 0 AND NOT EXISTS (SELECT 1 FROM beneficiaries bn WHERE bn.bill_id = b.bill_id)
                     THEN b.gross_amount_override
                     ELSE COALESCE((SELECT SUM(bn.amount) FROM beneficiaries bn WHERE bn.bill_id = b.bill_id), 0.0)
                END AS gross,
                b.purpose_text
         FROM bills b
         WHERE (?2 = '' OR b.financial_year = ?2)
           AND (b.bill_no LIKE ?1 OR b.hoa_accounting LIKE ?1 OR b.purpose_text LIKE ?1
                OR b.sanction_order_no LIKE ?1 OR b.reference_no LIKE ?1 OR b.tv_no LIKE ?1
                OR b.token_no LIKE ?1 OR b.gp_name LIKE ?1)
         ORDER BY b.bill_id DESC LIMIT 12",
    ) {
        if let Ok(rows) = st.query_map(params![&pattern, fy_opt.unwrap_or("")], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, String>(7)?,
            ))
        }) {
            for r in rows.flatten() {
                out.push(crate::models::GlobalSearchResult {
                    kind: "bill".into(),
                    title: format!("Bill {}", r.1),
                    subtitle: format!("{} · {} · {} · {}", r.2, r.3, r.4, r.7),
                    financial_year: r.5,
                    amount: round_money(r.6),
                    target_tab: "bills".into(),
                    target_id: r.0.to_string(),
                    query_hint: r.1,
                });
            }
        }
    }

    // Allotments
    if let Ok(mut st) = conn.prepare(
        "SELECT allotment_key, wbifms_allotment_id, allotment_type, allotment_date, hoa_accounting,
                financial_year, (allotted_amount - withdrawal), memo_no, remarks
         FROM allotments
         WHERE (?2 = '' OR financial_year = ?2)
           AND (wbifms_allotment_id LIKE ?1 OR hoa_accounting LIKE ?1 OR memo_no LIKE ?1 OR remarks LIKE ?1 OR agency_name LIKE ?1)
         LIMIT 10",
    ) {
        if let Ok(rows) = st.query_map(params![&pattern, fy_opt.unwrap_or("")], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
            ))
        }) {
            for r in rows.flatten() {
                out.push(crate::models::GlobalSearchResult {
                    kind: "allotment".into(),
                    title: format!("Allotment {}", r.1),
                    subtitle: format!("{} · {} · Memo {} · {}", r.2, r.3, r.7, r.8),
                    financial_year: r.5,
                    amount: round_money(r.6),
                    target_tab: "allotments".into(),
                    target_id: r.0,
                    query_hint: r.1,
                });
            }
        }
    }

    // FTO Numbers
    if let Ok(mut st) = conn.prepare(
        "SELECT b.bill_id, f.fto_no, b.bill_no, b.financial_year, f.fto_amount, b.gp_name
         FROM bill_ftos f JOIN bills b ON b.bill_id = f.bill_id
         WHERE (?2 = '' OR b.financial_year = ?2) AND f.fto_no LIKE ?1
         LIMIT 8",
    ) {
        if let Ok(rows) = st.query_map(params![&pattern, fy_opt.unwrap_or("")], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, String>(5)?,
            ))
        }) {
            for r in rows.flatten() {
                out.push(crate::models::GlobalSearchResult {
                    kind: "fto".into(),
                    title: format!("FTO {}", r.1),
                    subtitle: format!("Bill {} · GP {}", r.2, r.5),
                    financial_year: r.3,
                    amount: round_money(r.4),
                    target_tab: "bills".into(),
                    target_id: r.0.to_string(),
                    query_hint: r.1,
                });
            }
        }
    }

    // Beneficiaries / Payees
    if let Ok(mut st) = conn.prepare(
        "SELECT b.bill_id, bn.beneficiary_name, b.bill_no, b.financial_year, bn.amount, b.bill_date
         FROM beneficiaries bn JOIN bills b ON b.bill_id = bn.bill_id
         WHERE (?2 = '' OR b.financial_year = ?2) AND bn.beneficiary_name LIKE ?1
         LIMIT 8",
    ) {
        if let Ok(rows) = st.query_map(params![&pattern, fy_opt.unwrap_or("")], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, String>(5)?,
            ))
        }) {
            for r in rows.flatten() {
                out.push(crate::models::GlobalSearchResult {
                    kind: "beneficiary".into(),
                    title: r.1,
                    subtitle: format!("Bill {} · {}", r.2, r.5),
                    financial_year: r.3,
                    amount: round_money(r.4),
                    target_tab: "bills".into(),
                    target_id: r.0.to_string(),
                    query_hint: r.2,
                });
            }
        }
    }

    // HOAs
    if let Ok(mut st) = conn.prepare(
        "SELECT hoa_accounting, description FROM hoa_master
         WHERE hoa_accounting LIKE ?1 OR description LIKE ?1 LIMIT 6",
    ) {
        if let Ok(rows) = st.query_map(params![&pattern], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for r in rows.flatten() {
                out.push(crate::models::GlobalSearchResult {
                    kind: "hoa".into(),
                    title: r.0.clone(),
                    subtitle: if r.1.is_empty() { "Head of Account".into() } else { r.1 },
                    financial_year: fy_opt.unwrap_or("").into(),
                    amount: 0.0,
                    target_tab: "dashboard".into(),
                    target_id: r.0.clone(),
                    query_hint: r.0,
                });
            }
        }
    }

    Ok(out)
}

