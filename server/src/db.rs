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
        return user_dirs
            .home_dir()
            .join("WBIFMS_Bills")
            .display()
            .to_string();
    }
    "WBIFMS_Bills".to_string()
}

fn seed_default_settings(conn: &Connection) -> Result<(), String> {
    let default_fy = current_indian_fy();
    let default_dir = default_output_base_dir();
    let defaults = [
        ("output_base_dir", default_dir.as_str()),
        ("office_name", ""),
        ("office_address", ""),
        ("office_email", ""),
        ("ddo_designation", ""),
        ("signature_office_name", ""),
        ("ddo_code", ""),
        ("treasury_name", ""),
        ("treasury_address", ""),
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
        office_name: fetch("office_name", ""),
        office_address: fetch("office_address", ""),
        office_email: fetch("office_email", ""),
        ddo_designation: fetch("ddo_designation", ""),
        signature_office_name: fetch("signature_office_name", ""),
        ddo_code: fetch("ddo_code", ""),
        treasury_name: fetch("treasury_name", ""),
        treasury_address: fetch("treasury_address", ""),
        emblem_path: fetch("emblem_path", ""),
        auto_backup_dir: fetch("auto_backup_dir", ""),
        backup_keep_count: fetch("backup_keep_count", "14").parse::<usize>().unwrap_or(14).clamp(1, 365),
        office_unit_name: fetch("office_unit_name", ""),
        gp_names_csv: fetch("gp_names_csv", ""),
        typst_binary_path: fetch("typst_binary_path", ""),
        default_fy: fetch("default_fy", &current_indian_fy()),
    })
}

pub fn save_settings(conn: &mut Connection, settings: &AppSettings) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let keep_str = settings.backup_keep_count.clamp(1, 365).to_string();
    let pairs = [
        ("output_base_dir", settings.output_base_dir.trim()),
        ("office_name", settings.office_name.trim()),
        ("office_address", settings.office_address.trim()),
        ("office_email", settings.office_email.trim()),
        ("ddo_designation", settings.ddo_designation.trim()),
        (
            "signature_office_name",
            settings.signature_office_name.trim(),
        ),
        ("ddo_code", settings.ddo_code.trim()),
        ("treasury_name", settings.treasury_name.trim()),
        ("treasury_address", settings.treasury_address.trim()),
        ("emblem_path", settings.emblem_path.trim()),
        ("auto_backup_dir", settings.auto_backup_dir.trim()),
        ("backup_keep_count", keep_str.as_str()),
        ("office_unit_name", settings.office_unit_name.trim()),
        ("gp_names_csv", settings.gp_names_csv.trim()),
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

pub fn list_bill_types(
    conn: &Connection,
    include_inactive: bool,
) -> Result<Vec<BillTypeConfig>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT code, display_name, entry_mode, active, template_source
             FROM bill_types
             WHERE (?1 = 1 OR active = 1)
             ORDER BY created_at, code",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![include_inactive], |row| {
            Ok(BillTypeConfig {
                code: row.get(0)?,
                display_name: row.get(1)?,
                entry_mode: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                template_source: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string());
    rows
}

pub fn save_bill_type(conn: &mut Connection, bill_type: &BillTypeConfig) -> Result<(), String> {
    let code = bill_type.code.trim().to_ascii_uppercase();
    if code.is_empty()
        || code.len() > 32
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(
            "Bill type code must use 1–32 uppercase letters, digits, or underscores.".into(),
        );
    }
    let display_name = bill_type.display_name.trim();
    if display_name.is_empty() || display_name.len() > 100 {
        return Err("Bill type name is required and must be at most 100 characters.".into());
    }
    if !matches!(
        bill_type.entry_mode.as_str(),
        "STANDARD" | "BENEFICIARY" | "EMD"
    ) {
        return Err("Entry mode must be STANDARD, BENEFICIARY, or EMD.".into());
    }
    if bill_type.template_source.len() > 2 * 1024 * 1024 {
        return Err("Typst template must be no larger than 2 MB.".into());
    }
    let existing_active: Option<i64> = conn
        .query_row(
            "SELECT active FROM bill_types WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    if existing_active == Some(0) && bill_type.active {
        return Err(
            "Deactivated bill types stay archived. Create a new bill type with a new code instead."
                .into(),
        );
    }
    if existing_active == Some(1) && !bill_type.active {
        return Err("Use Deactivate & Reassign to archive this bill type safely.".into());
    }

    conn.execute(
        "INSERT INTO bill_types (code, display_name, entry_mode, active, template_source, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, datetime('now', 'localtime'))
         ON CONFLICT(code) DO UPDATE SET
           display_name = excluded.display_name,
           entry_mode = excluded.entry_mode,
           active = excluded.active,
           template_source = excluded.template_source,
           updated_at = excluded.updated_at",
        params![
            code,
            display_name,
            bill_type.entry_mode,
            bill_type.active,
            bill_type.template_source
        ],
    )
    .map_err(|e| format!("Failed saving bill type: {}", e))?;
    Ok(())
}

pub fn deactivate_bill_type(
    conn: &mut Connection,
    code: &str,
    request: &DeactivateBillTypeRequest,
) -> Result<usize, String> {
    let code = code.trim().to_ascii_uppercase();
    let replacement = request.replacement_code.trim().to_ascii_uppercase();
    if code == replacement {
        return Err("Choose a different active bill type for reassignment.".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let replacement_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![replacement],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if replacement_active == 0 {
        return Err("Replacement bill type must exist and be active.".into());
    }
    let source_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![code],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if source_active == 0 {
        return Err(format!("Bill type '{}' is not active.", code));
    }
    let bill_ids = {
        let mut stmt = tx
            .prepare("SELECT bill_id FROM bills WHERE bill_type = ?1 ORDER BY bill_id")
            .map_err(|error| error.to_string())?;
        let rows = stmt
            .query_map(params![code], |row| row.get::<_, i64>(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rows
    };
    let before_details = bill_ids
        .iter()
        .map(|bill_id| get_bill_detail(&tx, *bill_id))
        .collect::<Result<Vec<_>, _>>()?;
    let moved = tx
        .execute(
            "UPDATE bills SET bill_type = ?1 WHERE bill_type = ?2",
            params![replacement, code],
        )
        .map_err(|e| format!("Failed reassigning existing bills: {}", e))?;
    for before in &before_details {
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_type_deactivation_reassigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }
    tx.execute(
        "UPDATE bill_types SET active = 0, updated_at = datetime('now', 'localtime') WHERE code = ?1",
        params![code],
    )
    .map_err(|e| format!("Failed deactivating bill type: {}", e))?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_type_deactivated', ?1, ?2)",
        params![
            code,
            format!("Reassigned {} bill(s) to {}", moved, replacement)
        ],
    )
    .map_err(|e| format!("Failed recording bill type reassignment: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(moved)
}

pub fn reassign_selected_bill_types(
    conn: &mut Connection,
    bill_ids: &[i64],
    expected_source_code: &str,
    target_code: &str,
) -> Result<usize, String> {
    let source = expected_source_code.trim().to_ascii_uppercase();
    let target = target_code.trim().to_ascii_uppercase();
    if bill_ids.is_empty() {
        return Err("Select at least one bill to reassign.".into());
    }
    if bill_ids.len() > 5000 {
        return Err("A single bill-type change is limited to 5,000 bills.".into());
    }
    if source.is_empty() || target.is_empty() || source == target {
        return Err("Choose different source and target bill types.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = bill_ids.iter().copied().collect();
    if unique_ids.len() != bill_ids.len() || unique_ids.iter().any(|bill_id| *bill_id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let tx = conn.transaction().map_err(|error| error.to_string())?;
    let target_active: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![target],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if target_active == 0 {
        return Err(format!("Target bill type '{}' is not active.", target));
    }

    let mut before_details = Vec::with_capacity(bill_ids.len());
    for bill_id in bill_ids {
        let detail = get_bill_detail(&tx, *bill_id)?;
        if detail.bill_type != source {
            return Err(format!(
                "Bill '{}' is currently type '{}', not '{}'; no bills were changed.",
                detail.bill_no, detail.bill_type, source
            ));
        }
        before_details.push(detail);
    }

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let target_uses_status = supports_bill_and_file_status(&target);
    for before in &before_details {
        let (next_bs, next_fs, next_bs_ts, next_fs_ts) = if target_uses_status {
            let bs = if before.bill_status.trim().is_empty() {
                "Prepared".to_string()
            } else {
                before.bill_status.clone()
            };
            let fs = if before.file_prep_status.trim().is_empty() {
                "Pending".to_string()
            } else {
                before.file_prep_status.clone()
            };
            let b_ts = if before.bill_status_updated_at.trim().is_empty() {
                now_ts.clone()
            } else {
                before.bill_status_updated_at.clone()
            };
            let f_ts = if before.file_prep_status_updated_at.trim().is_empty() {
                now_ts.clone()
            } else {
                before.file_prep_status_updated_at.clone()
            };
            (bs, fs, b_ts, f_ts)
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
        tx.execute(
            "UPDATE bills SET
                bill_type = ?1,
                bill_status = ?2,
                file_prep_status = ?3,
                bill_status_updated_at = ?4,
                file_prep_status_updated_at = ?5
             WHERE bill_id = ?6",
            params![target, next_bs, next_fs, next_bs_ts, next_fs_ts, before.bill_id],
        )
        .map_err(|error| {
            format!(
                "Failed changing bill type for '{}': {}",
                before.bill_no, error
            )
        })?;
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_type_reassigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(before_details.len())
}

pub fn delete_inactive_bill_type(conn: &mut Connection, code: &str) -> Result<(), String> {
    let code = code.trim().to_ascii_uppercase();
    if code.is_empty() {
        return Err("Bill type code is required.".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let active: Option<i64> = tx
        .query_row(
            "SELECT active FROM bill_types WHERE code = ?1",
            params![code],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(active_flag) = active else {
        return Err(format!("Bill type '{}' was not found.", code));
    };
    if active_flag != 0 {
        return Err(format!(
            "Bill type '{}' is still active. Deactivate & Reassign it before deleting.",
            code
        ));
    }
    let ref_bills: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_type = ?1",
            params![code],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if ref_bills > 0 {
        return Err(format!(
            "Cannot delete '{}': {} existing bill(s) still reference this type.",
            code, ref_bills
        ));
    }
    tx.execute("DELETE FROM bill_types WHERE code = ?1", params![code])
        .map_err(|e| format!("Failed deleting bill type '{}': {}", code, e))?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_type_deleted', ?1, 'Deleted inactive bill type permanently')",
        params![code],
    )
    .map_err(|e| format!("Failed logging bill type deletion: {}", e))?;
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
    let bytes =
        std::fs::read(&temp_db).map_err(|e| format!("Failed reading portable backup file: {}", e));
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
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "Failed creating auto-backup folder '{}': {}",
            dir.display(),
            e
        )
    })?;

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
    // Verify integrity of the backup before rotating it into place
    if let Ok(check_conn) = Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        let integrity: String = check_conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .unwrap_or_else(|_| "error".to_string());
        if !integrity.eq_ignore_ascii_case("ok") {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Auto-backup integrity check failed: {}", integrity));
        }
    }
    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp, &dest)
        .map_err(|e| format!("Failed finalizing auto-backup '{}': {}", dest.display(), e))?;
    let _ = record_backup_today(conn);

    // Retention pruning: keep only the newest `backup_keep_count` daily backup files
    let keep = settings.backup_keep_count.clamp(1, 365);
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut backups: Vec<(String, std::path::PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("wbifms_backup_") && name.ends_with(".db") {
                    Some((name, e.path()))
                } else {
                    None
                }
            })
            .collect();
        backups.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, old_path) in backups.into_iter().skip(keep) {
            let _ = std::fs::remove_file(old_path);
        }
    }

    Ok(Some(dest.display().to_string()))
}

pub fn validate_backup_sqlite(path: &Path) -> Result<(i64, i64, i64), String> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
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
            return Err(format!(
                "Uploaded .db is missing required table '{}'.",
                name
            ));
        }
        conn.query_row(&format!("SELECT COUNT(*) FROM {}", name), [], |r| r.get(0))
            .map_err(|e| e.to_string())
    };

    let hoas = check_table("hoa_master")?;
    let allotments = check_table("allotments")?;
    let bills = check_table("bills")?;
    Ok((hoas, allotments, bills))
}

pub fn delete_all_data_with_backup(
    conn: &mut Connection,
    db_path: &Path,
) -> Result<DeleteAllDataResult, String> {
    let bytes = export_portable_backup_bytes(conn)?;
    let settings = get_settings(conn)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S");
    let filename = format!("wbifms_pre_delete_{}.db", stamp);

    let backup_dir = if !settings.auto_backup_dir.trim().is_empty() {
        Path::new(settings.auto_backup_dir.trim()).to_path_buf()
    } else if let Some(parent) = db_path.parent() {
        parent.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    std::fs::create_dir_all(&backup_dir).map_err(|e| {
        format!(
            "Failed creating backup folder '{}': {}",
            backup_dir.display(),
            e
        )
    })?;
    let backup_path = backup_dir.join(&filename);
    std::fs::write(&backup_path, &bytes).map_err(|e| {
        format!(
            "Failed saving backup file '{}' before deleting data: {}",
            backup_path.display(),
            e
        )
    })?;

    // If auto_backup_dir was used, also save a safety copy beside wbifms.db when possible
    if !settings.auto_backup_dir.trim().is_empty() {
        if let Some(parent) = db_path.parent() {
            if parent != backup_dir {
                let _ = std::fs::write(parent.join(&filename), &bytes);
            }
        }
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch(
        "
        DELETE FROM bill_audit_history;
        DELETE FROM audit_events;
        DELETE FROM bill_allotment_map;
        DELETE FROM bill_ftos;
        DELETE FROM beneficiaries;
        DELETE FROM bills;
        DELETE FROM allotments;
        DELETE FROM hoa_master;
        DELETE FROM financial_years;
        ",
    )
    .map_err(|e| format!("Failed clearing database records: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;

    let backup_str = backup_path.display().to_string();
    Ok(DeleteAllDataResult {
        backup_path: backup_str.clone(),
        message: format!(
            "All allotments, bills, beneficiaries, HOAs, and custom financial years were deleted. Backup saved at: {}",
            backup_str
        ),
    })
}

fn canonicalize_financial_year(raw_fy: &str) -> Result<String, String> {
    let trimmed = raw_fy.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 2 || parts[0].len() != 4 || parts[1].len() != 4 {
        return Err("Financial year must be in YYYY-YYYY format (for example, 2027-2028).".into());
    }
    let y1: i32 = parts[0]
        .parse()
        .map_err(|_| "Financial year must start with a 4-digit year.".to_string())?;
    let y2: i32 = parts[1]
        .parse()
        .map_err(|_| "Financial year must end with a 4-digit year.".to_string())?;
    if y2 != y1 + 1 {
        return Err(format!(
            "Invalid financial year '{}': second year must be {}.",
            trimmed,
            y1 + 1
        ));
    }
    Ok(format!("{}-{}", y1, y2))
}

pub fn create_financial_year(conn: &Connection, raw_fy: &str) -> Result<String, String> {
    let canonical = canonicalize_financial_year(raw_fy)?;
    conn.execute(
        "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
        params![canonical],
    )
    .map_err(|e| format!("Failed creating financial year '{}': {}", canonical, e))?;
    Ok(canonical)
}

/// Renames a financial year across `financial_years`, `bills`, `allotments`,
/// `bill_audit_history`, and `app_settings.default_fy`.
pub fn update_financial_year(
    conn: &mut Connection,
    old_fy: &str,
    new_fy: &str,
) -> Result<String, String> {
    let old_trimmed = old_fy.trim();
    if old_trimmed.is_empty() || old_trimmed.eq_ignore_ascii_case("ALL") {
        return Err("Select a valid financial year to edit.".into());
    }
    let new_canonical = canonicalize_financial_year(new_fy)?;
    if old_trimmed == new_canonical {
        conn.execute(
            "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
            params![new_canonical],
        )
        .map_err(|e| e.to_string())?;
        return Ok(new_canonical);
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let collision_bill: Option<String> = tx
        .query_row(
            "SELECT b1.bill_no
             FROM bills b1
             JOIN bills b2 ON b1.bill_no = b2.bill_no
             WHERE b1.financial_year = ?1 AND b2.financial_year = ?2
             LIMIT 1",
            params![old_trimmed, new_canonical],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(bill_no) = collision_bill {
        return Err(format!(
            "Cannot rename FY '{}' to '{}': bill number '{}' already exists in {}.",
            old_trimmed, new_canonical, bill_no, new_canonical
        ));
    }

    tx.execute(
        "INSERT OR IGNORE INTO financial_years (financial_year) VALUES (?1)",
        params![new_canonical],
    )
    .map_err(|e| format!("Failed creating target financial year '{}': {}", new_canonical, e))?;

    tx.execute(
        "DELETE FROM financial_years WHERE financial_year = ?1",
        params![old_trimmed],
    )
    .map_err(|e| format!("Failed removing old financial year '{}': {}", old_trimmed, e))?;

    let moved_bills = tx
        .execute(
            "UPDATE bills SET financial_year = ?1 WHERE financial_year = ?2",
            params![new_canonical, old_trimmed],
        )
        .map_err(|e| format!("Failed updating bills financial year: {}", e))?;

    let moved_allotments = tx
        .execute(
            "UPDATE allotments SET financial_year = ?1 WHERE financial_year = ?2",
            params![new_canonical, old_trimmed],
        )
        .map_err(|e| format!("Failed updating allotments financial year: {}", e))?;

    tx.execute(
        "UPDATE bill_audit_history SET financial_year = ?1 WHERE financial_year = ?2",
        params![new_canonical, old_trimmed],
    )
    .map_err(|e| format!("Failed updating bill audit history financial year: {}", e))?;

    tx.execute(
        "UPDATE app_settings SET value = ?1 WHERE key = 'default_fy' AND value = ?2",
        params![new_canonical, old_trimmed],
    )
    .map_err(|e| format!("Failed updating default financial year setting: {}", e))?;

    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('financial_year_updated', ?1, ?2)",
        params![
            new_canonical,
            format!(
                "Renamed FY '{}' to '{}' ({} bill(s), {} allotment(s))",
                old_trimmed, new_canonical, moved_bills, moved_allotments
            )
        ],
    )
    .map_err(|e| format!("Failed logging financial year edit: {}", e))?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(new_canonical)
}

/// Deletes a financial year only if it contains no bills (and no allotments or current system FY).
pub fn delete_financial_year(conn: &mut Connection, raw_fy: &str) -> Result<(), String> {
    let target = raw_fy.trim();
    if target.is_empty() || target.eq_ignore_ascii_case("ALL") {
        return Err("Select a valid financial year to delete.".into());
    }
    if target == current_indian_fy() {
        return Err(format!(
            "Cannot delete the active system Financial Year '{}'.",
            target
        ));
    }

    let bill_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE financial_year = ?1",
            params![target],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if bill_count > 0 {
        return Err(format!(
            "Cannot delete Financial Year '{}': {} bill(s) exist in it. Financial years with bill data can only be edited.",
            target, bill_count
        ));
    }

    let allotment_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM allotments WHERE financial_year = ?1",
            params![target],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if allotment_count > 0 {
        return Err(format!(
            "Cannot delete Financial Year '{}': {} allotment record(s) still reference it. Edit it instead or clear those allotments first.",
            target, allotment_count
        ));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let affected = tx
        .execute(
            "DELETE FROM financial_years WHERE financial_year = ?1",
            params![target],
        )
        .map_err(|e| format!("Failed deleting financial year '{}': {}", target, e))?;
    if affected == 0 {
        return Err(format!("Financial Year '{}' was not found.", target));
    }

    let fallback_fy = current_indian_fy();
    tx.execute(
        "UPDATE app_settings SET value = ?1 WHERE key = 'default_fy' AND value = ?2",
        params![fallback_fy, target],
    )
    .map_err(|e| format!("Failed resetting default_fy setting: {}", e))?;

    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('financial_year_deleted', ?1, 'Deleted unused financial year (0 bills)')",
        params![target],
    )
    .map_err(|e| format!("Failed logging financial year deletion: {}", e))?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_financial_years(conn: &Connection) -> Result<Vec<String>, String> {
    let current_fy = current_indian_fy();
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT financial_year FROM (
                SELECT financial_year FROM financial_years
                UNION
                SELECT financial_year FROM allotments
                UNION
                SELECT financial_year FROM bills
                UNION
                SELECT ?1 AS financial_year
            ) WHERE TRIM(financial_year) != ''
            ORDER BY financial_year DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![current_fy], |row| row.get::<_, String>(0))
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
                let allot_type = normalize_allotment_type(&rec.allotment_type)?;
                tx.execute(
                    "INSERT INTO allotments (
                        allotment_key, wbifms_allotment_id, hoa_accounting,
                        financial_year, allotment_date, memo_no, agency_name, remarks,
                        allotment_type, allotted_amount, withdrawal
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        rec.allotment_key,
                        rec.wbifms_allotment_id,
                        accounting,
                        rec.financial_year,
                        rec.allotment_date,
                        rec.memo_no,
                        rec.agency_name,
                        rec.remarks.trim(),
                        allot_type,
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
                if same_amt && same_wd && old_memo == rec.memo_no && old_date == rec.allotment_date
                {
                    unchanged_count += 1;
                } else {
                    tx.execute(
                        "UPDATE allotments
                         SET allotted_amount = ?1,
                             withdrawal = ?2,
                             memo_no = ?3,
                             allotment_date = ?4,
                             financial_year = ?5,
                             agency_name = CASE WHEN ?6 != '' THEN ?6 ELSE agency_name END,
                             imported_at = datetime('now', 'localtime')
                         WHERE allotment_key = ?7",
                        params![
                            rec.allotted_amount,
                            rec.withdrawal,
                            rec.memo_no,
                            rec.allotment_date,
                            rec.financial_year,
                            rec.agency_name,
                            rec.allotment_key
                        ],
                    )
                    .map_err(|e| {
                        format!("Failed updating allotment {}: {}", rec.allotment_key, e)
                    })?;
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

/// Inserts only NEW sanctions/allotments (used by daily WBJIT Excel uploads so existing sanctions are never overwritten or duplicated).
pub fn insert_new_allotments_only(
    conn: &mut Connection,
    records: &[ParsedAllotmentRow],
    warnings: Vec<String>,
) -> Result<AllotmentImportSummary, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let mut inserted_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut new_allotments = Vec::new();

    for rec in records {
        let accounting = sanitize_hoa(&rec.hoa_accounting);
        let raw_hoa = if rec.hoa_wbifms_raw.trim().is_empty() {
            accounting.clone()
        } else {
            rec.hoa_wbifms_raw.trim().to_string()
        };

        tx.execute(
            "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
             VALUES (?1, ?2, '')",
            params![accounting, raw_hoa],
        )
        .map_err(|e| format!("HOA master insert failed for {}: {}", accounting, e))?;

        let exists: Option<String> = tx
            .query_row(
                "SELECT allotment_key FROM allotments WHERE allotment_key = ?1",
                params![rec.allotment_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        if exists.is_some() {
            unchanged_count += 1;
            continue;
        }

        let allot_type = normalize_allotment_type(&rec.allotment_type)?;
        tx.execute(
            "INSERT INTO allotments (
                allotment_key, wbifms_allotment_id, hoa_accounting,
                financial_year, allotment_date, memo_no, agency_name, remarks,
                allotment_type, allotted_amount, withdrawal
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                rec.allotment_key,
                rec.wbifms_allotment_id,
                accounting,
                rec.financial_year,
                rec.allotment_date,
                rec.memo_no,
                rec.agency_name,
                rec.remarks.trim(),
                allot_type,
                rec.allotted_amount,
                rec.withdrawal
            ],
        )
        .map_err(|e| {
            format!(
                "Failed inserting WBJIT allotment {}: {}",
                rec.allotment_key, e
            )
        })?;
        inserted_count += 1;
        new_allotments.push(rec.clone());
    }

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AllotmentImportSummary {
        inserted_count,
        updated_count: 0,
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
    let allot_type = normalize_allotment_type(&input.allotment_type)?;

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
            financial_year, allotment_date, memo_no, agency_name, remarks,
            allotment_type, allotted_amount, withdrawal
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(allotment_key) DO UPDATE SET
            financial_year = excluded.financial_year,
            allotment_date = excluded.allotment_date,
            memo_no = excluded.memo_no,
            agency_name = CASE WHEN excluded.agency_name != '' THEN excluded.agency_name ELSE allotments.agency_name END,
            remarks = CASE WHEN excluded.remarks != '' THEN excluded.remarks ELSE allotments.remarks END,
            allotment_type = CASE WHEN excluded.allotment_type != '' THEN excluded.allotment_type ELSE allotments.allotment_type END,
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
            input.agency_name.trim(),
            input.remarks.trim(),
            allot_type,
            input.allotted_amount,
            input.withdrawal
        ],
    )
    .map_err(|e| format!("Failed saving allotment: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    let saved = get_allotment_by_key(conn, &key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &saved.allotment_key,
        &saved.wbifms_allotment_id,
        "MANUAL_UPSERT",
        &format!("Saved manual allotment ₹{:.2} ({})", saved.allotted_amount, saved.hoa_accounting),
        None,
        serde_json::to_string(&saved).ok(),
    );
    Ok(saved)
}

fn get_allotment_by_key(conn: &Connection, key: &str) -> Result<AllotmentRecord, String> {
    conn.query_row(
        "SELECT v.allotment_key, v.wbifms_allotment_id, v.hoa_accounting, v.hoa_description,
                v.financial_year, v.allotment_date, v.memo_no, v.agency_name, v.remarks,
                v.allotment_type, v.allotted_amount, v.withdrawal, v.net_allotted, v.total_billed,
                v.remaining_balance, v.imported_at,
                COALESCE(p.original_filename, ''), COALESCE(p.size_bytes, 0),
                COALESCE(p.uploaded_at, '')
         FROM v_allotment_balances v
         LEFT JOIN allotment_pdfs p ON p.allotment_key = v.allotment_key
         WHERE v.allotment_key = ?1",
        params![key],
        |row| {
            let pdf_filename: String = row.get(16)?;
            Ok(AllotmentRecord {
                allotment_key: row.get(0)?,
                wbifms_allotment_id: row.get(1)?,
                hoa_accounting: row.get(2)?,
                hoa_description: row.get(3)?,
                financial_year: row.get(4)?,
                allotment_date: row.get(5)?,
                memo_no: row.get(6)?,
                agency_name: row.get(7)?,
                remarks: row.get(8)?,
                allotment_type: row.get(9)?,
                allotted_amount: row.get(10)?,
                withdrawal: row.get(11)?,
                net_allotted: row.get(12)?,
                total_billed: row.get(13)?,
                remaining_balance: row.get(14)?,
                imported_at: row.get(15)?,
                has_pdf: !pdf_filename.is_empty(),
                pdf_filename,
                pdf_size_bytes: row.get(17)?,
                pdf_uploaded_at: row.get(18)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn allotment_pdfs_dir(db_path: &Path) -> std::path::PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("allotment_pdfs")
}

fn sanitize_allotment_pdf_filename(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 8);
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("allotment");
    }
    format!("{}.pdf", out)
}

pub fn save_allotment_pdf(
    conn: &mut Connection,
    db_path: &Path,
    allotment_key: &str,
    original_filename: &str,
    bytes: &[u8],
) -> Result<AllotmentRecord, String> {
    let key = allotment_key.trim();
    if key.is_empty() {
        return Err("Allotment key is required.".into());
    }
    if !bytes.starts_with(b"%PDF") {
        return Err("Uploaded file is not a valid PDF document (%PDF header missing).".into());
    }
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM allotments WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists == 0 {
        return Err(format!("Allotment '{}' does not exist.", key));
    }

    let dir = allotment_pdfs_dir(db_path);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed creating allotment PDFs folder: {}", e))?;

    let prev_stored: Option<String> = conn
        .query_row(
            "SELECT stored_filename FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(old_name) = prev_stored {
        let old_path = dir.join(old_name);
        if old_path.is_file() {
            let _ = std::fs::remove_file(old_path);
        }
    }

    let stored_filename = sanitize_allotment_pdf_filename(key);
    let dest = dir.join(&stored_filename);
    std::fs::write(&dest, bytes)
        .map_err(|e| format!("Failed saving PDF '{}': {}", dest.display(), e))?;

    let orig = if original_filename.trim().is_empty() {
        stored_filename.clone()
    } else {
        original_filename.trim().to_string()
    };
    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    conn.execute(
        "INSERT INTO allotment_pdfs (allotment_key, original_filename, stored_filename, size_bytes, uploaded_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(allotment_key) DO UPDATE SET
            original_filename = excluded.original_filename,
            stored_filename = excluded.stored_filename,
            size_bytes = excluded.size_bytes,
            uploaded_at = excluded.uploaded_at",
        params![key, orig, stored_filename, bytes.len() as i64, now_ts],
    )
    .map_err(|e| format!("Failed recording allotment PDF metadata: {}", e))?;

    let saved = get_allotment_by_key(conn, key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &saved.allotment_key,
        &saved.wbifms_allotment_id,
        "PDF_ATTACHED",
        &format!("Attached PDF '{}'", orig),
        None,
        serde_json::to_string(&saved).ok(),
    );
    Ok(saved)
}

pub fn get_allotment_pdf_bytes(
    conn: &Connection,
    db_path: &Path,
    allotment_key: &str,
) -> Result<(String, Vec<u8>), String> {
    let key = allotment_key.trim();
    let (orig, stored): (String, String) = conn
        .query_row(
            "SELECT original_filename, stored_filename
             FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| format!("No PDF is attached to allotment '{}'.", key))?;
    let path = allotment_pdfs_dir(db_path).join(&stored);
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Stored PDF file '{}' not found on disk: {}", stored, e))?;
    let dl_name = if orig.trim().is_empty() {
        stored
    } else {
        orig
    };
    Ok((dl_name, bytes))
}

pub fn delete_allotment_pdf(
    conn: &mut Connection,
    db_path: &Path,
    allotment_key: &str,
) -> Result<AllotmentRecord, String> {
    let key = allotment_key.trim();
    let stored: Option<String> = conn
        .query_row(
            "SELECT stored_filename FROM allotment_pdfs WHERE allotment_key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let before_allot = get_allotment_by_key(conn, key).ok();
    conn.execute(
        "DELETE FROM allotment_pdfs WHERE allotment_key = ?1",
        params![key],
    )
    .map_err(|e| format!("Failed deleting allotment PDF record: {}", e))?;
    if let Some(name) = stored {
        let path = allotment_pdfs_dir(db_path).join(name);
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }
    let after_allot = get_allotment_by_key(conn, key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &after_allot.allotment_key,
        &after_allot.wbifms_allotment_id,
        "PDF_DELETED",
        "Removed attached PDF order",
        before_allot.as_ref().and_then(|a| serde_json::to_string(a).ok()),
        serde_json::to_string(&after_allot).ok(),
    );
    Ok(after_allot)
}

pub fn list_allotment_pdfs(conn: &Connection) -> Result<Vec<AllotmentPdfMeta>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT allotment_key, original_filename, stored_filename, size_bytes, uploaded_at
             FROM allotment_pdfs
             ORDER BY allotment_key ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(AllotmentPdfMeta {
                allotment_key: r.get(0)?,
                original_filename: r.get(1)?,
                stored_filename: r.get(2)?,
                size_bytes: r.get(3)?,
                uploaded_at: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn update_allotment(
    conn: &mut Connection,
    req: &UpdateAllotmentRequest,
) -> Result<AllotmentRecord, String> {
    let old_key = req.original_allotment_key.trim();
    if old_key.is_empty() {
        return Err("Original allotment key is required.".to_string());
    }
    let id = req.wbifms_allotment_id.trim();
    if id.is_empty() {
        return Err("Allotment / Sanction ID is required.".to_string());
    }
    let accounting = sanitize_hoa(&req.hoa_accounting);
    if accounting.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    let fy = req.financial_year.trim();
    if fy.is_empty() {
        return Err("Financial year is required.".to_string());
    }
    if !req.allotted_amount.is_finite()
        || req.allotted_amount < 0.0
        || !req.withdrawal.is_finite()
        || req.withdrawal < 0.0
    {
        return Err("Allotted and withdrawal amounts must be finite and non-negative.".to_string());
    }

    let existing = get_allotment_by_key(conn, old_key)
        .map_err(|_| format!("Allotment '{}' not found.", old_key))?;

    let new_key = if existing.hoa_accounting == accounting
        && existing.wbifms_allotment_id == id
    {
        old_key.to_string()
    } else {
        format!("{}|{}", accounting, id)
    };

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;

    if new_key != old_key {
        let collision: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM allotments WHERE allotment_key = ?1",
                params![new_key],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if collision > 0 {
            return Err(format!(
                "Another allotment already exists with key '{}'.",
                new_key
            ));
        }
    }

    tx.execute(
        "INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, ?2)
         ON CONFLICT(hoa_accounting) DO UPDATE SET
            description = CASE WHEN ?2 != '' THEN ?2 ELSE hoa_master.description END",
        params![
            accounting,
            req.hoa_description.as_deref().unwrap_or("").trim()
        ],
    )
    .map_err(|e| format!("Failed updating HOA master '{}': {}", accounting, e))?;

    let allot_type = normalize_allotment_type(&req.allotment_type)?;

    tx.execute(
        "UPDATE allotments
         SET allotment_key = ?1,
             wbifms_allotment_id = ?2,
             hoa_accounting = ?3,
             financial_year = ?4,
             allotment_date = ?5,
             memo_no = ?6,
             agency_name = ?7,
             remarks = ?8,
             allotment_type = ?9,
             allotted_amount = ?10,
             withdrawal = ?11
         WHERE allotment_key = ?12",
        params![
            new_key,
            id,
            accounting,
            fy,
            req.allotment_date.trim(),
            req.memo_no.trim(),
            req.agency_name.trim(),
            req.remarks.trim(),
            allot_type,
            round_money(req.allotted_amount),
            round_money(req.withdrawal),
            old_key
        ],
    )
    .map_err(|e| format!("Failed updating allotment '{}': {}", old_key, e))?;

    if new_key != old_key {
        tx.execute(
            "UPDATE bill_allotment_map SET allotment_key = ?1 WHERE allotment_key = ?2",
            params![new_key, old_key],
        )
        .map_err(|e| format!("Failed updating linked bill charges: {}", e))?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    let updated = get_allotment_by_key(conn, &new_key)?;
    crate::accounting::insert_allotment_audit_history(
        conn,
        &updated.allotment_key,
        &updated.wbifms_allotment_id,
        "UPDATED",
        &format!(
            "Updated allotment (₹{:.2} -> ₹{:.2}, withdrawal ₹{:.2} -> ₹{:.2})",
            existing.allotted_amount, updated.allotted_amount, existing.withdrawal, updated.withdrawal
        ),
        serde_json::to_string(&existing).ok(),
        serde_json::to_string(&updated).ok(),
    );
    Ok(updated)
}

pub fn list_allotments(
    conn: &Connection,
    financial_year: Option<&str>,
    hoa_accounting: Option<&str>,
) -> Result<Vec<AllotmentRecord>, String> {
    let mut sql = String::from(
        "SELECT v.allotment_key, v.wbifms_allotment_id, v.hoa_accounting, v.hoa_description,
                v.financial_year, v.allotment_date, v.memo_no, v.agency_name, v.remarks,
                v.allotment_type, v.allotted_amount, v.withdrawal, v.net_allotted, v.total_billed,
                v.remaining_balance, v.imported_at,
                COALESCE(p.original_filename, ''), COALESCE(p.size_bytes, 0),
                COALESCE(p.uploaded_at, '')
         FROM v_allotment_balances v
         LEFT JOIN allotment_pdfs p ON p.allotment_key = v.allotment_key
         WHERE 1=1",
    );
    let mut bind_vals: Vec<String> = Vec::new();
    if let Some(fy) = financial_year {
        if !fy.trim().is_empty() && fy != "ALL" {
            bind_vals.push(fy.trim().to_string());
            sql.push_str(&format!(" AND v.financial_year = ?{}", bind_vals.len()));
        }
    }
    if let Some(hoa) = hoa_accounting {
        if !hoa.trim().is_empty() {
            bind_vals.push(sanitize_hoa(hoa));
            sql.push_str(&format!(" AND v.hoa_accounting = ?{}", bind_vals.len()));
        }
    }
    sql.push_str(" ORDER BY v.imported_at DESC, v.allotment_date DESC, v.wbifms_allotment_id ASC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let params_ref: Vec<&dyn rusqlite::ToSql> = bind_vals
        .iter()
        .map(|s| s as &dyn rusqlite::ToSql)
        .collect();

    let rows = stmt
        .query_map(params_ref.as_slice(), |row| {
            let pdf_filename: String = row.get(16)?;
            Ok(AllotmentRecord {
                allotment_key: row.get(0)?,
                wbifms_allotment_id: row.get(1)?,
                hoa_accounting: row.get(2)?,
                hoa_description: row.get(3)?,
                financial_year: row.get(4)?,
                allotment_date: row.get(5)?,
                memo_no: row.get(6)?,
                agency_name: row.get(7)?,
                remarks: row.get(8)?,
                allotment_type: row.get(9)?,
                allotted_amount: row.get(10)?,
                withdrawal: row.get(11)?,
                net_allotted: row.get(12)?,
                total_billed: row.get(13)?,
                remaining_balance: row.get(14)?,
                imported_at: row.get(15)?,
                has_pdf: !pdf_filename.is_empty(),
                pdf_filename,
                pdf_size_bytes: row.get(17)?,
                pdf_uploaded_at: row.get(18)?,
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
        conn.query_row("SELECT COUNT(*) FROM bills WHERE COALESCE(is_rejected, 0) = 0", [], |r| r.get(0))
            .unwrap_or(0)
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM bills WHERE COALESCE(is_rejected, 0) = 0 AND financial_year = ?1",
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
    let vbgramg_bill_type = normalize_vbgramg_bill_type(&req.vbgramg_bill_type)?;
    let (deduction_mode, clean_ftos, effective_deds) =
        resolve_ftos_and_deductions(req, &vbgramg_bill_type)?;
    let mut normalized_req = req.clone();
    normalized_req.it_deduction = effective_deds[0];
    normalized_req.cess_deduction = effective_deds[1];
    normalized_req.cgst_deduction = effective_deds[2];
    normalized_req.sgst_deduction = effective_deds[3];
    normalized_req.sd_deduction = effective_deds[4];
    validate_bill_amounts(&normalized_req)?;
    let hoa = sanitize_hoa(&req.hoa_accounting);
    if hoa.is_empty() {
        return Err("Head of Account is required.".to_string());
    }
    if req.beneficiaries.is_empty() && !(req.gross_amount_override.is_finite() && req.gross_amount_override > 0.0) {
        return Err("At least one beneficiary / description row is required.".to_string());
    }

    // Exact integer paise checks to eliminate floating point drift
    let ben_total_paise: i64 = if req.beneficiaries.is_empty() {
        (req.gross_amount_override * 100.0).round() as i64
    } else {
        req.beneficiaries
            .iter()
            .map(|b| (b.amount * 100.0).round() as i64)
            .sum()
    };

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
    let active_type: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![bill_type],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if active_type == 0 {
        return Err(format!(
            "Bill type '{}' does not exist or is inactive.",
            bill_type
        ));
    }

    // Ensure HOA exists in hoa_master before inserting bill FK
    tx.execute(
        "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, '')",
        params![hoa],
    )
    .map_err(|e| format!("Failed registering HOA '{}': {}", hoa, e))?;

    // A bill number may be reused in another financial year, but not within the same year.
    let exists: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills WHERE bill_no = ?1 AND financial_year = ?2",
            params![bill_no, req.financial_year.trim()],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Err(format!(
            "Bill No '{}' already exists for financial year '{}'.",
            bill_no,
            req.financial_year.trim()
        ));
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

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let uses_status = supports_bill_and_file_status(&bill_type);
    let (bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at) =
        if uses_status {
            (
                normalize_bill_status(&req.bill_status)?,
                normalize_file_prep_status(&req.file_prep_status)?,
                now_ts.clone(),
                now_ts,
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
    let gross_override = if req.beneficiaries.is_empty() {
        round_money(req.gross_amount_override.max(0.0))
    } else {
        0.0
    };
    let clean_bts: Vec<(f64, String)> = req
        .by_transfers
        .iter()
        .filter(|b| b.amount.is_finite() && b.amount > 0.0)
        .map(|b| (round_money(b.amount), b.transfer_to.trim().to_string()))
        .collect();
    let by_transfer = if !clean_bts.is_empty() {
        round_money(clean_bts.iter().map(|(a, _)| *a).sum())
    } else {
        round_money(req.by_transfer.max(0.0))
    };
    // Insert bill header
    tx.execute(
        "INSERT INTO bills (
            bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
            hoa_accounting, financial_year, purpose_text, gp_name, vbgramg_bill_type,
            deduction_mode, bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at,
            it_deduction, cess_deduction, cgst_deduction, sgst_deduction, sd_deduction,
            by_transfer, gross_amount_override
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
        params![
            bill_no,
            req.bill_date.trim(),
            bill_type,
            req.sanction_order_no.trim(),
            req.sanction_date.trim(),
            hoa,
            req.financial_year.trim(),
            req.purpose_text.trim(),
            req.gp_name.trim(),
            vbgramg_bill_type,
            deduction_mode,
            bill_status,
            file_prep_status,
            bill_status_updated_at,
            file_prep_status_updated_at,
            effective_deds[0],
            effective_deds[1],
            effective_deds[2],
            effective_deds[3],
            effective_deds[4],
            by_transfer,
            gross_override
        ],
    )
    .map_err(|e| format!("Failed creating bill: {}", e))?;
    let bill_id = tx.last_insert_rowid();

    // Insert multiple By Transfer entries when supplied
    for (bt_amt, bt_to) in &clean_bts {
        tx.execute(
            "INSERT INTO bill_by_transfers (bill_id, amount, transfer_to) VALUES (?1, ?2, ?3)",
            params![bill_id, bt_amt, bt_to],
        )
        .map_err(|e| format!("Failed inserting By Transfer entry: {}", e))?;
    }

    // Insert FTOs
    for f in &clean_ftos {
        tx.execute(
            "INSERT INTO bill_ftos (
                bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                cgst_deduction, sgst_deduction, sd_deduction
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                bill_id,
                f.fto_no,
                f.fto_amount,
                f.it_deduction,
                f.cess_deduction,
                f.cgst_deduction,
                f.sgst_deduction,
                f.sd_deduction
            ],
        )
        .map_err(|e| format!("Failed inserting FTO {}: {}", f.fto_no, e))?;
    }

    // Insert beneficiaries
    for b in &req.beneficiaries {
        if b.beneficiary_name.trim().is_empty() {
            return Err("Beneficiary name cannot be blank.".to_string());
        }
        tx.execute(
            "INSERT INTO beneficiaries (
                bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                bill_id,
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
            "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                bill_id,
                bill_no,
                c.allotment_key.trim(),
                (c.amount_charged * 100.0).round() / 100.0
            ],
        )
        .map_err(|e| format!("Failed linking allotment {}: {}", c.allotment_key, e))?;
    }

    let created_detail = get_bill_detail(&tx, bill_id)?;
    insert_bill_audit_history(
        &tx,
        "bill_created",
        current_audit_actor(),
        None,
        Some(&created_detail),
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(created_detail)
}

fn round_money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) fn current_audit_actor() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Local user".to_string())
}

pub(crate) fn insert_bill_audit_history(
    conn: &Connection,
    action: &str,
    actor: String,
    before: Option<&BillDetail>,
    after: Option<&BillDetail>,
) -> Result<(), String> {
    let subject = after
        .or(before)
        .ok_or("Bill history needs a bill snapshot.")?;
    conn.execute(
        "INSERT INTO bill_audit_history (
            bill_id, bill_no, financial_year, action, actor, before_json, after_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            subject.bill_id,
            subject.bill_no,
            subject.financial_year,
            action,
            actor,
            before
                .map(serde_json::to_string)
                .transpose()
                .map_err(|error| error.to_string())?,
            after
                .map(serde_json::to_string)
                .transpose()
                .map_err(|error| error.to_string())?
        ],
    )
    .map_err(|error| format!("Failed recording bill audit history: {}", error))?;
    Ok(())
}

pub fn list_bill_audit_history(
    conn: &Connection,
    bill_id: i64,
) -> Result<Vec<BillAuditEvent>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, bill_id, bill_no, financial_year, action, actor,
                    before_json, after_json, created_at, undone_at
             FROM bill_audit_history
             WHERE bill_id = ?1
             ORDER BY created_at DESC, id DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![bill_id], |row| {
            let before: Option<String> = row.get(6)?;
            let after: Option<String> = row.get(7)?;
            let parse = |json: Option<String>| -> rusqlite::Result<Option<BillDetail>> {
                json.map(|value| {
                    serde_json::from_str(&value).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            value.len(),
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                })
                .transpose()
            };
            Ok(BillAuditEvent {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                bill_no: row.get(2)?,
                financial_year: row.get(3)?,
                action: row.get(4)?,
                actor: row.get(5)?,
                before: parse(before)?,
                after: parse(after)?,
                created_at: row.get(8)?,
                undone_at: row.get(9)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Failed reading bill audit history: {}", error))?;
    Ok(rows)
}

pub fn undo_bill_audit_history(
    conn: &mut Connection,
    bill_id: i64,
    event_id: i64,
) -> Result<BillDetail, String> {
    let (action, before_json, after_json, undone_at): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT action, before_json, after_json, undone_at
             FROM bill_audit_history WHERE id = ?1 AND bill_id = ?2",
            params![event_id, bill_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| format!("Bill audit event not found: {}", error))?;
    if undone_at.is_some() {
        return Err("This bill change has already been undone.".into());
    }
    if action == "bill_type_deactivation_reassigned" {
        return Err(
            "A deactivated bill type remains archived. Create a new bill type with a new code instead of reactivating it."
                .into(),
        );
    }
    let before: BillDetail = serde_json::from_str(
        before_json
            .as_deref()
            .ok_or("This history event does not contain a restorable before snapshot.")?,
    )
    .map_err(|error| format!("Invalid before snapshot in bill history: {}", error))?;
    let after: BillDetail = serde_json::from_str(
        after_json
            .as_deref()
            .ok_or("This history event does not contain an after snapshot.")?,
    )
    .map_err(|error| format!("Invalid after snapshot in bill history: {}", error))?;
    let current = get_bill_detail(conn, bill_id)?;
    let current_json = serde_json::to_value(&current).map_err(|error| error.to_string())?;
    let expected_json = serde_json::to_value(&after).map_err(|error| error.to_string())?;
    if current_json != expected_json {
        return Err("This bill has newer changes. Undo the latest change first.".into());
    }

    let request = UpdateBillRequest {
        original_bill_id: bill_id,
        bill: CreateBillRequest {
            bill_no: before.bill_no.clone(),
            bill_date: before.bill_date.clone(),
            bill_type: before.bill_type.clone(),
            sanction_order_no: before.sanction_order_no.clone(),
            sanction_date: before.sanction_date.clone(),
            hoa_accounting: before.hoa_accounting.clone(),
            financial_year: before.financial_year.clone(),
            purpose_text: before.purpose_text.clone(),
            gp_name: before.gp_name.clone(),
            vbgramg_bill_type: before.vbgramg_bill_type.clone(),
            deduction_mode: before.deduction_mode.clone(),
            bill_status: before.bill_status.clone(),
            file_prep_status: before.file_prep_status.clone(),
            it_deduction: before.it_deduction,
            cess_deduction: before.cess_deduction,
            cgst_deduction: before.cgst_deduction,
            sgst_deduction: before.sgst_deduction,
            sd_deduction: before.sd_deduction,
            by_transfer: before.by_transfer,
            by_transfers: Vec::new(),
            gross_amount_override: before.gross_amount_override,
            beneficiaries: before
                .beneficiaries
                .iter()
                .map(|beneficiary| crate::models::BeneficiaryInput {
                    beneficiary_name: beneficiary.beneficiary_name.clone(),
                    amount: beneficiary.amount,
                    grn_number: beneficiary.grn_number.clone(),
                    challan_no: beneficiary.challan_no.clone(),
                    challan_date: beneficiary.challan_date.clone(),
                })
                .collect(),
            ftos: before
                .ftos
                .iter()
                .map(|fto| BillFtoInput {
                    fto_no: fto.fto_no.clone(),
                    fto_amount: fto.fto_amount,
                    it_deduction: fto.it_deduction,
                    cess_deduction: fto.cess_deduction,
                    cgst_deduction: fto.cgst_deduction,
                    sgst_deduction: fto.sgst_deduction,
                    sd_deduction: fto.sd_deduction,
                })
                .collect(),
            allotment_charges: before
                .allotment_charges
                .iter()
                .map(|charge| crate::models::BillAllotmentChargeInput {
                    allotment_key: charge.allotment_key.clone(),
                    amount_charged: charge.amount_charged,
                })
                .collect(),
            allow_overdraft: false,
        },
    };
    let restored = update_bill_with_policy(conn, &request, Some("bill_restored"))?;
    conn.execute(
        "UPDATE bill_audit_history
         SET undone_at = datetime('now', 'localtime')
         WHERE id = ?1 AND bill_id = ?2 AND undone_at IS NULL",
        params![event_id, bill_id],
    )
    .map_err(|error| format!("Failed marking bill change as undone: {}", error))?;
    Ok(restored)
}

pub fn is_material_or_admin_vbgramg(vbgramg_bill_type: &str) -> bool {
    matches!(
        vbgramg_bill_type.trim().to_ascii_lowercase().as_str(),
        "materials bill" | "admin bill"
    )
}

fn resolve_ftos_and_deductions(
    req: &CreateBillRequest,
    vbgramg_bill_type: &str,
) -> Result<(String, Vec<BillFtoInput>, [f64; 5]), String> {
    let is_wbjit = matches!(
        req.bill_type.trim().to_ascii_uppercase().as_str(),
        "WBJIT_BILLS" | "WBJIT"
    );
    let allow_fto_wise = is_material_or_admin_vbgramg(vbgramg_bill_type) || is_wbjit;
    let requested_fto_wise = req.deduction_mode.trim().eq_ignore_ascii_case("FTO_WISE");

    let mut clean_ftos: Vec<BillFtoInput> = Vec::new();
    for f in &req.ftos {
        let has_ded = f.it_deduction > 0.0
            || f.cess_deduction > 0.0
            || f.cgst_deduction > 0.0
            || f.sgst_deduction > 0.0
            || f.sd_deduction > 0.0;
        if f.fto_no.trim().is_empty() && f.fto_amount <= 0.0 && !has_ded {
            continue;
        }
        let no = f.fto_no.trim().to_string();
        if no.is_empty() {
            return Err("FTO Number cannot be blank when FTO Amount is provided.".into());
        }
        if !f.fto_amount.is_finite() || f.fto_amount < 0.0 {
            return Err("FTO amounts must be finite and non-negative.".into());
        }
        let mut item = BillFtoInput {
            fto_no: no,
            fto_amount: round_money(f.fto_amount),
            it_deduction: round_money(f.it_deduction),
            cess_deduction: round_money(f.cess_deduction),
            cgst_deduction: round_money(f.cgst_deduction),
            sgst_deduction: round_money(f.sgst_deduction),
            sd_deduction: round_money(f.sd_deduction),
        };
        for (lbl, val) in [
            ("IT", item.it_deduction),
            ("CESS", item.cess_deduction),
            ("CGST", item.cgst_deduction),
            ("SGST", item.sgst_deduction),
            ("SD", item.sd_deduction),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("FTO {} deduction must be finite and non-negative.", lbl));
            }
        }
        if !requested_fto_wise || !allow_fto_wise {
            if has_ded && vbgramg_bill_type.eq_ignore_ascii_case("Wage Bill") {
                return Err("Wage Bill cannot have any deductions.".into());
            }
            if has_ded && requested_fto_wise && !allow_fto_wise {
                return Err(
                    "FTO-wise deductions are only supported for Materials Bill and Admin Bill."
                        .into(),
                );
            }
            item.it_deduction = 0.0;
            item.cess_deduction = 0.0;
            item.cgst_deduction = 0.0;
            item.sgst_deduction = 0.0;
            item.sd_deduction = 0.0;
        } else {
            let ded_sum = round_money(
                item.it_deduction
                    + item.cess_deduction
                    + item.cgst_deduction
                    + item.sgst_deduction
                    + item.sd_deduction,
            );
            if (ded_sum * 100.0).round() as i64 > (item.fto_amount * 100.0).round() as i64 {
                return Err(format!(
                    "FTO '{}': deductions (₹{:.2}) cannot exceed FTO gross amount (₹{:.2}).",
                    item.fto_no, ded_sum, item.fto_amount
                ));
            }
        }
        clean_ftos.push(item);
    }

    if requested_fto_wise && allow_fto_wise {
        let sum_it = round_money(clean_ftos.iter().map(|f| f.it_deduction).sum());
        let sum_cess = round_money(clean_ftos.iter().map(|f| f.cess_deduction).sum());
        let sum_cgst = round_money(clean_ftos.iter().map(|f| f.cgst_deduction).sum());
        let sum_sgst = round_money(clean_ftos.iter().map(|f| f.sgst_deduction).sum());
        let sum_sd = round_money(clean_ftos.iter().map(|f| f.sd_deduction).sum());
        Ok((
            "FTO_WISE".to_string(),
            clean_ftos,
            [sum_it, sum_cess, sum_cgst, sum_sgst, sum_sd],
        ))
    } else {
        Ok((
            "BILL_WISE".to_string(),
            clean_ftos,
            [
                round_money(req.it_deduction),
                round_money(req.cess_deduction),
                round_money(req.cgst_deduction),
                round_money(req.sgst_deduction),
                round_money(req.sd_deduction),
            ],
        ))
    }
}

pub fn supports_bill_and_file_status(bill_type: &str) -> bool {
    matches!(
        bill_type.trim().to_ascii_uppercase().as_str(),
        "MGNREGA" | "WBJIT_BILLS" | "WBJIT" | "VBGRAMG"
    )
}

pub fn normalize_bill_status(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "prepared" => Ok("Prepared".to_string()),
        "submitted" => Ok("Submitted".to_string()),
        "passed" => Ok("Passed".to_string()),
        other => Err(format!(
            "Invalid bill status '{}'. Expected Prepared, Submitted, or Passed.",
            other
        )),
    }
}

pub fn normalize_file_prep_status(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "pending" => Ok("Pending".to_string()),
        "send today" | "send_today" | "sendtoday" => Ok("Send Today".to_string()),
        "done" => Ok("Done".to_string()),
        other => Err(format!(
            "Invalid file preparation status '{}'. Expected Pending, Send Today, or Done.",
            other
        )),
    }
}

pub fn normalize_vbgramg_bill_type(raw: &str) -> Result<String, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" => Ok(String::new()),
        "wage bill" | "wage" => Ok("Wage Bill".to_string()),
        "ssk bill" | "ssk" => Ok("SSK Bill".to_string()),
        "skilled labour bill" | "skilled labour" | "skilled labor bill" | "skilled labor" => {
            Ok("Skilled Labour Bill".to_string())
        }
        "materials bill" | "materials" | "material bill" | "material" => {
            Ok("Materials Bill".to_string())
        }
        "admin bill" | "admin" => Ok("Admin Bill".to_string()),
        other => Err(format!("Invalid VB-G RAM-G bill type '{}'.", other)),
    }
}

pub(crate) fn parse_bill_date_sort_key(raw: &str) -> Option<chrono::NaiveDate> {
    let trimmed = raw.trim();
    for fmt in ["%d/%m/%Y", "%d-%m-%Y", "%Y-%m-%d", "%d.%m.%Y", "%Y/%m/%d"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(trimmed, fmt) {
            return Some(d);
        }
    }
    None
}

fn validate_bill_amounts(req: &CreateBillRequest) -> Result<(i64, Vec<usize>, i64), String> {
    let mut total = 0_i64;
    if req.beneficiaries.is_empty() {
        if !req.gross_amount_override.is_finite() || req.gross_amount_override <= 0.0 {
            return Err("At least one beneficiary / description row is required.".into());
        }
        total = (req.gross_amount_override * 100.0).round() as i64;
    } else {
        for (index, beneficiary) in req.beneficiaries.iter().enumerate() {
            if beneficiary.beneficiary_name.trim().is_empty() {
                return Err("Beneficiary name cannot be blank.".into());
            }
            if !beneficiary.amount.is_finite() || beneficiary.amount < 0.0 {
                return Err("Beneficiary amounts must be finite and non-negative.".into());
            }
            total += (beneficiary.amount * 100.0).round() as i64;
            if index > 10000 {
                return Err("A bill cannot contain more than 10,000 beneficiary rows.".into());
            }
        }
    }
    if total <= 0 {
        return Err("Total beneficiary amount must be greater than ₹0.".into());
    }

    let deductions = [
        ("IT", req.it_deduction),
        ("CESS", req.cess_deduction),
        ("CGST", req.cgst_deduction),
        ("SGST", req.sgst_deduction),
        ("SD", req.sd_deduction),
    ];
    let mut deduction_paise = 0_i64;
    for (label, amount) in deductions {
        if !amount.is_finite() || amount < 0.0 {
            return Err(format!(
                "{} deduction must be finite and non-negative.",
                label
            ));
        }
        deduction_paise += (amount * 100.0).round() as i64;
    }
    if !req.by_transfer.is_finite() || req.by_transfer < 0.0 {
        return Err("By Transfer amount must be finite and non-negative.".into());
    }
    let bt_effective = if !req.by_transfers.is_empty() {
        let mut s = 0.0;
        for b in &req.by_transfers {
            if !b.amount.is_finite() || b.amount < 0.0 {
                return Err("Every By Transfer entry amount must be finite and non-negative.".into());
            }
            s += b.amount;
        }
        s
    } else {
        req.by_transfer
    };
    let by_transfer_paise = (bt_effective * 100.0).round() as i64;
    if deduction_paise + by_transfer_paise > total {
        return Err("Total deductions + By Transfer cannot exceed the gross bill amount.".into());
    }
    if req.vbgramg_bill_type.trim().eq_ignore_ascii_case("Wage Bill") && deduction_paise > 0 {
        return Err("Wage Bill cannot have any deductions.".into());
    }

    let mut active_charges = Vec::new();
    let mut charge_total = 0_i64;
    for (index, charge) in req.allotment_charges.iter().enumerate() {
        if !charge.amount_charged.is_finite() || charge.amount_charged < 0.0 {
            return Err("Allotment charges must be finite and non-negative.".into());
        }
        if charge.amount_charged > 0.0 && charge.allotment_key.trim().is_empty() {
            return Err("Each positive allotment charge must select an allotment.".into());
        }
        if !charge.allotment_key.trim().is_empty() && charge.amount_charged > 0.0 {
            active_charges.push(index);
            charge_total += (charge.amount_charged * 100.0).round() as i64;
        }
    }
    if charge_total > 0 && total != charge_total {
        return Err(format!(
            "Mismatch: Beneficiary total (₹{:.2}) does not equal Allotment charge total (₹{:.2}).",
            total as f64 / 100.0,
            charge_total as f64 / 100.0
        ));
    }
    Ok((total, active_charges, charge_total))
}

pub fn update_bill(conn: &mut Connection, req: &UpdateBillRequest) -> Result<BillDetail, String> {
    update_bill_with_policy(conn, req, None)
}

fn update_bill_with_policy(
    conn: &mut Connection,
    req: &UpdateBillRequest,
    action_override: Option<&str>,
) -> Result<BillDetail, String> {
    let old_bill_id = req.original_bill_id;
    let bill = &req.bill;
    let new_bill_no = bill.bill_no.trim();
    if old_bill_id <= 0 || new_bill_no.is_empty() {
        return Err("Original bill and current bill number are required.".into());
    }
    let bill_type = bill.bill_type.trim().to_ascii_uppercase();
    let vbgramg_bill_type = normalize_vbgramg_bill_type(&bill.vbgramg_bill_type)?;
    let (deduction_mode, clean_ftos, effective_deds) =
        resolve_ftos_and_deductions(bill, &vbgramg_bill_type)?;
    let mut normalized_bill = bill.clone();
    normalized_bill.it_deduction = effective_deds[0];
    normalized_bill.cess_deduction = effective_deds[1];
    normalized_bill.cgst_deduction = effective_deds[2];
    normalized_bill.sgst_deduction = effective_deds[3];
    normalized_bill.sd_deduction = effective_deds[4];
    let (_, active_charge_indices, charge_total_paise) = validate_bill_amounts(&normalized_bill)?;
    let hoa = sanitize_hoa(&bill.hoa_accounting);
    if hoa.is_empty() {
        return Err("Head of Account is required.".into());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;
    let old_detail = get_bill_detail(&tx, old_bill_id)?;
    let active_type: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bill_types WHERE code = ?1 AND active = 1",
            params![bill_type],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if active_type == 0 {
        return Err(format!(
            "Bill type '{}' does not exist or is inactive.",
            bill_type
        ));
    }
    let duplicate: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM bills
             WHERE bill_no = ?1 AND financial_year = ?2 AND bill_id != ?3",
            params![new_bill_no, bill.financial_year.trim(), old_bill_id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if duplicate > 0 {
        return Err(format!(
            "Bill No '{}' already exists for financial year '{}'.",
            new_bill_no,
            bill.financial_year.trim()
        ));
    }
    tx.execute(
        "INSERT OR IGNORE INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
         VALUES (?1, ?1, '')",
        params![hoa],
    )
    .map_err(|e| format!("Failed registering HOA '{}': {}", hoa, e))?;

    tx.execute(
        "DELETE FROM bill_allotment_map WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill allotment charges: {}", e))?;
    if charge_total_paise > 0 && !bill.allow_overdraft {
        let mut requested_by_key: std::collections::BTreeMap<&str, i64> =
            std::collections::BTreeMap::new();
        for &index in &active_charge_indices {
            let charge = &bill.allotment_charges[index];
            *requested_by_key
                .entry(charge.allotment_key.trim())
                .or_default() += (charge.amount_charged * 100.0).round() as i64;
        }
        for (allotment_key, requested) in requested_by_key {
            let remaining: Option<f64> = tx
                .query_row(
                    "SELECT remaining_balance FROM v_allotment_balances WHERE allotment_key = ?1",
                    params![allotment_key],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let remaining =
                remaining.ok_or_else(|| format!("Allotment key '{}' not found.", allotment_key))?;
            if requested > (remaining * 100.0).round() as i64 {
                return Err(format!(
                    "OVERDRAFT BLOCKED: Allotment '{}' has only ₹{:.2} remaining, cannot charge ₹{:.2}.",
                    allotment_key,
                    remaining,
                    requested as f64 / 100.0
                ));
            }
        }
    }

    let uses_status = supports_bill_and_file_status(&bill_type);
    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let (bill_status, file_prep_status, bill_status_updated_at, file_prep_status_updated_at) =
        if uses_status {
            let bs = if bill.bill_status.trim().is_empty() {
                if old_detail.bill_status.trim().is_empty() {
                    "Prepared".to_string()
                } else {
                    old_detail.bill_status.clone()
                }
            } else {
                normalize_bill_status(&bill.bill_status)?
            };
            let fs = if bill.file_prep_status.trim().is_empty() {
                if old_detail.file_prep_status.trim().is_empty() {
                    "Pending".to_string()
                } else {
                    old_detail.file_prep_status.clone()
                }
            } else {
                normalize_file_prep_status(&bill.file_prep_status)?
            };
            let b_ts = if bs != old_detail.bill_status {
                now_ts.clone()
            } else {
                old_detail.bill_status_updated_at.clone()
            };
            let f_ts = if fs != old_detail.file_prep_status {
                now_ts.clone()
            } else {
                old_detail.file_prep_status_updated_at.clone()
            };
            (bs, fs, b_ts, f_ts)
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };

    let gross_override = if bill.beneficiaries.is_empty() {
        round_money(bill.gross_amount_override.max(0.0))
    } else {
        0.0
    };
    let clean_bts: Vec<(f64, String)> = bill
        .by_transfers
        .iter()
        .filter(|b| b.amount.is_finite() && b.amount > 0.0)
        .map(|b| (round_money(b.amount), b.transfer_to.trim().to_string()))
        .collect();
    let by_transfer = if !clean_bts.is_empty() {
        round_money(clean_bts.iter().map(|(a, _)| *a).sum())
    } else {
        round_money(bill.by_transfer.max(0.0))
    };
    tx.execute(
        "UPDATE bills SET
           bill_no = ?1, bill_date = ?2, bill_type = ?3, sanction_order_no = ?4,
           sanction_date = ?5, hoa_accounting = ?6, financial_year = ?7,
           purpose_text = ?8, gp_name = ?9, vbgramg_bill_type = ?10,
           deduction_mode = ?11,
           bill_status = ?12, file_prep_status = ?13,
           bill_status_updated_at = ?14, file_prep_status_updated_at = ?15,
           it_deduction = ?16, cess_deduction = ?17,
           cgst_deduction = ?18, sgst_deduction = ?19, sd_deduction = ?20,
           by_transfer = ?21, gross_amount_override = ?22
         WHERE bill_id = ?23",
        params![
            new_bill_no,
            bill.bill_date.trim(),
            bill_type,
            bill.sanction_order_no.trim(),
            bill.sanction_date.trim(),
            hoa,
            bill.financial_year.trim(),
            bill.purpose_text.trim(),
            bill.gp_name.trim(),
            vbgramg_bill_type,
            deduction_mode,
            bill_status,
            file_prep_status,
            bill_status_updated_at,
            file_prep_status_updated_at,
            effective_deds[0],
            effective_deds[1],
            effective_deds[2],
            effective_deds[3],
            effective_deds[4],
            by_transfer,
            gross_override,
            old_bill_id
        ],
    )
    .map_err(|e| format!("Failed updating bill: {}", e))?;
    tx.execute(
        "DELETE FROM bill_by_transfers WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill By Transfer rows: {}", e))?;
    for (bt_amt, bt_to) in &clean_bts {
        tx.execute(
            "INSERT INTO bill_by_transfers (bill_id, amount, transfer_to) VALUES (?1, ?2, ?3)",
            params![old_bill_id, bt_amt, bt_to],
        )
        .map_err(|e| format!("Failed updating By Transfer rows: {}", e))?;
    }
    tx.execute(
        "DELETE FROM bill_ftos WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill FTOs: {}", e))?;
    for fto in &clean_ftos {
        tx.execute(
            "INSERT INTO bill_ftos (
                bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                cgst_deduction, sgst_deduction, sd_deduction
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                old_bill_id,
                fto.fto_no,
                fto.fto_amount,
                fto.it_deduction,
                fto.cess_deduction,
                fto.cgst_deduction,
                fto.sgst_deduction,
                fto.sd_deduction
            ],
        )
        .map_err(|e| format!("Failed updating FTO rows: {}", e))?;
    }
    tx.execute(
        "DELETE FROM beneficiaries WHERE bill_id = ?1",
        params![old_bill_id],
    )
    .map_err(|e| format!("Failed replacing bill beneficiaries: {}", e))?;
    for beneficiary in &bill.beneficiaries {
        tx.execute(
            "INSERT INTO beneficiaries (bill_id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                old_bill_id,
                new_bill_no,
                beneficiary.beneficiary_name.trim(),
                round_money(beneficiary.amount),
                beneficiary.grn_number.trim(),
                beneficiary.challan_no.trim(),
                beneficiary.challan_date.trim()
            ],
        )
        .map_err(|e| format!("Failed updating beneficiary rows: {}", e))?;
    }
    for index in active_charge_indices {
        let charge = &bill.allotment_charges[index];
        tx.execute(
            "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                old_bill_id,
                new_bill_no,
                charge.allotment_key.trim(),
                round_money(charge.amount_charged)
            ],
        )
        .map_err(|e| format!("Failed updating allotment charges: {}", e))?;
    }
    let updated_detail = get_bill_detail(&tx, old_bill_id)?;
    let action = action_override.unwrap_or(if old_detail.bill_type != updated_detail.bill_type {
        "bill_type_reassigned"
    } else {
        "bill_updated"
    });
    insert_bill_audit_history(
        &tx,
        action,
        current_audit_actor(),
        Some(&old_detail),
        Some(&updated_detail),
    )?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_updated', ?1, ?2)",
        params![
            old_bill_id.to_string(),
            serde_json::to_string(&old_detail).map_err(|e| e.to_string())?
        ],
    )
    .map_err(|e| format!("Failed recording bill edit: {}", e))?;
    tx.commit().map_err(|e| e.to_string())?;
    get_bill_detail(conn, old_bill_id)
}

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

pub fn list_bills(
    conn: &Connection,
    financial_year: Option<&str>,
) -> Result<Vec<BillSummary>, String> {
    let mut sql = String::from(
        "SELECT
            b.bill_id,
            b.bill_no,
            b.bill_date,
            b.bill_type,
            b.sanction_order_no,
            b.sanction_date,
            b.hoa_accounting,
            COALESCE(h.description, '') AS hoa_description,
            b.financial_year,
            b.purpose_text,
            b.gp_name,
            b.vbgramg_bill_type,
            b.deduction_mode,
            b.bill_status,
            b.file_prep_status,
            b.bill_status_updated_at,
            b.file_prep_status_updated_at,
            ROUND(CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END, 2) AS total_amount,
            ROUND(b.it_deduction, 2),
            ROUND(b.cess_deduction, 2),
            ROUND(b.cgst_deduction, 2),
            ROUND(b.sgst_deduction, 2),
            ROUND(b.sd_deduction, 2),
            ROUND((CASE WHEN COALESCE(ben.ben_count, 0) > 0 THEN ben.total_amt ELSE b.gross_amount_override END) - b.it_deduction - b.cess_deduction - b.cgst_deduction - b.sgst_deduction - b.sd_deduction - b.by_transfer, 2),
            COALESCE(ben.ben_count, 0) AS beneficiary_count,
            COALESCE(fto_agg.fto_count, 0) AS fto_count,
            COALESCE(fto_agg.fto_csv, '') AS fto_numbers_csv,
            COALESCE(amap.allot_csv, '') AS allotment_keys_csv,
            b.created_at,
            ROUND(b.by_transfer, 2),
            COALESCE(bt_agg.bt_details, ''),
            COALESCE(b.reference_no, ''),
            COALESCE(b.tr_form_no, ''),
            COALESCE(b.treasury_module, ''),
            COALESCE(b.token_no, ''),
            COALESCE(b.token_date, ''),
            COALESCE(b.tv_no, ''),
            COALESCE(b.tv_date, ''),
            COALESCE(b.cheque_no, ''),
            COALESCE(b.treasury_passed_date, '')
         FROM bills b
         LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
         LEFT JOIN (
             SELECT bill_id, SUM(amount) AS total_amt, COUNT(*) AS ben_count
             FROM beneficiaries
             GROUP BY bill_id
         ) ben ON ben.bill_id = b.bill_id
         LEFT JOIN (
             SELECT bill_id, COUNT(*) AS fto_count, GROUP_CONCAT(fto_no, ', ') AS fto_csv
             FROM bill_ftos
             GROUP BY bill_id
         ) fto_agg ON fto_agg.bill_id = b.bill_id
         LEFT JOIN (
             SELECT bill_id,
                    GROUP_CONCAT(
                        CASE WHEN TRIM(transfer_to) != '' THEN printf('%.0f', amount) || ' -> ' || TRIM(transfer_to)
                             ELSE printf('%.0f', amount) END,
                        '; '
                    ) AS bt_details
             FROM bill_by_transfers
             GROUP BY bill_id
         ) bt_agg ON bt_agg.bill_id = b.bill_id
         LEFT JOIN (
             SELECT m.bill_id, GROUP_CONCAT(a.wbifms_allotment_id, ', ') AS allot_csv
             FROM bill_allotment_map m
             LEFT JOIN allotments a ON a.allotment_key = m.allotment_key
             GROUP BY m.bill_id
         ) amap ON amap.bill_id = b.bill_id",
    );

    let filter_fy = financial_year
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != "ALL");

    if filter_fy.is_some() {
        sql.push_str(" WHERE COALESCE(b.is_rejected, 0) = 0 AND b.financial_year = ?1");
    } else {
        sql.push_str(" WHERE COALESCE(b.is_rejected, 0) = 0");
    }

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<BillSummary> {
        Ok(BillSummary {
            bill_id: row.get(0)?,
            bill_no: row.get(1)?,
            bill_date: row.get(2)?,
            bill_type: row.get(3)?,
            sanction_order_no: row.get(4)?,
            sanction_date: row.get(5)?,
            hoa_accounting: row.get(6)?,
            hoa_description: row.get(7)?,
            financial_year: row.get(8)?,
            purpose_text: row.get(9)?,
            gp_name: row.get(10)?,
            vbgramg_bill_type: row.get(11)?,
            deduction_mode: row.get(12)?,
            bill_status: row.get(13)?,
            file_prep_status: row.get(14)?,
            bill_status_updated_at: row.get(15)?,
            file_prep_status_updated_at: row.get(16)?,
            total_amount: row.get(17)?,
            it_deduction: row.get(18)?,
            cess_deduction: row.get(19)?,
            cgst_deduction: row.get(20)?,
            sgst_deduction: row.get(21)?,
            sd_deduction: row.get(22)?,
            by_transfer: row.get(29)?,
            by_transfer_details: row.get(30)?,
            reference_no: row.get(31)?,
            tr_form_no: row.get(32)?,
            treasury_module: row.get(33)?,
            token_no: row.get(34)?,
            token_date: row.get(35)?,
            tv_no: row.get(36)?,
            tv_date: row.get(37)?,
            cheque_no: row.get(38)?,
            treasury_passed_date: row.get(39)?,
            net_amount: row.get(23)?,
            beneficiary_count: row.get(24)?,
            fto_count: row.get(25)?,
            fto_numbers_csv: row.get(26)?,
            allotment_keys_csv: row.get(27)?,
            created_at: row.get(28)?,
        })
    };

    let mut rows = if let Some(fy) = filter_fy {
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

    // Default sort: by bill date (newest bill date first, not creation order)
    rows.sort_by(|a, b| {
        let da = parse_bill_date_sort_key(&a.bill_date);
        let db = parse_bill_date_sort_key(&b.bill_date);
        db.cmp(&da).then_with(|| b.bill_id.cmp(&a.bill_id))
    });

    Ok(rows)
}

pub fn get_bill_detail(conn: &Connection, bill_id: i64) -> Result<BillDetail, String> {
    let header = conn
        .query_row(
            "SELECT b.bill_no, b.bill_date, b.bill_type, b.sanction_order_no, b.sanction_date,
                    b.hoa_accounting, COALESCE(h.description, ''), b.financial_year,
                    b.purpose_text, b.it_deduction, b.cess_deduction, b.cgst_deduction,
                    b.sgst_deduction, b.sd_deduction, b.created_at, b.bill_id,
                    b.gp_name, b.vbgramg_bill_type, b.deduction_mode, b.bill_status, b.file_prep_status,
                    b.bill_status_updated_at, b.file_prep_status_updated_at,
                    b.by_transfer, b.gross_amount_override
             FROM bills b
             LEFT JOIN hoa_master h ON h.hoa_accounting = b.hoa_accounting
             WHERE b.bill_id = ?1",
            params![bill_id],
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
                    row.get::<_, f64>(9)?,
                    row.get::<_, f64>(10)?,
                    row.get::<_, f64>(11)?,
                    row.get::<_, f64>(12)?,
                    row.get::<_, f64>(13)?,
                    row.get::<_, String>(14)?,
                    row.get::<_, i64>(15)?,
                    row.get::<_, String>(16)?,
                    row.get::<_, String>(17)?,
                    row.get::<_, String>(18)?,
                    row.get::<_, String>(19)?,
                    row.get::<_, String>(20)?,
                    row.get::<_, String>(21)?,
                    row.get::<_, String>(22)?,
                    row.get::<_, f64>(23)?,
                    row.get::<_, f64>(24)?,
                ))
            },
        )
        .map_err(|e| format!("Bill ID '{}' not found: {}", bill_id, e))?;

    let mut ben_stmt = conn
        .prepare(
            "SELECT id, bill_no, beneficiary_name, amount, grn_number, challan_no, challan_date
             FROM beneficiaries WHERE bill_id = ?1 ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let beneficiaries = ben_stmt
        .query_map(params![bill_id], |row| {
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

    let mut fto_stmt = conn
        .prepare(
            "SELECT id, bill_id, fto_no, fto_amount, it_deduction, cess_deduction,
                    cgst_deduction, sgst_deduction, sd_deduction
             FROM bill_ftos WHERE bill_id = ?1 ORDER BY id ASC",
        )
        .map_err(|e| e.to_string())?;
    let ftos = fto_stmt
        .query_map(params![bill_id], |row| {
            let amt: f64 = row.get(3)?;
            let it: f64 = row.get(4)?;
            let cess: f64 = row.get(5)?;
            let cgst: f64 = row.get(6)?;
            let sgst: f64 = row.get(7)?;
            let sd: f64 = row.get(8)?;
            Ok(BillFtoRow {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                fto_no: row.get(2)?,
                fto_amount: amt,
                it_deduction: it,
                cess_deduction: cess,
                cgst_deduction: cgst,
                sgst_deduction: sgst,
                sd_deduction: sd,
                net_amount: round_money((amt - it - cess - cgst - sgst - sd).max(0.0)),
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
             WHERE m.bill_id = ?1
             ORDER BY m.id ASC",
        )
        .map_err(|e| e.to_string())?;
    let allotment_charges = ch_stmt
        .query_map(params![bill_id], |row| {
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

    let mut bt_stmt = conn
        .prepare("SELECT id, bill_id, amount, transfer_to FROM bill_by_transfers WHERE bill_id = ?1 ORDER BY id ASC")
        .map_err(|e| e.to_string())?;
    let by_transfers = bt_stmt
        .query_map(params![bill_id], |row| {
            Ok(crate::models::BillByTransferRow {
                id: row.get(0)?,
                bill_id: row.get(1)?,
                amount: row.get(2)?,
                transfer_to: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let treasury = conn
        .query_row(
            "SELECT COALESCE(reference_no, ''), COALESCE(tr_form_no, ''), COALESCE(treasury_module, ''),
                    COALESCE(token_no, ''), COALESCE(token_date, ''), COALESCE(tv_no, ''),
                    COALESCE(tv_date, ''), COALESCE(cheque_no, ''), COALESCE(treasury_passed_date, '')
             FROM bills WHERE bill_id = ?1",
            params![bill_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                ))
            },
        )
        .unwrap_or_default();

    let total_amount: f64 = if beneficiaries.is_empty() {
        header.24
    } else {
        beneficiaries.iter().map(|b| b.amount).sum()
    };
    let total_amount = (total_amount * 100.0).round() / 100.0;
    let by_transfer = if !by_transfers.is_empty() {
        round_money(by_transfers.iter().map(|b| b.amount).sum())
    } else {
        round_money(header.23)
    };
    let net_amount = round_money(
        total_amount - header.9 - header.10 - header.11 - header.12 - header.13 - by_transfer,
    );

    Ok(BillDetail {
        bill_id: header.15,
        bill_no: header.0,
        bill_date: header.1,
        bill_type: header.2,
        sanction_order_no: header.3,
        sanction_date: header.4,
        hoa_accounting: header.5,
        hoa_description: header.6,
        financial_year: header.7,
        purpose_text: header.8,
        gp_name: header.16,
        vbgramg_bill_type: header.17,
        deduction_mode: header.18,
        bill_status: header.19,
        file_prep_status: header.20,
        bill_status_updated_at: header.21,
        file_prep_status_updated_at: header.22,
        total_amount,
        it_deduction: header.9,
        cess_deduction: header.10,
        cgst_deduction: header.11,
        sgst_deduction: header.12,
        sd_deduction: header.13,
        by_transfer,
        by_transfers,
        reference_no: treasury.0,
        tr_form_no: treasury.1,
        treasury_module: treasury.2,
        token_no: treasury.3,
        token_date: treasury.4,
        tv_no: treasury.5,
        tv_date: treasury.6,
        cheque_no: treasury.7,
        treasury_passed_date: treasury.8,
        gross_amount_override: round_money(header.24),
        net_amount,
        total_amount_words: rupees_to_words(total_amount),
        beneficiaries,
        ftos,
        allotment_charges,
        created_at: header.14,
    })
}

pub fn commit_eb02_bills(
    conn: &mut Connection,
    req: &crate::models::Eb02CommitRequest,
) -> Result<crate::models::Eb02CommitSummary, String> {
    let mut inserted_count = 0usize;
    let mut skipped_existing_count = 0usize;
    let mut inserted_bill_nos = Vec::new();
    let mut errors = Vec::new();

    for item in &req.bills {
        let bill_no = item.bill_no.trim();
        let fy = item.financial_year.trim();
        if bill_no.is_empty() || fy.is_empty() {
            errors.push("Skipped bill with empty bill number or financial year.".into());
            continue;
        }
        if let Some(num) = crate::eb02_parser::extract_numeric_bill_no(bill_no) {
            if let Ok(Some((existing_no, _))) =
                crate::eb02_parser::db_bill_exists_by_numeric(conn, fy, &num)
            {
                skipped_existing_count += 1;
                errors.push(format!(
                    "Skipped '{}' (numeric '{}' already exists as '{}' in FY {}).",
                    bill_no, num, existing_no, fy
                ));
                continue;
            }
        }
        let bill_type = item.bill_type.trim().to_ascii_uppercase();
        let gross = round_money(item.gross_amount.max(0.0));
        let bt = round_money(item.by_transfer.max(0.0));
        if gross <= 0.0 {
            errors.push(format!("Skipped '{}': gross amount must be > 0.", bill_no));
            continue;
        }
        let without_ben = item.without_beneficiary || bill_type == "BENEFICIARY";
        let beneficiaries = if without_ben {
            Vec::new()
        } else {
            let desc = if item.description.trim().is_empty() {
                if item.purpose_text.trim().is_empty() {
                    "UNKNOWN".to_string()
                } else {
                    item.purpose_text.trim().to_string()
                }
            } else {
                item.description.trim().to_string()
            };
            vec![crate::models::BeneficiaryInput {
                beneficiary_name: desc,
                amount: gross,
                grn_number: String::new(),
                challan_no: String::new(),
                challan_date: String::new(),
            }]
        };
        let create_req = CreateBillRequest {
            bill_no: bill_no.to_string(),
            bill_date: item.bill_date.trim().to_string(),
            bill_type,
            sanction_order_no: item.reference_no.trim().to_string(),
            sanction_date: item.bill_date.trim().to_string(),
            hoa_accounting: item.hoa_accounting.trim().to_string(),
            financial_year: fy.to_string(),
            purpose_text: item.purpose_text.trim().to_string(),
            by_transfer: bt,
            by_transfers: Vec::new(),
            gross_amount_override: if without_ben { gross } else { 0.0 },
            beneficiaries,
            allotment_charges: Vec::new(),
            allow_overdraft: true,
            ..Default::default()
        };
        match create_bill(conn, &create_req) {
            Ok(detail) => {
                let passed_dt = if !item.tv_date.trim().is_empty() {
                    item.tv_date.trim()
                } else if !item.token_date.trim().is_empty() {
                    item.token_date.trim()
                } else {
                    ""
                };
                let _ = conn.execute(
                    "UPDATE bills
                     SET reference_no = ?1,
                         tr_form_no = ?2,
                         treasury_module = ?3,
                         token_no = ?4,
                         token_date = ?5,
                         tv_no = ?6,
                         tv_date = ?7,
                         cheque_no = ?8,
                         treasury_passed_date = ?9
                     WHERE bill_id = ?10",
                    params![
                        item.reference_no.trim(),
                        item.tr_form_no.trim(),
                        item.module.trim(),
                        item.token_no.trim(),
                        item.token_date.trim(),
                        item.tv_no.trim(),
                        item.tv_date.trim(),
                        item.cheque_no.trim(),
                        passed_dt,
                        detail.bill_id
                    ],
                );
                inserted_count += 1;
                inserted_bill_nos.push(detail.bill_no);
            }
            Err(err) => {
                errors.push(format!("Failed '{}': {}", bill_no, err));
            }
        }
    }

    Ok(crate::models::Eb02CommitSummary {
        inserted_count,
        skipped_existing_count,
        inserted_bill_nos,
        errors,
    })
}

pub fn reconcile_eb02_treasury_metadata(
    conn: &mut Connection,
    req: &crate::models::Eb02ReconcileRequest,
) -> Result<crate::models::Eb02ReconcileSummary, String> {
    let mut updated_count = 0usize;
    let mut errors = Vec::new();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now_ts = chrono::Local::now().format("%d/%m/%Y %H:%M").to_string();

    for item in &req.items {
        if item.bill_id <= 0 {
            continue;
        }
        let passed_dt = if !item.tv_date.trim().is_empty() {
            item.tv_date.trim()
        } else if !item.token_date.trim().is_empty() {
            item.token_date.trim()
        } else {
            ""
        };
        let res = if item.mark_passed {
            tx.execute(
                "UPDATE bills
                 SET reference_no = CASE WHEN ?1 != '' THEN ?1 ELSE reference_no END,
                     tr_form_no = CASE WHEN ?2 != '' THEN ?2 ELSE tr_form_no END,
                     treasury_module = CASE WHEN ?3 != '' THEN ?3 ELSE treasury_module END,
                     token_no = CASE WHEN ?4 != '' THEN ?4 ELSE token_no END,
                     token_date = CASE WHEN ?5 != '' THEN ?5 ELSE token_date END,
                     tv_no = CASE WHEN ?6 != '' THEN ?6 ELSE tv_no END,
                     tv_date = CASE WHEN ?7 != '' THEN ?7 ELSE tv_date END,
                     cheque_no = CASE WHEN ?8 != '' THEN ?8 ELSE cheque_no END,
                     treasury_passed_date = CASE WHEN ?9 != '' THEN ?9 ELSE treasury_passed_date END,
                     bill_status = CASE WHEN TRIM(bill_status) IN ('', 'Prepared', 'Submitted') THEN 'Passed' ELSE bill_status END,
                     bill_status_updated_at = ?10
                 WHERE bill_id = ?11",
                params![
                    item.reference_no.trim(),
                    item.tr_form_no.trim(),
                    item.module.trim(),
                    item.token_no.trim(),
                    item.token_date.trim(),
                    item.tv_no.trim(),
                    item.tv_date.trim(),
                    item.cheque_no.trim(),
                    passed_dt,
                    now_ts,
                    item.bill_id
                ],
            )
        } else {
            tx.execute(
                "UPDATE bills
                 SET reference_no = CASE WHEN ?1 != '' THEN ?1 ELSE reference_no END,
                     tr_form_no = CASE WHEN ?2 != '' THEN ?2 ELSE tr_form_no END,
                     treasury_module = CASE WHEN ?3 != '' THEN ?3 ELSE treasury_module END,
                     token_no = CASE WHEN ?4 != '' THEN ?4 ELSE token_no END,
                     token_date = CASE WHEN ?5 != '' THEN ?5 ELSE token_date END,
                     tv_no = CASE WHEN ?6 != '' THEN ?6 ELSE tv_no END,
                     tv_date = CASE WHEN ?7 != '' THEN ?7 ELSE tv_date END,
                     cheque_no = CASE WHEN ?8 != '' THEN ?8 ELSE cheque_no END,
                     treasury_passed_date = CASE WHEN ?9 != '' THEN ?9 ELSE treasury_passed_date END
                 WHERE bill_id = ?10",
                params![
                    item.reference_no.trim(),
                    item.tr_form_no.trim(),
                    item.module.trim(),
                    item.token_no.trim(),
                    item.token_date.trim(),
                    item.tv_no.trim(),
                    item.tv_date.trim(),
                    item.cheque_no.trim(),
                    passed_dt,
                    item.bill_id
                ],
            )
        };
        match res {
            Ok(n) if n > 0 => updated_count += 1,
            Ok(_) => errors.push(format!("Bill ID {} not found.", item.bill_id)),
            Err(e) => errors.push(format!("Bill ID {}: {}", item.bill_id, e)),
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(crate::models::Eb02ReconcileSummary {
        updated_count,
        errors,
    })
}

pub fn update_bill_treasury_manual(
    conn: &mut Connection,
    bill_id: i64,
    req: &crate::models::ManualTreasuryUpdateRequest,
) -> Result<BillDetail, String> {
    if bill_id <= 0 {
        return Err("Invalid bill ID.".into());
    }
    let before_detail = get_bill_detail(conn, bill_id).ok();
    let passed_dt = if !req.treasury_passed_date.trim().is_empty() {
        req.treasury_passed_date.trim().to_string()
    } else if req.mark_passed && !req.tv_date.trim().is_empty() {
        req.tv_date.trim().to_string()
    } else {
        String::new()
    };
    let n = if req.mark_passed {
        conn.execute(
            "UPDATE bills
             SET reference_no = ?1,
                 tr_form_no = ?2,
                 treasury_module = ?3,
                 token_no = ?4,
                 token_date = ?5,
                 tv_no = ?6,
                 tv_date = ?7,
                 cheque_no = ?8,
                 treasury_passed_date = ?9,
                 bill_status = CASE WHEN UPPER(TRIM(bill_type)) IN ('MGNREGA', 'WBJIT_BILLS', 'WBJIT', 'VBGRAMG') THEN 'Passed' ELSE bill_status END
             WHERE bill_id = ?10",
            params![
                req.reference_no.trim(),
                req.tr_form_no.trim(),
                req.treasury_module.trim(),
                req.token_no.trim(),
                req.token_date.trim(),
                req.tv_no.trim(),
                req.tv_date.trim(),
                req.cheque_no.trim(),
                passed_dt,
                bill_id,
            ],
        )
    } else {
        conn.execute(
            "UPDATE bills
             SET reference_no = ?1,
                 tr_form_no = ?2,
                 treasury_module = ?3,
                 token_no = ?4,
                 token_date = ?5,
                 tv_no = ?6,
                 tv_date = ?7,
                 cheque_no = ?8,
                 treasury_passed_date = ?9
             WHERE bill_id = ?10",
            params![
                req.reference_no.trim(),
                req.tr_form_no.trim(),
                req.treasury_module.trim(),
                req.token_no.trim(),
                req.token_date.trim(),
                req.tv_no.trim(),
                req.tv_date.trim(),
                req.cheque_no.trim(),
                passed_dt,
                bill_id,
            ],
        )
    }
    .map_err(|e| format!("Failed updating treasury details: {}", e))?;
    if n == 0 {
        return Err(format!("Bill ID {} not found.", bill_id));
    }
    let after_detail = get_bill_detail(conn, bill_id)?;
    let _ = insert_bill_audit_history(
        conn,
        "TREASURY_UPDATED",
        current_audit_actor(),
        before_detail.as_ref(),
        Some(&after_detail),
    );
    Ok(after_detail)
}

pub fn list_attention_resolutions(
    conn: &Connection,
    category: Option<&str>,
) -> Result<Vec<crate::models::AttentionResolutionRow>, String> {
    let cat = category.unwrap_or("").trim();
    let map_row = |r: &rusqlite::Row<'_>| {
        Ok(crate::models::AttentionResolutionRow {
            id: r.get(0)?,
            category: r.get(1)?,
            entity_key: r.get(2)?,
            resolution: r.get(3)?,
            note: r.get(4)?,
            resolved_at: r.get(5)?,
        })
    };
    if cat.is_empty() {
        let mut st = conn
            .prepare(
                "SELECT id, category, entity_key, resolution, note, resolved_at
                 FROM attention_resolutions ORDER BY resolved_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    } else {
        let mut st = conn
            .prepare(
                "SELECT id, category, entity_key, resolution, note, resolved_at
                 FROM attention_resolutions WHERE category = ?1 ORDER BY resolved_at DESC, id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map(params![cat], map_row)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
}

pub fn upsert_attention_resolution(
    conn: &Connection,
    req: &crate::models::UpsertAttentionResolutionRequest,
) -> Result<crate::models::AttentionResolutionRow, String> {
    let category = req.category.trim();
    let entity_key = req.entity_key.trim();
    let resolution = req.resolution.trim();
    if category.is_empty() || entity_key.is_empty() || resolution.is_empty() {
        return Err("category, entity_key, and resolution are required.".into());
    }
    conn.execute(
        "INSERT INTO attention_resolutions (category, entity_key, resolution, note, resolved_at)
         VALUES (?1, ?2, ?3, ?4, datetime('now', 'localtime'))
         ON CONFLICT(category, entity_key) DO UPDATE SET
           resolution = excluded.resolution,
           note = excluded.note,
           resolved_at = datetime('now', 'localtime')",
        params![category, entity_key, resolution, req.note.trim()],
    )
    .map_err(|e| format!("Failed saving attention resolution: {}", e))?;
    conn.query_row(
        "SELECT id, category, entity_key, resolution, note, resolved_at
         FROM attention_resolutions WHERE category = ?1 AND entity_key = ?2",
        params![category, entity_key],
        |r| {
            Ok(crate::models::AttentionResolutionRow {
                id: r.get(0)?,
                category: r.get(1)?,
                entity_key: r.get(2)?,
                resolution: r.get(3)?,
                note: r.get(4)?,
                resolved_at: r.get(5)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn delete_attention_resolution(
    conn: &Connection,
    category: &str,
    entity_key: &str,
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM attention_resolutions WHERE category = ?1 AND entity_key = ?2",
        params![category.trim(), entity_key.trim()],
    )
    .map_err(|e| format!("Failed deleting attention resolution: {}", e))?;
    Ok(())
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

pub fn bulk_update_bill_statuses(
    conn: &mut Connection,
    req: &BulkUpdateBillStatusRequest,
) -> Result<usize, String> {
    if req.bill_ids.is_empty() {
        return Err("Select at least one bill to update status.".into());
    }
    if req.bill_ids.len() > 5000 {
        return Err("Bulk status update is limited to 5,000 bills at once.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = req.bill_ids.iter().copied().collect();
    if unique_ids.len() != req.bill_ids.len() || unique_ids.iter().any(|id| *id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let next_bill_status = req
        .bill_status
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(normalize_bill_status)
        .transpose()?;
    let next_file_status = req
        .file_prep_status
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(normalize_file_prep_status)
        .transpose()?;

    if next_bill_status.is_none() && next_file_status.is_none() {
        return Err("Choose a Bill Status and/or File Preparation Status to apply.".into());
    }

    let now_ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut updated_count = 0usize;

    for &bill_id in &req.bill_ids {
        let before = get_bill_detail(&tx, bill_id)?;
        if !supports_bill_and_file_status(&before.bill_type) {
            return Err(format!(
                "Bill and file status only apply to VB-G RAM-G and WBJIT bills (bill '{}' is '{}').",
                before.bill_no, before.bill_type
            ));
        }
        let bill_changed = next_bill_status
            .as_ref()
            .is_some_and(|s| s != &before.bill_status);
        let file_changed = next_file_status
            .as_ref()
            .is_some_and(|s| s != &before.file_prep_status);

        if !bill_changed && !file_changed {
            continue;
        }

        let final_bill_status = next_bill_status
            .as_ref()
            .cloned()
            .unwrap_or_else(|| before.bill_status.clone());
        let final_file_status = next_file_status
            .as_ref()
            .cloned()
            .unwrap_or_else(|| before.file_prep_status.clone());
        let final_bill_ts = if bill_changed {
            now_ts.clone()
        } else {
            before.bill_status_updated_at.clone()
        };
        let final_file_ts = if file_changed {
            now_ts.clone()
        } else {
            before.file_prep_status_updated_at.clone()
        };

        tx.execute(
            "UPDATE bills SET
                bill_status = ?1,
                file_prep_status = ?2,
                bill_status_updated_at = ?3,
                file_prep_status_updated_at = ?4
             WHERE bill_id = ?5",
            params![
                final_bill_status,
                final_file_status,
                final_bill_ts,
                final_file_ts,
                bill_id
            ],
        )
        .map_err(|e| format!("Failed updating statuses for bill '{}': {}", before.bill_no, e))?;

        let after = get_bill_detail(&tx, bill_id)?;
        let action = match (bill_changed, file_changed) {
            (true, true) => "bill_statuses_updated",
            (true, false) => "bill_status_updated",
            (false, true) => "file_prep_status_updated",
            (false, false) => unreachable!(),
        };
        insert_bill_audit_history(
            &tx,
            action,
            current_audit_actor(),
            Some(&before),
            Some(&after),
        )?;

        let mut changes = Vec::new();
        if bill_changed {
            changes.push(format!(
                "Bill Status: {} -> {}",
                before.bill_status, after.bill_status
            ));
        }
        if file_changed {
            changes.push(format!(
                "File Prep Status: {} -> {}",
                before.file_prep_status, after.file_prep_status
            ));
        }
        tx.execute(
            "INSERT INTO audit_events (event_type, entity_key, details)
             VALUES (?1, ?2, ?3)",
            params![action, before.bill_no, changes.join("; ")],
        )
        .map_err(|e| format!("Failed logging status change: {}", e))?;

        updated_count += 1;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(updated_count)
}

/// Atomically deletes a bill after recording a full snapshot in `bill_audit_history`
/// and `audit_events`; ON DELETE CASCADE deletes child rows in `beneficiaries` and
/// `bill_allotment_map`, restoring balances.
pub fn delete_bill(conn: &mut Connection, bill_id: i64) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let before = get_bill_detail(&tx, bill_id)?;
    insert_bill_audit_history(
        &tx,
        "bill_deleted",
        current_audit_actor(),
        Some(&before),
        None,
    )?;
    tx.execute(
        "INSERT INTO audit_events (event_type, entity_key, details)
         VALUES ('bill_deleted', ?1, ?2)",
        params![
            before.bill_no,
            format!(
                "Deleted bill #{} ({}, FY {}, ₹{:.2})",
                before.bill_id, before.bill_type, before.financial_year, before.total_amount
            )
        ],
    )
    .map_err(|e| format!("Failed logging bill deletion: {}", e))?;
    let affected = tx
        .execute("DELETE FROM bills WHERE bill_id = ?1", params![bill_id])
        .map_err(|e| format!("Failed deleting bill ID '{}': {}", bill_id, e))?;
    if affected == 0 {
        return Err(format!("Bill ID '{}' does not exist.", bill_id));
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Bulk-links (or re-links) selected bills so each bill's gross amount is charged
/// against `allotment_key`, recording `bill_allotment_assigned` in `bill_audit_history`.
pub fn assign_allotment_to_bills(
    conn: &mut Connection,
    bill_ids: &[i64],
    allotment_key: &str,
    allow_overdraft: bool,
) -> Result<usize, String> {
    let target_key = allotment_key.trim().to_string();
    if bill_ids.is_empty() {
        return Err("Select at least one bill to link an allotment.".into());
    }
    if bill_ids.len() > 5000 {
        return Err("Bulk allotment assignment is limited to 5,000 bills at once.".into());
    }
    if target_key.is_empty() {
        return Err("Allotment key is required.".into());
    }
    let unique_ids: std::collections::HashSet<i64> = bill_ids.iter().copied().collect();
    if unique_ids.len() != bill_ids.len() || unique_ids.iter().any(|id| *id <= 0) {
        return Err("The selected bill IDs are invalid or duplicated.".into());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let allot_row: Option<(String, f64)> = tx
        .query_row(
            "SELECT hoa_accounting, remaining_balance
             FROM v_allotment_balances
             WHERE allotment_key = ?1",
            params![target_key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (allot_hoa, rem_balance) =
        allot_row.ok_or_else(|| format!("Allotment key '{}' not found.", target_key))?;

    let mut before_details = Vec::with_capacity(bill_ids.len());
    let mut additional_paise: i64 = 0;
    for bill_id in bill_ids {
        let detail = get_bill_detail(&tx, *bill_id)?;
        if detail.hoa_accounting != allot_hoa {
            return Err(format!(
                "Bill '{}' uses HOA {}, which does not match allotment HOA {}.",
                detail.bill_no, detail.hoa_accounting, allot_hoa
            ));
        }
        let already_on_target_paise: i64 = detail
            .allotment_charges
            .iter()
            .filter(|c| c.allotment_key == target_key)
            .map(|c| (c.amount_charged * 100.0).round() as i64)
            .sum();
        let needed_paise = (detail.total_amount * 100.0).round() as i64;
        additional_paise += needed_paise - already_on_target_paise;
        before_details.push(detail);
    }

    let rem_paise = (rem_balance * 100.0).round() as i64;
    if !allow_overdraft && additional_paise > rem_paise {
        return Err(format!(
            "OVERDRAFT BLOCKED: Allotment '{}' has ₹{:.2} remaining, cannot charge an additional ₹{:.2}.",
            target_key,
            rem_paise as f64 / 100.0,
            additional_paise as f64 / 100.0
        ));
    }

    for before in &before_details {
        tx.execute(
            "DELETE FROM bill_allotment_map WHERE bill_id = ?1",
            params![before.bill_id],
        )
        .map_err(|e| {
            format!(
                "Failed clearing existing allotment charges for '{}': {}",
                before.bill_no, e
            )
        })?;
        let charge_amt = round_money(before.total_amount);
        if charge_amt > 0.0 {
            tx.execute(
                "INSERT INTO bill_allotment_map (bill_id, bill_no, allotment_key, amount_charged)
                 VALUES (?1, ?2, ?3, ?4)",
                params![before.bill_id, before.bill_no, target_key, charge_amt],
            )
            .map_err(|e| {
                format!(
                    "Failed linking allotment '{}' to bill '{}': {}",
                    target_key, before.bill_no, e
                )
            })?;
        }
        let after = get_bill_detail(&tx, before.bill_id)?;
        insert_bill_audit_history(
            &tx,
            "bill_allotment_assigned",
            current_audit_actor(),
            Some(before),
            Some(&after),
        )?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(before_details.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BeneficiaryInput, BillAllotmentChargeInput};

    #[test]
    fn bill_numbers_are_unique_per_financial_year() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_bill_year_identity_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = open_and_init_db(&db_path).unwrap();
        let make_bill = |financial_year: &str| CreateBillRequest {
            bill_no: "REUSED-BILL-1".into(),
            bill_date: "11/08/2026".into(),
            bill_type: "WBJIT_BILLS".into(),
            sanction_order_no: "SANCTION-1".into(),
            sanction_date: "11/08/2026".into(),
            hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
            financial_year: financial_year.into(),
            purpose_text: "Duplicate number regression test".into(),
            gp_name: String::new(),
            vbgramg_bill_type: String::new(),
            bill_status: String::new(),
            file_prep_status: String::new(),
            deduction_mode: String::new(),
            it_deduction: 5.0,
            cess_deduction: 2.0,
            cgst_deduction: 3.0,
            sgst_deduction: 4.0,
            sd_deduction: 6.0,
            by_transfer: 0.0,
            by_transfers: Vec::new(),
            gross_amount_override: 0.0,
            beneficiaries: vec![BeneficiaryInput {
                beneficiary_name: "Test Payee".into(),
                amount: 100.0,
                grn_number: String::new(),
                challan_no: String::new(),
                challan_date: String::new(),
            }],
            ftos: Vec::new(),
            allotment_charges: vec![],
            allow_overdraft: true,
        };

        let first = create_bill(&mut conn, &make_bill("2025-2026")).unwrap();
        let second = create_bill(&mut conn, &make_bill("2026-2027")).unwrap();
        let mut no_deduction_bill = make_bill("2027-2028");
        no_deduction_bill.bill_no = "NO-DEDUCTION".into();
        no_deduction_bill.it_deduction = 0.0;
        no_deduction_bill.cess_deduction = 0.0;
        no_deduction_bill.cgst_deduction = 0.0;
        no_deduction_bill.sgst_deduction = 0.0;
        no_deduction_bill.sd_deduction = 0.0;
        create_bill(&mut conn, &no_deduction_bill).unwrap();
        assert_ne!(first.bill_id, second.bill_id);
        assert_eq!(first.bill_no, second.bill_no);
        assert!(create_bill(&mut conn, &make_bill("2025-2026")).is_err());
        assert_eq!(
            list_bills(&conn, None)
                .unwrap()
                .iter()
                .filter(|bill| bill.bill_no == "REUSED-BILL-1")
                .count(),
            2
        );
        save_bill_type(
            &mut conn,
            &BillTypeConfig {
                code: "MGNREGA".into(),
                display_name: "VB-G RAM-G".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: String::new(),
            },
        )
        .unwrap();
        assert_eq!(
            reassign_selected_bill_types(&mut conn, &[first.bill_id], "WBJIT_BILLS", "MGNREGA").unwrap(),
            1
        );
        assert_eq!(
            get_bill_detail(&conn, first.bill_id).unwrap().bill_type,
            "MGNREGA"
        );
        assert_eq!(
            get_bill_detail(&conn, second.bill_id).unwrap().bill_type,
            "WBJIT_BILLS"
        );
        let fy_2025_report = report_bill_deductions(&conn, "2025-2026").unwrap();
        assert_eq!(fy_2025_report.len(), 1);
        let first_report_row = &fy_2025_report[0];
        assert_eq!(first_report_row.bill_id, first.bill_id);
        assert_eq!(first_report_row.bill_type, "MGNREGA");
        assert_eq!(first_report_row.gross_amount, 100.0);
        assert_eq!(first_report_row.it_deduction, 5.0);
        assert_eq!(first_report_row.cess_deduction, 2.0);
        assert_eq!(first_report_row.cgst_deduction, 3.0);
        assert_eq!(first_report_row.sgst_deduction, 4.0);
        assert_eq!(first_report_row.sd_deduction, 6.0);
        assert_eq!(first_report_row.net_amount, 80.0);
        let report_workbook = crate::excel_export::export_bill_deductions_bytes(
            "Test Office",
            "2025-2026",
            &fy_2025_report,
        )
        .unwrap();
        assert!(report_workbook.starts_with(b"PK"));
        let fy_2026_report = report_bill_deductions(&conn, "2026-2027").unwrap();
        assert_eq!(fy_2026_report.len(), 1);
        assert_eq!(fy_2026_report[0].bill_id, second.bill_id);
        assert_eq!(fy_2026_report[0].bill_type, "WBJIT_BILLS");
        assert!(report_bill_deductions(&conn, "2027-2028")
            .unwrap()
            .is_empty());
        assert_eq!(report_bill_deductions(&conn, "ALL").unwrap().len(), 2);
        assert!(
            reassign_selected_bill_types(&mut conn, &[second.bill_id], "STANDARD", "MGNREGA")
                .is_err()
        );
        assert!(list_bill_audit_history(&conn, first.bill_id)
            .unwrap()
            .iter()
            .any(|event| event.action == "bill_type_reassigned"));
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_one_zero_zero_bill_numbers_preserve_user_selected_type() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_no_prefix_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        for bill_no in ["0100123/26-27", "01000252438/26-27"] {
            let created = create_bill(
                &mut conn,
                &CreateBillRequest {
                    bill_no: bill_no.into(),
                    bill_date: "11/08/2026".into(),
                    bill_type: "STANDARD".into(),
                    sanction_order_no: "S-1".into(),
                    sanction_date: "11/08/2026".into(),
                    hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
                    financial_year: "2026-2027".into(),
                    purpose_text: "User-selected standard bill".into(),
                    gp_name: String::new(),
                    vbgramg_bill_type: String::new(),
                    bill_status: String::new(),
                    file_prep_status: String::new(),
                deduction_mode: String::new(),
                    it_deduction: 0.0,
                    cess_deduction: 0.0,
                    cgst_deduction: 0.0,
                    sgst_deduction: 0.0,
                    sd_deduction: 0.0,
                    by_transfer: 0.0,
                    by_transfers: Vec::new(),
                    gross_amount_override: 0.0,
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: "Test Payee".into(),
                        amount: 500.0,
                        grn_number: String::new(),
                        challan_no: String::new(),
                        challan_date: String::new(),
                    }],
                    ftos: Vec::new(),
                    allotment_charges: vec![],
                    allow_overdraft: true,
                },
            )
            .unwrap();
            assert_eq!(created.bill_type, "STANDARD");
        }

        // Reopen database to confirm startup initialization does not rewrite 0100* bills to WBJIT
        drop(conn);
        let conn = open_and_init_db(&db_path).unwrap();
        let bills = list_bills(&conn, Some("2026-2027")).unwrap();
        assert_eq!(bills.len(), 2);
        assert!(bills.iter().all(|b| b.bill_type == "STANDARD"));

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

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
                CREATE TABLE allotments (
                    allotment_key TEXT PRIMARY KEY,
                    wbifms_allotment_id TEXT NOT NULL,
                    hoa_accounting TEXT NOT NULL,
                    financial_year TEXT NOT NULL,
                    allotment_date TEXT NOT NULL,
                    memo_no TEXT NOT NULL DEFAULT '',
                    allotted_amount REAL NOT NULL DEFAULT 0.0,
                    withdrawal REAL NOT NULL DEFAULT 0.0,
                    imported_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                    FOREIGN KEY (hoa_accounting) REFERENCES hoa_master(hoa_accounting)
                );
                CREATE TABLE beneficiaries (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    bill_no TEXT NOT NULL,
                    beneficiary_name TEXT NOT NULL,
                    amount REAL NOT NULL,
                    grn_number TEXT NOT NULL DEFAULT '',
                    challan_no TEXT NOT NULL DEFAULT '',
                    challan_date TEXT NOT NULL DEFAULT '',
                    FOREIGN KEY (bill_no) REFERENCES bills(bill_no) ON DELETE CASCADE
                );
                CREATE TABLE bill_allotment_map (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    bill_no TEXT NOT NULL,
                    allotment_key TEXT NOT NULL,
                    amount_charged REAL NOT NULL,
                    FOREIGN KEY (bill_no) REFERENCES bills(bill_no) ON DELETE CASCADE,
                    FOREIGN KEY (allotment_key) REFERENCES allotments(allotment_key)
                );
                INSERT INTO hoa_master (hoa_accounting, hoa_wbifms_raw, description)
                VALUES ('40-2216-03-002-001-35-00-V', '40-2216-03-002-001-35-00-V', 'Legacy HOA');
                INSERT INTO allotments (
                    allotment_key, wbifms_allotment_id, hoa_accounting, financial_year,
                    allotment_date, allotted_amount, withdrawal
                ) VALUES (
                    '40-2216-03-002-001-35-00-V|LEGACY', 'LEGACY',
                    '40-2216-03-002-001-35-00-V', '2026-2027', '01/04/2026', 500, 0
                );
                INSERT INTO bills (
                    bill_no, bill_date, bill_type, sanction_order_no, sanction_date,
                    hoa_accounting, financial_year, purpose_text
                ) VALUES (
                    'LEGACY-1', '01/04/2026', 'STANDARD', 'LEGACY-SANCTION', '01/04/2026',
                    '40-2216-03-002-001-35-00-V', '2026-2027', 'Keep during migration'
                );
                INSERT INTO beneficiaries (bill_no, beneficiary_name, amount, grn_number)
                VALUES ('LEGACY-1', 'Legacy Payee', 50, 'LEGACY-GRN');
                INSERT INTO bill_allotment_map (bill_no, allotment_key, amount_charged)
                VALUES ('LEGACY-1', '40-2216-03-002-001-35-00-V|LEGACY', 50);
                ",
            )
            .unwrap();
        }

        let mut conn = open_and_init_db(&db_path).unwrap();
        let legacy_id: i64 = conn
            .query_row(
                "SELECT bill_id FROM bills WHERE bill_no = 'LEGACY-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let legacy = get_bill_detail(&conn, legacy_id).unwrap();
        assert_eq!(legacy.bill_type, "STANDARD");
        assert_eq!(legacy.purpose_text, "Keep during migration");
        assert_eq!(legacy.net_amount, 50.0);
        assert_eq!(legacy.beneficiaries[0].beneficiary_name, "Legacy Payee");
        assert_eq!(legacy.allotment_charges[0].amount_charged, 50.0);
        add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "1459".into(),
                hoa_raw_or_accounting: "40-2216-03-002-001-35-00-V".into(),
                hoa_description: Some("PBA".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/04/2026".into(),
                memo_no: "M-1".into(),
                agency_name: String::new(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 500000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        for (bill_no, btype) in [
            ("B-STD-1", "STANDARD"),
            ("B-BEN-1", "BENEFICIARY"),
            ("B-EMD-1", "EMD"),
            ("0100999/26-27", "WBJIT_BILLS"),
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
                    gp_name: String::new(),
                    vbgramg_bill_type: String::new(),
                    bill_status: String::new(),
                    file_prep_status: String::new(),
                deduction_mode: String::new(),
                    it_deduction: 0.0,
                    cess_deduction: 0.0,
                    cgst_deduction: 0.0,
                    sgst_deduction: 0.0,
                    sd_deduction: 0.0,
                    by_transfer: 0.0,
                    by_transfers: Vec::new(),
                    gross_amount_override: 0.0,
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: "Test Payee".into(),
                        amount: 1000.0,
                        grn_number: "GRN1".into(),
                        challan_no: "CH1".into(),
                        challan_date: "01-08-2026".into(),
                    }],
                    ftos: Vec::new(),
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

        save_bill_type(
            &mut conn,
            &BillTypeConfig {
                code: "WORKS".into(),
                display_name: "Works Bill".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: "#let data = json(\"sanction_data.json\")".into(),
            },
        )
        .unwrap();
        let custom = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100123/26-27".into(),
                bill_date: "12/08/2026".into(),
                bill_type: "WORKS".into(),
                sanction_order_no: "5001".into(),
                sanction_date: "12/08/2026".into(),
                hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "Custom type".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 50.0,
                cess_deduction: 25.0,
                cgst_deduction: 10.0,
                sgst_deduction: 10.0,
                sd_deduction: 5.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Works supplier".into(),
                    amount: 1000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                ftos: Vec::new(),
                allotment_charges: vec![],
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(custom.net_amount, 900.0);
        assert_eq!(custom.it_deduction, 50.0);
        drop(conn);
        let mut conn = open_and_init_db(&db_path).unwrap();
        let custom_id: i64 = conn
            .query_row(
                "SELECT bill_id FROM bills WHERE bill_no = '0100123/26-27'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            get_bill_detail(&conn, custom_id).unwrap().bill_type,
            "WORKS"
        );
        let edited = update_bill(
            &mut conn,
            &UpdateBillRequest {
                original_bill_id: custom_id,
                bill: CreateBillRequest {
                    bill_no: "WORKS-1-CORRECTED".into(),
                    bill_date: "13/08/2026".into(),
                    bill_type: "WORKS".into(),
                    sanction_order_no: "5002".into(),
                    sanction_date: "13/08/2026".into(),
                    hoa_accounting: "40-2216-03-002-001-35-00-V".into(),
                    financial_year: "2026-2027".into(),
                    purpose_text: "Corrected".into(),
                    gp_name: String::new(),
                    vbgramg_bill_type: String::new(),
                    bill_status: String::new(),
                    file_prep_status: String::new(),
                deduction_mode: String::new(),
                    it_deduction: 100.0,
                    cess_deduction: 0.0,
                    cgst_deduction: 0.0,
                    sgst_deduction: 0.0,
                    sd_deduction: 50.0,
                    by_transfer: 0.0,
                    by_transfers: Vec::new(),
                    gross_amount_override: 0.0,
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: "Corrected supplier".into(),
                        amount: 1000.0,
                        grn_number: "GRN".into(),
                        challan_no: "".into(),
                        challan_date: "".into(),
                    }],
                    ftos: Vec::new(),
                    allotment_charges: vec![],
                    allow_overdraft: false,
                },
            },
        )
        .unwrap();
        assert_eq!(edited.bill_no, "WORKS-1-CORRECTED");
        assert_eq!(edited.net_amount, 850.0);
        let history = list_bill_audit_history(&conn, custom_id).unwrap();
        let edit_event = history
            .iter()
            .find(|event| event.action == "bill_updated")
            .unwrap();
        let restored = undo_bill_audit_history(&mut conn, custom_id, edit_event.id).unwrap();
        assert_eq!(restored.bill_no, "0100123/26-27");
        assert_eq!(restored.purpose_text, "Custom type");
        assert_eq!(restored.net_amount, 900.0);
        assert!(list_bill_audit_history(&conn, custom_id)
            .unwrap()
            .iter()
            .find(|event| event.id == edit_event.id)
            .unwrap()
            .undone_at
            .is_some());
        assert_eq!(
            deactivate_bill_type(
                &mut conn,
                "WORKS",
                &DeactivateBillTypeRequest {
                    replacement_code: "STANDARD".into(),
                },
            )
            .unwrap(),
            1
        );
        assert_eq!(
            get_bill_detail(&conn, custom_id).unwrap().bill_type,
            "STANDARD"
        );
        let reassignment = list_bill_audit_history(&conn, custom_id)
            .unwrap()
            .into_iter()
            .find(|event| event.action == "bill_type_deactivation_reassigned")
            .unwrap();
        assert!(undo_bill_audit_history(&mut conn, custom_id, reassignment.id).is_err());
        assert!(save_bill_type(
            &mut conn,
            &BillTypeConfig {
                code: "WORKS".into(),
                display_name: "Works Bill".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: "#let data = json(\"sanction_data.json\")".into(),
            },
        )
        .is_err());
        save_bill_type(
            &mut conn,
            &BillTypeConfig {
                code: "WORKS_NEW".into(),
                display_name: "Works Bill (New)".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: "#let data = json(\"sanction_data.json\")".into(),
            },
        )
        .unwrap();
        assert_eq!(
            get_bill_detail(&conn, custom_id).unwrap().bill_type,
            "STANDARD"
        );
        let configured_types = list_bill_types(&conn, true).unwrap();
        assert!(configured_types
            .iter()
            .any(|bill_type| bill_type.code == "WORKS" && !bill_type.active));
        assert!(configured_types
            .iter()
            .any(|bill_type| bill_type.code == "WORKS_NEW" && bill_type.active));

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
                INSERT INTO beneficiaries (bill_id, bill_no, beneficiary_name, amount) VALUES
                  ((SELECT bill_id FROM bills WHERE bill_no = 'B1'), 'B1', 'Payee 1', 17776.0),
                  ((SELECT bill_id FROM bills WHERE bill_no = 'B2'), 'B2', 'Payee 2', 13772.0);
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

    #[test]
    fn test_emd_pba_and_wbjit_mgnrega_reports() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_reports_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("reports.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        upsert_parsed_allotments(
            &mut conn,
            &[
                ParsedAllotmentRow {
                    allotment_key: "40-2505-02-101-011-00-31-02-V|S1|WB1".into(),
                    wbifms_allotment_id: "S1".into(),
                    hoa_wbifms_raw: "40-2505-02-101-011-00-31-02-V".into(),
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    financial_year: "2026-2027".into(),
                    allotment_date: "11/12/2026".into(),
                    memo_no: "".into(),
                    agency_name: "GPO DIGNAGAR 3201009008 MGNREGS".into(),
                    remarks: String::new(),
                    allotment_type: String::new(),
                    allotted_amount: 100000.0,
                    withdrawal: 0.0,
                },
                ParsedAllotmentRow {
                    allotment_key: "40-2505-02-101-011-00-31-02-V|S1|WB2".into(),
                    wbifms_allotment_id: "S1".into(),
                    hoa_wbifms_raw: "40-2505-02-101-011-00-31-02-V".into(),
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    financial_year: "2026-2027".into(),
                    allotment_date: "11/12/2026".into(),
                    memo_no: "".into(),
                    agency_name: "GPO CHAKDIGNAGAR 3201009006 MGNREGS".into(),
                    remarks: String::new(),
                    allotment_type: String::new(),
                    allotted_amount: 250000.0,
                    withdrawal: 0.0,
                },
                ParsedAllotmentRow {
                    allotment_key: "40-2505-02-101-011-00-31-02-V|S1|WB3".into(),
                    wbifms_allotment_id: "S1".into(),
                    hoa_wbifms_raw: "40-2505-02-101-011-00-31-02-V".into(),
                    hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                    financial_year: "2026-2027".into(),
                    allotment_date: "11/12/2026".into(),
                    memo_no: "".into(),
                    agency_name: "GPO DOGACHI 3201009009 MGNREGS".into(),
                    remarks: String::new(),
                    allotment_type: String::new(),
                    allotted_amount: 150000.0,
                    withdrawal: 0.0,
                },
            ],
            vec![],
        )
        .unwrap();

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "010001".into(),
                bill_date: "12/12/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "501".into(),
                sanction_date: "12/12/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G WAGE PAYMENT BILL OF CHAKDIGNAGAR GRAM PANCHAYAT"
                        .into(),
                    amount: 50000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                ftos: Vec::new(),
                allotment_charges: vec![],
                allow_overdraft: false,
            },
        )
        .unwrap();

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "010002".into(),
                bill_date: "12/12/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "502".into(),
                sanction_date: "12/12/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM G WAGE PAYMENT BILL OF DOGACHHI GP".into(),
                    amount: 40000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                ftos: Vec::new(),
                allotment_charges: vec![],
                allow_overdraft: false,
            },
        )
        .unwrap();

        let rep = report_wbjit_mgnrega(&conn, "2026-2027").unwrap();
        // CHAKDIGNAGAR must NOT leak into DIGNAGAR
        let dignagar = rep
            .gp_rows
            .iter()
            .find(|r| r.gp_name == "DIGNAGAR")
            .unwrap();
        assert_eq!(dignagar.total_billed, 0.0);
        assert_eq!(dignagar.available_balance, 100000.0);

        let chak = rep
            .gp_rows
            .iter()
            .find(|r| r.gp_name == "CHAKDIGNAGAR")
            .unwrap();
        assert_eq!(chak.total_billed, 50000.0);
        assert_eq!(chak.available_balance, 200000.0);

        // DOGACHHI in bill matches DOGACHI in MGNREGS allotment
        let dogachi = rep.gp_rows.iter().find(|r| r.gp_name == "DOGACHI").unwrap();
        assert_eq!(dogachi.total_billed, 40000.0);
        assert_eq!(dogachi.available_balance, 110000.0);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_new_features_db_operations() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_new_features_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        // 1. Fresh DB has blank office details and includes MGNREGA (VB-G RAM-G) + WBJIT_BILLS (WBJIT) built-ins, without duplicate VBGRAMG
        let settings = get_settings(&conn).unwrap();
        assert_eq!(settings.office_name, "");
        assert_eq!(settings.ddo_code, "");
        let types = list_bill_types(&conn, true).unwrap();
        assert!(types.iter().any(|t| t.code == "MGNREGA" && t.display_name == "VB-G RAM-G" && t.active));
        assert!(types.iter().any(|t| t.code == "WBJIT_BILLS" && t.display_name == "WBJIT" && t.active));
        assert!(!types.iter().any(|t| t.code == "VBGRAMG"));

        // 2. Create custom financial year & verify list includes current FY + custom FY
        let created_fy = create_financial_year(&conn, "2028-2029").unwrap();
        assert_eq!(created_fy, "2028-2029");
        assert!(create_financial_year(&conn, "2028-2030").is_err());
        let fys = list_financial_years(&conn).unwrap();
        assert!(fys.contains(&"2028-2029".to_string()));
        assert!(fys.contains(&current_indian_fy()));

        // 3. Inactive bill type deletion works only after deactivation and with 0 bills
        save_bill_type(
            &mut conn,
            &BillTypeConfig {
                code: "TEMP_TYPE".into(),
                display_name: "Temp Type".into(),
                entry_mode: "STANDARD".into(),
                active: true,
                template_source: String::new(),
            },
        )
        .unwrap();
        assert!(delete_inactive_bill_type(&mut conn, "TEMP_TYPE").is_err());
        deactivate_bill_type(
            &mut conn,
            "TEMP_TYPE",
            &DeactivateBillTypeRequest {
                replacement_code: "STANDARD".into(),
            },
        )
        .unwrap();
        delete_inactive_bill_type(&mut conn, "TEMP_TYPE").unwrap();
        assert!(!list_bill_types(&conn, true)
            .unwrap()
            .iter()
            .any(|t| t.code == "TEMP_TYPE"));

        // 4. Editable allotment + remarks column + linked bill_allotment_map update
        let added = add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "ALLOT-1".into(),
                hoa_raw_or_accounting: "40-2216-03-002-001-35-00-V".into(),
                hoa_description: Some("Housing".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-10".into(),
                agency_name: "Test Agency".into(),
                remarks: "Initial remark".into(),
                allotment_type: "E-BILLING".into(),
                allotted_amount: 10000.0,
                withdrawal: 500.0,
            },
        )
        .unwrap();
        assert_eq!(added.remarks, "Initial remark");

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "B-ALLOT-1".into(),
                bill_date: "02/05/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "SO-1".into(),
                sanction_date: "02/05/2026".into(),
                hoa_accounting: added.hoa_accounting.clone(),
                financial_year: "2026-2027".into(),
                purpose_text: "Test".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Payee".into(),
                    amount: 2000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: Vec::new(),
                allotment_charges: vec![BillAllotmentChargeInput {
                    allotment_key: added.allotment_key.clone(),
                    amount_charged: 2000.0,
                }],
                allow_overdraft: false,
            },
        )
        .unwrap();

        let edited = update_allotment(
            &mut conn,
            &UpdateAllotmentRequest {
                original_allotment_key: added.allotment_key.clone(),
                wbifms_allotment_id: "ALLOT-1-REV".into(),
                hoa_accounting: added.hoa_accounting.clone(),
                hoa_description: Some("Housing Updated".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "03/05/2026".into(),
                memo_no: "M-11".into(),
                agency_name: "Updated Agency".into(),
                remarks: "Verified by DDO".into(),
                allotment_type: "WBJIT".into(),
                allotted_amount: 12000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();
        assert_eq!(edited.wbifms_allotment_id, "ALLOT-1-REV");
        assert_eq!(edited.remarks, "Verified by DDO");
        assert_eq!(edited.allotment_type, "WBJIT");
        assert_eq!(edited.total_billed, 2000.0);
        assert_eq!(edited.remaining_balance, 10000.0);

        // 5. Save user office settings, then Delete All Data -> backup file exists & settings survive
        let mut custom_settings = settings;
        custom_settings.office_name = "Custom Block Office".into();
        save_settings(&mut conn, &custom_settings).unwrap();

        let wipe = delete_all_data_with_backup(&mut conn, &db_path).unwrap();
        let backup_file = std::path::Path::new(&wipe.backup_path);
        assert!(backup_file.is_file());
        let (bak_hoas, bak_allots, bak_bills) = validate_backup_sqlite(backup_file).unwrap();
        assert!(bak_hoas >= 1 && bak_allots == 1 && bak_bills == 1);

        assert!(list_allotments(&conn, Some("ALL"), None).unwrap().is_empty());
        assert!(list_bills(&conn, Some("ALL")).unwrap().is_empty());
        assert!(list_hoas(&conn).unwrap().is_empty());
        assert_eq!(get_settings(&conn).unwrap().office_name, "Custom Block Office");

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_bill_logs_audit_snapshot_and_bulk_assign_allotment_respects_overdraft() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_audit_delete_assign_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let hoa = "2215-01-196-00-001-31-00-V";
        let allot = add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "ALLOT-BULK-1".into(),
                hoa_raw_or_accounting: hoa.into(),
                hoa_description: Some("Test HOA".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-1".into(),
                agency_name: "Agency".into(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 5000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        let make_bill = |no: &str, amt: f64| CreateBillRequest {
            bill_no: no.into(),
            bill_date: "05/05/2026".into(),
            bill_type: "STANDARD".into(),
            sanction_order_no: "SO-1".into(),
            sanction_date: "05/05/2026".into(),
            hoa_accounting: hoa.into(),
            financial_year: "2026-2027".into(),
            purpose_text: "Work".into(),
            gp_name: String::new(),
            vbgramg_bill_type: String::new(),
            bill_status: String::new(),
            file_prep_status: String::new(),
            deduction_mode: String::new(),
            it_deduction: 0.0,
            cess_deduction: 0.0,
            cgst_deduction: 0.0,
            sgst_deduction: 0.0,
            sd_deduction: 0.0,
            by_transfer: 0.0,
            by_transfers: Vec::new(),
            gross_amount_override: 0.0,
            beneficiaries: vec![BeneficiaryInput {
                beneficiary_name: "Payee".into(),
                amount: amt,
                grn_number: String::new(),
                challan_no: String::new(),
                challan_date: String::new(),
            }],
            ftos: Vec::new(),
            allotment_charges: Vec::new(),
            allow_overdraft: false,
        };

        let b1 = create_bill(&mut conn, &make_bill("B-DEL-1", 3000.0)).unwrap();
        let b2 = create_bill(&mut conn, &make_bill("B-DEL-2", 3000.0)).unwrap();

        // Overdraft blocked when linking both (6000 > 5000)
        let overdraft_err =
            assign_allotment_to_bills(&mut conn, &[b1.bill_id, b2.bill_id], &allot.allotment_key, false)
                .unwrap_err();
        assert!(overdraft_err.contains("OVERDRAFT BLOCKED"));

        // Linking just b1 succeeds and updates allotment balance
        let linked =
            assign_allotment_to_bills(&mut conn, &[b1.bill_id], &allot.allotment_key, false)
                .unwrap();
        assert_eq!(linked, 1);
        let refreshed_b1 = get_bill_detail(&conn, b1.bill_id).unwrap();
        assert_eq!(refreshed_b1.allotment_charges.len(), 1);
        assert_eq!(refreshed_b1.allotment_charges[0].amount_charged, 3000.0);

        // Delete b1 and verify audit snapshot is preserved
        delete_bill(&mut conn, b1.bill_id).unwrap();
        assert!(get_bill_detail(&conn, b1.bill_id).is_err());
        let history = list_bill_audit_history(&conn, b1.bill_id).unwrap();
        assert!(history.iter().any(|ev| ev.action == "bill_deleted" && ev.before.is_some()));
        let event_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_events WHERE event_type = 'bill_deleted' AND entity_key = 'B-DEL-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(event_count, 1);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn financial_year_edit_and_delete_guard_bill_data() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_fy_edit_delete_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let fy_empty = create_financial_year(&conn, "2029-2030").unwrap();
        assert_eq!(fy_empty, "2029-2030");
        delete_financial_year(&mut conn, &fy_empty).unwrap();
        assert!(!list_financial_years(&conn).unwrap().contains(&fy_empty));

        let fy_src = create_financial_year(&conn, "2030-2031").unwrap();
        let hoa = "2215-01-196-00-001-31-00-V";
        let _bill = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "FY-BILL-1".into(),
                bill_date: "01/06/2030".into(),
                bill_type: "STANDARD".into(),
                sanction_order_no: "SO-30".into(),
                sanction_date: "01/06/2030".into(),
                hoa_accounting: hoa.into(),
                financial_year: fy_src.clone(),
                purpose_text: "FY Move".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Vendor".into(),
                    amount: 1000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: Vec::new(),
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();

        // Deleting an FY with bill data must be blocked
        let del_err = delete_financial_year(&mut conn, &fy_src).unwrap_err();
        assert!(del_err.contains("1 bill(s) exist"));

        // Editing/renaming that FY moves the bill & audit records cleanly
        let renamed = update_financial_year(&mut conn, &fy_src, "2031-2032").unwrap();
        assert_eq!(renamed, "2031-2032");
        assert!(list_bills(&conn, Some("2030-2031")).unwrap().is_empty());
        assert_eq!(list_bills(&conn, Some("2031-2032")).unwrap().len(), 1);
        assert!(delete_financial_year(&mut conn, "2031-2032").is_err());

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vbgramg_ftos_statuses_wage_deduction_guard_and_bill_date_sort() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_vbgramg_test_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let hoa = "40-2505-02-101-011-00-31-02-V";

        // Wage Bill must reject deductions
        let wage_err = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100999001".into(),
                bill_date: "15/12/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "7001".into(),
                sanction_date: "15/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "ASANNAGAR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 100.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Wage Bill Payment of ASANNAGAR Gram Panchayat".into(),
                    amount: 5000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![BillFtoInput {
                    fto_no: "FTO-1".into(),
                    fto_amount: 5000.0,
                    ..Default::default()
                }],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap_err();
        assert!(wage_err.contains("Wage Bill cannot have any deductions"));

        // Older bill date created FIRST, then newer bill date, then backdated bill created LAST
        let b_mid = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100999002".into(),
                bill_date: "15/12/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "7002".into(),
                sanction_date: "15/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "ASANNAGAR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Wage Bill Payment of ASANNAGAR Gram Panchayat".into(),
                    amount: 5000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![
                    BillFtoInput { fto_no: "FTO-A".into(), fto_amount: 2000.0, ..Default::default() },
                    BillFtoInput { fto_no: "FTO-B".into(), fto_amount: 3000.0, ..Default::default() },
                ],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(b_mid.bill_status, "Prepared");
        assert_eq!(b_mid.file_prep_status, "Pending");
        assert_eq!(b_mid.ftos.len(), 2);
        assert!(!b_mid.bill_status_updated_at.is_empty());

        let b_new = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100999003".into(),
                bill_date: "20/12/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "7003".into(),
                sanction_date: "20/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Materials Bill Payment".into(),
                gp_name: "BHALUKA".into(),
                vbgramg_bill_type: "Materials Bill".into(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 100.0,
                cess_deduction: 0.0,
                cgst_deduction: 50.0,
                sgst_deduction: 50.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Materials Bill Payment of BHALUKA Gram Panchayat".into(),
                    amount: 10000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![BillFtoInput { fto_no: "FTO-C".into(), fto_amount: 10000.0, ..Default::default() }],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(b_new.net_amount, 9800.0);

        // Backdated bill created LAST -> must NOT appear first in list_bills!
        let _b_old = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100999004".into(),
                bill_date: "01/12/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "7004".into(),
                sanction_date: "01/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "RUIPUKUR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Wage Bill Payment of RUIPUKUR Gram Panchayat".into(),
                    amount: 1000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();

        let listed = list_bills(&conn, Some("2026-2027")).unwrap();
        assert_eq!(
            listed.iter().map(|b| b.bill_no.as_str()).collect::<Vec<_>>(),
            vec!["0100999003", "0100999002", "0100999004"]
        );

        // Bulk status change + audit history log check (VB-G RAM-G and WBJIT only)
        let b_std = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "STD/26-27/001".into(),
                bill_date: "21/12/2026".into(),
                bill_type: "STANDARD".into(),
                sanction_order_no: "8001".into(),
                sanction_date: "21/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "Contingency".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: "Prepared".into(),
                file_prep_status: "Pending".into(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Vendor".into(),
                    amount: 500.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(b_std.bill_status, "");
        assert_eq!(b_std.file_prep_status, "");
        assert_eq!(b_std.bill_status_updated_at, "");
        assert!(
            bulk_update_bill_statuses(
                &mut conn,
                &BulkUpdateBillStatusRequest {
                    bill_ids: vec![b_std.bill_id],
                    bill_status: Some("Submitted".into()),
                    file_prep_status: None,
                },
            )
            .is_err()
        );

        let b_wbjit = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "WBJIT/26-27/001".into(),
                bill_date: "21/12/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "8002".into(),
                sanction_date: "21/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "WBJIT".into(),
                gp_name: String::new(),
                vbgramg_bill_type: String::new(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                deduction_mode: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Agency".into(),
                    amount: 700.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(b_wbjit.bill_status, "Prepared");
        assert_eq!(b_wbjit.file_prep_status, "Pending");

        let updated = bulk_update_bill_statuses(
            &mut conn,
            &BulkUpdateBillStatusRequest {
                bill_ids: vec![b_mid.bill_id, b_new.bill_id, b_wbjit.bill_id],
                bill_status: Some("Submitted".into()),
                file_prep_status: Some("Send Today".into()),
            },
        )
        .unwrap();
        assert_eq!(updated, 3);

        let after_mid = get_bill_detail(&conn, b_mid.bill_id).unwrap();
        assert_eq!(after_mid.bill_status, "Submitted");
        assert_eq!(after_mid.file_prep_status, "Send Today");
        let hist = list_bill_audit_history(&conn, b_mid.bill_id).unwrap();
        assert!(hist.iter().any(|h| h.action == "bill_statuses_updated"));

        // FTO-wise deductions for Materials Bill and Admin Bill
        let fto_ded_bill = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "0100999005".into(),
                bill_date: "22/12/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "7005".into(),
                sanction_date: "22/12/2026".into(),
                hoa_accounting: hoa.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Materials Bill Payment".into(),
                gp_name: "DOGACHHI".into(),
                vbgramg_bill_type: "Materials Bill".into(),
                deduction_mode: "FTO_WISE".into(),
                bill_status: String::new(),
                file_prep_status: String::new(),
                it_deduction: 0.0,
                cess_deduction: 0.0,
                cgst_deduction: 0.0,
                sgst_deduction: 0.0,
                sd_deduction: 0.0,
                by_transfer: 0.0,
                by_transfers: Vec::new(),
                gross_amount_override: 0.0,
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "VB-G RAM-G Materials Bill Payment of DOGACHHI Gram Panchayat".into(),
                    amount: 5000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![
                    BillFtoInput {
                        fto_no: "FTO-MAT-1".into(),
                        fto_amount: 3000.0,
                        it_deduction: 60.0,
                        cess_deduction: 30.0,
                        cgst_deduction: 0.0,
                        sgst_deduction: 0.0,
                        sd_deduction: 0.0,
                    },
                    BillFtoInput {
                        fto_no: "FTO-MAT-2".into(),
                        fto_amount: 2000.0,
                        it_deduction: 40.0,
                        cess_deduction: 0.0,
                        cgst_deduction: 20.0,
                        sgst_deduction: 20.0,
                        sd_deduction: 0.0,
                    },
                ],
                allotment_charges: Vec::new(),
                allow_overdraft: false,
            },
        )
        .unwrap();
        assert_eq!(fto_ded_bill.deduction_mode, "FTO_WISE");
        assert_eq!(fto_ded_bill.it_deduction, 100.0);
        assert_eq!(fto_ded_bill.cess_deduction, 30.0);
        assert_eq!(fto_ded_bill.cgst_deduction, 20.0);
        assert_eq!(fto_ded_bill.sgst_deduction, 20.0);
        assert_eq!(fto_ded_bill.sd_deduction, 0.0);
        assert_eq!(fto_ded_bill.net_amount, 4830.0);
        assert_eq!(fto_ded_bill.ftos[0].net_amount, 2910.0);
        assert_eq!(fto_ded_bill.ftos[1].net_amount, 1920.0);

        // SSK Bill must reject FTO_WISE deductions
        assert!(
            create_bill(
                &mut conn,
                &CreateBillRequest {
                    bill_no: "0100999006".into(),
                    bill_date: "22/12/2026".into(),
                    bill_type: "MGNREGA".into(),
                    sanction_order_no: "7006".into(),
                    sanction_date: "22/12/2026".into(),
                    hoa_accounting: hoa.into(),
                    financial_year: "2026-2027".into(),
                    purpose_text: "VB-G RAM-G SSK Bill Payment".into(),
                    gp_name: "DOGACHHI".into(),
                    vbgramg_bill_type: "SSK Bill".into(),
                    deduction_mode: "FTO_WISE".into(),
                    ftos: vec![BillFtoInput {
                        fto_no: "FTO-SSK-1".into(),
                        fto_amount: 1000.0,
                        it_deduction: 50.0,
                        ..Default::default()
                    }],
                    beneficiaries: vec![BeneficiaryInput {
                        beneficiary_name: "SSK".into(),
                        amount: 1000.0,
                        grn_number: String::new(),
                        challan_no: String::new(),
                        challan_date: String::new(),
                    }],
                    ..Default::default()
                },
            )
            .is_err()
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn allotment_pdf_storage_and_vbgramg_gp_reports_work() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_allot_pdf_gp_reports_{}",
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        let hoa_others = "40-2505-02-101-011-00-31-02-V";
        let hoa_sc = "40-2505-02-789-011-00-31-02-V";
        let hoa_st = "40-2505-02-796-011-00-31-02-V";

        let a1 = add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "AL-OTH-1".into(),
                hoa_raw_or_accounting: hoa_others.into(),
                hoa_description: Some("MGNREGS OTHERS".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-1".into(),
                agency_name: "ASANNAGAR GP MGNREGS".into(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 10000.0,
                withdrawal: 1000.0,
            },
        )
        .unwrap();
        let _a2 = add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "AL-SC-1".into(),
                hoa_raw_or_accounting: hoa_sc.into(),
                hoa_description: Some("MGNREGS SC".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "02/05/2026".into(),
                memo_no: "M-2".into(),
                agency_name: "ASANNAGAR GP MGNREGS".into(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 5000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();
        let _a3 = add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "AL-ST-1".into(),
                hoa_raw_or_accounting: hoa_st.into(),
                hoa_description: Some("MGNREGS ST".into()),
                financial_year: "2026-2027".into(),
                allotment_date: "03/05/2026".into(),
                memo_no: "M-3".into(),
                agency_name: "DOGACHI GP MGNREGS".into(),
                remarks: String::new(),
                allotment_type: String::new(),
                allotted_amount: 4000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        // Allotment PDF attach / retrieve / delete + invalid PDF guard
        assert!(save_allotment_pdf(&mut conn, &db_path, &a1.allotment_key, "bad.txt", b"not a pdf").is_err());
        let saved_pdf = save_allotment_pdf(
            &mut conn,
            &db_path,
            &a1.allotment_key,
            "sanction_al_oth_1.pdf",
            b"%PDF-1.4 sample allotment",
        )
        .unwrap();
        assert!(saved_pdf.has_pdf);
        assert_eq!(saved_pdf.pdf_filename, "sanction_al_oth_1.pdf");
        let (dl_name, dl_bytes) = get_allotment_pdf_bytes(&conn, &db_path, &a1.allotment_key).unwrap();
        assert_eq!(dl_name, "sanction_al_oth_1.pdf");
        assert!(dl_bytes.starts_with(b"%PDF-1.4"));

        // Bills across ASANNAGAR (Submitted + Pending, Passed + Done) & DOGACHHI (Submitted + Send Today)
        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "VB-GP-1".into(),
                bill_date: "10/06/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "S1".into(),
                sanction_date: "10/06/2026".into(),
                hoa_accounting: hoa_others.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "ASANNAGAR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: "Submitted".into(),
                file_prep_status: "Pending".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Payee".into(),
                    amount: 3000.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![
                    BillFtoInput { fto_no: "FTO-G1-A".into(), fto_amount: 1000.0, ..Default::default() },
                    BillFtoInput { fto_no: "FTO-G1-B".into(), fto_amount: 2000.0, ..Default::default() },
                ],
                ..Default::default()
            },
        )
        .unwrap();

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "VB-GP-2".into(),
                bill_date: "11/06/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "S2".into(),
                sanction_date: "11/06/2026".into(),
                hoa_accounting: hoa_sc.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "ASANNAGAR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: "Passed".into(),
                file_prep_status: "Done".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Payee".into(),
                    amount: 1500.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![BillFtoInput { fto_no: "FTO-G2-A".into(), fto_amount: 1500.0, ..Default::default() }],
                ..Default::default()
            },
        )
        .unwrap();

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "VB-GP-3".into(),
                bill_date: "12/06/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "S3".into(),
                sanction_date: "12/06/2026".into(),
                hoa_accounting: hoa_st.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "DOGACHHI".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: "Submitted".into(),
                file_prep_status: "Send Today".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Payee".into(),
                    amount: 2500.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![BillFtoInput { fto_no: "FTO-G3-A".into(), fto_amount: 2500.0, ..Default::default() }],
                ..Default::default()
            },
        )
        .unwrap();

        // Also verify WBJIT_BILLS & non-2505 HOAs are excluded from VB-G RAM-G GP reports,
        // and Passed + Done does NOT count toward Ready# (only Submitted + Done counts).
        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "WBJIT-EX-1".into(),
                bill_date: "14/06/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "W1".into(),
                sanction_date: "14/06/2026".into(),
                hoa_accounting: hoa_sc.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "Other scheme".into(),
                gp_name: "ASANNAGAR".into(),
                bill_status: "Submitted".into(),
                file_prep_status: "Pending".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Agency".into(),
                    amount: 7777.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ..Default::default()
            },
        )
        .unwrap();

        create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "VB-GP-4".into(),
                bill_date: "15/06/2026".into(),
                bill_type: "MGNREGA".into(),
                sanction_order_no: "S4".into(),
                sanction_date: "15/06/2026".into(),
                hoa_accounting: hoa_others.into(),
                financial_year: "2026-2027".into(),
                purpose_text: "VB-G RAM-G Wage Bill Payment".into(),
                gp_name: "ASANNAGAR".into(),
                vbgramg_bill_type: "Wage Bill".into(),
                bill_status: "Submitted".into(),
                file_prep_status: "Done".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Payee".into(),
                    amount: 1200.0,
                    grn_number: String::new(),
                    challan_no: String::new(),
                    challan_date: String::new(),
                }],
                ftos: vec![BillFtoInput { fto_no: "FTO-G4-A".into(), fto_amount: 1200.0, ..Default::default() }],
                ..Default::default()
            },
        )
        .unwrap();

        let gp_allot = report_vbgramg_gp_allotment_exp(&conn, "2026-2027").unwrap();
        let asannagar_a = gp_allot.rows.iter().find(|r| r.gp_name == "ASANNAGAR").unwrap();
        assert_eq!(asannagar_a.others_allotted, 9000.0);
        assert_eq!(asannagar_a.others_expenditure, 4200.0);
        assert_eq!(asannagar_a.others_unspent, 4800.0);
        assert_eq!(asannagar_a.sc_allotted, 5000.0);
        assert_eq!(asannagar_a.sc_expenditure, 1500.0);
        assert_eq!(asannagar_a.sc_unspent, 3500.0);
        assert_eq!(asannagar_a.total_allotted, 14000.0);
        assert_eq!(asannagar_a.total_expenditure, 5700.0);
        assert_eq!(asannagar_a.total_unspent, 8300.0);

        let dogachhi_a = gp_allot.rows.iter().find(|r| r.gp_name == "DOGACHHI").unwrap();
        assert_eq!(dogachhi_a.st_allotted, 4000.0);
        assert_eq!(dogachhi_a.st_expenditure, 2500.0);
        assert_eq!(dogachhi_a.st_unspent, 1500.0);

        let gp_status = report_vbgramg_gp_status(&conn, "2026-2027").unwrap();
        // Total bills must exclude WBJIT-EX-1 (only 4 MGNREGA bills)
        assert_eq!(gp_status.totals.bill_count, 4);
        let asannagar_s = gp_status.rows.iter().find(|r| r.gp_name == "ASANNAGAR").unwrap();
        assert_eq!(asannagar_s.fto_count, 4);
        assert_eq!(asannagar_s.bill_count, 3);
        assert_eq!(asannagar_s.submitted_bill_count, 2);
        assert_eq!(asannagar_s.submitted_bill_amount, 4200.0);
        assert_eq!(asannagar_s.passed_bill_count, 1);
        assert_eq!(asannagar_s.passed_bill_amount, 1500.0);
        assert_eq!(asannagar_s.fto_hard_copy_pending_count, 2);
        assert_eq!(asannagar_s.fto_hard_copy_pending_amount, 3000.0);
        assert_eq!(asannagar_s.bill_hard_copy_pending_count, 1);
        assert_eq!(asannagar_s.bill_hard_copy_pending_amount, 3000.0);
        // Ready# counts ONLY Submitted + Done (1200.0), NOT Passed + Done (1500.0)!
        assert_eq!(asannagar_s.bill_hard_copy_ready_count, 1);
        assert_eq!(asannagar_s.bill_hard_copy_ready_amount, 1200.0);

        let dogachhi_s = gp_status.rows.iter().find(|r| r.gp_name == "DOGACHHI").unwrap();
        assert_eq!(dogachhi_s.bill_send_today_count, 1);
        assert_eq!(dogachhi_s.bill_send_today_amount, 2500.0);

        let cleared_pdf = delete_allotment_pdf(&mut conn, &db_path, &a1.allotment_key).unwrap();
        assert!(!cleared_pdf.has_pdf);

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_v130_wbjit_missing_pdf_exclusion_resolutions_treasury_and_ftos() {
        let dir = std::env::temp_dir().join(format!(
            "wbifms_v130_test_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("wbifms.db");
        let mut conn = open_and_init_db(&db_path).unwrap();

        upsert_hoa(
            &conn,
            &HoaMaster {
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_wbifms_raw: "40-2505-02-101-011-00-31-02-V".into(),
                description: "Test HOA".into(),
            },
        )
        .unwrap();

        // 1. WBJIT allotment excluded from missing-pdf; E-BILLING allotment included
        add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "D-WBJIT-1".into(),
                hoa_raw_or_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_description: None,
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-1".into(),
                agency_name: "Test".into(),
                remarks: "".into(),
                allotment_type: "WBJIT".into(),
                allotted_amount: 10000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();
        add_manual_allotment(
            &mut conn,
            &ManualAllotmentInput {
                wbifms_allotment_id: "EBILL-1".into(),
                hoa_raw_or_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                hoa_description: None,
                financial_year: "2026-2027".into(),
                allotment_date: "01/05/2026".into(),
                memo_no: "M-2".into(),
                agency_name: "Test".into(),
                remarks: "".into(),
                allotment_type: "E-BILLING".into(),
                allotted_amount: 5000.0,
                withdrawal: 0.0,
            },
        )
        .unwrap();

        // 2. Two duplicate Standard bills + one FY mismatch bill + one WBJIT bill with FTO-wise deductions
        let mk_std = |no: &str, dt: &str, fy: &str| CreateBillRequest {
            bill_no: no.into(),
            bill_date: dt.into(),
            bill_type: "STANDARD".into(),
            sanction_order_no: "S1".into(),
            sanction_date: dt.into(),
            hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
            financial_year: fy.into(),
            purpose_text: "Test".into(),
            beneficiaries: vec![BeneficiaryInput {
                beneficiary_name: "Payee A".into(),
                amount: 1000.0,
                grn_number: "".into(),
                challan_no: "".into(),
                challan_date: "".into(),
            }],
            ..Default::default()
        };
        let d1 = create_bill(&mut conn, &mk_std("DUP-1", "10/06/2026", "2026-2027")).unwrap();
        let _d2 = create_bill(&mut conn, &mk_std("DUP-2", "10/06/2026", "2026-2027")).unwrap();
        let mm = create_bill(&mut conn, &mk_std("MM-1", "10/01/2026", "2026-2027")).unwrap();

        let wbjit_bill = create_bill(
            &mut conn,
            &CreateBillRequest {
                bill_no: "WBJ-FTO-1".into(),
                bill_date: "15/06/2026".into(),
                bill_type: "WBJIT_BILLS".into(),
                sanction_order_no: "S2".into(),
                sanction_date: "15/06/2026".into(),
                hoa_accounting: "40-2505-02-101-011-00-31-02-V".into(),
                financial_year: "2026-2027".into(),
                purpose_text: "WBJIT Material".into(),
                deduction_mode: "FTO_WISE".into(),
                beneficiaries: vec![BeneficiaryInput {
                    beneficiary_name: "Vendor X".into(),
                    amount: 5000.0,
                    grn_number: "".into(),
                    challan_no: "".into(),
                    challan_date: "".into(),
                }],
                ftos: vec![BillFtoInput {
                    fto_no: "FTO-WBJ-01".into(),
                    fto_amount: 5000.0,
                    it_deduction: 100.0,
                    cess_deduction: 50.0,
                    cgst_deduction: 90.0,
                    sgst_deduction: 90.0,
                    sd_deduction: 200.0,
                }],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(wbjit_bill.deduction_mode, "FTO_WISE");
        assert_eq!(wbjit_bill.it_deduction, 100.0);
        assert_eq!(wbjit_bill.net_amount, 4470.0);

        let ins0 = get_dashboard_insights(&conn, Some("2026-2027")).unwrap();
        let miss_pdf = ins0.attention.iter().find(|i| i.key == "missing-pdf").unwrap();
        assert_eq!(miss_pdf.count, 1);
        assert_eq!(miss_pdf.filter_ids[0], "40-2505-02-101-011-00-31-02-V|EBILL-1");
        assert_eq!(
            ins0.attention.iter().find(|i| i.key == "duplicate-bills").unwrap().count,
            2
        );
        assert_eq!(
            ins0.attention.iter().find(|i| i.key == "fy-date-mismatch").unwrap().count,
            1
        );

        // 3. Resolve duplicate & FY mismatch
        upsert_attention_resolution(
            &conn,
            &crate::models::UpsertAttentionResolutionRequest {
                category: "duplicate-bills".into(),
                entity_key: d1.bill_id.to_string(),
                resolution: "not_duplicate".into(),
                note: "Different work order".into(),
            },
        )
        .unwrap();
        upsert_attention_resolution(
            &conn,
            &crate::models::UpsertAttentionResolutionRequest {
                category: "fy-date-mismatch".into(),
                entity_key: mm.bill_id.to_string(),
                resolution: "resolved".into(),
                note: "Verified".into(),
            },
        )
        .unwrap();

        let ins1 = get_dashboard_insights(&conn, Some("2026-2027")).unwrap();
        assert_eq!(
            ins1.attention.iter().find(|i| i.key == "duplicate-bills").unwrap().count,
            0
        );
        assert_eq!(
            ins1.attention.iter().find(|i| i.key == "fy-date-mismatch").unwrap().count,
            0
        );

        // 4. Manual treasury update + clearing field
        let tr = update_bill_treasury_manual(
            &mut conn,
            d1.bill_id,
            &crate::models::ManualTreasuryUpdateRequest {
                reference_no: "REF-MAN-1".into(),
                token_no: "TK-99".into(),
                token_date: "12/06/2026".into(),
                tv_no: "TV-44".into(),
                tv_date: "15/06/2026".into(),
                cheque_no: "CHQ-77".into(),
                treasury_module: "e-Billing".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(tr.reference_no, "REF-MAN-1");
        assert_eq!(tr.token_no, "TK-99");
        assert_eq!(tr.tv_no, "TV-44");
        assert_eq!(tr.cheque_no, "CHQ-77");

        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
