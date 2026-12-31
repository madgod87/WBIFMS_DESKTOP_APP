use crate::models::{AppSettings, BillDetail, SanctionPdfResult};
use crate::rupees_to_words::{format_inr_compact, rupees_to_words};
use serde::Serialize;
use std::collections::HashMap;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Creates a subprocess command that hides console windows on Windows (`CREATE_NO_WINDOW`).
pub(crate) fn silent_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

const STANDARD_TEMPLATE: &str = include_str!("../../templates/sanction_standard.typ");
const BENEFICIARY_TEMPLATE: &str = include_str!("../../templates/sanction_beneficiary.typ");
const EMD_TEMPLATE: &str = include_str!("../../templates/sanction_emd.typ");
const VBGRAMG_TEMPLATE: &str = include_str!("../../templates/sanction_VBGRAMG.typ");

include!(concat!(env!("OUT_DIR"), "/bundled_emblem.rs"));
include!(concat!(env!("OUT_DIR"), "/bundled_typst.rs"));

#[derive(Serialize)]
struct SanctionTemplatePayload<'a> {
    office_name: &'a str,
    office_address: &'a str,
    office_email: &'a str,
    ddo_designation: &'a str,
    signature_office_name: &'a str,
    ddo_code: &'a str,
    treasury_name: &'a str,
    treasury_address: &'a str,
    emblem_file: String,
    bill_no: &'a str,
    bill_date: String,
    bill_type: &'a str,
    sanction_order_no: &'a str,
    sanction_date: String,
    hoa_accounting: &'a str,
    hoa_description: &'a str,
    financial_year: &'a str,
    purpose_text: &'a str,
    emd_purpose_line: String,
    total_amount_inr: String,
    total_amount_plain: String,
    total_amount_words: &'a str,
    net_amount_words: String,
    deductions_present: bool,
    deductions: Vec<TemplateDeduction>,
    it_deduction_inr: String,
    cess_deduction_inr: String,
    cgst_deduction_inr: String,
    sgst_deduction_inr: String,
    sd_deduction_inr: String,
    net_amount_inr: String,
    beneficiary_count: usize,
    beneficiaries: Vec<TemplateBeneficiary<'a>>,
    vbgramg_bill_type: &'a str,
    deduction_mode: &'a str,
    fto_count: usize,
    show_fto_it: bool,
    show_fto_cess: bool,
    show_fto_cgst: bool,
    show_fto_sgst: bool,
    show_fto_sd: bool,
    show_fto_deductions: bool,
    fto_total_gross_inr: String,
    fto_total_it_inr: String,
    fto_total_cess_inr: String,
    fto_total_cgst_inr: String,
    fto_total_sgst_inr: String,
    fto_total_sd_inr: String,
    fto_total_net_inr: String,
    ftos: Vec<TemplateFto<'a>>,
    allotments: Vec<TemplateAllotment<'a>>,
}

#[derive(Serialize)]
struct TemplateFto<'a> {
    sl_no: usize,
    fto_no: &'a str,
    gross_amount_inr: String,
    it_inr: String,
    cess_inr: String,
    cgst_inr: String,
    sgst_inr: String,
    sd_inr: String,
    net_amount_inr: String,
}

#[derive(Serialize)]
struct TemplateBeneficiary<'a> {
    sl_no: usize,
    beneficiary_name: &'a str,
    amount_inr: String,
    grn_number: &'a str,
    challan_no: &'a str,
    challan_date: String,
}

#[derive(Serialize)]
struct TemplateDeduction {
    label: &'static str,
    amount_inr: String,
}

#[derive(Serialize)]
struct TemplateAllotment<'a> {
    wbifms_allotment_id: &'a str,
    memo_no: &'a str,
    allotment_date: String,
    amount_charged_inr: String,
}

/// Converts a Bill No like `BILL/2025-26/001` into a safe download filename component `BILL_2025-26_001`.
pub fn sanitize_windows_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == ' ');
    if trimmed.is_empty() {
        "UNTITLED_BILL".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_pdf_date(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let date_part = trimmed
        .split(|character| character == 'T' || character == ' ')
        .next()
        .unwrap_or(trimmed);
    for format in [
        "%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y", "%Y-%m-%d", "%Y/%m/%d", "%Y.%m.%d",
    ] {
        if let Ok(date) = chrono::NaiveDate::parse_from_str(date_part, format) {
            return date.format("%d/%m/%Y").to_string();
        }
    }
    trimmed.to_string()
}

pub fn resolve_emblem_bytes(settings: &AppSettings, db_path: &Path) -> Option<(String, Vec<u8>)> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !settings.emblem_path.trim().is_empty() {
        candidates.push(PathBuf::from(settings.emblem_path.trim()));
    }
    if !settings.output_base_dir.trim().is_empty() {
        let base_tpl = Path::new(&settings.output_base_dir).join("_templates");
        for ext in ["png", "svg", "jpg", "jpeg"] {
            candidates.push(base_tpl.join(format!("emblem.{}", ext)));
        }
    }
    if let Some(db_dir) = db_path.parent() {
        for ext in ["png", "svg", "jpg", "jpeg"] {
            candidates.push(db_dir.join(format!("emblem.{}", ext)));
        }
    }
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for ext in ["png", "svg", "jpg", "jpeg"] {
                candidates.push(exe_dir.join(format!("emblem.{}", ext)));
            }
        }
    }

    for cand in candidates {
        if cand.is_file() {
            if let Ok(bytes) = std::fs::read(&cand) {
                let ext = cand
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("png")
                    .to_ascii_lowercase();
                return Some((ext, bytes));
            }
        }
    }

    if let Some(bytes) = BUNDLED_EMBLEM_PNG {
        return Some(("png".to_string(), bytes.to_vec()));
    }

    None
}

fn embedded_typst_runtime_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("in", "gov.wb", "wbifms-desktop") {
        return proj.data_local_dir().join("runtime");
    }
    std::env::temp_dir().join("wbifms-runtime")
}

fn extract_embedded_typst_gz(gz_bytes: &[u8], runtime_dir: &Path) -> Option<PathBuf> {
    use flate2::read::GzDecoder;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let digest = Sha256::digest(gz_bytes);
    let hash12: String = digest.iter().take(6).map(|b| format!("{:02x}", b)).collect();
    let ext = if cfg!(target_os = "windows") { ".exe" } else { "" };
    let target_name = format!("typst-{}{}", hash12, ext);
    let target_path = runtime_dir.join(&target_name);

    if target_path.is_file() {
        if let Ok(meta) = std::fs::metadata(&target_path) {
            if meta.len() > 0 {
                return Some(target_path);
            }
        }
    }

    std::fs::create_dir_all(runtime_dir).ok()?;
    let tmp_path = runtime_dir.join(format!("{}.tmp.{}", target_name, std::process::id()));
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut out = std::fs::File::create(&tmp_path).ok()?;
    if std::io::copy(&mut decoder, &mut out).is_err() || out.flush().is_err() {
        drop(out);
        let _ = std::fs::remove_file(&tmp_path);
        return None;
    }
    drop(out);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(perms) = std::fs::metadata(&tmp_path).map(|m| m.permissions()) {
            let mut p = perms;
            p.set_mode(0o755);
            let _ = std::fs::set_permissions(&tmp_path, p);
        }
    }

    if std::fs::rename(&tmp_path, &target_path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        if target_path.is_file() {
            return Some(target_path);
        }
        return None;
    }

    // Best-effort cleanup of older extracted embedded Typst versions
    if let Ok(entries) = std::fs::read_dir(runtime_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("typst-") && name != target_name && !name.contains(".tmp.") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    Some(target_path)
}

fn extract_embedded_typst() -> Option<PathBuf> {
    let gz = BUNDLED_TYPST_GZ?;
    extract_embedded_typst_gz(gz, &embedded_typst_runtime_dir())
}

pub fn resolve_typst_binary(configured_path: &str) -> Option<PathBuf> {
    // Android 10+ SELinux/W^X blocks executing standalone CLI binaries from app storage.
    #[cfg(target_os = "android")]
    {
        let _ = configured_path;
        return None;
    }

    #[cfg(not(target_os = "android"))]
    {
    let trimmed = configured_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.exists() {
            return Some(p);
        }
    }

    // Check sidecar `typst.exe` or `typst` placed beside the server executable
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidates = [
                dir.join("typst.exe"),
                dir.join("typst"),
                dir.join("binaries").join("typst.exe"),
                dir.join("binaries").join("typst"),
            ];
            for c in candidates {
                if c.exists() {
                    return Some(c);
                }
            }
        }
    }

    // Check built-in Typst embedded inside the executable (self-contained release builds)
    if let Some(embedded) = extract_embedded_typst() {
        return Some(embedded);
    }

    // Check system PATH
    let bin_name = if cfg!(target_os = "windows") {
        "typst.exe"
    } else {
        "typst"
    };
    let status = silent_command(bin_name).arg("--version").output();
    if status.map(|o| o.status.success()).unwrap_or(false) {
        return Some(PathBuf::from(bin_name));
    }

    // Check WinGet default Typst installation location on Windows
    #[cfg(target_os = "windows")]
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let winget_pkgs = PathBuf::from(local_app).join("Microsoft\\WinGet\\Packages");
        if let Ok(entries) = std::fs::read_dir(&winget_pkgs) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("Typst.Typst") {
                    if let Ok(sub) = std::fs::read_dir(entry.path()) {
                        for s in sub.flatten() {
                            let cand = s.path().join("typst.exe");
                            if cand.is_file() {
                                return Some(cand);
                            }
                        }
                    }
                }
            }
        }
    }

    None
    }
}

/// Detects whether Typst is available from configured path, bundled sidecar, PATH, or WinGet,
/// and reports its resolved path and `--version` string.
pub fn detect_typst_status(configured_path: &str) -> crate::models::TypstStatus {
    match resolve_typst_binary(configured_path) {
        Some(bin) => {
            let version = silent_command(&bin)
                .arg("--version")
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            crate::models::TypstStatus {
                installed: !version.is_empty() || bin.exists(),
                path: bin.to_string_lossy().to_string(),
                version,
            }
        }
        None => crate::models::TypstStatus {
            installed: false,
            path: String::new(),
            version: String::new(),
        },
    }
}

fn template_for_bill_type(bill_type: &str) -> (&'static str, &'static str) {
    match bill_type {
        "EMD" => ("sanction_emd.typ", EMD_TEMPLATE),
        "BENEFICIARY" => ("sanction_beneficiary.typ", BENEFICIARY_TEMPLATE),
        "MGNREGA" | "VBGRAMG" => ("sanction_VBGRAMG.typ", VBGRAMG_TEMPLATE),
        _ => ("sanction_standard.typ", STANDARD_TEMPLATE),
    }
}

/// Compiles the Sanction Order PDF in an isolated temporary directory and returns the raw PDF bytes
/// for direct browser download or inline preview (never writes into user Documents folders).
pub fn generate_sanction_order_pdf_bytes(
    bill: &BillDetail,
    settings: &AppSettings,
    db_path: &Path,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    generate_sanction_order_pdf_bytes_with_templates(bill, settings, db_path, &HashMap::new())
}

pub fn generate_sanction_order_pdf_bytes_with_templates(
    bill: &BillDetail,
    settings: &AppSettings,
    db_path: &Path,
    template_sources: &HashMap<String, String>,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let staging_dir = std::env::temp_dir().join(format!("wbifms_sanction_{}", stamp));
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating temp staging folder: {}", e))?;

    let result = compile_in_staging(&staging_dir, bill, settings, db_path, template_sources);
    let _ = std::fs::remove_dir_all(&staging_dir);
    result
}

pub fn validate_bill_type_template(
    bill_type: &str,
    entry_mode: &str,
    source: &str,
    settings: &AppSettings,
    db_path: &Path,
) -> Result<(), String> {
    if source.trim().is_empty() {
        return Ok(());
    }
    let templates = HashMap::from([(bill_type.to_string(), source.to_string())]);
    let (_, result) = generate_sanction_order_pdf_bytes_with_templates(
        &template_preview_bill(bill_type, entry_mode),
        settings,
        db_path,
        &templates,
    )?;
    if !result.typst_used {
        return Err(result.message);
    }
    Ok(())
}

pub fn generate_bill_type_template_preview(
    bill_type: &str,
    entry_mode: &str,
    source: &str,
    settings: &AppSettings,
    db_path: &Path,
) -> Result<Vec<u8>, String> {
    let preview_source = if !source.trim().is_empty() {
        source
    } else if bill_type.eq_ignore_ascii_case("MGNREGA") || bill_type.eq_ignore_ascii_case("VBGRAMG") {
        VBGRAMG_TEMPLATE
    } else {
        match entry_mode {
            "EMD" => EMD_TEMPLATE,
            "BENEFICIARY" => BENEFICIARY_TEMPLATE,
            _ => STANDARD_TEMPLATE,
        }
    };
    let templates = if preview_source.trim().is_empty() {
        HashMap::new()
    } else {
        HashMap::from([(bill_type.to_string(), preview_source.to_string())])
    };
    let (bytes, result) = generate_sanction_order_pdf_bytes_with_templates(
        &template_preview_bill(bill_type, entry_mode),
        settings,
        db_path,
        &templates,
    )?;
    if !result.typst_used {
        return Err(result.message);
    }
    bytes.ok_or_else(|| "Typst completed without returning a preview PDF.".into())
}

fn template_preview_bill(bill_type: &str, entry_mode: &str) -> BillDetail {
    let total_amount = 12500.0;
    let is_emd = entry_mode == "EMD";
    BillDetail {
        bill_id: 0,
        bill_no: "TEMPLATE-PREVIEW/2026-27/001".into(),
        bill_date: "15/06/2026".into(),
        bill_type: bill_type.to_string(),
        sanction_order_no: "PREVIEW-SANCTION-001".into(),
        sanction_date: "14/06/2026".into(),
        hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
        hoa_description: "Template preview head of account".into(),
        financial_year: "2026-2027".into(),
        purpose_text: "Sample purpose for bill type template preview".into(),
        gp_name: String::new(),
        vbgramg_bill_type: String::new(),
        deduction_mode: String::new(),
        bill_status: "Prepared".into(),
        file_prep_status: "Pending".into(),
        bill_status_updated_at: String::new(),
        file_prep_status_updated_at: String::new(),
        total_amount,
        it_deduction: 500.0,
        cess_deduction: 0.0,
        cgst_deduction: 0.0,
        sgst_deduction: 0.0,
        sd_deduction: 0.0,
        by_transfer: 0.0,
        by_transfers: Vec::new(),
        reference_no: String::new(),
        tr_form_no: String::new(),
        treasury_module: String::new(),
        token_no: String::new(),
        token_date: String::new(),
        tv_no: String::new(),
        tv_date: String::new(),
        cheque_no: String::new(),
        treasury_passed_date: String::new(),
        gross_amount_override: 0.0,
        net_amount: 12000.0,
        total_amount_words: rupees_to_words(total_amount),
        beneficiaries: vec![crate::models::BeneficiaryRow {
            id: 1,
            bill_no: "TEMPLATE-PREVIEW/2026-27/001".into(),
            beneficiary_name: "Sample Beneficiary / Work Description".into(),
            amount: total_amount,
            grn_number: if is_emd { "PREVIEW-GRN-001" } else { "" }.into(),
            challan_no: if is_emd { "PREVIEW-CH-001" } else { "" }.into(),
            challan_date: if is_emd { "12/06/2026" } else { "" }.into(),
        }],
        ftos: Vec::new(),
        allotment_charges: vec![crate::models::BillAllotmentChargeRow {
            id: 1,
            bill_no: "TEMPLATE-PREVIEW/2026-27/001".into(),
            allotment_key: "PREVIEW-ALLOTMENT".into(),
            wbifms_allotment_id: "PREVIEW-ALLOTMENT-001".into(),
            memo_no: "PREVIEW-MEMO-001".into(),
            allotment_date: "10/06/2026".into(),
            amount_charged: total_amount,
        }],
        created_at: String::new(),
    }
}

/// Compiles multiple Sanction Orders (even of mixed bill types) into a single paginated A4 PDF.
pub fn generate_batch_sanction_pdf_bytes(
    bills: &[BillDetail],
    settings: &AppSettings,
    db_path: &Path,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    generate_batch_sanction_pdf_bytes_with_templates(bills, settings, db_path, &HashMap::new())
}

pub fn generate_batch_sanction_pdf_bytes_with_templates(
    bills: &[BillDetail],
    settings: &AppSettings,
    db_path: &Path,
    template_sources: &HashMap<String, String>,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    if bills.is_empty() {
        return Err("Select at least one bill for batch Sanction Order generation.".to_string());
    }

    let Some(typst_bin) = resolve_typst_binary(&settings.typst_binary_path) else {
        return Ok((
            None,
            SanctionPdfResult {
                bill_folder: String::new(),
                pdf_path: None,
                json_path: String::new(),
                typst_used: false,
                message: "Typst is not installed or configured. The print preview is opening; choose Print / Save PDF to create the PDF. For direct downloads, install Typst or set its executable path in Settings."
                    .to_string(),
            },
        ));
    };

    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let staging_dir = std::env::temp_dir().join(format!("wbifms_sanction_batch_{}", stamp));
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating temp staging folder: {}", e))?;

    let res = compile_batch_in_staging(
        &staging_dir,
        bills,
        settings,
        db_path,
        &typst_bin,
        template_sources,
    );
    let _ = std::fs::remove_dir_all(&staging_dir);
    res
}

fn build_payload<'a>(
    bill: &'a BillDetail,
    settings: &'a AppSettings,
    emblem_file: String,
) -> SanctionTemplatePayload<'a> {
    let deductions = [
        ("Income Tax (IT)", bill.it_deduction),
        ("CESS", bill.cess_deduction),
        ("CGST", bill.cgst_deduction),
        ("SGST", bill.sgst_deduction),
        ("Security Deposit (SD)", bill.sd_deduction),
    ]
    .into_iter()
    .filter(|(_, amount)| *amount > 0.0)
    .map(|(label, amount)| TemplateDeduction {
        label,
        amount_inr: format_inr_compact(amount),
    })
    .collect::<Vec<_>>();

    let emd_purpose_line = if !bill.purpose_text.trim().is_empty() {
        bill.purpose_text.trim().to_string()
    } else {
        let challan_count = bill.beneficiaries.len();
        let agency_count = bill
            .beneficiaries
            .iter()
            .map(|b| b.beneficiary_name.trim().to_ascii_uppercase())
            .filter(|n| !n.is_empty())
            .collect::<HashSet<_>>()
            .len();
        format!(
            "Release of Earnest Money of {} challans in favour of {} nos agencies",
            challan_count,
            agency_count.max(1)
        )
    };

    let allow_fto_ded_cols = bill.vbgramg_bill_type.eq_ignore_ascii_case("Materials Bill")
        || bill.vbgramg_bill_type.eq_ignore_ascii_case("Admin Bill");
    let fto_gross_sum: f64 = bill.ftos.iter().map(|f| f.fto_amount).sum();
    let fto_it_sum: f64 = bill.ftos.iter().map(|f| f.it_deduction).sum();
    let fto_cess_sum: f64 = bill.ftos.iter().map(|f| f.cess_deduction).sum();
    let fto_cgst_sum: f64 = bill.ftos.iter().map(|f| f.cgst_deduction).sum();
    let fto_sgst_sum: f64 = bill.ftos.iter().map(|f| f.sgst_deduction).sum();
    let fto_sd_sum: f64 = bill.ftos.iter().map(|f| f.sd_deduction).sum();
    let fto_net_sum: f64 = bill
        .ftos
        .iter()
        .map(|f| {
            if f.net_amount > 0.0
                || (f.it_deduction + f.cess_deduction + f.cgst_deduction + f.sgst_deduction + f.sd_deduction)
                    > 0.0
            {
                (f.fto_amount
                    - f.it_deduction
                    - f.cess_deduction
                    - f.cgst_deduction
                    - f.sgst_deduction
                    - f.sd_deduction)
                    .max(0.0)
            } else {
                f.fto_amount
            }
        })
        .sum();
    let show_fto_it = allow_fto_ded_cols && fto_it_sum > 0.004;
    let show_fto_cess = allow_fto_ded_cols && fto_cess_sum > 0.004;
    let show_fto_cgst = allow_fto_ded_cols && fto_cgst_sum > 0.004;
    let show_fto_sgst = allow_fto_ded_cols && fto_sgst_sum > 0.004;
    let show_fto_sd = allow_fto_ded_cols && fto_sd_sum > 0.004;
    let show_fto_deductions =
        show_fto_it || show_fto_cess || show_fto_cgst || show_fto_sgst || show_fto_sd;

    SanctionTemplatePayload {
        office_name: &settings.office_name,
        office_address: &settings.office_address,
        office_email: &settings.office_email,
        ddo_designation: &settings.ddo_designation,
        signature_office_name: &settings.signature_office_name,
        ddo_code: &settings.ddo_code,
        treasury_name: &settings.treasury_name,
        treasury_address: &settings.treasury_address,
        emblem_file,
        bill_no: &bill.bill_no,
        bill_date: format_pdf_date(&bill.bill_date),
        bill_type: &bill.bill_type,
        sanction_order_no: &bill.sanction_order_no,
        sanction_date: format_pdf_date(&bill.sanction_date),
        hoa_accounting: &bill.hoa_accounting,
        hoa_description: &bill.hoa_description,
        financial_year: &bill.financial_year,
        purpose_text: &bill.purpose_text,
        emd_purpose_line,
        total_amount_inr: format_inr_compact(bill.total_amount),
        total_amount_plain: format_inr_compact(bill.total_amount),
        total_amount_words: &bill.total_amount_words,
        net_amount_words: rupees_to_words(bill.net_amount),
        deductions_present: !deductions.is_empty(),
        deductions,
        it_deduction_inr: format_inr_compact(bill.it_deduction),
        cess_deduction_inr: format_inr_compact(bill.cess_deduction),
        cgst_deduction_inr: format_inr_compact(bill.cgst_deduction),
        sgst_deduction_inr: format_inr_compact(bill.sgst_deduction),
        sd_deduction_inr: format_inr_compact(bill.sd_deduction),
        net_amount_inr: format_inr_compact(bill.net_amount),
        beneficiary_count: bill.beneficiaries.len(),
        beneficiaries: bill
            .beneficiaries
            .iter()
            .enumerate()
            .map(|(i, b)| TemplateBeneficiary {
                sl_no: i + 1,
                beneficiary_name: &b.beneficiary_name,
                amount_inr: format_inr_compact(b.amount),
                grn_number: &b.grn_number,
                challan_no: &b.challan_no,
                challan_date: format_pdf_date(&b.challan_date),
            })
            .collect(),
        vbgramg_bill_type: &bill.vbgramg_bill_type,
        deduction_mode: &bill.deduction_mode,
        fto_count: bill.ftos.len(),
        show_fto_it,
        show_fto_cess,
        show_fto_cgst,
        show_fto_sgst,
        show_fto_sd,
        show_fto_deductions,
        fto_total_gross_inr: format_inr_compact(fto_gross_sum),
        fto_total_it_inr: format_inr_compact(fto_it_sum),
        fto_total_cess_inr: format_inr_compact(fto_cess_sum),
        fto_total_cgst_inr: format_inr_compact(fto_cgst_sum),
        fto_total_sgst_inr: format_inr_compact(fto_sgst_sum),
        fto_total_sd_inr: format_inr_compact(fto_sd_sum),
        fto_total_net_inr: format_inr_compact(fto_net_sum),
        ftos: bill
            .ftos
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let net = (f.fto_amount
                    - f.it_deduction
                    - f.cess_deduction
                    - f.cgst_deduction
                    - f.sgst_deduction
                    - f.sd_deduction)
                    .max(0.0);
                TemplateFto {
                    sl_no: i + 1,
                    fto_no: &f.fto_no,
                    gross_amount_inr: format_inr_compact(f.fto_amount),
                    it_inr: format_inr_compact(f.it_deduction),
                    cess_inr: format_inr_compact(f.cess_deduction),
                    cgst_inr: format_inr_compact(f.cgst_deduction),
                    sgst_inr: format_inr_compact(f.sgst_deduction),
                    sd_inr: format_inr_compact(f.sd_deduction),
                    net_amount_inr: format_inr_compact(net),
                }
            })
            .collect(),
        allotments: bill
            .allotment_charges
            .iter()
            .map(|a| TemplateAllotment {
                wbifms_allotment_id: &a.wbifms_allotment_id,
                memo_no: &a.memo_no,
                allotment_date: format_pdf_date(&a.allotment_date),
                amount_charged_inr: format_inr_compact(a.amount_charged),
            })
            .collect(),
    }
}

fn load_template_source(
    bill_type: &str,
    settings: &AppSettings,
    template_sources: &HashMap<String, String>,
) -> (String, String) {
    if let Some(source) = template_sources
        .get(bill_type)
        .filter(|source| !source.trim().is_empty())
    {
        let safe_code: String = bill_type
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        return (format!("custom_{}.typ", safe_code), source.clone());
    }
    let (typ_filename, default_tpl) = template_for_bill_type(bill_type);
    let custom_tpl_path = if !settings.output_base_dir.trim().is_empty() {
        Some(
            Path::new(&settings.output_base_dir)
                .join("_templates")
                .join(typ_filename),
        )
    } else {
        None
    };
    let source = if let Some(p) = custom_tpl_path.filter(|p| p.is_file()) {
        std::fs::read_to_string(&p).unwrap_or_else(|_| default_tpl.to_string())
    } else {
        default_tpl.to_string()
    };
    (typ_filename.to_string(), source)
}

fn run_typst_compile(
    folder: &Path,
    typ_path: &Path,
    pdf_path: &Path,
    typst_bin: &Path,
) -> Result<Vec<u8>, String> {
    let mut cmd = silent_command(typst_bin);
    cmd.arg("compile")
        .arg(typ_path)
        .arg(pdf_path)
        .current_dir(folder);

    let output = cmd
        .output()
        .map_err(|e| format!("Failed executing Typst binary: {}", e))?;

    if output.status.success() {
        std::fs::read(pdf_path).map_err(|e| format!("Failed reading compiled PDF: {}", e))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Typst compilation failed: {}", stderr))
    }
}

fn compile_batch_in_staging(
    folder: &Path,
    bills: &[BillDetail],
    settings: &AppSettings,
    db_path: &Path,
    typst_bin: &Path,
    template_sources: &HashMap<String, String>,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    let emblem_file = if let Some((ext, bytes)) = resolve_emblem_bytes(settings, db_path) {
        let filename = format!("emblem.{}", ext);
        std::fs::write(folder.join(&filename), bytes)
            .map_err(|e| format!("Failed staging emblem image: {}", e))?;
        filename
    } else {
        String::new()
    };

    let mut includes = Vec::with_capacity(bills.len());
    for (idx, bill) in bills.iter().enumerate() {
        let json_name = format!("bill_{}.json", idx);
        let typ_name = format!("bill_{}.typ", idx);
        let payload = build_payload(bill, settings, emblem_file.clone());
        let json_str = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed serializing batch sanction JSON: {}", e))?;
        std::fs::write(folder.join(&json_name), json_str)
            .map_err(|e| format!("Failed writing {}: {}", json_name, e))?;

        let (_, template_source) =
            load_template_source(&bill.bill_type, settings, template_sources);
        let patched = template_source.replace(
            "json(\"sanction_data.json\")",
            &format!("json(\"{}\")", json_name),
        );
        std::fs::write(folder.join(&typ_name), patched)
            .map_err(|e| format!("Failed writing {}: {}", typ_name, e))?;

        includes.push(format!("#include \"{}\"", typ_name));
    }

    let batch_typ_path = folder.join("batch_sanctions.typ");
    let batch_pdf_path = folder.join("batch_sanctions.pdf");
    std::fs::write(&batch_typ_path, includes.join("\n#pagebreak(weak: true)\n"))
        .map_err(|e| format!("Failed writing batch_sanctions.typ: {}", e))?;

    let bytes = run_typst_compile(folder, &batch_typ_path, &batch_pdf_path, typst_bin)?;
    Ok((
        Some(bytes),
        SanctionPdfResult {
            bill_folder: String::new(),
            pdf_path: None,
            json_path: String::new(),
            typst_used: true,
            message: format!(
                "Compiled combined A4 Sanction Order PDF for {} bill(s).",
                bills.len()
            ),
        },
    ))
}

fn compile_in_staging(
    folder: &Path,
    bill: &BillDetail,
    settings: &AppSettings,
    db_path: &Path,
    template_sources: &HashMap<String, String>,
) -> Result<(Option<Vec<u8>>, SanctionPdfResult), String> {
    let json_path = folder.join("sanction_data.json");
    let (typ_filename, template_source) =
        load_template_source(&bill.bill_type, settings, template_sources);
    let typ_path = folder.join(typ_filename);
    let pdf_path = folder.join("sanction_order.pdf");

    let emblem_file = if let Some((ext, bytes)) = resolve_emblem_bytes(settings, db_path) {
        let filename = format!("emblem.{}", ext);
        std::fs::write(folder.join(&filename), bytes)
            .map_err(|e| format!("Failed staging emblem image: {}", e))?;
        filename
    } else {
        String::new()
    };

    let payload = build_payload(bill, settings, emblem_file);
    let json_str = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed serializing sanction JSON: {}", e))?;
    std::fs::write(&json_path, json_str)
        .map_err(|e| format!("Failed writing sanction_data.json: {}", e))?;

    std::fs::write(&typ_path, template_source)
        .map_err(|e| format!("Failed writing Typst template: {}", e))?;

    if let Some(typst_bin) = resolve_typst_binary(&settings.typst_binary_path) {
        let bytes = run_typst_compile(folder, &typ_path, &pdf_path, &typst_bin)?;
        return Ok((
            Some(bytes),
            SanctionPdfResult {
                bill_folder: String::new(),
                pdf_path: None,
                json_path: String::new(),
                typst_used: true,
                message: "Sanction Order PDF compiled and ready for download.".to_string(),
            },
        ));
    }

    Ok((
        None,
        SanctionPdfResult {
            bill_folder: String::new(),
            pdf_path: None,
            json_path: String::new(),
            typst_used: false,
            message: "Typst is not installed or configured. The print preview is opening; choose Print / Save PDF to create the PDF. For direct downloads, install Typst or set its executable path in Settings.".to_string(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::BeneficiaryRow;

    #[test]
    fn test_format_pdf_dates_as_day_month_year() {
        assert_eq!(format_pdf_date("2026-08-11"), "11/08/2026");
        assert_eq!(format_pdf_date("11-08-2026"), "11/08/2026");
        assert_eq!(format_pdf_date("2026-08-11T00:00:00Z"), "11/08/2026");
        assert_eq!(format_pdf_date(""), "");
        assert_eq!(format_pdf_date("not a date"), "not a date");
    }

    #[test]
    fn test_generate_sanction_order_bytes_for_all_three_types() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_pdf_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");

        // Intentionally use a non-existent output_base_dir to verify temp-only PDF compilation never touches it
        let settings = AppSettings {
            output_base_dir: "Z:\\nonexistent_folder_should_not_be_created".into(),
            office_name: "Office of the Block Development Officer".into(),
            office_address: "Krishnagar-I Development Block, Nadia".into(),
            office_email: "bdo.krishnagar1@gmail.com".into(),
            ddo_designation: "Block Development Officer".into(),
            signature_office_name: "Krishnagar-I Dev. Block,".into(),
            ddo_code: "NADBDO001".into(),
            treasury_name: "Krishnagar-I Treasury".into(),
            treasury_address: "Krishnagar, Nadia".into(),
            emblem_path: "".into(),
            auto_backup_dir: "".into(),
            download_dir: "".into(),
            backup_keep_count: 14,
            office_unit_name: "".into(),
            gp_names_csv: "".into(),
            typst_binary_path: "".into(),
            default_fy: "2026-2027".into(),
        };
        let custom_template = "#let data = json(\"sanction_data.json\")".to_string();
        let assigned_templates =
            std::collections::HashMap::from([("WORKS".to_string(), custom_template.clone())]);
        let (template_name, template_source) =
            load_template_source("WORKS", &settings, &assigned_templates);
        assert_eq!(template_name, "custom_WORKS.typ");
        assert_eq!(template_source, custom_template);

        let mut batch_bills = Vec::new();
        for (bill_no, btype) in [
            ("158-PBA/KGR-I/26-27", "BENEFICIARY"),
            ("114/26-27", "EMD"),
            ("01000252438/26-27", "WBJIT_BILLS"),
            ("VB-001/26-27", "MGNREGA"),
        ] {
            let it_deduction = if btype == "BENEFICIARY" { 100.0 } else { 0.0 };
            let bill = BillDetail {
                bill_id: batch_bills.len() as i64 + 1,
                bill_no: bill_no.into(),
                bill_date: "11/08/2026".into(),
                bill_type: btype.into(),
                sanction_order_no: "4693".into(),
                sanction_date: "11/08/2026".into(),
                hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
                hoa_description: "".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "".into(),
                gp_name: String::new(),
                vbgramg_bill_type: if btype == "MGNREGA" { "Materials Bill".into() } else { String::new() },
                deduction_mode: if btype == "MGNREGA" { "FTO_WISE".into() } else { String::new() },
                bill_status: "Prepared".into(),
                file_prep_status: "Pending".into(),
                bill_status_updated_at: String::new(),
                file_prep_status_updated_at: String::new(),
                total_amount: 10826.0,
                it_deduction,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                reference_no: String::new(),
                tr_form_no: String::new(),
                treasury_module: String::new(),
                token_no: String::new(),
                token_date: String::new(),
                tv_no: String::new(),
                tv_date: String::new(),
                cheque_no: String::new(),
                treasury_passed_date: String::new(),
                gross_amount_override: 0.0,
                net_amount: 10826.0 - it_deduction,
                total_amount_words: "Rupees Ten Thousand Eight Hundred Twenty Six Only".into(),
                beneficiaries: vec![BeneficiaryRow {
                    id: 1,
                    bill_no: bill_no.into(),
                    beneficiary_name: "SD AND CESS TRANSFER TO HOLDING A/C".into(),
                    amount: 10826.0,
                    grn_number: "192026270160423054".into(),
                    challan_no: "8443114167".into(),
                    challan_date: "29/07/2026".into(),
                }],
                ftos: if btype == "MGNREGA" {
                    vec![
                        crate::models::BillFtoRow {
                            id: 1,
                            bill_id: 4,
                            fto_no: "2026121817054414369706".into(),
                            fto_amount: 5826.0,
                            it_deduction: 50.0,
                            cess_deduction: 0.0,
                            cgst_deduction: 25.0,
                            sgst_deduction: 25.0,
                            sd_deduction: 0.0,
                            net_amount: 5726.0,
                        },
                        crate::models::BillFtoRow {
                            id: 2,
                            bill_id: 4,
                            fto_no: "2026121817054714369746".into(),
                            fto_amount: 5000.0,
                            it_deduction: 0.0,
                            cess_deduction: 0.0,
                            cgst_deduction: 0.0,
                            sgst_deduction: 0.0,
                            sd_deduction: 0.0,
                            net_amount: 5000.0,
                        },
                    ]
                } else {
                    Vec::new()
                },
                allotment_charges: vec![],
                created_at: "".into(),
            };
            let payload = build_payload(&bill, &settings, String::new());
            assert_eq!(payload.total_amount_words, bill.total_amount_words);
            if btype == "MGNREGA" {
                assert_eq!(payload.ftos.len(), 2);
                assert!(payload.show_fto_deductions);
                assert!(payload.show_fto_it);
                assert!(!payload.show_fto_cess);
                assert!(payload.show_fto_cgst);
                assert!(payload.show_fto_sgst);
                assert!(!payload.show_fto_sd);
            }
            if it_deduction > 0.0 {
                assert_eq!(payload.deductions.len(), 1);
                assert_eq!(payload.deductions[0].label, "Income Tax (IT)");
                assert_eq!(
                    payload.deductions[0].amount_inr,
                    format_inr_compact(it_deduction)
                );
                assert_eq!(payload.net_amount_words, rupees_to_words(bill.net_amount));
            } else {
                assert!(payload.deductions.is_empty());
            }
            let (pdf_bytes, res) =
                generate_sanction_order_pdf_bytes(&bill, &settings, &db_path).unwrap();
            if res.typst_used {
                let bytes = pdf_bytes.expect("PDF bytes present when typst_used");
                assert!(bytes.starts_with(b"%PDF"));
            }
            batch_bills.push(bill);
        }

        let (batch_bytes, batch_res) =
            generate_batch_sanction_pdf_bytes(&batch_bills, &settings, &db_path).unwrap();
        if batch_res.typst_used {
            let bytes = batch_bytes.expect("Batch PDF bytes present when typst_used");
            assert!(bytes.starts_with(b"%PDF"));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_extract_embedded_typst_gz_caches_and_cleans_old() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let dir = std::env::temp_dir().join(format!(
            "wbifms_typst_embed_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let stale = dir.join("typst-000000000000");
        std::fs::write(&stale, b"old-version").unwrap();

        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(b"fake-typst-binary-payload").unwrap();
        let gz = encoder.finish().unwrap();

        let extracted = extract_embedded_typst_gz(&gz, &dir).unwrap();
        assert!(extracted.is_file());
        assert_eq!(std::fs::read(&extracted).unwrap(), b"fake-typst-binary-payload");
        assert!(!stale.exists(), "stale embedded typst binary should be cleaned up");

        // Second call hits cache cleanly
        let cached = extract_embedded_typst_gz(&gz, &dir).unwrap();
        assert_eq!(cached, extracted);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
