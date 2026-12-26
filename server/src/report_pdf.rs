//! Low-ink A4 Typst PDF generator for all registers, reports, and drilldown exports:
//! - Standard A4 paper (portrait or landscape based on column count/width)
//! - Full borders on all table cells (`stroke: 0.6pt + black`)
//! - White background only (zero black background fills to minimize ink)
//! - Bold headers & totals, repeating header rows across multi-page reports
//! - Footer with compact `madgod` mark (left) and `Page X of Y` pagination (right)

use crate::models::{AppSettings, ReportPdfRequest};
use crate::sanction_pdf::{resolve_typst_binary, silent_command};
use serde::Serialize;

const FOOTER_LOGO_BYTES: &[u8] = include_bytes!("../../templates/madgod_logo.png");

const REPORT_TYPST_TEMPLATE: &str = r#"#let data = json("report_data.json")

#set page(
  paper: "a4",
  flipped: data.landscape,
  margin: (top: 11mm, bottom: 14mm, left: 9mm, right: 9mm),
  footer: context [
    #set text(size: 8pt, fill: black)
    #line(length: 100%, stroke: 0.45pt + black)
    #v(2pt)
    #grid(
      columns: (1fr, 1fr),
      align: (left + horizon, right + horizon),
      [#image("madgod_logo.png", height: 11pt)],
      [Page #counter(page).display() of #counter(page).final().first()],
    )
  ],
)

#set text(
  font: ("Georgia", "Times New Roman", "Liberation Serif"),
  size: if data.columns.len() >= 13 { 6.5pt } else if data.columns.len() >= 9 { 7.4pt } else { 8.4pt },
  fill: black,
  hyphenate: false,
)
#show table: set par(justify: false, leading: 0.45em)

#align(center)[
  #if data.office_name != "" [
    *#data.office_name* \
  ]
  #text(size: 10.5pt, weight: "bold")[#data.title] \
  #if data.subtitle != "" [
    #text(size: 8pt)[#data.subtitle]
  ]
]

#v(4pt)

#let col_widths = data.columns.map(c => c.width * 1fr)
#let col_aligns = data.columns.map(c => {
  if c.align == "right" { right }
  else if c.align == "center" { center }
  else { left }
})

#let render_cell(val, bold: false) = {
  block(width: 100%, clip: true, inset: (x: 0.5pt, y: 1.5pt))[
    #if bold [*#val*] else [#val]
  ]
}

#table(
  columns: col_widths,
  align: col_aligns,
  stroke: 0.6pt + black,
  fill: none,
  inset: (x: 2.8pt, y: 3pt),
  table.header(
    repeat: true,
    ..data.columns.map(c => render_cell(c.label, bold: true)),
  ),
  ..data.rows.flatten().map(cell => render_cell(cell)),
  ..if data.has_totals {
    data.totals.map(cell => render_cell(cell, bold: true))
  } else { () },
)
"#;

/// Inserts zero-width spaces after `-` in long hyphenated codes and inside long unbroken tokens
/// (such as 22-digit FTO numbers or long HOAs) so Typst wraps cleanly inside table cells
/// without overflowing into adjacent columns.
fn wrap_cell_for_pdf(raw: &str, max_token_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    let mut in_word = false;
    let mut word_start = 0usize;

    for (idx, ch) in raw.char_indices() {
        if ch.is_whitespace() {
            if in_word {
                push_wrapped_word(&raw[word_start..idx], max_token_chars, &mut out);
                in_word = false;
            }
            out.push(ch);
        } else if !in_word {
            word_start = idx;
            in_word = true;
        }
    }
    if in_word {
        push_wrapped_word(&raw[word_start..], max_token_chars, &mut out);
    }
    out
}

fn push_wrapped_word(word: &str, max_token_chars: usize, out: &mut String) {
    let len = word.chars().count();
    if len <= max_token_chars {
        out.push_str(word);
        return;
    }
    let mut since_break = 0usize;
    for ch in word.chars() {
        out.push(ch);
        since_break += 1;
        if ch == '-' || ch == '/' || since_break >= max_token_chars {
            out.push('\u{200B}');
            since_break = 0;
        }
    }
}

#[derive(Serialize)]
struct TypstReportColumn {
    label: String,
    align: String,
    width: f64,
}

#[derive(Serialize)]
struct TypstReportPayload<'a> {
    office_name: &'a str,
    title: &'a str,
    subtitle: &'a str,
    landscape: bool,
    columns: Vec<TypstReportColumn>,
    rows: Vec<Vec<String>>,
    has_totals: bool,
    totals: Vec<String>,
}

pub fn generate_report_pdf_bytes(
    req: &ReportPdfRequest,
    settings: &AppSettings,
) -> Result<Vec<u8>, String> {
    if req.columns.is_empty() {
        return Err("Select at least one column before exporting PDF.".into());
    }
    let typst_bin = resolve_typst_binary(&settings.typst_binary_path).ok_or_else(|| {
        "Typst compiler was not found. Keep typst.exe beside wbifms-desktop.exe or set its path in Settings."
            .to_string()
    })?;

    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let staging_dir = std::env::temp_dir().join(format!("wbifms_report_pdf_{}", stamp));
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating temp report PDF folder: {}", e))?;

    let result = compile_report_pdf_in_dir(&staging_dir, req, settings, &typst_bin);
    let _ = std::fs::remove_dir_all(&staging_dir);
    result
}

fn compile_report_pdf_in_dir(
    dir: &std::path::Path,
    req: &ReportPdfRequest,
    settings: &AppSettings,
    typst_bin: &std::path::Path,
) -> Result<Vec<u8>, String> {
    let totals_vec: Vec<String> = req
        .totals
        .as_ref()
        .map(|v| v.iter().map(|c| wrap_cell_for_pdf(c, 12)).collect())
        .unwrap_or_default();
    let has_totals = req.totals.is_some() && !totals_vec.is_empty();
    let cols = req
        .columns
        .iter()
        .map(|c| TypstReportColumn {
            label: wrap_cell_for_pdf(&c.label, 14),
            align: match c.align.as_str() {
                "right" | "center" => c.align.clone(),
                _ => "left".to_string(),
            },
            width: if c.width > 0.1 { c.width } else { 1.0 },
        })
        .collect();
    let wrapped_rows: Vec<Vec<String>> = req
        .rows
        .iter()
        .map(|row| row.iter().map(|cell| wrap_cell_for_pdf(cell, 12)).collect())
        .collect();

    let payload = TypstReportPayload {
        office_name: &settings.office_name,
        title: &req.title,
        subtitle: &req.subtitle,
        landscape: req.landscape || req.columns.len() >= 7,
        columns: cols,
        rows: wrapped_rows,
        has_totals,
        totals: totals_vec,
    };

    let json_path = dir.join("report_data.json");
    let logo_path = dir.join("madgod_logo.png");
    let typ_path = dir.join("report.typ");
    let pdf_path = dir.join("report.pdf");

    std::fs::write(&logo_path, FOOTER_LOGO_BYTES)
        .map_err(|e| format!("Failed writing report footer logo: {}", e))?;
    std::fs::write(
        &json_path,
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Failed writing report JSON: {}", e))?;
    std::fs::write(&typ_path, REPORT_TYPST_TEMPLATE)
        .map_err(|e| format!("Failed writing report template: {}", e))?;

    let output = silent_command(typst_bin)
        .arg("compile")
        .arg(&typ_path)
        .arg(&pdf_path)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("Failed executing Typst: {}", e))?;

    if output.status.success() {
        std::fs::read(&pdf_path).map_err(|e| format!("Failed reading compiled report PDF: {}", e))
    } else {
        Err(format!(
            "Report PDF compilation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ReportPdfColumn;

    #[test]
    fn generates_multipage_a4_report_pdf_if_typst_present() {
        let settings = AppSettings {
            output_base_dir: String::new(),
            office_name: "Office of the Block Development Officer".into(),
            office_address: "Krishnagar-I, Nadia".into(),
            office_email: String::new(),
            ddo_designation: "BDO".into(),
            signature_office_name: String::new(),
            ddo_code: String::new(),
            treasury_name: String::new(),
            treasury_address: String::new(),
            emblem_path: String::new(),
            auto_backup_dir: String::new(),
            backup_keep_count: 14,
            office_unit_name: String::new(),
            gp_names_csv: String::new(),
            typst_binary_path: String::new(),
            default_fy: "2026-2027".into(),
        };
        if resolve_typst_binary(&settings.typst_binary_path).is_none() {
            return;
        }
        let rows: Vec<Vec<String>> = (1..=60)
            .map(|i| {
                vec![
                    i.to_string(),
                    format!("BILL/{:03}", i),
                    "ASANNAGAR".to_string(),
                    format!("{}.00", i * 100),
                ]
            })
            .collect();
        let req = ReportPdfRequest {
            filename_prefix: "Test_Report".into(),
            title: "MULTI-PAGE TEST REPORT".into(),
            subtitle: "FY 2026-2027 | Rows: 60".into(),
            landscape: false,
            columns: vec![
                ReportPdfColumn { label: "Sl.".into(), align: "right".into(), width: 0.6 },
                ReportPdfColumn { label: "Bill No".into(), align: "left".into(), width: 1.5 },
                ReportPdfColumn { label: "GP Name".into(), align: "left".into(), width: 1.5 },
                ReportPdfColumn { label: "Amount".into(), align: "right".into(), width: 1.2 },
            ],
            rows,
            totals: Some(vec!["".into(), "TOTAL".into(), "".into(), "183000.00".into()]),
        };
        let bytes = generate_report_pdf_bytes(&req, &settings).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
    }
}
