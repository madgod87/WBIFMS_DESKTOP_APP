use crate::models::{
    AllotmentImportSummary, AllotmentRecord, AppSettings, BeneficiaryRow, BillAllotmentChargeRow,
    BillDetail, BillSummary, CreateBillRequest, DashboardStats, HoaClosingBalance, HoaMaster,
    ManualAllotmentInput, ParsedAllotmentRow,
};
use crate::pdf_parser::sanitize_hoa;
use crate::rupees_to_words::rupees_to_words;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub fn open_and_init_db(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create database folder: {}", e))?;
    }
    let mut conn = Connection::open(db_path)
        .map_err(|e| format!("Failed to open SQLite database: {}", e))?;

    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;

        CREATE TABLE IF NOT EXISTS hoa_master (
            hoa_accounting TEXT PRIMARY KEY,
            hoa_wbifms_raw TEXT UNIQUE NOT NULL,
            description TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS allotments (
            allotment_key TEXT PRIMARY KEY,
            wbifms_allotment_id TEXT NOT NULL,
            hoa_accounting TEXT NOT NULL,
            financial_year TEXT NOT NULL,
            allotment_date TEXT NOT NULL,
            memo_no TEXT NOT NULL DEFAULT '',
            allotted_amount REAL NOT NULL DEFAULT 0.0,
            withdrawal REAL NOT NULL DEFAULT 0.0,
            imported_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_allotments_hoa_fy
            ON allotments(hoa_accounting, financial_year);

        CREATE TABLE IF NOT EXISTS bills (
            bill_no TEXT PRIMARY KEY,
            bill_date TEXT NOT NULL,
            bill_type TEXT NOT NULL CHECK (bill_type IN ('STANDARD', 'BENEFICIARY', 'EMD')),
            sanction_order_no TEXT NOT NULL DEFAULT '',
            sanction_date TEXT NOT NULL DEFAULT '',
            hoa_accounting TEXT NOT NULL,
            financial_year TEXT NOT NULL,
            purpose_text TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_bills_hoa_fy
            ON bills(hoa_accounting, financial_year);

        CREATE TABLE IF NOT EXISTS beneficiaries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_no TEXT NOT NULL,
            beneficiary_name TEXT NOT NULL,
            amount REAL NOT NULL,
            grn_number TEXT NOT NULL DEFAULT '',
            challan_no TEXT NOT NULL DEFAULT '',
            challan_date TEXT NOT NULL DEFAULT '',
            FOREIGN KEY (bill_no) REFERENCES bills(bill_no) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_beneficiaries_bill_no
            ON beneficiaries(bill_no);

        CREATE TABLE IF NOT EXISTS bill_allotment_map (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_no TEXT NOT NULL,
            allotment_key TEXT NOT NULL,
            amount_charged REAL NOT NULL,
            FOREIGN KEY (bill_no) REFERENCES bills(bill_no) ON DELETE CASCADE,
            FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
        );

        CREATE INDEX IF NOT EXISTS idx_bill_allotment_bill_no
            ON bill_allotment_map(bill_no);
        CREATE INDEX IF NOT EXISTS idx_bill_allotment_key
            ON bill_allotment_map(allotment_key);

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| format!("Failed to initialize database schema: {}", e))?;

    migrate_bills_table_if_needed(&conn)?;

    conn.execute_batch(
        "
        CREATE VIEW IF NOT EXISTS v_allotment_balances AS
        SELECT
            a.allotment_key,
            a.wbifms_allotment_id,
            a.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            a.financial_year,
            a.allotment_date,
            a.memo_no,
            ROUND(a.allotted_amount, 2) AS allotted_amount,
            ROUND(a.withdrawal, 2) AS withdrawal,
            ROUND(a.allotted_amount - a.withdrawal, 2) AS net_allotted,
            ROUND(COALESCE(m.total_charged, 0.0), 2) AS total_billed,
            ROUND((a.allotted_amount - a.withdrawal) - COALESCE(m.total_charged, 0.0), 2) AS remaining_balance,
            a.imported_at
        FROM allotments a
        LEFT JOIN hoa_master h ON h.hoa_accounting = a.hoa_accounting
        LEFT JOIN (
            SELECT allotment_key, SUM(amount_charged) AS total_charged
            FROM bill_allotment_map
            GROUP BY allotment_key
        ) m ON m.allotment_key = a.allotment_key;

        DROP VIEW IF EXISTS v_hoa_closing_balance;
        CREATE VIEW v_hoa_closing_balance AS
        WITH keys AS (
            SELECT hoa_accounting, financial_year FROM allotments
            UNION
            SELECT hoa_accounting, financial_year FROM bills
        ),
        allot_agg AS (
            SELECT
                hoa_accounting,
                financial_year,
                COUNT(allotment_key) AS allotment_count,
                SUM(allotted_amount) AS total_allotted,
                SUM(withdrawal) AS total_withdrawal,
                SUM(allotted_amount - withdrawal) AS total_net_allotted
            FROM allotments
            GROUP BY hoa_accounting, financial_year
        ),
        bill_agg AS (
            SELECT
                b.hoa_accounting,
                b.financial_year,
                SUM(ben.amount) AS total_billed
            FROM bills b
            JOIN beneficiaries ben ON ben.bill_no = b.bill_no
            GROUP BY b.hoa_accounting, b.financial_year
        )
        SELECT
            k.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            k.financial_year,
            COALESCE(a.allotment_count, 0) AS allotment_count,
            ROUND(COALESCE(a.total_allotted, 0.0), 2) AS total_allotted,
            ROUND(COALESCE(a.total_withdrawal, 0.0), 2) AS total_withdrawal,
            ROUND(COALESCE(a.total_net_allotted, 0.0), 2) AS total_net_allotted,
            ROUND(COALESCE(b.total_billed, 0.0), 2) AS total_expenditure,
            ROUND(COALESCE(a.total_net_allotted, 0.0) - COALESCE(b.total_billed, 0.0), 2) AS closing_balance
        FROM keys k
        LEFT JOIN hoa_master h ON h.hoa_accounting = k.hoa_accounting
        LEFT JOIN allot_agg a ON a.hoa_accounting = k.hoa_accounting AND a.financial_year = k.financial_year
        LEFT JOIN bill_agg b ON b.hoa_accounting = k.hoa_accounting AND b.financial_year = k.financial_year;
        ",
    )
    .map_err(|e| format!("Failed to initialize database views: {}", e))?;

    seed_default_settings(&conn)?;
    normalize_existing_dates(&conn)?;
    consolidate_canonical_hoas(&mut conn)?;
    Ok(conn)
}

fn consolidate_canonical_hoas(conn: &mut Connection) -> Result<(), String> {
    let hoas: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT hoa_accounting, description FROM hoa_master")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let to_merge: Vec<(String, String, String)> = hoas
        .into_iter()
        .filter_map(|(old_hoa, desc)| {
            let canonical = sanitize_hoa(&old_hoa);
            if !canonical.is_empty() && canonical != old_hoa {
                Some((old_hoa, canonical, desc))
            } else {
                None
            }
        })
        .collect();

    if to_merge.is_empty() {
        return Ok(());
    }

    conn.execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|e| e.to_string())?;

    let res = (|| -> Result<(), String> {
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        for (old_hoa, canonical, old_desc) in to_merge {
            tx.execute(
                "UPDATE bills SET hoa_accounting = ?1 WHERE hoa_accounting = ?2",
                params![canonical, old_hoa],
            )
            .map_err(|e| format!("Failed migrating bills HOA '{}' -> '{}': {}", old_hoa, canonical, e))?;

            let old_allots: Vec<(String, String)> = {
                let mut astmt = tx
                    .prepare("SELECT allotment_key, wbifms_allotment_id FROM allotments WHERE hoa_accounting = ?1")
                    .map_err(|e| e.to_string())?;
                let rows = astmt
                    .query_map(params![old_hoa], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .map_err(|e| e.to_string())?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?;
                rows
            };

            for (old_key, allot_id) in old_allots {
                let new_key = format!("{}|{}", canonical, allot_id);
                if new_key == old_key {
                    tx.execute(
                        "UPDATE allotments SET hoa_accounting = ?1 WHERE allotment_key = ?2",
                        params![canonical, old_key],
                    )
                    .map_err(|e| e.to_string())?;
                    continue;
                }
                let target_exists: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM allotments WHERE allotment_key = ?1",
                        params![new_key],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;

                tx.execute(
                    "UPDATE bill_allotment_map SET allotment_key = ?1 WHERE allotment_key = ?2",
                    params![new_key, old_key],
                )
                .map_err(|e| e.to_string())?;

                if target_exists > 0 {
                    tx.execute(
                        "DELETE FROM allotments WHERE allotment_key = ?1",
                        params![old_key],
                    )
                    .map_err(|e| e.to_string())?;
                } else {
                    tx.execute(
                        "UPDATE allotments SET allotment_key = ?1, hoa_accounting = ?2 WHERE allotment_key = ?3",
                        params![new_key, canonical, old_key],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }

            tx.execute(
                "DELETE FROM hoa_master WHERE hoa_accounting = ?1",
                params![old_hoa],
            )
            .map_err(|e| e.to_string())?;

            tx.execute(
                "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                 VALUES (?1, ?1, ?2)
                 ON CONFLICT(hoa_accounting) DO UPDATE SET
                    description = CASE WHEN hoa_master.description = '' THEN excluded.description ELSE hoa_master.description END",
                params![canonical, old_desc],
            )
            .map_err(|e| format!("Failed consolidating HOA '{}': {}", canonical, e))?;
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    })();

    let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
    res
}

fn normalize_existing_dates(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        UPDATE bills SET bill_date = REPLACE(bill_date, '-', '/')
            WHERE bill_date GLOB '[0-9][0-9]-[0-9][0-9]-[0-9][0-9][0-9][0-9]';
        UPDATE bills SET sanction_date = REPLACE(sanction_date, '-', '/')
            WHERE sanction_date GLOB '[0-9][0-9]-[0-9][0-9]-[0-9][0-9][0-9][0-9]';
        UPDATE beneficiaries SET challan_date = REPLACE(challan_date, '-', '/')
            WHERE challan_date GLOB '[0-9][0-9]-[0-9][0-9]-[0-9][0-9][0-9][0-9]';
        UPDATE allotments SET allotment_date = REPLACE(allotment_date, '-', '/')
            WHERE allotment_date GLOB '[0-9][0-9]-[0-9][0-9]-[0-9][0-9][0-9][0-9]';
        ",
    )
    .map_err(|e| format!("Failed normalizing date formats: {}", e))?;
    Ok(())
}

fn migrate_bills_table_if_needed(conn: &Connection) -> Result<(), String> {
    let table_sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'bills'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    if let Some(sql) = table_sql {
        if !sql.contains("'BENEFICIARY'") {
            conn.execute_batch(
                "
                PRAGMA foreign_keys = OFF;
                BEGIN IMMEDIATE;
                DROP VIEW IF EXISTS v_hoa_closing_balance;
                DROP VIEW IF EXISTS v_allotment_balances;
                CREATE TABLE bills_new (
                    bill_no TEXT PRIMARY KEY,
                    bill_date TEXT NOT NULL,
                    bill_type TEXT NOT NULL CHECK (bill_type IN ('STANDARD', 'BENEFICIARY', 'EMD')),
                    sanction_order_no TEXT NOT NULL DEFAULT '',
                    sanction_date TEXT NOT NULL DEFAULT '',
                    hoa_accounting TEXT NOT NULL,
                    financial_year TEXT NOT NULL,
                    purpose_text TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                    FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
                );
                INSERT INTO bills_new (
                    bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                    hoa_accounting, financial_year, purpose_text, created_at
                )
                SELECT bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                       hoa_accounting, financial_year, purpose_text, created_at
                FROM bills;
                DROP TABLE bills;
                ALTER TABLE bills_new RENAME TO bills;
                CREATE INDEX IF NOT EXISTS idx_bills_hoa_fy
                    ON bills(hoa_accounting, financial_year);
                COMMIT;
                PRAGMA foreign_keys = ON;
                ",
            )
            .map_err(|e| format!("Failed migrating bills table for BENEFICIARY type: {}", e))?;
        }
    }
    Ok(())
}

fn current_indian_fy() -> String {
    use chrono::Datelike;
    let now = chrono::Local::now();
    let year = now.year();
    if now.month() >= 4 {
        format!("{}-{}", year, year + 1)
    } else {
        format!("{}-{}", year - 1, year)
    }
}

pub fn default_output_base_dir() -> String {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(docs) = user_dirs.document_dir() {
            return docs.join("WBIFMS_Bills").display().to_string();
        }
        return user_dirs.home_dir().join("WBIFMS_Bills").display().to_string();
    }
    "WBIFMS_Bills".to_string()
}

fn seed_default_settings(conn: &Connection) -> Result<(), String> {
    let default_fy = current_indian_fy();
    let default_dir = default_output_base_dir();
    let defaults = [
        ("output_base_dir", default_dir.as_str()),
        ("office_name", "Office of the Block Development Officer"),
        ("office_address", "Krishnagar-I Development Block, Nadia"),
        ("office_email", "bdo.krishnagar1@gmail.com"),
        ("ddo_designation", "Block Development Officer"),
        ("signature_office_name", "Krishnagar-I Dev. Block,"),
        ("ddo_code", "NADBDO001"),
        ("treasury_name", "Krishnagar-I Treasury"),
        ("treasury_address", "Krishnagar, Nadia"),
        ("emblem_path", ""),
        ("auto_backup_dir", ""),
        ("typst_binary_path", ""),
        ("default_fy", default_fy.as_str()),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO app_settings (key, value) VALUES (?1, ?2)",
            params![k, v],
        )
        .map_err(|e| format!("Failed seeding default setting {}: {}", k, e))?;
    }
    Ok(())
}

pub fn get_settings(conn: &Connection) -> Result<AppSettings, String> {
    let fetch = |key: &str, fallback: &str| -> String {
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_else(|_| fallback.to_string())
    };
    let default_dir = default_output_base_dir();
    Ok(AppSettings {
        output_base_dir: fetch("output_base_dir", &default_dir),
        office_name: fetch("office_name", "Office of the Block Development Officer"),
        office_address: fetch("office_address", "Krishnagar-I Development Block, Nadia"),
        office_email: fetch("office_email", "bdo.krishnagar1@gmail.com"),
        ddo_designation: fetch("ddo_designation", "Block Development Officer"),
        signature_office_name: fetch("signature_office_name", "Krishnagar-I Dev. Block,"),
        ddo_code: fetch("ddo_code", ""),
        treasury_name: fetch("treasury_name", "Krishnagar-I Treasury"),
        treasury_address: fetch("treasury_address", "Krishnagar, Nadia"),
        emblem_path: fetch("emblem_path", ""),
        auto_backup_dir: fetch("auto_backup_dir", ""),
        typst_binary_path: fetch("typst_binary_path", ""),
        default_fy: fetch("default_fy", &current_indian_fy()),
    })
}

pub fn save_settings(conn: &mut Connection, settings: &AppSettings) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let pairs = [
        ("output_base_dir", settings.output_base_dir.trim()),
        ("office_name", settings.office_name.trim()),
        ("office_address", settings.office_address.trim()),
        ("office_email", settings.office_email.trim()),
        ("ddo_designation", settings.ddo_designation.trim()),
        ("signature_office_name", settings.signature_office_name.trim()),
        ("ddo_code", settings.ddo_code.trim()),
        ("treasury_name", settings.treasury_name.trim()),
        ("treasury_address", settings.treasury_address.trim()),
        ("emblem_path", settings.emblem_path.trim()),
        ("auto_backup_dir", settings.auto_backup_dir.trim()),
        ("typst_binary_path", settings.typst_binary_path.trim()),
        ("default_fy", settings.default_fy.trim()),
    ];
    for (k, v) in pairs {
        tx.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )
        .map_err(|e| format!("Failed updating setting {}: {}", k, e))?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn today_iso_date() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn get_last_backup_date(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM app_settings WHERE key = 'last_backup_date'",
        [],
        |r| r.get::<_, String>(0),
    )
    .unwrap_or_default()
}

pub fn record_backup_today(conn: &Connection) -> Result<String, String> {
    let today = today_iso_date();
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES ('last_backup_date', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![today],
    )
    .map_err(|e| format!("Failed recording backup date: {}", e))?;
    Ok(today)
}

/// Creates a self-contained, single-file cross-platform SQLite snapshot via `VACUUM INTO`.
pub fn export_portable_backup_bytes(conn: &Connection) -> Result<Vec<u8>, String> {
    let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
    let temp_db = std::env::temp_dir().join(format!("wbifms_portable_bak_{}.db", stamp));
    if temp_db.exists() {
        let _ = std::fs::remove_file(&temp_db);
    }
    conn.execute("VACUUM INTO ?1", params![temp_db.display().to_string()])
        .map_err(|e| format!("SQLite VACUUM INTO backup failed: {}", e))?;
    let bytes = std::fs::read(&temp_db)
        .map_err(|e| format!("Failed reading portable backup file: {}", e));
    let _ = std::fs::remove_file(&temp_db);
    let data = bytes?;
    let _ = record_backup_today(conn);
    Ok(data)
}

/// Writes today's portable backup to `auto_backup_dir` if configured (skips if already created today unless `force` is true).
pub fn run_daily_auto_backup(conn: &Connection, force: bool) -> Result<Option<String>, String> {
    let settings = get_settings(conn)?;
    let dir_str = settings.auto_backup_dir.trim();
    if dir_str.is_empty() {
        return Ok(None);
    }
    let dir = Path::new(dir_str);
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed creating auto-backup folder '{}': {}", dir.display(), e))?;

    let today = today_iso_date();
    let dest = dir.join(format!("wbifms_backup_{}.db", today));
    if dest.exists() && !force {
        let _ = record_backup_today(conn);
        return Ok(None);
    }

    let tmp = dir.join(format!("wbifms_backup_{}.db.tmp", today));
    if tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
    }
    conn.execute("VACUUM INTO ?1", params![tmp.display().to_string()])
        .map_err(|e| format!("Daily auto-backup failed: {}", e))?;
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp, &dest)
        .map_err(|e| format!("Failed finalizing auto-backup '{}': {}", dest.display(), e))?;
    let _ = record_backup_today(conn);
    Ok(Some(dest.display().to_string()))
}

pub fn validate_backup_sqlite(path: &Path) -> Result<(i64, i64, i64), String> {
    let conn = Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("Not a valid SQLite database: {}", e))?;

    let check_table = |name: &str| -> Result<i64, String> {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            return Err(format!("Uploaded .db is missing required table '{}'.", name));
        }
        conn.query_row(&format!("SELECT COUNT(*) FROM {}", name), [], |r| r.get(0))
            .map_err(|e| e.to_string())
    };

    let hoas = check_table("hoa_master")?;
    let allotments = check_table("allotments")?;
    let bills = check_table("bills")?;
    Ok((hoas, allotments, bills))
}

pub fn list_financial_years(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT financial_year FROM (
                SELECT financial_year FROM allotments
                UNION
                SELECT financial_year FROM bills
                UNION
                SELECT value AS financial_year FROM app_settings WHERE key = 'default_fy'
            ) WHERE TRIM(financial_year) != ''
            ORDER BY financial_year DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn list_hoas(conn: &Connection) -> Result<Vec<HoaMaster>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT hoa_accounting, hoa_wbifms_raw, description
             FROM hoa_master
             ORDER BY hoa_accounting ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(HoaMaster {
                hoa_accounting: row.get(0)?,
                hoa_wbifms_raw: row.get(1)?,
                description: row.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn upsert_hoa(conn: &Connection, hoa: &HoaMaster) -> Result<HoaMaster, String> {
    let accounting = sanitize_hoa(&hoa.hoa_accounting);
    if accounting.is_empty() {
        return Err("Head of Account cannot be empty.".to_string());
    }
    let raw = if hoa.hoa_wbifms_raw.trim().is_empty() {
        accounting.clone()
    } else {
        hoa.hoa_wbifms_raw.trim().to_string()
    };
    conn.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            hoa_wbifms_raw = excluded.hoa_wbifms_raw,
            description = excluded.description",
        params![accounting, raw, hoa.description.trim()],
    )
    .map_err(|e| format!("Failed saving HOA master record: {}", e))?;

    Ok(HoaMaster {
        hoa_accounting: accounting,
        hoa_wbifms_raw: raw,
        description: hoa.description.trim().to_string(),
    })
}

pub fn delete_hoa(conn: &Connection, hoa_accounting: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM hoa_master WHERE hoa_accounting = ?1",
        params![hoa_accounting],
    )
    .map_err(|e| {
        format!(
            "Cannot delete HOA '{}' (it may be referenced by existing allotments or bills): {}",
            hoa_accounting, e
        )
    })?;
    Ok(())
}

pub fn upsert_parsed_allotments(
    conn: &mut Connection,
    records: &[ParsedAllotmentRow],
    warnings: Vec<String>,
) -> Result<AllotmentImportSummary, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let mut inserted_count = 0usize;
    let mut updated_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut new_allotments = Vec::new();

    for rec in records {
        let accounting = sanitize_hoa(&rec.hoa_accounting);
        let raw_hoa = if rec.hoa_wbifms_raw.trim().is_empty() {
            accounting.clone()
        } else {
            rec.hoa_wbifms_raw.trim().to_string()
        };

        // Ensure HOA exists in hoa_master before inserting allotment FK
        tx.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
             VALUES (?1, ?2, '')",
            params![accounting, raw_hoa],
        )
        .map_err(|e| format!("HOA master insert failed for {}: {}", accounting, e))?;

        // Check existing allotment to track New vs Updated vs Unchanged
        let existing: Option<(f64, f64, String, String)> = tx
            .query_row(
                "SELECT allotted_amount, withdrawal, memo_no, allotment_date
                 FROM allotments WHERE allotment_key = ?1",
                params![rec.allotment_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        match existing {
            None => {
                tx.execute(
                    "INSERT INTO allotments (
                        allotment_key, wbifms_allotment_id, hoa_accounting,
                        financial_year, allotment_date, memo_no,
                        allotted_amount, withdrawal
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        rec.allotment_key,
                        rec.wbifms_allotment_id,
                        accounting,
                        rec.financial_year,
                        rec.allotment_date,
                        rec.memo_no,
                        rec.allotted_amount,
                        rec.withdrawal
                    ],
                )
                .map_err(|e| format!("Failed inserting allotment {}: {}", rec.allotment_key, e))?;
                inserted_count += 1;
                new_allotments.push(rec.clone());
            }
            Some((old_amt, old_wd, old_memo, old_date)) => {
                let same_amt = ((old_amt - rec.allotted_amount).abs() * 100.0).round() == 0.0;
                let same_wd = ((old_wd - rec.withdrawal).abs() * 100.0).round() == 0.0;
                if same_amt && same_wd && old_memo == rec.memo_no && old_date == rec.allotment_date {
                    unchanged_count += 1;
                } else {
                    tx.execute(
                        "UPDATE allotments
                         SET allotted_amount = ?1,
                             withdrawal = ?2,
                             memo_no = ?3,
                             allotment_date = ?4,
                             financial_year = ?5,
                             imported_at = datetime('now', 'localtime')
                         WHERE allotment_key = ?6",
                        params![
                            rec.allotted_amount,
                            rec.withdrawal,
                            rec.memo_no,
                            rec.allotment_date,
                            rec.financial_year,
                            rec.allotment_key
                        ],
                    )
                    .map_err(|e| format!("Failed updating allotment {}: {}", rec.allotment_key, e))?;
                    updated_count += 1;
                }
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AllotmentImportSummary {
        inserted_count,
        updated_count,
        unchanged_count,
        total_parsed: records.len(),
        new_allotments,
        warnings,
    })
}

pub fn add_manual_allotment(
    conn: &mut Connection,
    input: &ManualAllotmentInput,
) -> Result<AllotmentRecord, String> {
    let accounting = sanitize_hoa(&input.hoa_raw_or_accounting);
    if accounting.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    let id = input.wbifms_allotment_id.trim();
    if id.is_empty() {
        return Err("WBIFMS Allotment / Sanction ID is required.".to_string());
    }
    let key = format!("{}|{}", accounting, id);

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            description = CASE WHEN excluded.description != '' THEN excluded.description ELSE hoa_master.description END",
        params![
            accounting,
            input.hoa_raw_or_accounting.trim(),
            input.hoa_description.as_deref().unwrap_or("").trim()
        ],
    )
    .map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO allotments (
            allotment_key, wbifms_allotment_id, hoa_accounting,
            financial_year, allotment_date, memo_no,
            allotted_amount, withdrawal
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(allotment_key) DO UPDATE SET
            financial_year = excluded.financial_year,
            allotment_date = excluded.allotment_date,
            memo_no = excluded.memo_no,
            allotted_amount = excluded.allotted_amount,
            withdrawal = excluded.withdrawal,
            imported_at = datetime('now', 'localtime')",
        params![
            key,
            id,
            accounting,
            input.financial_year.trim(),
            input.allotment_date.trim(),
            input.memo_no.trim(),
            input.allotted_amount,
            input.withdrawal
        ],
    )
    .map_err(|e| format!("Failed saving allotment: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;

    let rec = conn
        .query_row(
            "SELECT allotment_key, wbifms_allotment_id, hoa_accounting, hoa_description,
                    financial_year, allotment_date, memo_no, allotted_amount, withdrawal,
                    net_allotted, total_billed, remaining_balance, imported_at
             FROM v_allotment_balances WHERE allotment_key = ?1",
            params![key],
            |row| {
                Ok(AllotmentRecord {
                    allotment_key: row.get(0)?,
                    wbifms_allotment_id: row.get(1)?,
                    hoa_accounting: row.get(2)?,
                    hoa_description: row.get(3)?,
                    financial_year: row.get(4)?,
                    allotment_date: row.get(5)?,
                    memo_no: row.get(6)?,
                    allotted_amount: row.get(7)?,
                    withdrawal: row.get(8)?,
                    net_allotted: row.get(9)?,
                    total_billed: row.get(10)?,
                    remaining_balance: row.get(11)?,
                    imported_at: row.get(12)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;

    Ok(rec)
}

pub fn list_allotments(
    conn: &Connection,
    financial_year: Option<&str>,
    hoa_accounting: Option<&str>,
) -> Result<Vec<AllotmentRecord>, String> {
    let mut sql = String::from(
        "SELECT allotment_key, wbifms_allotment_id, hoa_accounting, hoa_description,
                financial_year, allotment_date, memo_no, allotted_amount, withdrawal,
                net_allotted, total_billed, remaining_balance, imported_at
         FROM v_allotment_balances WHERE 1=1",
    );
    let mut bind_vals: Vec<String> = Vec::new();
    if let Some(fy) = financial_year {
        if !fy.trim().is_empty() && fy != "ALL" {
            bind_vals.push(fy.trim().to_string());
            sql.push_str(&format!(" AND financial_year = ?{}", bind_vals.len()));
        }
    }
    if let Some(hoa) = hoa_accounting {
        if !hoa.trim().is_empty() {
            bind_vals.push(sanitize_hoa(hoa));
            sql.push_str(&format!(" AND hoa_accounting = ?{}", bind_vals.len()));
        }
    }
    sql.push_str(" ORDER BY imported_at DESC, allotment_date DESC, wbifms_allotment_id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let params_ref: Vec<&dyn rusqlite::ToSql> =
        bind_vals.iter().map(|s| s as &dyn rusqlite::ToSql).collect();

    let rows = stmt
        .query_map(params_ref.as_slice(), |row| {
            Ok(AllotmentRecord {
                allotment_key: row.get(0)?,
                wbifms_allotment_id: row.get(1)?,
                hoa_accounting: row.get(2)?,
                hoa_description: row.get(3)?,
                financial_year: row.get(4)?,
                allotment_date: row.get(5)?,
                memo_no: row.get(6)?,
                allotted_amount: row.get(7)?,
                withdrawal: row.get(8)?,
                net_allotted: row.get(9)?,
                total_billed: row.get(10)?,
                remaining_balance: row.get(11)?,
                imported_at: row.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(rows)
}

pub fn get_dashboard_stats(
    conn: &Connection,
    financial_year: &str,
) -> Result<DashboardStats, String> {
    let filter_all = financial_year.trim().is_empty() || financial_year == "ALL";

    let hoa_balances: Vec<HoaClosingBalance> = if filter_all {
        let mut stmt = conn
            .prepare(
                "SELECT hoa_accounting, hoa_description, financial_year, allotment_count,
                        total_allotted, total_withdrawal, total_net_allotted,
                        total_expenditure, closing_balance
                 FROM v_hoa_closing_balance
                 ORDER BY financial_year DESC, hoa_accounting ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], map_hoa_closing_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT hoa_accounting, hoa_description, financial_year, allotment_count,
                        total_allotted, total_withdrawal, total_net_allotted,
                        total_expenditure, closing_balance
                 FROM v_hoa_closing_balance
                 WHERE financial_year = ?1
                 ORDER BY hoa_accounting ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![financial_year], map_hoa_closing_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    let total_net_allotted: f64 = hoa_balances.iter().map(|h| h.total_net_allotted).sum();
    let total_expenditure: f64 = hoa_balances.iter().map(|h| h.total_expenditure).sum();
    let total_closing_balance: f64 = hoa_balances.iter().map(|h| h.closing_balance).sum();
    let total_allotments: i64 = hoa_balances.iter().map(|h| h.allotment_count).sum();

    let total_bills: i64 = if filter_all {
        conn.query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0))
            .unwrap_or(0)
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM bills WHERE financial_year = ?1",
            params![financial_year],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };

    Ok(DashboardStats {
        financial_year: financial_year.to_string(),
        total_net_allotted: (total_net_allotted * 100.0).round() / 100.0,
        total_expenditure: (total_expenditure * 100.0).round() / 100.0,
        total_closing_balance: (total_closing_balance * 100.0).round() / 100.0,
        total_bills,
        total_allotments,
        hoa_balances,
    })
}

fn map_hoa_closing_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HoaClosingBalance> {
    Ok(HoaClosingBalance {
        hoa_accounting: row.get(0)?,
        hoa_description: row.get(1)?,
        financial_year: row.get(2)?,
        allotment_count: row.get(3)?,
        total_allotted: row.get(4)?,
        total_withdrawal: row.get(5)?,
        total_net_allotted: row.get(6)?,
        total_expenditure: row.get(7)?,
        closing_balance: row.get(8)?,
    })
}

pub fn create_bill(conn: &mut Connection, req: &CreateBillRequest) -> Result<BillDetail, String> {
    let bill_no = req.bill_no.trim();
    if bill_no.is_empty() {
        return Err("Bill Number is required.".to_string());
    }
    let bill_type = req.bill_type.trim().to_uppercase();
    if bill_type != "STANDARD" && bill_type != "BENEFICIARY" && bill_type != "EMD" {
        return Err("Bill Type must be STANDARD, BENEFICIARY, or EMD.".to_string());
    }
    let hoa = sanitize_hoa(&req.hoa_accounting);
    if hoa.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    if req.beneficiaries.is_empty() {
        return Err("At least one beneficiary / description row is required.".to_string());
    }

    // Exact integer paise checks to eliminate floating point drift
    let ben_total_paise: i64 = req
        .beneficiaries
        .iter()
        .map(|b| (b.amount * 100.0).round() as i64)
        .sum();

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

    // Ensure HOA exists in hoa_master before inserting bill FK
    tx.execute(
        "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, '')",
        params![hoa],
    )
    .map_err(|e| format!("Failed registering HOA '{}': {}", hoa, e))?;

    // Check duplicate bill_no
    let exists: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_no = ?1",
            params![bill_no],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Err(format!("Bill No '{}' already exists.", bill_no));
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

    // Insert bill header
    tx.execute(
        "INSERT INTO bills (
            bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
            hoa_accounting, financial_year, purpose_text
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            bill_no,
            req.bill_date.trim(),
            bill_type,
            req.sanction_order_no.trim(),
            req.sanction_date.trim(),
            hoa,
            req.financial_year.trim(),
            req.purpose_text.trim()
        ],
    )
    .map_err(|e| format!("Failed creating bill: {}", e))?;

    // Insert beneficiaries
    for b in &req.beneficiaries {
        if b.beneficiary_name.trim().is_empty() {
            return Err("Beneficiary name cannot be blank.".to_string());
        }
        tx.execute(
            "INSERT INTO beneficiaries (
                bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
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
            "INSERT INTO bill_allotment_map (bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3)",
            params![
                bill_no,
                c.allotment_key.trim(),
                (c.amount_charged * 100.0).round() / 100.0
            ],
        )
        .map_err(|e| format!("Failed linking allotment {}: {}", c.allotment_key, e))?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    get_bill_detail(conn, bill_no)
}

pub fn list_bills(conn: &Connection, financial_year: Option<&str>) -> Result<Vec<BillSummary>, String> {
    let mut sql = String::from(
        "SELECT
            b.bill_no,
            b.bill_date,
            b.bill_type,
            b.sanction_order_no,
            b.sanction_date,
            b.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            b.financial_year,
            b.purpose_text,
            ROUND(COALESCE(ben.total_amt, 0.0), 2) AS total_amount,
            COALESCE(ben.ben_count, 0) AS beneficiary_count,
            COALESCE(amap.allot_csv, '') AS allotment_keys_csv,
            b.created_at
         FROM bills b
         LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
         LEFT JOIN (
             SELECT bill_no, SUM(amount) AS total_amt, COUNT(*) AS ben_count
             FROM beneficiaries
             GROUP BY bill_no
         ) ben ON ben.bill_no = b.bill_no
         LEFT JOIN (
             SELECT m.bill_no, GROUP_CONCAT(a.wbifms_allotment_id, ', ') AS allot_csv
             FROM bill_allotment_map m
             LEFT JOIN allotments a ON a.allotment_key = m.allotment_key
             GROUP BY m.bill_no
         ) amap ON amap.bill_no = b.bill_no",
    );

    let filter_fy = financial_year
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "ALL");

    if filter_fy.is_some() {
        sql.push_str(" WHERE b.financial_year = ?1");
    }
    sql.push_str(" ORDER BY b.created_at DESC, b.bill_date DESC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<BillSummary> {
        Ok(BillSummary {
            bill_no: row.get(0)?,
            bill_date: row.get(1)?,
            bill_type: row.get(2)?,
            sanction_order_no: row.get(3)?,
            sanction_date: row.get(4)?,
            hoa_accounting: row.get(5)?,
            hoa_description: row.get(6)?,
            financial_year: row.get(7)?,
            purpose_text: row.get(8)?,
            total_amount: row.get(9)?,
            beneficiary_count: row.get(10)?,
            allotment_keys_csv: row.get(11)?,
            created_at: row.get(12)?,
        })
    };

    let rows = if let Some(fy) = filter_fy {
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

    Ok(rows)
}

pub fn get_bill_detail(conn: &Connection, bill_no: &str) -> Result<BillDetail, String> {
    let header = conn
        .query_row(
            "SELECT b.bill_no, b.bill_date, b.bill_type, b.sanction_order_no, b.sanction_date,
                    b.hoa_accounting, COALESCE(h.description, ''), b.financial_year,
                    b.purpose_text, b.created_at
             FROM bills b
             LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
             WHERE b.bill_no = ?1",
            params![bill_no],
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
                    row.get::<_, String>(9)?,
                ))
            },
        )
        .map_err(|e| format!("Bill '{}' not found: {}", bill_no, e))?;

    let mut ben_stmt = conn
        .prepare(
            "SELECT id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             FROM beneficiaries WHERE bill_no = ?1 ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let beneficiaries = ben_stmt
        .query_map(params![bill_no], |row| {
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

    let mut ch_stmt = conn
        .prepare(
            "SELECT m.id, m.bill_no, m.allotment_key, COALESCE(a.wbifms_allotment_id, ''),
                    COALESCE(a.memo_no, ''), COALESCE(a.allotment_date, ''), m.amount_charged
             FROM bill_allotment_map m
             LEFT JOIN allotments a ON a.allotment_key = m.allotment_key
             WHERE m.bill_no = ?1
             ORDER BY m.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let allotment_charges = ch_stmt
        .query_map(params![bill_no], |row| {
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

    let total_amount: f64 = beneficiaries.iter().map(|b| b.amount).sum();
    let total_amount = (total_amount * 100.0).round() / 100.0;

    Ok(BillDetail {
        bill_no: header.0,
        bill_date: header.1,
        bill_type: header.2,
        sanction_order_no: header.3,
        sanction_date: header.4,
        hoa_accounting: header.5,
        hoa_description: header.6,
        financial_year: header.7,
        purpose_text: header.8,
        total_amount,
        total_amount_words: rupees_to_words(total_amount),
        beneficiaries,
        allotment_charges,
        created_at: header.9,
    })
}

/// Atomically deletes a bill; ON DELETE CASCADE automatically deletes
/// child rows in `beneficiaries` and `bill_allotment_map`, restoring balances.
pub fn delete_bill(conn: &mut Connection, bill_no: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let affected = tx
        .execute("DELETE FROM bills WHERE bill_no = ?1", params![bill_no])
        .map_err(|e| format!("Failed deleting bill '{}': {}", bill_no, e))?;
    if affected == 0 {
        return Err(format!("Bill '{}' does not exist.", bill_no));
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BeneficiaryInput, BillAllotmentChargeInput};

    #[test]
    fn test_migrate_legacy_bills_table_and_create_three_bill_types() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_db_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");

        // Create legacy schema without BENEFICIARY in bills CHECK constraint
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "
                CREATE TABLE hoa_master (
                    hoa_accounting TEXT PRIMARY KEY,
                    hoa_wbifms_raw TEXT UNIQUE NOT NULL,
                    description TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE bills (
                    bill_no TEXT PRIMARY KEY,
                    bill_date TEXT NOT NULL,
                    bill_type TEXT NOT NULL CHECK (bill_type IN ('STANDARD', 'EMD')),
                    sanction_order_no TEXT NOT NULL DEFAULT '',
                    sanction_date TEXT NOT NULL DEFAULT '',
                    hoa_accounting TEXT NOT NULL,
                    financial_year TEXT NOT NULL,
                    purpose_text TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                    FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
                );
                ",
            )
            .unwrap();
        }

        let mut conn = open_and_init_db(&db_path).unwrap();
        add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "1459".into(),
                hoa_raw_or_accounting: "40-2216-03-002-001-35-00-V".into(),
                hoa_description: Some("PBA".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/04/2026".into(),
                memo_no: "M-1".into(),
                allotted_amount: 500000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        for (bill_no, btype) in [
            ("B-STD-1", "STANDARD"),
            ("B-BEN-1", "BENEFICIARY"),
            ("B-EMD-1", "EMD"),
        ] {
            let detail = create_bill(
                &mut conn,
                &CreateBillRequest {
                    bill_no: bill_no.into(),
                    bill_date: "11-08-2026".into(),
                    bill_type: btype.into(),
                    sanction_order_no: "4693".into(),
                    sanction_date: "11-08-2026".into(),
                    hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
                    financial_year: "2026-2027".into(),
                    purpose_text: "Test".into(),
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: "Test Payee".into(),
                        amount: 1000.0,
                        grn_number: "GRN1".into(),
                        challan_no: "CH1".into(),
                        challan_date: "01-08-2026".into(),
                    }],
                    allotment_charges: vec![BillAllotmentChargeInput {
                        allotment_key: "40-2216-03-002-001-00-35-00-V|1459".into(),
                        amount_charged: 1000.0,
                    }],
                    allow_overdraft: false,
                },
            )
            .unwrap();
            assert_eq!(detail.bill_type, btype);
        }

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_consolidate_shorthand_and_swapped_hoas() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_hoa_merge_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");

        {
            let conn = open_and_init_db(&db_path).unwrap();
            conn.execute_batch(
                "
                INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description) VALUES
                  ('07-2225-01-800-006-00-02-00-V', '07-2225-01-800-006-00-02-00-V', 'Cultural'),
                  ('07-2225-01-800-00-006-02-V', '07-2225-01-800-00-006-02-V', ''),
                  ('07-2225-01-800-006-02-V', '07-2225-01-800-006-02-V', '');
                INSERT INTO allotments (allotment_key, wbifms_allotment_id, hoa_accounting, financial_year, allotment_date, memo_no, allotted_amount, withdrawal) VALUES
                  ('07-2225-01-800-006-00-02-00-V|1459', '1459', '07-2225-01-800-006-00-02-00-V', '2026-2027', '29/07/2026', '', 87912.0, 0.0);
                INSERT INTO bills (bill_no, bill_date, bill_type, sanction_order_no, sanction_date, hoa_accounting, financial_year, purpose_text) VALUES
                  ('B1', '01/08/2026', 'STANDARD', '1', '01/08/2026', '07-2225-01-800-00-006-02-V', '2026-2027', ''),
                  ('B2', '02/08/2026', 'STANDARD', '2', '02/08/2026', '07-2225-01-800-006-02-V', '2026-2027', '');
                INSERT INTO beneficiaries (bill_no, beneficiary_name, amount) VALUES
                  ('B1', 'Payee 1', 17776.0),
                  ('B2', 'Payee 2', 13772.0);
                ",
            )
            .unwrap();
            drop(conn);
        }

        let conn = open_and_init_db(&db_path).unwrap();
        let stats = get_dashboard_stats(&conn, "2026-2027").unwrap();
        assert_eq!(stats.hoa_balances.len(), 1);
        let row = &stats.hoa_balances[0];
        assert_eq!(row.hoa_accounting, "07-2225-01-800-006-00-02-00-V");
        assert_eq!(row.total_net_allotted, 87912.0);
        assert_eq!(row.total_expenditure, 31548.0);
        assert_eq!(row.closing_balance, 56364.0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
