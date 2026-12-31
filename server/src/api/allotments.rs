use super::*;

#[derive(Deserialize)]
pub(super) struct AllotmentAuditQuery {
    allotment_key: Option<String>,
}

pub(super) async fn allotment_audit_history_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AllotmentAuditQuery>,
) -> ApiResult<Vec<crate::accounting::AllotmentAuditEvent>> {
    run_db(state, move |conn, _| {
        crate::accounting::list_allotment_audit_history(conn, q.allotment_key.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct AttentionResolutionQuery {
    category: Option<String>,
    entity_key: Option<String>,
}

pub(super) async fn list_attention_resolutions_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AttentionResolutionQuery>,
) -> ApiResult<Vec<crate::models::AttentionResolutionRow>> {
    run_db(state, move |conn, _| {
        db::list_attention_resolutions(conn, q.category.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn upsert_attention_resolution_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<crate::models::UpsertAttentionResolutionRequest>,
) -> ApiResult<crate::models::AttentionResolutionRow> {
    run_db(state, move |conn, _| {
        db::upsert_attention_resolution(conn, &req)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn delete_attention_resolution_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AttentionResolutionQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let cat = q.category.unwrap_or_default();
    let key = q.entity_key.unwrap_or_default();
    run_db(state, move |conn, _| {
        db::delete_attention_resolution(conn, &cat, &key)
            .map(|_| StatusCode::NO_CONTENT)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn get_dashboard_insights_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<DashboardInsightsResponse> {
    run_db(state, move |conn, _| {
        db::get_dashboard_insights(conn, q.fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct SearchQuery {
    q: Option<String>,
    fy: Option<String>,
}

pub(super) async fn global_search_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Vec<GlobalSearchResult>> {
    let query = q.q.unwrap_or_default();
    let fy = q.fy;
    run_read_db(state, move |conn| {
        db::global_search(conn, &query, fy.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]

#[derive(Serialize)]
pub(super) struct SurrenderPlanningRow {
    allotment_key: String,
    wbifms_allotment_id: String,
    allotment_type: String,
    hoa_accounting: String,
    allotment_date: String,
    memo_no: String,
    net_allotted: f64,
    total_billed: f64,
    remaining_balance: f64,
    utilization_pct: f64,
    age_days: i64,
    remarks: String,
}

pub(super) async fn surrender_planning_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<Vec<SurrenderPlanningRow>> {
    run_read_db(state, move |conn| {
        let fy_opt = q
            .fy
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ALL"));
        let rows = db::list_allotments(conn, fy_opt, None).map_err(db_err)?;
        let today = chrono::Local::now().date_naive();
        let mut out: Vec<SurrenderPlanningRow> = rows
            .into_iter()
            .filter(|a| a.remaining_balance > 0.01)
            .map(|a| {
                let util = if a.net_allotted > 0.0 {
                    ((a.total_billed / a.net_allotted) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                let age = crate::allotment_pdf_matcher::parse_ddmmyyyy_naive(&a.allotment_date)
                    .map(|nd| (today - nd).num_days().max(0))
                    .unwrap_or(0);
                SurrenderPlanningRow {
                    allotment_key: a.allotment_key,
                    wbifms_allotment_id: a.wbifms_allotment_id,
                    allotment_type: a.allotment_type,
                    hoa_accounting: a.hoa_accounting,
                    allotment_date: a.allotment_date,
                    memo_no: a.memo_no,
                    net_allotted: a.net_allotted,
                    total_billed: a.total_billed,
                    remaining_balance: a.remaining_balance,
                    utilization_pct: util,
                    age_days: age,
                    remarks: a.remarks,
                }
            })
            .collect();
        out.sort_by(|a, b| b.remaining_balance.partial_cmp(&a.remaining_balance).unwrap_or(std::cmp::Ordering::Equal));
        Ok(Json(out))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct RolloverReq {
    from_fy: String,
    to_fy: String,
}

#[derive(Serialize)]
pub(super) struct RolloverSummary {
    from_fy: String,
    to_fy: String,
    unspent_allotments_count: usize,
    unspent_total_amount: f64,
    pending_bills_count: usize,
    message: String,
}

pub(super) async fn fy_rollover_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RolloverReq>,
) -> ApiResult<RolloverSummary> {
    run_db(state, move |conn, _| {
        let from_fy = req.from_fy.trim();
        let to_fy = req.to_fy.trim();
        if from_fy.is_empty() || to_fy.is_empty() || from_fy == to_fy {
            return Err(db_err("Choose two different Financial Years.".into()));
        }
        // Strictly additive: only creates target FY row; never deletes or alters historical FY data!
        let _ = db::create_financial_year(conn, to_fy);
        let allots = db::list_allotments(conn, Some(from_fy), None).map_err(db_err)?;
        let unspent: Vec<_> = allots.into_iter().filter(|a| a.remaining_balance > 0.01).collect();
        let unspent_total: f64 = unspent.iter().map(|a| a.remaining_balance).sum();
        let bills = db::list_bills(conn, Some(from_fy)).map_err(db_err)?;
        let pending_bills = bills
            .iter()
            .filter(|b| matches!(b.bill_status.as_str(), "Prepared" | "Submitted"))
            .count();
        Ok(Json(RolloverSummary {
            from_fy: from_fy.to_string(),
            to_fy: to_fy.to_string(),
            unspent_allotments_count: unspent.len(),
            unspent_total_amount: (unspent_total * 100.0).round() / 100.0,
            pending_bills_count: pending_bills,
            message: format!(
                "FY {} created cleanly (read-only snapshot from {} — no historical data modified). {} unspent allotment(s) totaling Rs. {:.2} and {} pending bill(s) remain tracked in {}.",
                to_fy, from_fy, unspent.len(), unspent_total, pending_bills, from_fy
            ),
        }))
    })
    .await
}

pub(super) async fn auto_match_allotment_pdfs_preview(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<crate::allotment_pdf_matcher::AllotmentPdfAutoMatchPreviewResponse> {
    let mut uploads: Vec<(String, Vec<u8>)> = Vec::new();
    let mut fy_filter: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("fy") => {
                let text = field.text().await.unwrap_or_default();
                if !text.trim().is_empty() {
                    fy_filter = Some(text);
                }
            }
            Some("files") | Some("file") => {
                let fname = field.file_name().unwrap_or("file.pdf").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| db_err(format!("Failed reading '{}': {}", fname, e)))?
                    .to_vec();
                uploads.push((fname, bytes));
            }
            _ => {}
        }
    }

    if uploads.is_empty() {
        return Err(db_err(
            "Please select a folder of allotment PDFs or a ZIP archive.".into(),
        ));
    }

    run_db(state, move |conn, _| {
        let settings = db::get_settings(conn).map_err(db_err)?;
        crate::allotment_pdf_matcher::preview_auto_match_allotment_pdfs(
            conn,
            &settings.ddo_code,
            fy_filter.as_deref(),
            uploads,
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

pub(super) async fn auto_match_allotment_pdfs_commit(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<crate::allotment_pdf_matcher::AllotmentPdfAutoAttachSummary> {
    let mut uploads: Vec<(String, Vec<u8>)> = Vec::new();
    let mut links_json = String::new();
    let mut new_allotments_json = String::new();
    let mut overwrite_existing = false;
    let mut fill_blank_memo = true;
    let mut fill_blank_remarks = false;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("links") => {
                links_json = field
                    .text()
                    .await
                    .map_err(|e| db_err(format!("Failed reading links payload: {}", e)))?;
            }
            Some("new_allotments") => {
                new_allotments_json = field
                    .text()
                    .await
                    .map_err(|e| db_err(format!("Failed reading new_allotments payload: {}", e)))?;
            }
            Some("overwrite_existing") => {
                let v = field.text().await.unwrap_or_default();
                overwrite_existing = v == "true" || v == "1";
            }
            Some("fill_blank_memo") => {
                let v = field.text().await.unwrap_or_default();
                fill_blank_memo = v == "true" || v == "1";
            }
            Some("fill_blank_remarks") => {
                let v = field.text().await.unwrap_or_default();
                fill_blank_remarks = v == "true" || v == "1";
            }
            Some("files") | Some("file") => {
                let fname = field.file_name().unwrap_or("file.pdf").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| db_err(format!("Failed reading '{}': {}", fname, e)))?
                    .to_vec();
                uploads.push((fname, bytes));
            }
            _ => {}
        }
    }

    let links: Vec<crate::allotment_pdf_matcher::AllotmentPdfAutoAttachLink> =
        if links_json.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&links_json)
                .map_err(|e| db_err(format!("Invalid links JSON: {}", e)))?
        };
    let new_allotments: Vec<crate::allotment_pdf_matcher::AllotmentPdfNewAllotmentCommit> =
        if new_allotments_json.trim().is_empty() {
            Vec::new()
        } else {
            serde_json::from_str(&new_allotments_json)
                .map_err(|e| db_err(format!("Invalid new_allotments JSON: {}", e)))?
        };

    run_db(state, move |conn, db_path| {
        crate::allotment_pdf_matcher::commit_auto_attach_allotment_pdfs(
            conn,
            db_path,
            uploads,
            &links,
            &new_allotments,
            overwrite_existing,
            fill_blank_memo,
            fill_blank_remarks,
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}


pub(super) async fn get_dashboard_stats(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> ApiResult<DashboardStats> {
    let fy = q.fy.unwrap_or_default();
    run_db(state, move |conn, _| {
        db::get_dashboard_stats(conn, &fy).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn list_financial_years(State(state): State<Arc<AppState>>) -> ApiResult<Vec<String>> {
    run_db(state, |conn, _| {
        db::list_financial_years(conn).map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct CreateFinancialYearPayload {
    financial_year: String,
}

#[derive(Deserialize)]
pub(super) struct UpdateFinancialYearPayload {
    old_financial_year: String,
    new_financial_year: String,
}

pub(super) async fn create_financial_year(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateFinancialYearPayload>,
) -> ApiResult<String> {
    run_db(state, move |conn, _| {
        db::create_financial_year(conn, &payload.financial_year)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn update_financial_year(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateFinancialYearPayload>,
) -> ApiResult<String> {
    run_db(state, move |conn, _| {
        db::update_financial_year(
            conn,
            &payload.old_financial_year,
            &payload.new_financial_year,
        )
        .map(Json)
        .map_err(db_err)
    })
    .await
}

pub(super) async fn delete_financial_year(
    State(state): State<Arc<AppState>>,
    Query(q): Query<FyQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    let fy = q.fy.unwrap_or_default();
    run_db(state, move |conn, _| {
        db::delete_financial_year(conn, &fy).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

pub(super) async fn list_hoas(State(state): State<Arc<AppState>>) -> ApiResult<Vec<HoaMaster>> {
    run_db(state, |conn, _| {
        db::list_hoas(conn).map(Json).map_err(db_err)
    })
    .await
}

pub(super) async fn upsert_hoa(
    State(state): State<Arc<AppState>>,
    Json(hoa): Json<HoaMaster>,
) -> ApiResult<HoaMaster> {
    run_db(state, move |conn, _| {
        let clean_key = sanitize_hoa(&hoa.hoa_accounting);
        let before = crate::undo::capture_hoa(conn, &clean_key);
        let saved = db::upsert_hoa(conn, &hoa).map_err(db_err)?;
        let (action, summary) = if before.is_some() {
            ("HOA_UPDATED", format!("Updated HOA {}", saved.hoa_accounting))
        } else {
            ("HOA_CREATED", format!("Added HOA {}", saved.hoa_accounting))
        };
        crate::undo::record_undo(
            conn,
            action,
            "hoa",
            &saved.hoa_accounting,
            &summary,
            before.as_ref(),
            Some(&saved),
        );
        Ok(Json(saved))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct HoaQuery {
    hoa: String,
}

pub(super) async fn delete_hoa(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HoaQuery>,
) -> Result<StatusCode, (StatusCode, String)> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_hoa(conn, &q.hoa);
        db::delete_hoa(conn, &q.hoa).map_err(db_err)?;
        if let Some(ref b) = before {
            crate::undo::record_undo(
                conn,
                "HOA_DELETED",
                "hoa",
                &b.hoa_accounting,
                &format!("Deleted HOA {}", b.hoa_accounting),
                before.as_ref(),
                None::<&HoaMaster>,
            );
        }
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}


pub(super) async fn sanitize_hoa_input(Json(input): Json<TextInput>) -> Json<TextOutput> {
    Json(TextOutput {
        result: sanitize_hoa(&input.value),
    })
}


pub(super) async fn amount_to_words(Json(input): Json<AmountInput>) -> Json<TextOutput> {
    Json(TextOutput {
        result: rupees_to_words(input.amount),
    })
}

pub(super) async fn preview_allotment_upload(mut multipart: Multipart) -> ApiResult<PdfParsePreview> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_name = String::from("upload.pdf");
    let mut override_fy: Option<String> = None;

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
        } else if name == "override_fy" {
            let txt = field
                .text()
                .await
                .map_err(|e| db_err(format!("Failed reading override_fy: {}", e)))?;
            let trimmed = txt.trim().to_string();
            if !trimmed.is_empty() {
                override_fy = Some(trimmed);
            }
        }
    }

    let bytes = file_bytes.ok_or_else(|| db_err("No file uploaded under field 'file'.".into()))?;
    run_blocking(move || {
        let ext = PathBuf::from(&file_name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("pdf")
            .to_lowercase();

        let stamp = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0);
        let temp_path = std::env::temp_dir().join(format!("wbifms_upload_{}.{}", stamp, ext));
        std::fs::write(&temp_path, &bytes)
            .map_err(|e| internal_err(format!("Failed staging uploaded file: {}", e)))?;

        let parse_res = if ext == "xlsx" || ext == "xls" || ext == "xlsm" || ext == "ods" {
            crate::bill_excel::parse_wbjit_allotment_excel(
                &bytes,
                &file_name,
                override_fy.as_deref(),
            )
        } else if ext == "csv" {
            parse_allotment_csv(&temp_path, override_fy.as_deref())
        } else {
            parse_wbifms_pdf(&temp_path, override_fy.as_deref())
        };
        let _ = std::fs::remove_file(&temp_path);

        parse_res.map(Json).map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct CommitAllotmentsPayload {
    records: Vec<ParsedAllotmentRow>,
    warnings: Vec<String>,
    #[serde(default)]
    insert_only: bool,
}

pub(super) async fn commit_parsed_allotments(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CommitAllotmentsPayload>,
) -> ApiResult<AllotmentImportSummary> {
    run_db(state, move |conn, _| {
        if payload.insert_only {
            db::insert_new_allotments_only(conn, &payload.records, payload.warnings)
                .map(Json)
                .map_err(db_err)
        } else {
            db::upsert_parsed_allotments(conn, &payload.records, payload.warnings)
                .map(Json)
                .map_err(db_err)
        }
    })
    .await
}

pub(super) async fn add_manual_allotment(
    State(state): State<Arc<AppState>>,
    Json(input): Json<ManualAllotmentInput>,
) -> ApiResult<AllotmentRecord> {
    run_db(state, move |conn, _| {
        let created = db::add_manual_allotment(conn, &input).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "ALLOTMENT_CREATED",
            "allotment",
            &created.allotment_key,
            &format!(
                "Added Allotment {} (₹{:.2})",
                created.wbifms_allotment_id, created.allotted_amount
            ),
            None::<&AllotmentRecord>,
            Some(&created),
        );
        Ok(Json(created))
    })
    .await
}

pub(super) async fn update_allotment(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateAllotmentRequest>,
) -> ApiResult<AllotmentRecord> {
    run_db(state, move |conn, _| {
        let before = crate::undo::capture_allotment(conn, &req.original_allotment_key);
        let updated = db::update_allotment(conn, &req).map_err(db_err)?;
        crate::undo::record_undo(
            conn,
            "ALLOTMENT_UPDATED",
            "allotment",
            &updated.allotment_key,
            &format!("Updated Allotment {}", updated.wbifms_allotment_id),
            before.as_ref(),
            Some(&updated),
        );
        Ok(Json(updated))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct ListAllotmentsQuery {
    fy: Option<String>,
    hoa: Option<String>,
}

pub(super) async fn list_allotments(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListAllotmentsQuery>,
) -> ApiResult<Vec<AllotmentRecord>> {
    run_db(state, move |conn, _| {
        db::list_allotments(conn, q.fy.as_deref(), q.hoa.as_deref())
            .map(Json)
            .map_err(db_err)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct AllotmentKeyQuery {
    allotment_key: String,
    inline: Option<u8>,
}

pub(super) async fn upload_allotment_pdf(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<AllotmentRecord> {
    let mut allotment_key: Option<String> = None;
    let mut filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| db_err(format!("Multipart error: {}", e)))?
    {
        match field.name() {
            Some("allotment_key") => {
                allotment_key = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| db_err(format!("Failed reading allotment_key: {}", e)))?,
                );
            }
            Some("file") => {
                filename = field.file_name().unwrap_or("allotment.pdf").to_string();
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| db_err(format!("Failed reading PDF bytes: {}", e)))?
                        .to_vec(),
                );
            }
            _ => {}
        }
    }

    let key = allotment_key.ok_or_else(|| db_err("Missing allotment_key.".into()))?;
    let bytes = file_bytes.ok_or_else(|| db_err("Please select a PDF file.".into()))?;
    run_db(state, move |conn, db_path| {
        db::save_allotment_pdf(conn, db_path, &key, &filename, &bytes)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

pub(super) async fn download_allotment_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AllotmentKeyQuery>,
) -> Result<Response, (StatusCode, String)> {
    let key = q.allotment_key;
    let (filename, bytes) = run_db(state, move |conn, db_path| {
        db::get_allotment_pdf_bytes(conn, db_path, &key).map_err(db_err)
    })
    .await?;
    let disposition = if q.inline.unwrap_or(0) == 1 {
        format!("inline; filename=\"{}\"", filename.replace('"', "_"))
    } else {
        format!("attachment; filename=\"{}\"", filename.replace('"', "_"))
    };
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        bytes,
    )
        .into_response())
}

pub(super) async fn delete_allotment_pdf(
    State(state): State<Arc<AppState>>,
    Query(q): Query<AllotmentKeyQuery>,
) -> ApiResult<AllotmentRecord> {
    let key = q.allotment_key;
    run_db(state, move |conn, db_path| {
        db::delete_allotment_pdf(conn, db_path, &key)
            .map(Json)
            .map_err(db_err)
    })
    .await
}

