"""
One-time migration helper: MS Access (.accdb / CSV exports) -> WBIFMS SQLite (wbifms.db).

Usage (CSV mode - zero ODBC drivers required):
    python scripts/migrate_access_to_sqlite.py --sqlite "C:\\Users\\<You>\\AppData\\Roaming\\in.gov.wb.wbifms-desktop\\wbifms.db" --csv-dir "./access_exports"

Usage (Direct Access mode - requires pyodbc + Microsoft Access Database Engine):
    python scripts/migrate_access_to_sqlite.py --sqlite "wbifms.db" --accdb "D:\\WBIFMS\\Bills.accdb"
"""

import argparse
import csv
import re
import sqlite3
from pathlib import Path


def sanitize_hoa(raw: str) -> str:
    cleaned = re.sub(r"\s+", "", (raw or "")).upper().replace("–", "-").replace("—", "-").replace("_", "-")
    if not cleaned:
        return ""
    if "-" in cleaned:
        return "-".join(p for p in cleaned.split("-") if p)
    if len(cleaned) == 19 and cleaned[:18].isdigit():
        return f"{cleaned[0:4]}-{cleaned[4:6]}-{cleaned[6:9]}-{cleaned[9:11]}-{cleaned[11:14]}-{cleaned[14:16]}-{cleaned[16:18]}-{cleaned[18:19]}"
    if len(cleaned) == 17 and cleaned[:16].isdigit():
        return f"{cleaned[0:4]}-{cleaned[4:6]}-{cleaned[6:9]}-{cleaned[9:12]}-{cleaned[12:14]}-{cleaned[14:16]}-{cleaned[16:17]}"
    return cleaned


def to_float(val) -> float:
    if val is None or val == "":
        return 0.0
    return float(str(val).replace(",", "").replace("₹", "").strip())


def read_csv_rows(path: Path):
    if not path.exists():
        print(f"  [skip] {path.name} not found")
        return []
    with path.open("r", encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def migrate_from_csv_dir(conn: sqlite3.Connection, csv_dir: Path):
    cur = conn.cursor()

    # 1. hoa_master.csv
    for row in read_csv_rows(csv_dir / "hoa_master.csv"):
        hoa_acc = sanitize_hoa(row.get("hoa_accounting") or row.get("HOA") or "")
        hoa_raw = (row.get("hoa_wbifms_raw") or hoa_acc).strip()
        desc = (row.get("description") or "").strip()
        if hoa_acc:
            cur.execute(
                """INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                   VALUES (?, ?, ?)
                   ON CONFLICT(hoa_accounting) DO UPDATE SET description = excluded.description""",
                (hoa_acc, hoa_raw, desc),
            )

    # 2. allotments.csv
    for row in read_csv_rows(csv_dir / "allotments.csv"):
        hoa_acc = sanitize_hoa(row.get("hoa_accounting") or row.get("hoa") or "")
        allot_id = (row.get("wbifms_allotment_id") or row.get("allotment_id") or "").strip()
        if not hoa_acc or not allot_id:
            continue
        cur.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description) VALUES (?, ?, '')",
            (hoa_acc, hoa_acc),
        )
        key = row.get("allotment_key") or f"{hoa_acc}|{allot_id}"
        cur.execute(
            """INSERT OR REPLACE INTO allotments
               (allotment_key, wbifms_allotment_id, hoa_accounting, financial_year,
                allotment_date, memo_no, allotted_amount, withdrawal)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                key.strip(),
                allot_id,
                hoa_acc,
                (row.get("financial_year") or "2025-2026").strip(),
                (row.get("allotment_date") or "").strip(),
                (row.get("memo_no") or "").strip(),
                to_float(row.get("allotted_amount")),
                to_float(row.get("withdrawal")),
            ),
        )

    # 3. bills.csv
    for row in read_csv_rows(csv_dir / "bills.csv"):
        bill_no = (row.get("bill_no") or "").strip()
        hoa_acc = sanitize_hoa(row.get("hoa_accounting") or row.get("hoa") or "")
        if not bill_no or not hoa_acc:
            continue
        cur.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description) VALUES (?, ?, '')",
            (hoa_acc, hoa_acc),
        )
        bill_type = (row.get("bill_type") or "STANDARD").strip().upper()
        if bill_type not in ("STANDARD", "EMD"):
            bill_type = "STANDARD"
        cur.execute(
            """INSERT OR REPLACE INTO bills
               (bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                hoa_accounting, financial_year, purpose_text)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                bill_no,
                (row.get("bill_date") or "").strip(),
                bill_type,
                (row.get("sanction_order_no") or "").strip(),
                (row.get("sanction_date") or "").strip(),
                hoa_acc,
                (row.get("financial_year") or "2025-2026").strip(),
                (row.get("purpose_text") or "").strip(),
            ),
        )

    # 4. beneficiaries.csv
    for row in read_csv_rows(csv_dir / "beneficiaries.csv"):
        bill_no = (row.get("bill_no") or "").strip()
        name = (row.get("beneficiary_name") or "").strip()
        if not bill_no or not name:
            continue
        cur.execute(
            """INSERT INTO beneficiaries
               (bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date)
               VALUES (?, ?, ?, ?, ?, ?)""",
            (
                bill_no,
                name,
                to_float(row.get("amount")),
                (row.get("grn_number") or "").strip(),
                (row.get("challan_no") or "").strip(),
                (row.get("challan_date") or "").strip(),
            ),
        )

    # 5. bill_allotment_map.csv
    for row in read_csv_rows(csv_dir / "bill_allotment_map.csv"):
        bill_no = (row.get("bill_no") or "").strip()
        key = (row.get("allotment_key") or "").strip()
        if not bill_no or not key:
            continue
        cur.execute(
            """INSERT INTO bill_allotment_map (bill_no, allotment_key, amount_charged)
               VALUES (?, ?, ?)""",
            (bill_no, key, to_float(row.get("amount_charged"))),
        )

    conn.commit()
    print("CSV migration completed successfully.")


def migrate_from_accdb(conn: sqlite3.Connection, accdb_path: Path):
    try:
        import pyodbc
    except ImportError:
        raise SystemExit("pyodbc is required for --accdb mode. Install with: pip install pyodbc")

    conn_str = (
        r"DRIVER={Microsoft Access Driver (*.mdb, *.accdb)};"
        f"DBQ={accdb_path.resolve()};"
    )
    acc_conn = pyodbc.connect(conn_str)
    acc_cur = acc_conn.cursor()

    tables = [t.table_name for t in acc_cur.tables(tableType="TABLE")]
    print("Found Access tables:", tables)
    print("Export your Access tables to CSV (matching hoa_master, allotments, bills, beneficiaries, bill_allotment_map) or customize the table/column mapping in this script.")
    acc_conn.close()


def main():
    parser = argparse.ArgumentParser(description="Migrate MS Access data to WBIFMS SQLite DB")
    parser.add_argument("--sqlite", required=True, help="Path to target wbifms.db")
    parser.add_argument("--csv-dir", help="Folder containing exported CSV files")
    parser.add_argument("--accdb", help="Path to MS Access .accdb file")
    args = parser.parse_args()

    sqlite_path = Path(args.sqlite)
    if not sqlite_path.exists():
        raise SystemExit(
            f"SQLite DB not found at {sqlite_path}. Launch the WBIFMS Desktop app once first so it creates the schema."
        )

    conn = sqlite3.connect(sqlite_path)
    conn.execute("PRAGMA foreign_keys = ON;")

    if args.csv_dir:
        migrate_from_csv_dir(conn, Path(args.csv_dir))
    elif args.accdb:
        migrate_from_accdb(conn, Path(args.accdb))
    else:
        print("Provide either --csv-dir or --accdb.")

    conn.close()


if __name__ == "__main__":
    main()
