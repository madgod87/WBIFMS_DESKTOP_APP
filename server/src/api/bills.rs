use super::*;

pub(super) async fn preview_eb02_upload(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<Eb02PreviewResponse> {
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        if field.name() == Some("file") {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| db_err(format!("Failed reading PDF bytes: {}", e)))?
                    .to_vec(),
            );
        }
    }
    let bytes = file_bytes.ok_or_else(|| db_err("Please select an EB-02 PDF file.".into()))?;
    run_db(state, move |conn, _| {
        crate::eb02_parser::preview_eb02_pdf(conn, &bytes)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn commit_eb02_upload(
    State(state): State<Arc<AppState>>,
    Json(req): Json<Eb02CommitRequest>,
) -> ApiResult<Eb02CommitSummary> {
    run_db(state, move |conn, _| {
        db::commit_eb02_bills(conn, &req).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn reconcile_eb02_upload(
    State(state): State<Arc<AppState>>,
    Json(req): Json<Eb02ReconcileRequest>,
) -> ApiResult<Eb02ReconcileSummary> {
    run_db(state, move |conn, _| {
        db::reconcile_eb02_treasury_metadata(conn, &req)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn update_bill_treasury_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<crate::models::ManualTreasuryUpdateRequest>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_bill_treasury(conn, id);
        let updated = db::update_bill_treasury_manual(conn, id, &req).map_err(db_err)?;
        let after = crate::undo::capture_bill_treasury(conn, id);
        crate::undo::record_undo(
            conn,
            "BILL_TREASURY_UPDATED",
            "bill",
            &id.to_string(),
            &format!("Updated Treasury for Bill {}", updated.bill_no),
            before.as_ref(),
            after.as_ref(),
        );
        Ok(Json(updated))
    })
    .await
}

pub(super) async fn list_rejected_bills_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<crate::accounting::RejectedBillRow>> {
    run_db(state, move |conn, _| {
        crate::accounting::list_rejected_bills(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn reject_bill_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<crate::accounting::RejectBillRequest>,
) -> ApiResult<crate::accounting::RejectedBillRow> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_bill_reject_state(conn, id);
        let row = crate::accounting::reject_bill(conn, id, &req.reason).map_err(db_err)?;
        let after = crate::undo::capture_bill_reject_state(conn, id);
        crate::undo::record_undo(
            conn,
            "BILL_REJECTED",
            "bill",
            &id.to_string(),
            &format!("Rejected Bill {} ({})", row.bill_no, row.financial_year),
            before.as_ref(),
            after.as_ref(),
        );
        Ok(Json(row))
    })
    .await
}

pub(super) async fn restore_rejected_bill_handler(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_bill_reject_state(conn, id);
        let label = db::get_bill_detail(conn, id)
            .map(|b| format!("{} ({})", b.bill_no, b.financial_year))
            .unwrap_or_else(|_| format!("#{}", id));
        crate::accounting::restore_rejected_bill(conn, id).map_err(db_err)?;
        let after = crate::undo::capture_bill_reject_state(conn, id);
        crate::undo::record_undo(
            conn,
            "BILL_RESTORED",
            "bill",
            &id.to_string(),
            &format!("Restored Rejected Bill {}", label),
            before.as_ref(),
            after.as_ref(),
        );
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

pub(super) async fn check_bill_duplicates_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::accounting::DuplicateCheckRequest>,
) -> ApiResult<Vec<crate::accounting::DuplicateCheckHit>> {
    run_db(state, move |conn, _| {
        crate::accounting::check_bill_duplicates(conn, &req)
            .map(Json)
            .map_err(db_err)
    })
    .await
}


#[derive(Deserialize)]
pub(super) struct BillIdsRequest {
    bill_ids: Vec<i64>,
}

pub(super) async fn export_file_movement_zip_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BillIdsRequest>,
) -> Result<Response, (StatusCode, String)> {
    let (filename, bytes) = run_db(state, move |conn, db_path| {
        crate::file_movement::build_file_movement_zip(conn, db_path, &req.bill_ids).map_err(db_err)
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


pub(super) async fn create_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateBillRequest>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        let created = db::create_bill(conn, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "BILL_CREATED",
            "bill",
            &created.bill_id.to_string(),
            &format!(
                "Created Bill {} ({}, ₹{:.2})",
                created.bill_no, created.financial_year, created.total_amount
            ),
            None::<&BillDetail>,
            Some(&created),
        );
        Ok(Json(created))
    })
    .await
}

pub(super) async fn update_bill(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateBillRequest>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        let before = db::get_bill_detail(conn, req.original_bill_id).ok();
        let updated = db::update_bill(conn, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "BILL_UPDATED",
            "bill",
            &updated.bill_id.to_string(),
            &format!("Updated Bill {} ({})", updated.bill_no, updated.financial_year),
            before.as_ref(),
            Some(&updated),
        );
        Ok(Json(updated))
    })
    .await
}

pub(super) async fn list_bills(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<BillSummary>> {
    run_db(state, move |conn, _| {
        db::list_bills(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct BillQuery {
    bill_id: i64,
}

pub(super) async fn get_bill_detail(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::get_bill_detail(conn, q.bill_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn delete_bill(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        let before = db::get_bill_detail(conn, q.bill_id).ok();
        db::delete_bill(conn, q.bill_id).map_err(db_err)?;
        if let Some(ref b) = before {
            crate::undo::record_undo(
                conn,
                "BILL_DELETED",
                "bill",
                &b.bill_id.to_string(),
                &format!(
                    "Deleted Bill {} ({}, ₹{:.2})",
                    b.bill_no, b.financial_year, b.total_amount
                ),
                before.as_ref(),
                None::<&BillDetail>,
            );
        }
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct ReassignBillTypesPayload {
    bill_ids: Vec<i64>,
    expected_source_code: String,
    target_code: String,
}

#[derive(Serialize)]
pub(super) struct ReassignBillTypesResult {
    updated_count: usize,
}

pub(super) async fn reassign_bill_types(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ReassignBillTypesPayload>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::reassign_selected_bill_types(
            conn,
            &payload.bill_ids,
            &payload.expected_source_code,
            &payload.target_code,
        )
        .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
        .map_err(db_err)
    })
    .await
}

pub(super) async fn assign_allotment_to_bills(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AssignAllotmentRequest>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::assign_allotment_to_bills(
            conn,
            &payload.bill_ids,
            &payload.allotment_key,
            payload.allow_overdraft,
        )
        .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
        .map_err(db_err)
    })
    .await
}

pub(super) async fn bulk_update_bill_statuses(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<BulkUpdateBillStatusRequest>,
) -> ApiResult<ReassignBillTypesResult> {
    run_db(state, move |conn, _| {
        db::bulk_update_bill_statuses(conn, &payload)
            .map(|updated_count| Json(ReassignBillTypesResult { updated_count }))
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct ExportVbgramgBillsPayload {
    bill_ids: Vec<i64>,
}

pub(super) async fn export_vbgramg_bills_excel(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ExportVbgramgBillsPayload>,
) -> Result<Response, (StatusCode, String)> {
    if payload.bill_ids.is_empty() {
        return Err(db_err("Select at least one bill to export.".into()));
    }
    let bill_ids = payload.bill_ids;
    let details = run_db(state, move |conn, _| {
        let mut out = Vec::with_capacity(bill_ids.len());
        for id in bill_ids {
            out.push(db::get_bill_detail(conn, id).map_err(db_err)?);
        }
        Ok(out)
    })
    .await?;
    let bytes = run_blocking(move || export_vbgramg_bills_excel_bytes(&details).map_err(internal_err))
        .await?;
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("VBGRAMG_Bills_{}.xlsx", stamp),
    )
}

pub(super) async fn list_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path(bill_id): Path<i64>,
) -> ApiResult<Vec<BillAuditEvent>> {
    run_db(state, move |conn, _| {
        db::list_bill_audit_history(conn, bill_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn undo_bill_audit_history(
    State(state): State<Arc<AppState>>,
    Path((bill_id, event_id)): Path<(i64, i64)>,
) -> ApiResult<BillDetail> {
    run_db(state, move |conn, _| {
        db::undo_bill_audit_history(conn, bill_id, event_id)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) struct UploadedExcelFields {
    bytes: Vec<u8>,
    file_name: String,
    default_fy: Option<String>,
    bill_type: Option<String>,
}

pub(super) async fn read_uploaded_excel_fields(
    mut multipart: Multipart,
) -> Result<UploadedExcelFields, (StatusCode, String)> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("upload.xlsx");
    let mut default_fy: Option<String> = None;
    let mut bill_type: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart upload error: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "file" {
            if let Some(fname) = field.file_name() {
                file_name = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| db_err(format!("Failed reading uploaded file: {}", e)))?;
            file_bytes = Some(data.to_vec());
        } else if name == "default_fy" {
            let txt = field.text().await.unwrap_or_default();
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                default_fy = Some(trimmed);
            }
        } else if name == "bill_type" {
            let txt = field.text().await.unwrap_or_default();
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                bill_type = Some(trimmed);
            }
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("No file uploaded under field 'file'.".into()))?;
    Ok(UploadedExcelFields {
        bytes,
        file_name,
        default_fy,
        bill_type,
    })
}

pub(super) async fn upload_standard_batch_excel(
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<BatchBillImportSummary> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_db(state, move |conn, _| {
        import_standard_batch_excel(
            conn,
            &fields.bytes,
            &fields.file_name,
            fields.default_fy.as_deref(),
            fields.bill_type.as_deref(),
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

pub(super) async fn upload_vbgramg_fto_excel(
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<VbgramgFtoSyncSummary> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_db(state, move |conn, _| {
        sync_vbgramg_fto_excel(
            conn,
            &fields.bytes,
            &fields.file_name,
            fields.default_fy.as_deref(),
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

pub(super) async fn upload_emd_excel_rows(multipart: Multipart) -> ApiResult<ExcelRowsParseResult> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_blocking(move || {
        parse_emd_excel_with_deductions(&fields.bytes, &fields.file_name)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn upload_pba_excel_rows(multipart: Multipart) -> ApiResult<ExcelRowsParseResult> {
    let fields = read_uploaded_excel_fields(multipart).await?;
    run_blocking(move || {
        parse_pba_excel_with_deductions(&fields.bytes, &fields.file_name)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct BatchTemplateQuery {
    bill_type: Option<String>,
}

pub(super) async fn download_sample_standard_excel(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BatchTemplateQuery>,
) -> Result<Response, (StatusCode, String)> {
    let requested = q
        .bill_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("STANDARD")
        .to_string();
    let (code, bytes) = run_db(state, move |conn, _| {
        let found = db::list_bill_types(conn, true)
            .map_err(db_err)?
            .into_iter()
            .find(|bt| bt.code.eq_ignore_ascii_case(&requested));
        let (code, display_name, entry_mode) = match found {
            Some(bt) => (bt.code, bt.display_name, bt.entry_mode),
            None => (
                requested.to_ascii_uppercase(),
                requested,
                "STANDARD".to_string(),
            ),
        };
        let bytes = sample_batch_excel_for_bill_type(&code, &display_name, &entry_mode)
            .map_err(internal_err)?;
        Ok((code, bytes))
    })
    .await?;
    let filename = if code.eq_ignore_ascii_case("STANDARD") {
        "Sample_Standard_Batch_Bills.xlsx".to_string()
    } else {
        format!("Sample_{}_Batch_Bills.xlsx", sanitize_windows_name(&code))
    };
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &filename,
    )
}

pub(super) async fn download_sample_emd_excel() -> Result<Response, (StatusCode, String)> {
    let bytes = run_blocking(|| sample_emd_rows_excel().map_err(internal_err)).await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Sample_EMD_Agencies.xlsx",
    )
}

pub(super) async fn download_sample_pba_excel() -> Result<Response, (StatusCode, String)> {
    let bytes = run_blocking(|| sample_pba_rows_excel().map_err(internal_err)).await?;
    attachment_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "Sample_PBA_Beneficiaries.xlsx",
    )
}

pub(super) async fn generate_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<BillQuery>,
) -> ApiResult<SanctionPdfResult> {
    let bill_id = q.bill_id;
    let db_path = state.current_db_path();
    let (bill, settings, templates) = run_db(state, move |conn, _| {
        let bill = db::get_bill_detail(conn, bill_id).map_err(db_err)?;
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        Ok((bill, settings, templates))
    })
    .await?;
    run_blocking(move || {
        let (_, res) = generate_sanction_order_pdf_bytes_with_templates(
            &bill, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        Ok(Json(res))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct SanctionPdfQuery {
    bill_id: i64,
    inline: Option<String>,
}

pub(super) async fn download_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SanctionPdfQuery>,
) -> Result<Response, (StatusCode, String)> {
    let bill_id = q.bill_id;
    let db_path = state.current_db_path();
    let (bill, settings, templates) = run_db(state, move |conn, _| {
        let bill = db::get_bill_detail(conn, bill_id).map_err(db_err)?;
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        Ok((bill, settings, templates))
    })
    .await?;
    let (bill_no, bytes) = run_blocking(move || {
        let (pdf_bytes, res) = generate_sanction_order_pdf_bytes_with_templates(
            &bill, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        let bytes = pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))?;
        Ok((bill.bill_no, bytes))
    })
    .await?;
    let filename = format!("Sanction_Order_{}.pdf", sanitize_windows_name(&bill_no));
    let is_inline = matches!(q.inline.as_deref(), Some("1") | Some("true"));
    let disposition = if is_inline {
        format!("inline; filename=\"{}\"", filename)
    } else {
        format!("attachment; filename=\"{}\"", filename)
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

#[derive(Deserialize)]
pub(super) struct BatchSanctionPdfPayload {
    bill_ids: Vec<i64>,
    #[serde(default)]
    inline: bool,
}

pub(super) async fn download_batch_sanction_pdf(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<BatchSanctionPdfPayload>,
) -> Result<Response, (StatusCode, String)> {
    if payload.bill_ids.is_empty() {
        return Err(db_err("Select at least one bill.".to_string()));
    }
    let bill_ids = payload.bill_ids;
    let db_path = state.current_db_path();
    let (bills, settings, templates) = run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        let templates = bill_template_sources(conn)?;
        let mut bills = Vec::with_capacity(bill_ids.len());
        for bill_id in &bill_ids {
            bills.push(db::get_bill_detail(conn, *bill_id).map_err(db_err)?);
        }
        Ok((bills, settings, templates))
    })
    .await?;

    let count = bills.len();
    let bytes = run_blocking(move || {
        let (pdf_bytes, res) = generate_batch_sanction_pdf_bytes_with_templates(
            &bills, &settings, &db_path, &templates,
        )
        .map_err(db_err)?;
        pdf_bytes.ok_or((StatusCode::NOT_FOUND, res.message))
    })
    .await?;
    let filename = format!("Sanction_Orders_Batch_{}_Bills.pdf", count);
    let disposition = if payload.inline {
        format!("inline; filename=\"{}\"", filename)
    } else {
        format!("attachment; filename=\"{}\"", filename)
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(bytes))
        .map_err(|e| internal_err(e.to_string()))
}

pub(super) fn bill_template_sources(
    conn: &rusqlite::Connection,
) -> Result<HashMap<String, String>, (StatusCode, String)> {
    db::list_bill_types(conn, true)
        .map(|types| {
            types
                .into_iter()
                .filter(|t| !t.template_source.trim().is_empty())
                .map(|t| (t.code, t.template_source))
                .collect()
        })
        .map_err(db_err)
}

pub(super) async fn get_office_name(state: Arc<AppState>) -> Result<String, (StatusCode, String)> {
    run_db(state, |conn, _| {
        db::get_settings(conn)
            .map(|s| crate::report_pdf::format_office_header_line(&s))
            .map_err(db_err)
    })
    .await
}

