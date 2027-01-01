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
      columns: (auto, 1fr, auto),
      gutter: 8pt,
      align: (left + horizon, left + horizon, right + horizon),
      [#image("madgod_logo.png", height: 11pt)],
      [#text(size: 7pt)[#data.footer_text]],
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
  #if data.office_header != "" [
    *#data.office_header* \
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

const REPORT_TYPST_MODERN_TEMPLATE: &str = r##"#let data = json("report_data.json")

// Designer Multi-Color Palette
#let ink_dark     = rgb("#0F172A")
#let royal_navy   = rgb("#1E3A8A")
#let indigo       = rgb("#4338CA")
#let indigo_vivid = rgb("#6366F1")
#let violet       = rgb("#7C3AED")
#let teal         = rgb("#0D9488")
#let cyan         = rgb("#06B6D4")
#let emerald      = rgb("#047857")
#let emerald_bg   = rgb("#ECFDF5")
#let amber        = rgb("#B45309")
#let amber_bg     = rgb("#FFFBEB")
#let rose         = rgb("#BE123C")
#let rose_bg      = rgb("#FFF1F2")
#let sky          = rgb("#0369A1")
#let sky_bg       = rgb("#F0F9FF")
#let indigo_bg    = rgb("#EEF2FF")
#let violet_bg    = rgb("#F5F3FF")
#let teal_bg      = rgb("#F0FDFA")
#let slate_text   = rgb("#1E293B")
#let slate_muted  = rgb("#64748B")
#let border_col   = rgb("#CBD5E1")
#let zebra_bg     = rgb("#F5F7FF")

#let rainbow_bar = rect(
  width: 100%,
  height: 3.5pt,
  fill: gradient.linear(
    indigo_vivid, violet, teal, emerald, rgb("#F59E0B"), rgb("#F43F5E"),
    angle: 0deg,
  ),
)

#let col_semantic_color(label) = {
  let l = lower(label)
  if l.contains("pending") or l.contains("overdue") or l.contains("reject") {
    rose
  } else if l.contains("passed") or l.contains("ready") or l.contains("unspent") or l.contains("balance") or l.contains("net") {
    emerald
  } else if l.contains("expenditure") or l.contains("deduct") or l.contains("cess") or l.contains("cgst") or l.contains("sgst") or l.contains(" sd") or l == "sd" {
    amber
  } else if l.contains("submit") or l.contains("allot") or l.contains("gross") or l.contains(" it") or l.starts-with("it ") {
    indigo
  } else if l.contains("fto") or l.contains("count") or l.contains("bill") or l.contains("send today") {
    teal
  } else {
    royal_navy
  }
}

#let col_header_bg(label, idx) = {
  let l = lower(label)
  if idx == 0 {
    ink_dark
  } else if l.contains("others") or l.contains("overall") {
    sky
  } else if l.contains("sc ") or l.contains("(789)") or l.contains("submit") {
    indigo
  } else if l.contains("st ") or l.contains("(796)") {
    violet
  } else if l.contains("pending") {
    rose
  } else if l.contains("passed") or l.contains("unspent") or l.contains("total") or l.contains("net") {
    emerald
  } else if l.contains("ready") or l.contains("fto") or l.contains("transfer") {
    teal
  } else if l.contains("expenditure") or l.contains("deduct") or l.contains("cess") or l.contains("sd") {
    amber
  } else {
    royal_navy
  }
}

#let is_numeric_str(s) = {
  let cleaned = s.replace(",", "").replace("₹", "").replace(" ", "").replace("-", "")
  cleaned.len() > 0 and cleaned.matches(regex("^[0-9]+(\\.[0-9]+)?$")).len() > 0
}

#let kpi_palette = (
  (indigo, indigo_bg, rgb("#C7D2FE")),
  (emerald, emerald_bg, rgb("#A7F3D0")),
  (teal, teal_bg, rgb("#99F6E4")),
  (amber, amber_bg, rgb("#FDE68A")),
  (rose, rose_bg, rgb("#FECDD3")),
  (violet, violet_bg, rgb("#DDD6FE")),
)

#set page(
  paper: "a4",
  flipped: data.landscape,
  margin: (top: 9mm, bottom: 14mm, left: 8.5mm, right: 8.5mm),
  footer: context [
    #rainbow_bar
    #v(2.5pt)
    #set text(size: 7.3pt, fill: slate_muted)
    #grid(
      columns: (auto, 1fr, auto),
      gutter: 8pt,
      align: (left + horizon, left + horizon, right + horizon),
      [#image("madgod_logo.png", height: 11pt)],
      [
        #text(fill: slate_text, weight: "semibold", size: 6.9pt)[#data.footer_text]
      ],
      [
        #box(
          fill: gradient.linear(ink_dark, royal_navy, angle: 0deg),
          radius: 4pt,
          inset: (x: 7pt, y: 2.2pt),
        )[#text(fill: white, weight: "bold", size: 7pt)[Page #counter(page).display() of #counter(page).final().first()]]
      ],
    )
  ],
)

#set text(
  font: ("Segoe UI", "Inter", "Arial", "Liberation Sans", "DejaVu Sans"),
  size: if data.columns.len() >= 14 { 6.0pt } else if data.columns.len() >= 10 { 6.8pt } else if data.columns.len() >= 7 { 7.5pt } else { 8.3pt },
  fill: slate_text,
  hyphenate: false,
)
#show table: set par(justify: false, leading: 0.42em)

// ── Designer Vector Hero Banner ──────────────────────────────────────────────
#block(
  width: 100%,
  radius: 7pt,
  clip: true,
  fill: gradient.linear(ink_dark, royal_navy, rgb("#0F766E"), angle: 16deg),
)[
  // Subtle decorative vector geometry (pure Typst shapes, 100% crisp at any DPI)
  #place(top + right, dx: 28pt, dy: -36pt)[
    #circle(radius: 52pt, fill: rgb("#FFFFFF10"), stroke: 1.1pt + rgb("#22D3EE30"))
  ]
  #place(bottom + right, dx: -140pt, dy: 26pt)[
    #circle(radius: 34pt, fill: rgb("#818CF81C"), stroke: 0.8pt + rgb("#A78BFA38"))
  ]
  #place(top + right, dx: -138pt, dy: 9pt)[
    #grid(
      columns: 5,
      gutter: 5pt,
      ..range(15).map(_ => circle(radius: 1.1pt, fill: rgb("#99F6E445"))),
    )
  ]
  #place(bottom + left, dx: -18pt, dy: 28pt)[
    #rotate(25deg)[
      #rect(width: 64pt, height: 22pt, radius: 5pt, fill: rgb("#2DD4BF14"))
    ]
  ]

  #pad(x: 13pt, y: 10pt)[
    #grid(
      columns: (1fr, auto),
      gutter: 12pt,
      align: (left + horizon, right + horizon),
      [
        #if data.office_header != "" [
          #box(
            fill: rgb("#FFFFFF1E"),
            stroke: 0.6pt + rgb("#67E8F970"),
            radius: 10pt,
            inset: (x: 7pt, y: 2pt),
          )[
            #text(size: 6.4pt, fill: rgb("#A5F3FC"), weight: "bold", tracking: 0.4pt)[
              ◆ #upper(data.office_header)
            ]
          ]
          #v(4pt)
        ]
        #text(size: 13pt, fill: white, weight: "bold", tracking: -0.2pt)[#data.title]
        #v(3pt)
        #rect(
          width: 84pt,
          height: 2.2pt,
          radius: 1pt,
          fill: gradient.linear(rgb("#22D3EE"), rgb("#A78BFA"), rgb("#FBBF24"), angle: 0deg),
        )
        #if data.subtitle != "" [
          #v(3.5pt)
          #text(size: 7.4pt, fill: rgb("#E2E8F0"))[#data.subtitle]
        ]
      ],
      [
        #box(
          fill: rgb("#0F172ACC"),
          stroke: 0.7pt + rgb("#67E8F960"),
          radius: 6pt,
          inset: (x: 9pt, y: 5.5pt),
        )[
          #align(right)[
            #text(size: 6pt, fill: rgb("#5EEAD4"), weight: "bold", tracking: 0.6pt)[REPORT SNAPSHOT] \
            #v(1.5pt)
            #text(size: 7.6pt, fill: white, weight: "bold")[#data.generated_at] \
            #v(2pt)
            #box(
              fill: gradient.linear(indigo, violet, angle: 0deg),
              radius: 3pt,
              inset: (x: 5.5pt, y: 1.6pt),
            )[#text(size: 6.2pt, fill: white, weight: "bold")[#data.row_count RECORDS  •  #data.columns.len() COLS]]
          ]
        ]
      ],
    )
  ]
  #rainbow_bar
]

#v(5.5pt)

// ── Auto-Generated Semantic Colorful KPI Summary Strip ───────────────────────
// Prioritize "Total ..." columns first so headline figures always appear on top!
#let kpi_bg_for(label) = {
  let l = lower(label)
  if l.contains("pending") or l.contains("overdue") or l.contains("reject") {
    (rose, rose_bg, rgb("#FECDD3"))
  } else if l.contains("passed") or l.contains("ready") or l.contains("unspent") or l.contains("balance") or l.contains("net") {
    (emerald, emerald_bg, rgb("#A7F3D0"))
  } else if l.contains("expenditure") or l.contains("deduct") or l.contains("cess") or l.contains("cgst") or l.contains("sgst") or l.contains(" sd") or l == "sd" {
    (amber, amber_bg, rgb("#FDE68A"))
  } else if l.contains("submit") or l.contains("allot") or l.contains("gross") or l.contains(" it") or l.starts-with("it ") {
    (indigo, indigo_bg, rgb("#C7D2FE"))
  } else if l.contains("fto") or l.contains("count") or l.contains("bill") or l.contains("send today") {
    (teal, teal_bg, rgb("#99F6E4"))
  } else {
    (violet, violet_bg, rgb("#DDD6FE"))
  }
}

#let kpi_items = ()
#if data.has_totals {
  // Pass 1: Headline Total columns
  for (i, col) in data.columns.enumerate() {
    let tv = data.totals.at(i, default: "")
    let ll = lower(col.label)
    if col.align == "right" and is_numeric_str(tv) and ll.contains("total") and kpi_items.len() < 5 {
      kpi_items.push((col.label, tv))
    }
  }
  // Pass 2: Remaining meaningful numeric columns
  for (i, col) in data.columns.enumerate() {
    let tv = data.totals.at(i, default: "")
    let ll = lower(col.label)
    if col.align == "right" and is_numeric_str(tv) and not ll.contains("total") and not (ll == "sl." or ll == "sl") and kpi_items.len() < 5 {
      kpi_items.push((col.label, tv))
    }
  }
}

#if kpi_items.len() > 0 [
  #grid(
    columns: (1fr,) * (kpi_items.len() + 1),
    gutter: 6pt,
    {
      let (fg, bg, bd) = kpi_palette.at(5)
      box(width: 100%, fill: bg, stroke: 0.6pt + bd, radius: 5pt, clip: true)[
        #rect(width: 100%, height: 2.5pt, fill: fg)
        #pad(x: 6.5pt, y: 4.5pt)[
          #text(size: 5.5pt, fill: fg, weight: "bold", tracking: 0.35pt)[TOTAL RECORDS] \
          #text(size: 9.5pt, fill: ink_dark, weight: "bold")[#data.row_count]
        ]
      ]
    },
    ..kpi_items.map(item => {
      let (lbl, val) = item
      let (fg, bg, bd) = kpi_bg_for(lbl)
      box(width: 100%, fill: bg, stroke: 0.6pt + bd, radius: 5pt, clip: true)[
        #rect(width: 100%, height: 2.5pt, fill: fg)
        #pad(x: 6.5pt, y: 4.5pt)[
          #text(size: 5.3pt, fill: fg, weight: "bold", tracking: 0.25pt)[#upper(lbl)] \
          #text(size: 8.8pt, fill: fg, weight: "bold")[#val]
        ]
      ]
    }),
  )
  #v(5.5pt)
]

// ── Multi-Color Executive Table ──────────────────────────────────────────────
#let col_widths = data.columns.map(c => c.width * 1fr)
#let col_aligns = data.columns.map(c => {
  if c.align == "right" { right }
  else if c.align == "center" { center }
  else { left }
})

#let render_header_cell(val) = {
  block(width: 100%, clip: true, inset: (x: 1.2pt, y: 1.8pt))[
    #text(fill: white, weight: "bold", size: 6.2pt)[#val]
  ]
}

#let render_data_cell(val, col_idx, col_meta) = {
  let text_col = if col_idx == 0 {
    ink_dark
  } else if val.starts-with("-") and is_numeric_str(val) {
    rose
  } else if col_meta.align == "right" and is_numeric_str(val) {
    col_semantic_color(col_meta.label)
  } else {
    slate_text
  }
  let is_key_col = col_idx == 0 or (col_idx == 1 and lower(data.columns.at(0).label).contains("sl"))
  let is_amt_bold = col_meta.align == "right" and (lower(col_meta.label).contains("total") or lower(col_meta.label).contains("unspent") or lower(col_meta.label).contains("net"))
  block(width: 100%, clip: true, inset: (x: 1.2pt, y: 1.4pt))[
    #if is_key_col [
      #text(fill: ink_dark, weight: "bold")[#val]
    ] else if is_amt_bold [
      #text(fill: text_col, weight: "bold")[#val]
    ] else [
      #text(fill: text_col)[#val]
    ]
  ]
}

#let render_total_cell(val, col_idx, col_meta) = {
  let fg = if col_meta.align == "right" and is_numeric_str(val) {
    col_semantic_color(col_meta.label)
  } else {
    royal_navy
  }
  block(width: 100%, clip: true, inset: (x: 1.2pt, y: 2pt))[
    #text(fill: fg, weight: "bold")[#val]
  ]
}

#let total_row_idx = data.rows.len() + 1

#table(
  columns: col_widths,
  align: col_aligns,
  stroke: (x, y) => {
    if y == 0 {
      0.45pt + rgb("#FFFFFF35")
    } else if data.has_totals and y == total_row_idx {
      (
        top: 1.3pt + indigo,
        bottom: 2.1pt + teal,
        left: 0.35pt + border_col,
        right: 0.35pt + border_col,
      )
    } else {
      0.35pt + border_col
    }
  },
  fill: (x, y) => {
    if y == 0 {
      col_header_bg(data.columns.at(x).label, x)
    } else if data.has_totals and y == total_row_idx {
      indigo_bg
    } else if calc.even(y) {
      zebra_bg
    } else {
      white
    }
  },
  inset: (x: 3pt, y: 3.1pt),
  table.header(
    repeat: true,
    ..data.columns.map(c => render_header_cell(c.label)),
  ),
  ..data.rows.enumerate().map(((_ri, row)) => {
    row.enumerate().map(((ci, cell)) => render_data_cell(cell, ci, data.columns.at(ci)))
  }).flatten(),
  ..if data.has_totals {
    data.totals.enumerate().map(((ci, cell)) => render_total_cell(cell, ci, data.columns.at(ci)))
  } else { () },
)
"##;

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

pub(crate) fn format_office_header_line(settings: &AppSettings) -> String {
    [
        settings.office_name.trim(),
        settings.office_address.trim(),
        settings.office_email.trim(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(", ")
}

pub(crate) fn format_footer_attribution(generated_by: &str) -> String {
    let name = generated_by.trim();
    if name.is_empty() {
        "REPORT GENERATED BY USER".to_string()
    } else {
        format!("REPORT GENERATED BY {}", name.to_uppercase())
    }
}

#[derive(Serialize)]
struct TypstReportPayload<'a> {
    office_name: &'a str,
    office_header: String,
    footer_text: String,
    title: &'a str,
    subtitle: &'a str,
    generated_at: String,
    row_count: usize,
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
    let Some(typst_bin) = resolve_typst_binary(&settings.typst_binary_path) else {
        return Ok(crate::pure_pdf::render_report_pdf(req, settings));
    };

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

    let row_count = wrapped_rows.len();
    let payload = TypstReportPayload {
        office_name: &settings.office_name,
        office_header: format_office_header_line(settings),
        footer_text: format_footer_attribution(&req.generated_by),
        title: &req.title,
        subtitle: &req.subtitle,
        generated_at: chrono::Local::now().format("%d/%m/%Y %I:%M %p").to_string(),
        row_count,
        landscape: req.landscape || req.columns.len() >= 7,
        columns: cols,
        rows: wrapped_rows,
        has_totals,
        totals: totals_vec,
    };

    let is_modern = req.style.trim().eq_ignore_ascii_case("modern");
    let template_src = if is_modern {
        REPORT_TYPST_MODERN_TEMPLATE
    } else {
        REPORT_TYPST_TEMPLATE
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
    std::fs::write(&typ_path, template_src)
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

const MULTI_SECTION_CLASSIC_TEMPLATE: &str = r#"#let data = json("report_data.json")

#set page(
  paper: "a4",
  flipped: data.landscape,
  margin: (top: 11mm, bottom: 14mm, left: 9mm, right: 9mm),
  footer: context [
    #set text(size: 8pt, fill: black)
    #line(length: 100%, stroke: 0.45pt + black)
    #v(2pt)
    #grid(
      columns: (auto, 1fr, auto),
      gutter: 8pt,
      align: (left + horizon, left + horizon, right + horizon),
      [#image("madgod_logo.png", height: 11pt)],
      [#text(size: 7pt)[#data.footer_text]],
      [Page #counter(page).display() of #counter(page).final().first()],
    )
  ],
)

#set text(
  font: ("Georgia", "Times New Roman", "Liberation Serif"),
  size: 7.4pt,
  fill: black,
  hyphenate: false,
)
#show table: set par(justify: false, leading: 0.45em)

#align(center)[
  #if data.office_header != "" [
    *#data.office_header* \
  ]
  #text(size: 11pt, weight: "bold")[#data.title] \
  #if data.subtitle != "" [
    #text(size: 8pt)[#data.subtitle]
  ]
]

#v(5pt)

#if data.kpis.len() > 0 [
  #table(
    columns: data.kpis.map(_ => 1fr),
    stroke: 0.6pt + black,
    fill: none,
    inset: (x: 4pt, y: 4pt),
    align: center,
    ..data.kpis.map(k => [
      #text(size: 6.5pt, weight: "bold")[#upper(k.label)] \
      #v(1pt)
      #text(size: 9.2pt, weight: "bold")[#k.value]
      #if k.sub != "" [ \ #text(size: 6pt)[#k.sub] ]
    ]),
  )
  #v(6pt)
]

#let render_cell(val, bold: false) = {
  block(width: 100%, clip: true, inset: (x: 0.5pt, y: 1.5pt))[
    #if bold [*#val*] else [#val]
  ]
}

#for (s_idx, sec) in data.sections.enumerate() [
  #if s_idx > 0 [ #v(10pt) ]
  #text(size: 9pt, weight: "bold")[#sec.title]
  #if sec.subtitle != "" [
    #h(6pt) #text(size: 7pt, style: "italic")[#sec.subtitle]
  ]
  #v(3pt)
  #if sec.rows.len() == 0 [
    #block(width: 100%, stroke: 0.5pt + black, inset: 6pt)[
      #text(size: 7.5pt, style: "italic")[No records in this section.]
    ]
  ] else [
    #let col_widths = sec.columns.map(c => c.width * 1fr)
    #let col_aligns = sec.columns.map(c => {
      if c.align == "right" { right }
      else if c.align == "center" { center }
      else { left }
    })
    #table(
      columns: col_widths,
      align: col_aligns,
      stroke: 0.55pt + black,
      fill: none,
      inset: (x: 2.5pt, y: 2.8pt),
      table.header(
        repeat: true,
        ..sec.columns.map(c => render_cell(c.label, bold: true)),
      ),
      ..sec.rows.flatten().map(cell => render_cell(cell)),
      ..if sec.has_totals {
        sec.totals.map(cell => render_cell(cell, bold: true))
      } else { () },
    )
  ]
]
"#;

const MULTI_SECTION_MODERN_TEMPLATE: &str = r##"#let data = json("report_data.json")

#let ink_dark     = rgb("#0F172A")
#let royal_navy   = rgb("#1E3A8A")
#let indigo       = rgb("#4338CA")
#let violet       = rgb("#7C3AED")
#let cyan_bright  = rgb("#06B6D4")
#let emerald_deep = rgb("#047857")
#let amber_deep   = rgb("#B45309")
#let rose_deep    = rgb("#BE123C")
#let slate_muted  = rgb("#475569")
#let border_soft  = rgb("#CBD5E1")
#let zebra_tint   = rgb("#F8FAFC")

#let hero_grad = gradient.linear(royal_navy, indigo, violet, angle: 12deg)
#let kpi_colors = (indigo, emerald_deep, cyan_bright, amber_deep, violet, rose_deep)

#set page(
  paper: "a4",
  flipped: data.landscape,
  margin: (top: 10mm, bottom: 13mm, left: 9mm, right: 9mm),
  footer: context [
    #line(length: 100%, stroke: 0.8pt + indigo)
    #v(2.5pt)
    #grid(
      columns: (1fr, auto),
      align: (left + horizon, right + horizon),
      [#image("madgod_logo.png", height: 11pt) #h(6pt) #text(size: 6.8pt, weight: "semibold", fill: ink_dark)[#data.footer_text] #h(5pt) #text(size: 6.6pt, fill: slate_muted)[• Generated #data.generated_at]],
      [#box(fill: hero_grad, radius: 99pt, inset: (x: 8pt, y: 2.5pt))[
        #text(size: 7pt, weight: "bold", fill: white)[Page #counter(page).display() of #counter(page).final().first()]
      ]],
    )
  ],
)

#set text(font: ("Segoe UI", "Calibri", "Liberation Sans"), size: 7.2pt, fill: ink_dark, hyphenate: false)
#show table: set par(justify: false, leading: 0.42em)

// Hero Banner
#block(
  width: 100%,
  fill: hero_grad,
  radius: 8pt,
  inset: (x: 13pt, y: 10pt),
  [
    #if data.office_header != "" [
      #text(size: 6.8pt, fill: rgb("#E0E7FF"), weight: "bold", tracking: 0.05em)[#upper(data.office_header)]
      #v(2pt)
    ]
    #text(size: 13pt, weight: "bold", fill: white)[#data.title]
    #if data.subtitle != "" [
      #v(2pt)
      #text(size: 7.8pt, fill: rgb("#DBEAFE"))[#data.subtitle]
    ]
  ]
)

#v(5pt)

// KPI Strip
#if data.kpis.len() > 0 [
  #grid(
    columns: data.kpis.map(_ => 1fr),
    gutter: 5pt,
    ..data.kpis.enumerate().map(((i, k)) => {
      let accent = kpi_colors.at(calc.rem(i, kpi_colors.len()))
      box(
        width: 100%,
        fill: white,
        radius: 6pt,
        stroke: (left: 3pt + accent, top: 0.6pt + border_soft, right: 0.6pt + border_soft, bottom: 0.6pt + border_soft),
        inset: (x: 6pt, y: 5pt),
        [
          #text(size: 6pt, weight: "bold", fill: slate_muted)[#upper(k.label)] \
          #v(1.5pt)
          #text(size: 9.2pt, weight: "bold", fill: accent)[#k.value]
          #if k.sub != "" [ \ #text(size: 5.8pt, fill: slate_muted)[#k.sub] ]
        ],
      )
    }),
  )
  #v(7pt)
]

#let sec_accents = (royal_navy, emerald_deep, violet, amber_deep)

#for (s_idx, sec) in data.sections.enumerate() [
  #let sacc = sec_accents.at(calc.rem(s_idx, sec_accents.len()))
  #if s_idx > 0 [ #v(9pt) ]
  #box(
    width: 100%,
    fill: sacc.lighten(92%),
    radius: 4pt,
    stroke: (left: 3.5pt + sacc),
    inset: (x: 8pt, y: 4pt),
    [
      #text(size: 8.8pt, weight: "bold", fill: sacc)[#sec.title]
      #if sec.subtitle != "" [
        #h(8pt) #text(size: 7pt, fill: slate_muted)[#sec.subtitle]
      ]
    ]
  )
  #v(3pt)
  #if sec.rows.len() == 0 [
    #box(width: 100%, stroke: 0.5pt + border_soft, radius: 4pt, inset: 7pt, fill: zebra_tint)[
      #text(size: 7.4pt, style: "italic", fill: slate_muted)[No records found in this section for the selected Financial Year.]
    ]
  ] else [
    #let col_widths = sec.columns.map(c => c.width * 1fr)
    #let col_aligns = sec.columns.map(c => {
      if c.align == "right" { right }
      else if c.align == "center" { center }
      else { left }
    })
    #table(
      columns: col_widths,
      align: col_aligns,
      stroke: 0.45pt + border_soft,
      fill: (_, y) => if y == 0 { sacc } else if sec.has_totals and y == sec.rows.len() + 1 { sacc.lighten(88%) } else if calc.even(y) { zebra_tint } else { white },
      inset: (x: 2.8pt, y: 2.8pt),
      table.header(
        repeat: true,
        ..sec.columns.map(c => text(fill: white, weight: "bold", size: 6.8pt)[#c.label]),
      ),
      ..sec.rows.flatten().map(cell => text(size: 6.8pt, fill: ink_dark)[#cell]),
      ..if sec.has_totals {
        sec.totals.map(cell => text(size: 7pt, weight: "bold", fill: sacc)[#cell])
      } else { () },
    )
  ]
]
"##;

#[derive(Serialize)]
struct TypstSectionPayload {
    title: String,
    subtitle: String,
    columns: Vec<TypstReportColumn>,
    rows: Vec<Vec<String>>,
    has_totals: bool,
    totals: Vec<String>,
}

#[derive(Serialize)]
struct TypstMultiSectionPayload<'a> {
    office_name: &'a str,
    office_header: String,
    footer_text: String,
    title: &'a str,
    subtitle: &'a str,
    generated_at: String,
    landscape: bool,
    kpis: &'a [crate::models::ReportKpiItem],
    sections: Vec<TypstSectionPayload>,
}

pub fn generate_multi_section_pdf_bytes(
    req: &crate::models::MultiSectionReportRequest,
    settings: &AppSettings,
) -> Result<Vec<u8>, String> {
    if req.sections.is_empty() {
        return Err("Provide at least one section before exporting PDF.".into());
    }
    let Some(typst_bin) = resolve_typst_binary(&settings.typst_binary_path) else {
        return Ok(crate::pure_pdf::render_multi_section_pdf(req, settings));
    };

    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let staging_dir = std::env::temp_dir().join(format!("wbifms_multi_pdf_{}", stamp));
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating temp report PDF folder: {}", e))?;

    let result = (|| {
        let sections: Vec<TypstSectionPayload> = req
            .sections
            .iter()
            .filter(|s| !s.columns.is_empty())
            .map(|sec| {
                let totals_vec: Vec<String> = sec
                    .totals
                    .as_ref()
                    .map(|v| v.iter().map(|c| wrap_cell_for_pdf(c, 12)).collect())
                    .unwrap_or_default();
                let has_totals = sec.totals.is_some() && !totals_vec.is_empty();
                TypstSectionPayload {
                    title: sec.title.clone(),
                    subtitle: sec.subtitle.clone(),
                    columns: sec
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
                        .collect(),
                    rows: sec
                        .rows
                        .iter()
                        .map(|row| row.iter().map(|cell| wrap_cell_for_pdf(cell, 12)).collect())
                        .collect(),
                    has_totals,
                    totals: totals_vec,
                }
            })
            .collect();

        let payload = TypstMultiSectionPayload {
            office_name: &settings.office_name,
            office_header: format_office_header_line(settings),
            footer_text: format_footer_attribution(&req.generated_by),
            title: &req.title,
            subtitle: &req.subtitle,
            generated_at: chrono::Local::now().format("%d/%m/%Y %I:%M %p").to_string(),
            landscape: req.landscape
                || sections.iter().any(|s| s.columns.len() >= 7),
            kpis: &req.kpis,
            sections,
        };

        let is_modern = req.style.trim().eq_ignore_ascii_case("modern");
        let template_src = if is_modern {
            MULTI_SECTION_MODERN_TEMPLATE
        } else {
            MULTI_SECTION_CLASSIC_TEMPLATE
        };

        let json_path = staging_dir.join("report_data.json");
        let logo_path = staging_dir.join("madgod_logo.png");
        let typ_path = staging_dir.join("report.typ");
        let pdf_path = staging_dir.join("report.pdf");

        std::fs::write(&logo_path, FOOTER_LOGO_BYTES)
            .map_err(|e| format!("Failed writing report footer logo: {}", e))?;
        std::fs::write(
            &json_path,
            serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("Failed writing report JSON: {}", e))?;
        std::fs::write(&typ_path, template_src)
            .map_err(|e| format!("Failed writing report template: {}", e))?;

        let output = silent_command(&typst_bin)
            .arg("compile")
            .arg(&typ_path)
            .arg(&pdf_path)
            .current_dir(&staging_dir)
            .output()
            .map_err(|e| format!("Failed executing Typst: {}", e))?;

        if output.status.success() {
            std::fs::read(&pdf_path)
                .map_err(|e| format!("Failed reading compiled report PDF: {}", e))
        } else {
            Err(format!(
                "Multi-section PDF compilation failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    })();

    let _ = std::fs::remove_dir_all(&staging_dir);
    result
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
            download_dir: String::new(),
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
            style: "classic".into(),
            generated_by: "MAIN ADMIN".into(),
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

        let mut modern_req = req;
        modern_req.style = "modern".into();
        modern_req.landscape = true;
        let modern_bytes = generate_report_pdf_bytes(&modern_req, &settings).unwrap();
        assert!(modern_bytes.starts_with(b"%PDF"));
    }
}
