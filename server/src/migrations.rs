//! Formal versioned SQLite migration runner (`PRAGMA user_version`) with automatic
//! pre-migration backup snapshots before altering existing non-empty databases.

use rusqlite::{params, Connection};
use std::path::Path;

pub const LATEST_SCHEMA_VERSION: i64 = 5;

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

    Ok(())
}
