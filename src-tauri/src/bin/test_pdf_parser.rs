//! Standalone CLI tool to verify Rust `pdf-extract` parsing on a real WBIFMS `ddoWiseAllotment.pdf`.
//!
//! Run from `src-tauri`:
//!   cargo run --bin test_pdf_parser -- "C:\path\to\ddoWiseAllotment.pdf"

use std::env;
use std::path::Path;
use wbifms_desktop_lib::pdf_parser::parse_wbifms_pdf;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cargo run --bin test_pdf_parser -- <path-to-ddoWiseAllotment.pdf> [FY]");
        std::process::exit(1);
    }

    let pdf_path = Path::new(&args[1]);
    let fy = args.get(2).map(|s| s.as_str());

    println!("Testing WBIFMS PDF Parser on: {}", pdf_path.display());
    match parse_wbifms_pdf(pdf_path, fy) {
        Ok(preview) => {
            println!("Detected Financial Year : {}", preview.detected_fy);
            println!("Parsed Allotment Rows   : {}", preview.records.len());
            if !preview.warnings.is_empty() {
                println!("\n--- Warnings ---");
                for w in &preview.warnings {
                    println!("  * {}", w);
                }
            }
            println!("\n--- Parsed Records ---");
            for (i, r) in preview.records.iter().enumerate() {
                println!(
                    "{:3}. Key={} | Date={} | Memo={} | Allotted={:.2} | Withdrawal={:.2}",
                    i + 1,
                    r.allotment_key,
                    r.allotment_date,
                    r.memo_no,
                    r.allotted_amount,
                    r.withdrawal
                );
            }
            println!("\n--- Raw Extracted Text Preview (first 1500 chars) ---");
            let snippet: String = preview.raw_text_preview.chars().take(1500).collect();
            println!("{}", snippet);
        }
        Err(err) => {
            eprintln!("ERROR: {}", err);
            std::process::exit(1);
        }
    }
}
