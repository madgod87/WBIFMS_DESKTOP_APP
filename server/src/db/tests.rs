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
