//! Formal versioned SQLite migration runner (`PRAGMA user_version`) with automatic
//! pre-migration backup snapshots before altering existing non-empty databases.

use rusqlite::{params, Connection};
use std::path::Path;

pub const LATEST_SCHEMA_VERSION: i64 = 8;

fn current_user_version(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0)
}

fn has_existing_user_data(conn: &Connection) -> bool {
    let bills: i64 = conn
        .query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0))
        .unwrap_or(0);
    let allots: i64 = conn
        .query_row("SELECT COUNT(*) FROM allotments", [], |r| r.get(0))
        .unwrap_or(0);
    bills > 0 || allots > 0
}

fn take_pre_migration_backup(conn: &Connection, db_path: &Path, from_v: i64, to_v: i64) {
    let Some(parent) = db_path.parent() else {
        return;
    };
    let backup_dir = parent.join("pre_migration_backups");
    let _ = std::fs::create_dir_all(&backup_dir);
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let dest = backup_dir.join(format!("wbifms_v{}_to_v{}_{}.db", from_v, to_v, stamp));
    let _ = conn.execute("VACUUM INTO ?1", params![dest.display().to_string()]);
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> bool {
    let sql = format!("PRAGMA table_info({})", table);
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return false;
    };
    let found = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .ok()
        .map(|it| it.flatten().any(|name| name.eq_ignore_ascii_case(column)))
        .unwrap_or(false);
    found
}

/// Called BEFORE `CREATE VIEW` on startup so views referencing `is_rejected` succeed on older DBs.
pub fn ensure_bill_rejected_columns(conn: &Connection) -> Result<(), String> {
    if !table_has_column(conn, "bills", "is_rejected") {
        conn.execute(
            "ALTER TABLE bills ADD COLUMN is_rejected INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Failed adding bills.is_rejected: {}", e))?;
    }
    if !table_has_column(conn, "bills", "rejected_reason") {
        conn.execute(
            "ALTER TABLE bills ADD COLUMN rejected_reason TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Failed adding bills.rejected_reason: {}", e))?;
    }
    if !table_has_column(conn, "bills", "rejected_at") {
        conn.execute(
            "ALTER TABLE bills ADD COLUMN rejected_at TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Failed adding bills.rejected_at: {}", e))?;
    }
    Ok(())
}

pub fn run_versioned_migrations(conn: &mut Connection, db_path: &Path) -> Result<(), String> {
    let cur = current_user_version(conn);
    if cur >= LATEST_SCHEMA_VERSION {
        return Ok(());
    }

    if cur > 0 && has_existing_user_data(conn) {
        take_pre_migration_backup(conn, db_path, cur, LATEST_SCHEMA_VERSION);
    }

    if cur < 4 {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS deduction_challans (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                financial_year TEXT NOT NULL,
                quarter TEXT NOT NULL,
                head_type TEXT NOT NULL,
                grn_no TEXT NOT NULL DEFAULT '',
                challan_no TEXT NOT NULL DEFAULT '',
                challan_date TEXT NOT NULL DEFAULT '',
                amount REAL NOT NULL DEFAULT 0.0,
                remarks TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            );
            CREATE INDEX IF NOT EXISTS idx_deduction_challans_fy_q
                ON deduction_challans(financial_year, quarter, head_type);

            CREATE TABLE IF NOT EXISTS vendors (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                vendor_name TEXT UNIQUE NOT NULL,
                gstin TEXT NOT NULL DEFAULT '',
                pan TEXT NOT NULL DEFAULT '',
                bank_account TEXT NOT NULL DEFAULT '',
                ifsc TEXT NOT NULL DEFAULT '',
                phone TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            );
            CREATE INDEX IF NOT EXISTS idx_vendors_name ON vendors(vendor_name);

            PRAGMA user_version = 4;
            ",
        )
        .map_err(|e| format!("Schema migration v4 failed: {}", e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    if cur < 5 {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS attention_resolutions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                category TEXT NOT NULL,
                entity_key TEXT NOT NULL,
                resolution TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                resolved_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                UNIQUE(category, entity_key)
            );
            CREATE INDEX IF NOT EXISTS idx_attention_res_cat
                ON attention_resolutions(category);

            PRAGMA user_version = 5;
            ",
        )
        .map_err(|e| format!("Schema migration v5 failed: {}", e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    if cur < 6 {
        ensure_bill_rejected_columns(conn)?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS allotment_audit_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                allotment_key TEXT NOT NULL,
                wbifms_allotment_id TEXT NOT NULL,
                action TEXT NOT NULL,
                summary TEXT NOT NULL DEFAULT '',
                actor TEXT NOT NULL DEFAULT 'Local user',
                before_json TEXT,
                after_json TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            );
            CREATE INDEX IF NOT EXISTS idx_allotment_audit_key
                ON allotment_audit_history(allotment_key, created_at DESC);

            CREATE INDEX IF NOT EXISTS idx_bills_rejected
                ON bills(is_rejected, financial_year);

            PRAGMA user_version = 6;
            ",
        )
        .map_err(|e| format!("Schema migration v6 failed: {}", e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    if cur < 7 {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS sd_releases (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                bill_id INTEGER NOT NULL,
                release_ref_no TEXT NOT NULL DEFAULT '',
                release_date TEXT NOT NULL DEFAULT '',
                released_amount REAL NOT NULL DEFAULT 0.0,
                remarks TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                FOREIGN KEY (bill_id) REFERENCES bills(bill_id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_sd_releases_bill ON sd_releases(bill_id);

            PRAGMA user_version = 7;
            ",
        )
        .map_err(|e| format!("Schema migration v7 failed: {}", e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    if cur < 8 {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS undo_stack (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action_type TEXT NOT NULL,
                entity_type TEXT NOT NULL,
                entity_key TEXT NOT NULL,
                summary TEXT NOT NULL,
                before_json TEXT,
                after_json TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                undone_at TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_undo_stack_active
                ON undo_stack(undone_at, id DESC);

            PRAGMA user_version = 8;
            ",
        )
        .map_err(|e| format!("Schema migration v8 failed: {}", e))?;
        tx.commit().map_err(|e| e.to_string())?;
    }

    Ok(())
}
