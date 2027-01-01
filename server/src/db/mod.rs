use crate::models::{
    AllotmentImportSummary, AllotmentPdfMeta, AllotmentRecord, AppSettings, BeneficiaryRow,
    BillAllotmentChargeRow, BillAuditEvent, BillDeductionsReportRow, BillDetail, BillFtoInput,
    BillFtoRow, BillSummary, BillTypeConfig, BulkUpdateBillStatusRequest, CreateBillRequest,
    DashboardStats, DeactivateBillTypeRequest, DeleteAllDataResult, EmdBeneficiaryReportRow,
    HoaClosingBalance, HoaMaster, ManualAllotmentInput, ParsedAllotmentRow,
    PbaBeneficiaryReportRow, UpdateAllotmentRequest, UpdateBillRequest,
    VbgramgGpAllotmentExpReport, VbgramgGpAllotmentExpRow, VbgramgGpAllotmentItem,
    VbgramgGpBillItem, VbgramgGpFtoItem, VbgramgGpStatusReport, VbgramgGpStatusRow,
    WbjitMgnregaBillRow, WbjitMgnregaGpRow, WbjitMgnregaHeadRow, WbjitMgnregaReport,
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
    let mut conn =
        Connection::open(db_path).map_err(|e| format!("Failed to open SQLite database: {}", e))?;

    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA cache_size = -16000;
        PRAGMA temp_store = MEMORY;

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
            agency_name TEXT NOT NULL DEFAULT '',
            remarks TEXT NOT NULL DEFAULT '',
            allotment_type TEXT NOT NULL DEFAULT '',
            allotted_amount REAL NOT NULL DEFAULT 0.0,
            withdrawal REAL NOT NULL DEFAULT 0.0,
            imported_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_allotments_hoa_fy
            ON allotments(hoa_accounting, financial_year);

        CREATE TABLE IF NOT EXISTS bills (
            bill_id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_no TEXT NOT NULL,
            bill_date TEXT NOT NULL,
            bill_type TEXT NOT NULL,
            sanction_order_no TEXT NOT NULL DEFAULT '',
            sanction_date TEXT NOT NULL DEFAULT '',
            hoa_accounting TEXT NOT NULL,
            financial_year TEXT NOT NULL,
            purpose_text TEXT NOT NULL DEFAULT '',
            gp_name TEXT NOT NULL DEFAULT '',
            vbgramg_bill_type TEXT NOT NULL DEFAULT '',
            deduction_mode TEXT NOT NULL DEFAULT 'BILL_WISE',
            bill_status TEXT NOT NULL DEFAULT '',
            file_prep_status TEXT NOT NULL DEFAULT '',
            bill_status_updated_at TEXT NOT NULL DEFAULT '',
            file_prep_status_updated_at TEXT NOT NULL DEFAULT '',
            it_deduction REAL NOT NULL DEFAULT 0.0,
            cess_deduction REAL NOT NULL DEFAULT 0.0,
            cgst_deduction REAL NOT NULL DEFAULT 0.0,
            sgst_deduction REAL NOT NULL DEFAULT 0.0,
            sd_deduction REAL NOT NULL DEFAULT 0.0,
            by_transfer REAL NOT NULL DEFAULT 0.0,
            gross_amount_override REAL NOT NULL DEFAULT 0.0,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_bills_hoa_fy
            ON bills(hoa_accounting, financial_year);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_bills_bill_no_fy
            ON bills(bill_no, financial_year);

        CREATE TABLE IF NOT EXISTS beneficiaries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_id INTEGER NOT NULL,
            bill_no TEXT NOT NULL,
            beneficiary_name TEXT NOT NULL,
            amount REAL NOT NULL,
            grn_number TEXT NOT NULL DEFAULT '',
            challan_no TEXT NOT NULL DEFAULT '',
            challan_date TEXT NOT NULL DEFAULT '',
            FOREIGN KEY (bill_id) REFERENCES bills(bill_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS bill_allotment_map (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_id INTEGER NOT NULL,
            bill_no TEXT NOT NULL,
            allotment_key TEXT NOT NULL,
            amount_charged REAL NOT NULL,
            FOREIGN KEY (bill_id) REFERENCES bills(bill_id) ON DELETE CASCADE,
            FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
        );

        CREATE INDEX IF NOT EXISTS idx_bill_allotment_key
            ON bill_allotment_map(allotment_key);
        CREATE INDEX IF NOT EXISTS idx_bills_type_fy
            ON bills(bill_type, financial_year);

        CREATE TABLE IF NOT EXISTS allotment_pdfs (
            allotment_key TEXT PRIMARY KEY,
            original_filename TEXT NOT NULL DEFAULT '',
            stored_filename TEXT NOT NULL,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            uploaded_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
                ON DELETE CASCADE ON UPDATE CASCADE
        );

        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS financial_years (
            financial_year TEXT PRIMARY KEY,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS bill_types (
            code TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            entry_mode TEXT NOT NULL CHECK (entry_mode IN ('STANDARD', 'BENEFICIARY', 'EMD')),
            active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
            template_source TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS audit_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            event_type TEXT NOT NULL,
            entity_key TEXT NOT NULL,
            details TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS bill_audit_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_id INTEGER NOT NULL,
            bill_no TEXT NOT NULL,
            financial_year TEXT NOT NULL,
            action TEXT NOT NULL,
            actor TEXT NOT NULL,
            before_json TEXT,
            after_json TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            undone_at TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_bill_audit_history_bill
            ON bill_audit_history(bill_id, created_at DESC);
        ",
    )
    .map_err(|e| format!("Failed to initialize database schema: {}", e))?;

    migrate_allotments_table_if_needed(&conn)?;
    migrate_bills_table_if_needed(&conn)?;
    migrate_bill_identity_if_needed(&conn)?;
    migrate_bill_vbgramg_and_status_columns(&conn)?;
    crate::migrations::ensure_bill_rejected_columns(&conn)?;
    crate::auth::ensure_users_schema(&conn)?;
    seed_default_bill_types(&conn)?;

    conn.execute_batch(
        "
        DROP VIEW IF EXISTS v_allotment_balances;
        CREATE VIEW v_allotment_balances AS
        SELECT
            a.allotment_key,
            a.wbifms_allotment_id,
            a.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            a.financial_year,
            a.allotment_date,
            a.memo_no,
            a.agency_name,
            a.remarks,
            a.allotment_type,
            ROUND(a.allotted_amount, 2) AS allotted_amount,
            ROUND(a.withdrawal, 2) AS withdrawal,
            ROUND(a.allotted_amount - a.withdrawal, 2) AS net_allotted,
            ROUND(COALESCE(m.total_charged, 0.0), 2) AS total_billed,
            ROUND((a.allotted_amount - a.withdrawal) - COALESCE(m.total_charged, 0.0), 2) AS remaining_balance,
            a.imported_at
        FROM allotments a
        LEFT JOIN hoa_master h ON h.hoa_accounting = a.hoa_accounting
        LEFT JOIN (
            SELECT bm.allotment_key, SUM(bm.amount_charged) AS total_charged
            FROM bill_allotment_map bm
            JOIN bills b ON b.bill_id = bm.bill_id
            WHERE COALESCE(b.is_rejected, 0) = 0
            GROUP BY bm.allotment_key
        ) m ON m.allotment_key = a.allotment_key;

        DROP VIEW IF EXISTS v_hoa_closing_balance;
        CREATE VIEW v_hoa_closing_balance AS
        WITH keys AS (
            SELECT hoa_accounting, financial_year FROM allotments
            UNION
            SELECT hoa_accounting, financial_year FROM bills WHERE COALESCE(is_rejected, 0) = 0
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
                SUM(CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END) AS total_billed
            FROM bills b
            LEFT JOIN (
                SELECT bill_id, SUM(amount) AS total_amt, COUNT(*) AS ben_count
                FROM beneficiaries
                GROUP BY bill_id
            ) ben ON ben.bill_id = b.bill_id
            WHERE COALESCE(b.is_rejected, 0) = 0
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
    crate::migrations::run_versioned_migrations(&mut conn, db_path)?;
    Ok(conn)
}

fn consolidate_canonical_hoas(conn: &mut Connection) -> Result<(), String> {
    let hoas: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT hoa_accounting, description FROM hoa_master")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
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
            .map_err(|e| {
                format!(
                    "Failed migrating bills HOA '{}' -> '{}': {}",
                    old_hoa, canonical, e
                )
            })?;

            let old_allots: Vec<(String, String)> = {
                let mut astmt = tx
                    .prepare("SELECT allotment_key, wbifms_allotment_id FROM allotments WHERE hoa_accounting = ?1")
                    .map_err(|e| e.to_string())?;
                let rows = astmt
                    .query_map(params![old_hoa], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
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

fn migrate_allotments_table_if_needed(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(allotments)")
        .map_err(|e| e.to_string())?;
    let cols: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !cols.iter().any(|c| c.eq_ignore_ascii_case("agency_name")) {
        conn.execute_batch(
            "ALTER TABLE allotments ADD COLUMN agency_name TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| format!("Failed adding agency_name column to allotments: {}", e))?;
    }
    if !cols.iter().any(|c| c.eq_ignore_ascii_case("remarks")) {
        conn.execute_batch(
            "ALTER TABLE allotments ADD COLUMN remarks TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| format!("Failed adding remarks column to allotments: {}", e))?;
    }
    if !cols.iter().any(|c| c.eq_ignore_ascii_case("allotment_type")) {
        conn.execute_batch(
            "ALTER TABLE allotments ADD COLUMN allotment_type TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| format!("Failed adding allotment_type column to allotments: {}", e))?;
    }
    Ok(())
}

fn normalize_allotment_type(raw: &str) -> Result<String, String> {
    let norm = raw.trim().to_ascii_uppercase();
    match norm.as_str() {
        "" => Ok(String::new()),
        "WBJIT" => Ok("WBJIT".to_string()),
        "E-BILLING" | "EBILLING" | "E BILLING" => Ok("E-BILLING".to_string()),
        other => Err(format!(
            "Invalid allotment type '{}'. Allowed values are 'WBJIT' or 'E-BILLING'.",
            other
        )),
    }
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
        let mut stmt = conn
            .prepare("PRAGMA table_info(bills)")
            .map_err(|e| e.to_string())?;
        let columns = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let required = [
            "it_deduction",
            "cess_deduction",
            "cgst_deduction",
            "sgst_deduction",
            "sd_deduction",
        ];
        let constrained = sql.to_ascii_uppercase().contains("CHECK (BILL_TYPE IN");
        if constrained {
            conn.execute_batch(
                "
                PRAGMA foreign_keys = OFF;
                BEGIN IMMEDIATE;
                DROP VIEW IF EXISTS v_hoa_closing_balance;
                DROP VIEW IF EXISTS v_allotment_balances;
                CREATE TABLE bills_new (
                    bill_no TEXT PRIMARY KEY,
                    bill_date TEXT NOT NULL,
                    bill_type TEXT NOT NULL,
                    sanction_order_no TEXT NOT NULL DEFAULT '',
                    sanction_date TEXT NOT NULL DEFAULT '',
                    hoa_accounting TEXT NOT NULL,
                    financial_year TEXT NOT NULL,
                    purpose_text TEXT NOT NULL DEFAULT '',
                    it_deduction REAL NOT NULL DEFAULT 0.0,
                    cess_deduction REAL NOT NULL DEFAULT 0.0,
                    cgst_deduction REAL NOT NULL DEFAULT 0.0,
                    sgst_deduction REAL NOT NULL DEFAULT 0.0,
                    sd_deduction REAL NOT NULL DEFAULT 0.0,
                    created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                    FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
                );
                INSERT INTO bills_new (
                    bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                    hoa_accounting, financial_year, purpose_text, it_deduction,
                    cess_deduction, cgst_deduction, sgst_deduction, sd_deduction, created_at
                )
                SELECT bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                       hoa_accounting, financial_year, purpose_text, 0, 0, 0, 0, 0, created_at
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
        } else {
            for column in required {
                if !columns
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(column))
                {
                    conn.execute(
                        &format!(
                            "ALTER TABLE bills ADD COLUMN {} REAL NOT NULL DEFAULT 0.0",
                            column
                        ),
                        [],
                    )
                    .map_err(|e| format!("Failed adding {} to bills: {}", column, e))?;
                }
            }
        }
    }
    Ok(())
}

fn migrate_bill_identity_if_needed(conn: &Connection) -> Result<(), String> {
    let has_bill_id: bool = conn
        .prepare("PRAGMA table_info(bills)")
        .map_err(|e| e.to_string())?
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|column| column.eq_ignore_ascii_case("bill_id"));

    if !has_bill_id {
        let migration = conn.execute_batch(
            "
            PRAGMA foreign_keys = OFF;
            BEGIN IMMEDIATE;
            DROP VIEW IF EXISTS v_hoa_closing_balance;
            DROP VIEW IF EXISTS v_allotment_balances;
            DROP INDEX IF EXISTS idx_bills_hoa_fy;
            DROP INDEX IF EXISTS idx_bills_bill_no_fy;
            DROP INDEX IF EXISTS idx_beneficiaries_bill_no;
            DROP INDEX IF EXISTS idx_bill_allotment_bill_no;

            ALTER TABLE bills RENAME TO bills_old;
            ALTER TABLE beneficiaries RENAME TO beneficiaries_old;
            ALTER TABLE bill_allotment_map RENAME TO bill_allotment_map_old;

            CREATE TABLE bills_new (
                bill_id INTEGER PRIMARY KEY AUTOINCREMENT,
                bill_no TEXT NOT NULL,
                bill_date TEXT NOT NULL,
                bill_type TEXT NOT NULL,
                sanction_order_no TEXT NOT NULL DEFAULT '',
                sanction_date TEXT NOT NULL DEFAULT '',
                hoa_accounting TEXT NOT NULL,
                financial_year TEXT NOT NULL,
                purpose_text TEXT NOT NULL DEFAULT '',
                it_deduction REAL NOT NULL DEFAULT 0.0,
                cess_deduction REAL NOT NULL DEFAULT 0.0,
                cgst_deduction REAL NOT NULL DEFAULT 0.0,
                sgst_deduction REAL NOT NULL DEFAULT 0.0,
                sd_deduction REAL NOT NULL DEFAULT 0.0,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting) ON UPDATE CASCADE
            );
            INSERT INTO bills_new (
                bill_id, bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                hoa_accounting, financial_year, purpose_text, it_deduction, cess_deduction,
                cgst_deduction, sgst_deduction, sd_deduction, created_at
            )
            SELECT rowid, bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                   hoa_accounting, financial_year, purpose_text, it_deduction, cess_deduction,
                   cgst_deduction, sgst_deduction, sd_deduction, created_at
            FROM bills_old;

            CREATE TABLE beneficiaries_new (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                bill_id INTEGER NOT NULL,
                bill_no TEXT NOT NULL,
                beneficiary_name TEXT NOT NULL,
                amount REAL NOT NULL,
                grn_number TEXT NOT NULL DEFAULT '',
                challan_no TEXT NOT NULL DEFAULT '',
                challan_date TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (bill_id) REFERENCES bills_new(bill_id) ON DELETE CASCADE
            );
            INSERT INTO beneficiaries_new (
                id, bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
            )
            SELECT ben.id, b.bill_id, ben.bill_no, ben.beneficiary_name, ben.amount,
                   ben.grn_number, ben.challan_no, ben.challan_date
            FROM beneficiaries_old ben
            JOIN bills_new b ON b.bill_no = ben.bill_no;

            CREATE TABLE bill_allotment_map_new (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                bill_id INTEGER NOT NULL,
                bill_no TEXT NOT NULL,
                allotment_key TEXT NOT NULL,
                amount_charged REAL NOT NULL,
                FOREIGN KEY (bill_id) REFERENCES bills_new(bill_id) ON DELETE CASCADE,
                FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
            );
            INSERT INTO bill_allotment_map_new (id, bill_id, bill_no, allotment_key, amount_charged)
            SELECT m.id, b.bill_id, m.bill_no, m.allotment_key, m.amount_charged
            FROM bill_allotment_map_old m
            JOIN bills_new b ON b.bill_no = m.bill_no;

            DROP TABLE beneficiaries_old;
            DROP TABLE bill_allotment_map_old;
            DROP TABLE bills_old;
            ALTER TABLE bills_new RENAME TO bills;
            ALTER TABLE beneficiaries_new RENAME TO beneficiaries;
            ALTER TABLE bill_allotment_map_new RENAME TO bill_allotment_map;
            COMMIT;
            PRAGMA foreign_keys = ON;
            ",
        );
        if let Err(error) = migration {
            let _ = conn.execute_batch("ROLLBACK; PRAGMA foreign_keys = ON;");
            return Err(format!(
                "Failed migrating bills to financial-year identity: {}",
                error
            ));
        }
    }

    conn.execute_batch(
        "
        CREATE UNIQUE INDEX IF NOT EXISTS idx_bills_bill_no_fy
            ON bills(bill_no, financial_year);
        CREATE INDEX IF NOT EXISTS idx_bills_hoa_fy
            ON bills(hoa_accounting, financial_year);
        CREATE INDEX IF NOT EXISTS idx_beneficiaries_bill_id
            ON beneficiaries(bill_id);
        CREATE INDEX IF NOT EXISTS idx_bill_allotment_bill_id
            ON bill_allotment_map(bill_id);
        CREATE INDEX IF NOT EXISTS idx_bill_allotment_key
            ON bill_allotment_map(allotment_key);
        CREATE INDEX IF NOT EXISTS idx_bills_type_fy
            ON bills(bill_type, financial_year);

        CREATE TABLE IF NOT EXISTS allotment_pdfs (
            allotment_key TEXT PRIMARY KEY,
            original_filename TEXT NOT NULL DEFAULT '',
            stored_filename TEXT NOT NULL,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            uploaded_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
                ON DELETE CASCADE ON UPDATE CASCADE
        );
        ",
    )
    .map_err(|e| format!("Failed creating bill identity indexes: {}", e))?;
    Ok(())
}

fn migrate_bill_vbgramg_and_status_columns(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("PRAGMA table_info(bills)")
        .map_err(|e| e.to_string())?;
    let cols: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let additions = [
        ("gp_name", "TEXT NOT NULL DEFAULT ''"),
        ("vbgramg_bill_type", "TEXT NOT NULL DEFAULT ''"),
        ("deduction_mode", "TEXT NOT NULL DEFAULT 'BILL_WISE'"),
        ("bill_status", "TEXT NOT NULL DEFAULT ''"),
        ("file_prep_status", "TEXT NOT NULL DEFAULT ''"),
        ("bill_status_updated_at", "TEXT NOT NULL DEFAULT ''"),
        ("file_prep_status_updated_at", "TEXT NOT NULL DEFAULT ''"),
        ("by_transfer", "REAL NOT NULL DEFAULT 0.0"),
        ("gross_amount_override", "REAL NOT NULL DEFAULT 0.0"),
    ];
    for (col_name, col_def) in additions {
        if !cols.iter().any(|c| c.eq_ignore_ascii_case(col_name)) {
            conn.execute(
                &format!("ALTER TABLE bills ADD COLUMN {} {}", col_name, col_def),
                [],
            )
            .map_err(|e| format!("Failed adding {} to bills: {}", col_name, e))?;
        }
    }

    // Clear statuses on non-(VB-G RAM-G / WBJIT) bills that received legacy defaults.
    conn.execute(
        "UPDATE bills
         SET bill_status = '',
             file_prep_status = '',
             bill_status_updated_at = '',
             file_prep_status_updated_at = ''
         WHERE UPPER(TRIM(bill_type)) NOT IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG')
           AND (bill_status != '' OR file_prep_status != '' OR bill_status_updated_at != '' OR file_prep_status_updated_at != '')",
        [],
    )
    .map_err(|e| format!("Failed clearing statuses on non-status bills: {}", e))?;

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS bill_ftos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            bill_id INTEGER NOT NULL,
            fto_no TEXT NOT NULL,
            fto_amount REAL NOT NULL DEFAULT 0.0,
            it_deduction REAL NOT NULL DEFAULT 0.0,
            cess_deduction REAL NOT NULL DEFAULT 0.0,
            cgst_deduction REAL NOT NULL DEFAULT 0.0,
            sgst_deduction REAL NOT NULL DEFAULT 0.0,
            sd_deduction REAL NOT NULL DEFAULT 0.0,
            FOREIGN KEY (bill_id) REFERENCES bills(bill_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_bill_ftos_bill_id
            ON bill_ftos(bill_id);
        CREATE INDEX IF NOT EXISTS idx_bill_ftos_fto_no
            ON bill_ftos(fto_no);
        CREATE INDEX IF NOT EXISTS idx_bills_gp_name
            ON bills(gp_name);
        CREATE INDEX IF NOT EXISTS idx_beneficiaries_bill_id
            ON beneficiaries(bill_id);
        ",
    )
    .map_err(|e| format!("Failed ensuring bill_ftos table: {}", e))?;

    let mut fto_stmt = conn
        .prepare("PRAGMA table_info(bill_ftos)")
        .map_err(|e| e.to_string())?;
    let fto_cols: Vec<String> = fto_stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for col_name in [
        "it_deduction",
        "cess_deduction",
        "cgst_deduction",
        "sgst_deduction",
        "sd_deduction",
    ] {
        if !fto_cols.iter().any(|c| c.eq_ignore_ascii_case(col_name)) {
            conn.execute(
                &format!(
                    "ALTER TABLE bill_ftos ADD COLUMN {} REAL NOT NULL DEFAULT 0.0",
                    col_name
                ),
                [],
            )
            .map_err(|e| format!("Failed adding {} to bill_ftos: {}", col_name, e))?;
        }
    }

    // Schema v2 additive migration: Treasury EB-02 reconciliation metadata columns on `bills`
    let mut bill_stmt = conn
        .prepare("PRAGMA table_info(bills)")
        .map_err(|e| e.to_string())?;
    let cur_bill_cols: Vec<String> = bill_stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for col_name in [
        "reference_no",
        "tr_form_no",
        "treasury_module",
        "token_no",
        "token_date",
        "tv_no",
        "tv_date",
        "cheque_no",
        "treasury_passed_date",
    ] {
        if !cur_bill_cols.iter().any(|c| c.eq_ignore_ascii_case(col_name)) {
            conn.execute(
                &format!(
                    "ALTER TABLE bills ADD COLUMN {} TEXT NOT NULL DEFAULT ''",
                    col_name
                ),
                [],
            )
            .map_err(|e| format!("Failed adding {} to bills: {}", col_name, e))?;
        }
    }
    let _ = conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_bills_ref_no ON bills(reference_no);
         CREATE TABLE IF NOT EXISTS bill_by_transfers (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             bill_id INTEGER NOT NULL,
             amount REAL NOT NULL DEFAULT 0.0,
             transfer_to TEXT NOT NULL DEFAULT '',
             FOREIGN KEY (bill_id) REFERENCES bills(bill_id) ON DELETE CASCADE
         );
         CREATE INDEX IF NOT EXISTS idx_bill_by_transfers_bill_id ON bill_by_transfers(bill_id);",
    );

    // Migrate legacy built-in MGNREGA/VBGRAMG template copies that predate FTO Details support
    // so the updated built-in `templates/sanction_VBGRAMG.typ` takes effect automatically.
    conn.execute(
        "UPDATE bill_types
         SET template_source = ''
         WHERE UPPER(TRIM(code)) IN ('MGNREGA', 'VBGRAMG')
           AND template_source LIKE '%SANCTION ORDER OF VB-G RAM-G%'
           AND template_source NOT LIKE '%data.ftos%'",
        [],
    )
    .map_err(|e| format!("Failed migrating MGNREGA sanction template: {}", e))?;

    Ok(())
}

fn seed_default_bill_types(conn: &Connection) -> Result<(), String> {
    for (code, name, mode) in [
        ("STANDARD", "Standard", "STANDARD"),
        ("BENEFICIARY", "Beneficiary (PBA)", "BENEFICIARY"),
        ("EMD", "EMD Refund", "EMD"),
        ("WBJIT_BILLS", "WBJIT", "STANDARD"),
        ("MGNREGA", "VB-G RAM-G", "STANDARD"),
    ] {
        conn.execute(
            "INSERT OR IGNORE INTO bill_types (code, display_name, entry_mode) VALUES (?1, ?2, ?3)",
            params![code, name, mode],
        )
        .map_err(|e| format!("Failed seeding bill type {}: {}", code, e))?;
    }
    conn.execute(
        "DELETE FROM bill_types
         WHERE code = 'VBGRAMG'
           AND TRIM(template_source) = ''
           AND NOT EXISTS (SELECT 1 FROM bills WHERE bill_type = 'VBGRAMG')",
        [],
    )
    .map_err(|e| format!("Failed cleaning unused VBGRAMG bill type: {}", e))?;
    Ok(())
}


mod allotments;
mod bills;
mod reports;
mod settings;

pub use allotments::*;
pub use bills::*;
pub use reports::*;
pub use settings::*;
use settings::seed_default_settings;
use bills::round_money;

#[cfg(test)]
mod tests;
