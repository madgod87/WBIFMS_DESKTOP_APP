use super::*;

pub(super) async fn sd_ledger_report_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<crate::accounting::SdLedgerReport> {
    run_db(state, move |conn, _| {
        crate::accounting::report_sd_ledger(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn create_sd_release_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::accounting::CreateSdReleaseRequest>,
) -> ApiResult<crate::accounting::SdReleaseRow> {
    run_db(state, move |conn, _| {
        let created = crate::accounting::create_sd_release(conn, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "SD_RELEASE_CREATED",
            "sd_release",
            &created.id.to_string(),
            &format!("Released SD ₹{:.2} (Ref: {})", created.released_amount, created.release_ref_no),
            None::<&crate::accounting::SdReleaseRow>,
            Some(&created),
        );
        Ok(Json(created))
    })
    .await
}

pub(super) async fn delete_sd_release_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_sd_release(conn, id);
        crate::accounting::delete_sd_release(conn, id).map_err(db_err)?;
        if let Some(ref b) = before {
            crate::undo::record_undo(
                conn,
                "SD_RELEASE_DELETED",
                "sd_release",
                &id.to_string(),
                &format!("Deleted SD Release ₹{:.2} (Ref: {})", b.released_amount, b.release_ref_no),
                before.as_ref(),
                None::<&crate::accounting::SdReleaseRow>,
            );
        }
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

pub(super) async fn vendor_payment_summary_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<crate::accounting::VendorPaymentSummary>> {
    run_db(state, move |conn, _| {
        crate::accounting::list_vendor_payment_summaries(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct VendorLedgerQuery {
    name: String,
    fy: Option<String>,
}

pub(super) async fn vendor_ledger_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<VendorLedgerQuery>,
) -> ApiResult<crate::accounting::VendorLedgerResponse> {
    run_db(state, move |conn, _| {
        crate::accounting::get_vendor_payment_ledger(conn, &q.name, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}


pub(super) async fn list_challans_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<crate::challans::DeductionChallanRow>> {
    run_read_db(state, move |conn| {
        crate::challans::list_challans(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn create_challan_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::challans::SaveDeductionChallanRequest>,
) -> ApiResult<crate::challans::DeductionChallanRow> {
    run_db(state, move |conn, _| {
        let created = crate::challans::create_challan(conn, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "CHALLAN_CREATED",
            "challan",
            &created.id.to_string(),
            &format!("Added {} Challan ₹{:.2} ({})", created.head_type, created.amount, created.quarter),
            None::<&crate::challans::DeductionChallanRow>,
            Some(&created),
        );
        Ok(Json(created))
    })
    .await
}

pub(super) async fn delete_challan_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_challan(conn, id);
        crate::challans::delete_challan(conn, id).map_err(db_err)?;
        if let Some(ref b) = before {
            crate::undo::record_undo(
                conn,
                "CHALLAN_DELETED",
                "challan",
                &id.to_string(),
                &format!("Deleted {} Challan ₹{:.2} ({})", b.head_type, b.amount, b.quarter),
                before.as_ref(),
                None::<&crate::challans::DeductionChallanRow>,
            );
        }
        Ok(Json(serde_json::json!({ "ok": true })))
    })
    .await
}

pub(super) async fn challan_quarterly_report_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<crate::challans::ChallanQuarterlyReport> {
    run_read_db(state, move |conn| {
        crate::challans::get_quarterly_report(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn list_vendors_handler(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<crate::vendors::VendorRecord>> {
    run_read_db(state, move |conn| {
        crate::vendors::list_vendors(conn).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn upsert_vendor_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::vendors::SaveVendorRequest>,
) -> ApiResult<crate::vendors::VendorRecord> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_vendor_by_name(conn, &req.vendor_name);
        let saved = crate::vendors::upsert_vendor(conn, &req).map_err(db_err)?;
        let (action, summary) = if before.is_some() {
            ("VENDOR_UPDATED", format!("Updated Vendor '{}'", saved.vendor_name))
        } else {
            ("VENDOR_CREATED", format!("Added Vendor '{}'", saved.vendor_name))
        };
        crate::undo::record_undo(
            conn,
            action,
            "vendor",
            &saved.id.to_string(),
            &summary,
            before.as_ref(),
            Some(&saved),
        );
        Ok(Json(saved))
    })
    .await
}

pub(super) async fn update_vendor_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(req): Json<crate::vendors::SaveVendorRequest>,
) -> ApiResult<crate::vendors::VendorRecord> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_vendor(conn, id);
        let saved = crate::vendors::update_vendor(conn, id, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "VENDOR_UPDATED",
            "vendor",
            &id.to_string(),
            &format!("Updated Vendor '{}'", saved.vendor_name),
            before.as_ref(),
            Some(&saved),
        );
        Ok(Json(saved))
    })
    .await
}

pub(super) async fn delete_vendor_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_vendor(conn, id);
        crate::vendors::delete_vendor(conn, id).map_err(db_err)?;
        if let Some(ref b) = before {
            crate::undo::record_undo(
                conn,
                "VENDOR_DELETED",
                "vendor",
                &id.to_string(),
                &format!("Deleted Vendor '{}'", b.vendor_name),
                before.as_ref(),
                None::<&crate::vendors::VendorRecord>,
            );
        }
        Ok(Json(serde_json::json!({ "ok": true })))
    })
    .await
}


pub(super) async fn export_audit_pack_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_default();
    let (filename, bytes) = run_db(state, move |conn, _| {
        crate::audit_pack::build_fy_audit_pack_zip(conn, &fy).map_err(db_err)
    })
    .await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response())
}


pub(super) async fn export_closing_balance(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let stats = db::get_dashboard_stats(conn, &fy_for_db).map_err(db_err)?;
        let allotments = db::list_allotments(conn, Some(&fy_for_db), None).map_err(db_err)?;
        export_closing_balance_bytes(
            &crate::report_pdf::format_office_header_line(&settings),
            &fy_for_db,
            &stats.hoa_balances,
            &allotments,
        )
        .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Closing_Balance_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
pub(super) struct FilteredClosingBalancePayload {
    financial_year: String,
    hoa_balances: Vec<HoaClosingBalance>,
    allotments: Vec<AllotmentRecord>,
}

pub(super) async fn export_filtered_closing_balance(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredClosingBalancePayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_closing_balance_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.hoa_balances,
            &payload.allotments,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Closing_Balance_{}_Filtered.xlsx", safe_fy),
    )
}

pub(super) async fn export_bill_register(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let bills = db::list_bills(conn, Some(&fy_for_db)).map_err(db_err)?;
        export_bill_register_bytes(&crate::report_pdf::format_office_header_line(&settings), &fy_for_db, &bills).map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Register_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
pub(super) struct FilteredBillRegisterPayload {
    financial_year: String,
    bills: Vec<BillSummary>,
}

pub(super) async fn export_filtered_bill_register(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredBillRegisterPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_bill_register_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.bills,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Register_{}_Filtered.xlsx", safe_fy),
    )
}

pub(super) async fn get_emd_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<EmdBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_emd_beneficiaries(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_pba_beneficiaries_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<PbaBeneficiaryReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_pba_beneficiaries(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_bill_deductions_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillDeductionsReportRow>> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_bill_deductions(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_wbjit_mgnrega_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<WbjitMgnregaReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_wbjit_mgnrega(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_vbgramg_gp_allotment_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<VbgramgGpAllotmentExpReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_vbgramg_gp_allotment_exp(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_vbgramg_gp_status_report(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<VbgramgGpStatusReport> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    run_db(state, move |conn, _| {
        db::report_vbgramg_gp_status(conn, &fy)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

fn is_bill_register_export(prefix: &str, title: &str) -> bool {
    let p = prefix.to_ascii_lowercase();
    let t = title.to_ascii_lowercase();
    p.contains("bill_register")
        || p.contains("bills_register")
        || t.contains("bill register")
        || t.contains("bills register")
}

pub(super) async fn export_dynamic_report_pdf(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(mut req): Json<ReportPdfRequest>,
) -> Result<Response, (StatusCode, String)> {
    if user.as_ref().map(|u| u.is_viewer() && !u.has_module("F5")).unwrap_or(false)
        && is_bill_register_export(&req.filename_prefix, &req.title)
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Viewers are not permitted to download the Bill Register unless granted F5 by Admin.".into(),
        ));
    }
    req.generated_by = user
        .as_ref()
        .map(|u| {
            let name = u.display_name.trim();
            if !name.is_empty() {
                name.to_string()
            } else {
                u.user_id.trim().to_string()
            }
        })
        .unwrap_or_default();
    let settings = run_db(state, |conn, _| db::get_settings(conn).map_err(db_err)).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || generate_report_pdf_bytes(&req, &settings).map_err(db_err))
        .await?;
    attachment_response(
        bytes,
        "application/pdf",
        &format!("{}_{}.pdf", safe_prefix, stamp),
    )
}

pub(super) async fn export_dynamic_report_excel(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(req): Json<ReportExcelRequest>,
) -> Result<Response, (StatusCode, String)> {
    if user.as_ref().map(|u| u.is_viewer() && !u.has_module("F5")).unwrap_or(false)
        && is_bill_register_export(&req.filename_prefix, &req.title)
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Viewers are not permitted to download the Bill Register unless granted F5 by Admin.".into(),
        ));
    }
    let office_name = get_office_name(state).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || {
        export_dynamic_report_excel_bytes(&office_name, &req).map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("{}_{}.xlsx", safe_prefix, stamp),
    )
}

pub(super) async fn export_multi_section_pdf_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(mut req): Json<MultiSectionReportRequest>,
) -> Result<Response, (StatusCode, String)> {
    if user.as_ref().map(|u| u.is_viewer() && !u.has_module("F5")).unwrap_or(false)
        && is_bill_register_export(&req.filename_prefix, &req.title)
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Viewers are not permitted to download the Bill Register unless granted F5 by Admin.".into(),
        ));
    }
    req.generated_by = user
        .as_ref()
        .map(|u| {
            let name = u.display_name.trim();
            if !name.is_empty() {
                name.to_string()
            } else {
                u.user_id.trim().to_string()
            }
        })
        .unwrap_or_default();
    let settings = run_db(state, |conn, _| db::get_settings(conn).map_err(db_err)).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || generate_multi_section_pdf_bytes(&req, &settings).map_err(db_err))
        .await?;
    attachment_response(
        bytes,
        "application/pdf",
        &format!("{}_{}.pdf", safe_prefix, stamp),
    )
}

pub(super) async fn export_multi_sheet_excel_handler(
    State(state): State<Arc<AppState>>,
    user: Option<axum::Extension<crate::auth::AuthUser>>,
    Json(req): Json<MultiSectionReportRequest>,
) -> Result<Response, (StatusCode, String)> {
    if user.as_ref().map(|u| u.is_viewer() && !u.has_module("F5")).unwrap_or(false)
        && is_bill_register_export(&req.filename_prefix, &req.title)
    {
        return Err((
            StatusCode::FORBIDDEN,
            "Viewers are not permitted to download the Bill Register unless granted F5 by Admin.".into(),
        ));
    }
    let office_name = get_office_name(state).await?;
    let safe_prefix = sanitize_windows_name(&req.filename_prefix);
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    let bytes = run_blocking(move || {
        export_multi_sheet_excel_bytes(&office_name, &req).map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("{}_{}.xlsx", safe_prefix, stamp),
    )
}

pub(super) async fn export_emd_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_emd_beneficiaries(conn, &fy_for_db).map_err(db_err)?;
        export_emd_beneficiaries_bytes(&crate::report_pdf::format_office_header_line(&settings), &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("EMD_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
pub(super) struct FilteredEmdPayload {
    financial_year: String,
    rows: Vec<EmdBeneficiaryReportRow>,
}

pub(super) async fn export_filtered_emd_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredEmdPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_emd_beneficiaries_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("EMD_Beneficiaries_Report_{}_Filtered.xlsx", safe_fy),
    )
}

pub(super) async fn export_pba_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_pba_beneficiaries(conn, &fy_for_db).map_err(db_err)?;
        export_pba_beneficiaries_bytes(&crate::report_pdf::format_office_header_line(&settings), &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("PBA_Beneficiaries_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
pub(super) struct FilteredPbaPayload {
    financial_year: String,
    rows: Vec<PbaBeneficiaryReportRow>,
}

pub(super) async fn export_filtered_pba_beneficiaries_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredPbaPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_pba_beneficiaries_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("PBA_Beneficiaries_Report_{}_Filtered.xlsx", safe_fy),
    )
}

pub(super) async fn export_bill_deductions_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let rows = db::report_bill_deductions(conn, &fy_for_db).map_err(db_err)?;
        export_bill_deductions_bytes(&crate::report_pdf::format_office_header_line(&settings), &fy_for_db, &rows)
            .map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Deductions_Report_{}.xlsx", safe_fy),
    )
}

#[derive(Deserialize)]
pub(super) struct FilteredDeductionsPayload {
    financial_year: String,
    rows: Vec<BillDeductionsReportRow>,
}

pub(super) async fn export_filtered_bill_deductions_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<FilteredDeductionsPayload>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&payload.financial_year);
    let bytes = run_blocking(move || {
        export_bill_deductions_bytes(
            &office_name,
            &format!("{} (Filtered View)", payload.financial_year),
            &payload.rows,
        )
        .map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("Bill_Deductions_Report_{}_Filtered.xlsx", safe_fy),
    )
}

pub(super) async fn export_wbjit_mgnrega_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_else(|| "ALL".to_string());
    let fy_for_db = fy.clone();
    let bytes = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let report = db::report_wbjit_mgnrega(conn, &fy_for_db).map_err(db_err)?;
        export_wbjit_mgnrega_bytes(&crate::report_pdf::format_office_header_line(&settings), &report).map_err(internal_err)
    })
    .await?;
    let safe_fy = sanitize_windows_name(&fy);
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("WBJIT_MGNREGA_Report_{}.xlsx", safe_fy),
    )
}

pub(super) async fn export_filtered_wbjit_mgnrega_excel(
    State(state): State<Arc<AppState>>,
    Json(mut report): Json<WbjitMgnregaReport>,
) -> Result<Response, (StatusCode, String)> {
    let office_name = get_office_name(state).await?;
    let safe_fy = sanitize_windows_name(&report.financial_year);
    report.financial_year = format!("{} (Filtered View)", report.financial_year);
    let bytes = run_blocking(move || {
        export_wbjit_mgnrega_bytes(&office_name, &report).map_err(internal_err)
    })
    .await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("WBJIT_MGNREGA_Report_{}_Filtered.xlsx", safe_fy),
    )
}

