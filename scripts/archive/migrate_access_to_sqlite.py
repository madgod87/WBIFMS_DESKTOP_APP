"""
One-time migration helper: MS Access (.accdb / CSV exports) -> WBIFMS SQLite (wbifms.db).

Supports both:
  1. Access table exports (`tblHOA.csv`, `tblBills.csv`, `tblBeneficiaries.csv`)
  2. Generic CSV exports (`hoa_master.csv`, `allotments.csv`, `bills.csv`, `beneficiaries.csv`, `bill_allotment_map.csv`)
  3. Direct `.accdb` connection via `pyodbc` + Microsoft Access Database Engine (`tblHOA`, `tblBills`, `tblBeneficiaries`)

Usage (CSV mode - zero ODBC drivers required):
    python scripts/migrate_access_to_sqlite.py --sqlite "<path-to-wbifms.db>" --csv-dir "./access_exports"

Usage (Direct Access mode - requires pyodbc + Microsoft Access Database Engine):
    python scripts/migrate_access_to_sqlite.py --sqlite "<path-to-wbifms.db>" --accdb "D:\\WBIFMS\\Bills.accdb"
"""

import argparse
import csv
import datetime
import re
import sqlite3
from pathlib import Path


def sanitize_hoa(raw: str) -> str:
    cleaned = re.sub(r"\s+", "", (raw or "")).upper().replace("–", "-").replace("—", "-").replace("_", "-")
    if not cleaned:
        return ""
    if "-" in cleaned:
        parts = [p for p in cleaned.split("-") if p]
        if (
            7 <= len(parts) <= 9
            and len(parts[0]) == 2 and parts[0].isdigit()
            and len(parts[1]) == 4 and parts[1].isdigit()
            and parts[2].isdigit() and parts[3].isdigit()
        ):
            tail = parts[4:]
            vc_idx = next((i for i, t in enumerate(tail) if t in ("V", "C", "N")), None)
            if vc_idx is not None:
                vc = tail[vc_idx]
                nums = [t for i, t in enumerate(tail) if i != vc_idx]
                if all(s.isdigit() for s in nums):
                    sub_major = parts[2][1:] if len(parts[2]) == 3 and parts[2].startswith("0") else parts[2]
                    resolved = None
                    if len(nums) == 4:
                        resolved = (nums[1], nums[0], nums[2], nums[3]) if (len(nums[0]) == 2 and len(nums[1]) == 3) else tuple(nums)
                    elif len(nums) == 3:
                        if len(nums[0]) == 2 and len(nums[1]) == 3:
                            resolved = (nums[1], nums[0], nums[2], "00")
                        elif nums[1] == "00":
                            resolved = (nums[0], "00", nums[2], "00")
                        else:
                            resolved = (nums[0], "00", nums[1], nums[2])
                    elif len(nums) == 2:
                        resolved = (nums[0], "00", nums[1], "00")
                    if resolved:
                        return f"{parts[0]}-{parts[1]}-{sub_major}-{parts[3]}-{resolved[0]}-{resolved[1]}-{resolved[2]}-{resolved[3]}-{vc}"
        return "-".join(parts)
    if len(cleaned) == 19 and cleaned[:18].isdigit():
        return f"{cleaned[0:4]}-{cleaned[4:6]}-{cleaned[6:9]}-{cleaned[9:11]}-{cleaned[11:14]}-{cleaned[14:16]}-{cleaned[16:18]}-{cleaned[18:19]}"
    if len(cleaned) == 17 and cleaned[:16].isdigit():
        return f"{cleaned[0:4]}-{cleaned[4:6]}-{cleaned[6:9]}-{cleaned[9:12]}-{cleaned[12:14]}-{cleaned[14:16]}-{cleaned[16:17]}"
    return cleaned


def to_float(val) -> float:
    if val is None or val == "":
        return 0.0
    return round(float(str(val).replace(",", "").replace("₹", "").strip()), 2)


def parse_access_date(val) -> tuple[str, datetime.date | None]:
    if val is None or val == "":
        return "", None
    if isinstance(val, datetime.datetime):
        d = val.date()
        return d.strftime("%d/%m/%Y"), d
    if isinstance(val, datetime.date):
        return val.strftime("%d/%m/%Y"), val

    raw = str(val).strip().split()[0]
    for fmt in ("%Y-%m-%d", "%Y/%m/%d", "%d/%m/%Y", "%d-%m-%Y", "%m/%d/%Y", "%d-%b-%Y", "%d-%b-%y"):
        try:
            d = datetime.datetime.strptime(raw, fmt).date()
            return d.strftime("%d/%m/%Y"), d
        except ValueError:
            continue
    return raw, None


def infer_fy(sanction_d: datetime.date | None, bill_d: datetime.date | None, bill_no: str) -> str:
    d = sanction_d or bill_d
    if d is not None:
        y = d.year
        return f"{y}-{y + 1}" if d.month >= 4 else f"{y - 1}-{y}"
    m = re.search(r"(\d{2})\s*[-/]\s*(\d{2})\b", bill_no)
    if m:
        y1, y2 = int(m.group(1)), int(m.group(2))
        if y2 == (y1 + 1) % 100:
            return f"20{y1:02d}-20{y2:02d}"
    today = datetime.date.today()
    return f"{today.year}-{today.year + 1}" if today.month >= 4 else f"{today.year - 1}-{today.year}"


def read_csv_rows(path: Path):
    if not path.exists():
        return None
    with path.open("r", encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def get_ci(row: dict, *keys: str) -> str:
    norm_map = {re.sub(r"[^a-z0-9]", "", k.lower()): v for k, v in row.items() if k}
    for k in keys:
        nk = re.sub(r"[^a-z0-9]", "", k.lower())
        if nk in norm_map and norm_map[nk] is not None:
            return str(norm_map[nk]).strip()
    return ""


def import_tables(conn: sqlite3.Connection, hoa_rows, allotment_rows, bill_rows, ben_rows, map_rows):
    cur = conn.cursor()

    # 1. HOAs (hoa_master / tblHOA)
    for row in hoa_rows:
        hoa_acc = sanitize_hoa(get_ci(row, "hoa_accounting", "HOA_Accounting", "HOA", "HeadOfAccount"))
        hoa_raw = get_ci(row, "hoa_wbifms_raw") or hoa_acc
        desc = get_ci(row, "description")
        if hoa_acc:
            cur.execute(
                """INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                   VALUES (?, ?, ?)
                   ON CONFLICT(hoa_accounting) DO UPDATE SET
                     description = CASE WHEN excluded.description != '' THEN excluded.description ELSE hoa_master.description END""",
                (hoa_acc, hoa_raw, desc),
            )

    # 2. Allotments (optional)
    for row in allotment_rows:
        hoa_acc = sanitize_hoa(get_ci(row, "hoa_accounting", "hoa", "HeadOfAccount"))
        allot_id = get_ci(row, "wbifms_allotment_id", "allotment_id")
        if not hoa_acc or not allot_id:
            continue
        cur.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description) VALUES (?, ?, '')",
            (hoa_acc, hoa_acc),
        )
        key = get_ci(row, "allotment_key") or f"{hoa_acc}|{allot_id}"
        cur.execute(
            """INSERT OR REPLACE INTO allotments
               (allotment_key, wbifms_allotment_id, hoa_accounting, financial_year,
                allotment_date, memo_no, allotted_amount, withdrawal)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                key,
                allot_id,
                hoa_acc,
                get_ci(row, "financial_year") or "2025-2026",
                get_ci(row, "allotment_date"),
                get_ci(row, "memo_no"),
                to_float(get_ci(row, "allotted_amount")),
                to_float(get_ci(row, "withdrawal")),
            ),
        )

    # Group beneficiaries by BillNo to infer EMD / BENEFICIARY bill types accurately
    ben_by_bill: dict[str, list[dict]] = {}
    for row in ben_rows:
        bill_no = get_ci(row, "bill_no", "BillNo")
        name = get_ci(row, "beneficiary_name", "BeneficiaryName")
        if not bill_no or not name:
            continue
        challan_date_str, _ = parse_access_date(get_ci(row, "challan_date", "ChallanDate"))
        ben_by_bill.setdefault(bill_no, []).append(
            {
                "name": name,
                "amount": to_float(get_ci(row, "amount", "Amount")),
                "grn": get_ci(row, "grn_number", "GRN_Number"),
                "challan_no": get_ci(row, "challan_no", "ChallanNo"),
                "challan_date": challan_date_str,
            }
        )

    # 3. Bills (bills / tblBills) + linked Beneficiaries (beneficiaries / tblBeneficiaries)
    for row in bill_rows:
        bill_no = get_ci(row, "bill_no", "BillNo")
        hoa_acc = sanitize_hoa(get_ci(row, "hoa_accounting", "HeadOfAccount", "hoa"))
        if not bill_no or not hoa_acc:
            continue
        cur.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description) VALUES (?, ?, '')",
            (hoa_acc, hoa_acc),
        )
        bill_date_str, bill_d = parse_access_date(get_ci(row, "bill_date", "BillDate"))
        sanc_date_str, sanc_d = parse_access_date(get_ci(row, "sanction_date", "SanctionDate"))
        if not bill_date_str:
            bill_date_str = sanc_date_str
        if not sanc_date_str:
            sanc_date_str = bill_date_str

        fy = get_ci(row, "financial_year")
        if len(fy) < 7:
            fy = infer_fy(sanc_d, bill_d, bill_no)

        bens = ben_by_bill.get(bill_no, [])
        has_emd = any(b["grn"] or b["challan_no"] for b in bens)
        has_pba = any("PBA BENEFICIARY" in b["name"].upper() for b in bens)

        raw_bt = get_ci(row, "bill_type", "BillType").upper()
        if raw_bt == "EMD" or "EMD" in raw_bt or ("REFUND" in raw_bt and has_emd):
            bill_type = "EMD"
        elif raw_bt == "BENEFICIARY" or has_pba:
            bill_type = "BENEFICIARY"
        else:
            bill_type = "STANDARD"

        cur.execute(
            """INSERT INTO bills
               (bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                hoa_accounting, financial_year, purpose_text)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(bill_no) DO UPDATE SET
                 bill_date = excluded.bill_date,
                 bill_type = excluded.bill_type,
                 sanction_order_no = excluded.sanction_order_no,
                 sanction_date = excluded.sanction_date,
                 hoa_accounting = excluded.hoa_accounting,
                 financial_year = excluded.financial_year,
                 purpose_text = excluded.purpose_text""",
            (
                bill_no,
                bill_date_str,
                bill_type,
                get_ci(row, "sanction_order_no", "SanctionOrderNo"),
                sanc_date_str,
                hoa_acc,
                fy,
                get_ci(row, "purpose_text"),
            ),
        )

        if bens:
            cur.execute("DELETE FROM beneficiaries WHERE bill_no = ?", (bill_no,))
            for b in bens:
                cur.execute(
                    """INSERT INTO beneficiaries
                       (bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date)
                       VALUES (?, ?, ?, ?, ?, ?)""",
                    (bill_no, b["name"], b["amount"], b["grn"], b["challan_no"], b["challan_date"]),
                )

    # 4. Optional bill_allotment_map
    for row in map_rows:
        bill_no = get_ci(row, "bill_no", "BillNo")
        key = get_ci(row, "allotment_key")
        if not bill_no or not key:
            continue
        cur.execute(
            """INSERT INTO bill_allotment_map (bill_no, allotment_key, amount_charged)
               VALUES (?, ?, ?)""",
            (bill_no, key, to_float(get_ci(row, "amount_charged"))),
        )

    conn.commit()


def migrate_from_csv_dir(conn: sqlite3.Connection, csv_dir: Path):
    hoa_rows = read_csv_rows(csv_dir / "tblHOA.csv") or read_csv_rows(csv_dir / "hoa_master.csv") or []
    allotment_rows = read_csv_rows(csv_dir / "allotments.csv") or []
    bill_rows = read_csv_rows(csv_dir / "tblBills.csv") or read_csv_rows(csv_dir / "bills.csv") or []
    ben_rows = read_csv_rows(csv_dir / "tblBeneficiaries.csv") or read_csv_rows(csv_dir / "beneficiaries.csv") or []
    map_rows = read_csv_rows(csv_dir / "bill_allotment_map.csv") or []

    import_tables(conn, hoa_rows, allotment_rows, bill_rows, ben_rows, map_rows)
    print(f"CSV migration completed: {len(bill_rows)} bills, {len(ben_rows)} beneficiary rows processed.")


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

    def fetch_table(name: str) -> list[dict]:
        try:
            acc_cur.execute(f"SELECT * FROM [{name}]")
            cols = [d[0] for d in acc_cur.description]
            return [dict(zip(cols, row)) for row in acc_cur.fetchall()]
        except Exception:
            return []

    hoa_rows = fetch_table("tblHOA")
    bill_rows = fetch_table("tblBills")
    ben_rows = fetch_table("tblBeneficiaries")
    acc_conn.close()

    import_tables(conn, hoa_rows, [], bill_rows, ben_rows, [])
    print(f"Access migration completed: {len(hoa_rows)} HOAs, {len(bill_rows)} bills, {len(ben_rows)} beneficiaries.")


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
