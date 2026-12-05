use crate::models::{AppSettings, BillDetail, SanctionPdfResult};
use crate::rupees_to_words::format_inr;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

const STANDARD_TEMPLATE: &str = include_str!("../../templates/sanction_standard.typ");
const EMD_TEMPLATE: &str = include_str!("../../templates/sanction_emd.typ");

#[derive(Serialize)]
struct SanctionTemplatePayload<'a> {
    office_name: &'a str,
    office_address: &'a str,
    ddo_designation: &'a str,
    ddo_code: &'a str,
    treasury_name: &'a str,
    bill_no: &'a str,
    bill_date: &'a str,
    bill_type: &'a str,
    sanction_order_no: &'a str,
    sanction_date: &'a str,
    hoa_accounting: &'a str,
    hoa_description: &'a str,
    financial_year: &'a str,
    purpose_text: &'a str,
    total_amount_inr: String,
    total_amount_words: &'a str,
    beneficiaries: Vec<TemplateBeneficiary<'a>>,
    allotments: Vec<TemplateAllotment<'a>>,
}

#[derive(Serialize)]
struct TemplateBeneficiary<'a> {
    sl_no: usize,
    beneficiary_name: &'a str,
    amount_inr: String,
    grn_number: &'a str,
    challan_no: &'a str,
    challan_date: &'a str,
}

#[derive(Serialize)]
struct TemplateAllotment<'a> {
    wbifms_allotment_id: &'a str,
    memo_no: &'a str,
    allotment_date: &'a str,
    amount_charged_inr: String,
}

/// Converts a Bill No like `BILL/2025-26/001` into a Windows-safe folder name `BILL_2025-26_001`.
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

/// Returns `D:\WBIFMS_Bills\[FY]\[SafeBillNo]` and ensures the folder exists on disk.
pub fn ensure_bill_folder(
    base_dir: &str,
    financial_year: &str,
    bill_no: &str,
) -> Result<PathBuf, String> {
    let safe_fy = sanitize_windows_name(financial_year);
    let safe_bill = sanitize_windows_name(bill_no);
    let folder = PathBuf::from(base_dir).join(safe_fy).join(safe_bill);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("Failed creating bill folder '{}': {}", folder.display(), e))?;
    Ok(folder)
}

fn resolve_typst_binary(configured_path: &str) -> Option<PathBuf> {
    let trimmed = configured_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.exists() {
            return Some(p);
        }
    }

    // Check sidecar `typst.exe` (or `typst`) placed beside the app executable
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            let candidates = [
                dir.join("typst.exe"),
                dir.join("typst"),
                dir.join("binaries").join("typst.exe"),
            ];
            for c in candidates {
                if c.exists() {
                    return Some(c);
                }
            }
        }
    }

    // Check system PATH
    let bin_name = if cfg!(target_os = "windows") {
        "typst.exe"
    } else {
        "typst"
    };
    let status = Command::new(bin_name).arg("--version").output();
    if status.map(|o| o.status.success()).unwrap_or(false) {
        return Some(PathBuf::from(bin_name));
    }

    None
}

pub fn generate_sanction_order_pdf(
    bill: &BillDetail,
    settings: &AppSettings,
) -> Result<SanctionPdfResult, String> {
    let folder = ensure_bill_folder(
        &settings.output_base_dir,
        &bill.financial_year,
        &bill.bill_no,
    )?;

    let safe_bill = sanitize_windows_name(&bill.bill_no);
    let json_path = folder.join("sanction_data.json");
    let typ_filename = if bill.bill_type == "EMD" {
        "sanction_emd.typ"
    } else {
        "sanction_standard.typ"
    };
    let typ_path = folder.join(typ_filename);
    let pdf_path = folder.join(format!("Sanction_Order_{}.pdf", safe_bill));

    let payload = SanctionTemplatePayload {
        office_name: &settings.office_name,
        office_address: &settings.office_address,
        ddo_designation: &settings.ddo_designation,
        ddo_code: &settings.ddo_code,
        treasury_name: &settings.treasury_name,
        bill_no: &bill.bill_no,
        bill_date: &bill.bill_date,
        bill_type: &bill.bill_type,
        sanction_order_no: &bill.sanction_order_no,
        sanction_date: &bill.sanction_date,
        hoa_accounting: &bill.hoa_accounting,
        hoa_description: &bill.hoa_description,
        financial_year: &bill.financial_year,
        purpose_text: &bill.purpose_text,
        total_amount_inr: format_inr(bill.total_amount),
        total_amount_words: &bill.total_amount_words,
        beneficiaries: bill
            .beneficiaries
            .iter()
            .enumerate()
            .map(|(i, b)| TemplateBeneficiary {
                sl_no: i + 1,
                beneficiary_name: &b.beneficiary_name,
                amount_inr: format_inr(b.amount),
                grn_number: &b.grn_number,
                challan_no: &b.challan_no,
                challan_date: &b.challan_date,
            })
            .collect(),
        allotments: bill
            .allotment_charges
            .iter()
            .map(|a| TemplateAllotment {
                wbifms_allotment_id: &a.wbifms_allotment_id,
                memo_no: &a.memo_no,
                allotment_date: &a.allotment_date,
                amount_charged_inr: format_inr(a.amount_charged),
            })
            .collect(),
    };

    let json_str = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed serializing sanction JSON: {}", e))?;
    std::fs::write(&json_path, json_str)
        .map_err(|e| format!("Failed writing sanction_data.json: {}", e))?;

    // Check if user has a custom override template in `{base_dir}\_templates\`
    let custom_tpl_path = Path::new(&settings.output_base_dir)
        .join("_templates")
        .join(typ_filename);
    let template_source = if custom_tpl_path.exists() {
        std::fs::read_to_string(&custom_tpl_path).unwrap_or_else(|_| {
            if bill.bill_type == "EMD" {
                EMD_TEMPLATE.to_string()
            } else {
                STANDARD_TEMPLATE.to_string()
            }
        })
    } else if bill.bill_type == "EMD" {
        EMD_TEMPLATE.to_string()
    } else {
        STANDARD_TEMPLATE.to_string()
    };

    std::fs::write(&typ_path, template_source)
        .map_err(|e| format!("Failed writing Typst template: {}", e))?;

    if let Some(typst_bin) = resolve_typst_binary(&settings.typst_binary_path) {
        let mut cmd = Command::new(&typst_bin);
        cmd.arg("compile")
            .arg(&typ_path)
            .arg(&pdf_path)
            .current_dir(&folder);

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let output = cmd
            .output()
            .map_err(|e| format!("Failed executing Typst binary: {}", e))?;

        if output.status.success() {
            return Ok(SanctionPdfResult {
                bill_folder: folder.display().to_string(),
                pdf_path: Some(pdf_path.display().to_string()),
                json_path: json_path.display().to_string(),
                typst_used: true,
                message: format!(
                    "Sanction Order PDF compiled with Typst: {}",
                    pdf_path.display()
                ),
            });
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Typst compilation failed: {}", stderr));
        }
    }

    Ok(SanctionPdfResult {
        bill_folder: folder.display().to_string(),
        pdf_path: None,
        json_path: json_path.display().to_string(),
        typst_used: false,
        message: "Bill folder & Typst JSON created. Typst binary was not found on PATH or in Settings—use the built-in Print Preview (Ctrl+P -> Save as PDF) or place typst.exe beside the app.".to_string(),
    })
}

pub fn open_folder_native(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("Path does not exist: {}", path));
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(p)
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(p)
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(p)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {}", e))?;
    }
    Ok(())
}
