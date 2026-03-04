use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::{
    models::*,
    state::{Operator, SharedState, TransferStatus},
};

type ApiError = (StatusCode, Json<ErrorResponse>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[tracing::instrument]
fn err(status: StatusCode, msg: &str) -> ApiError {
    (status, Json(ErrorResponse { error: msg.to_string() }))
}

#[tracing::instrument(skip(state, req))]
pub async fn create_operator(
    State(state): State<SharedState>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<CreateOperatorResponse>), ApiError> {
    let mut s = state.lock().await;

    if s.operators.values().any(|o| o.username == req.username) {
        return Err(err(StatusCode::CONFLICT, "Username already taken"));
    }

    let op = Operator { id: Uuid::new_v4(), username: req.username, password: req.password };
    let id = op.id;
    s.operators.insert(id, op);

    Ok((StatusCode::CREATED, Json(CreateOperatorResponse { operator_id: id })))
}

#[tracing::instrument(skip(state, req))]
pub async fn login_operator(
    State(state): State<SharedState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<LoginResponse> {
    let s = state.lock().await;

    s.operators
        .values()
        .find(|o| o.username == req.username && o.password == req.password)
        .map(|o| Json(LoginResponse { id: o.id }))
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Invalid credentials"))
}

#[tracing::instrument(skip(state))]
pub async fn list_pending_transfers(
    State(state): State<SharedState>,
    Path(operator_id): Path<Uuid>,
    Query(params): Query<PaginationParams>,
) -> ApiResult<PaginatedResponse<PendingTransferItem>> {
    let s = state.lock().await;

    if !s.operators.contains_key(&operator_id) {
        return Err(err(StatusCode::NOT_FOUND, "Operator not found"));
    }

    let page = params.page.unwrap_or(1).max(1);
    let page_size = params.page_size.unwrap_or(20).clamp(1, 100);

    let mut pending: Vec<&crate::state::Transfer> = s
        .transfers
        .values()
        .filter(|t| t.status == TransferStatus::Pending)
        .collect();

    pending.sort_by_key(|t| t.requested_at);

    let total = pending.len();
    let data: Vec<PendingTransferItem> = pending
        .into_iter()
        .skip((page - 1) * page_size)
        .take(page_size)
        .map(|t| PendingTransferItem {
            transfer_id: t.id,
            from_account_id: t.from_account_id,
            to_account_id: t.to_account_id,
            amount: t.amount,
            transfer_type: t.transfer_type.clone(),
            requested_at: t.requested_at,
            transfer_date: t.transfer_date.clone(),
        })
        .collect();

    Ok(Json(PaginatedResponse { data, page, page_size, total }))
}

#[tracing::instrument(skip(state))]
pub async fn approve_transfer(
    State(state): State<SharedState>,
    Path((operator_id, transfer_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ApproveTransferRequest>,
) -> ApiResult<serde_json::Value> {
    let mut s = state.lock().await;

    if !s.operators.contains_key(&operator_id) {
        return Err(err(StatusCode::NOT_FOUND, "Operator not found"));
    }

    let transfer = s
        .transfers
        .get(&transfer_id)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "Transfer not found"))?;

    if transfer.status != TransferStatus::Pending {
        return Err(err(StatusCode::CONFLICT, "Transfer is not in pending state"));
    }

    let from_id = transfer.from_account_id;
    let to_id = transfer.to_account_id;
    let amount = transfer.amount;

    if req.body.approve {
        let from_balance = s
            .accounts
            .get(&from_id)
            .map(|a| a.balance)
            .ok_or_else(|| err(StatusCode::NOT_FOUND, "Source account not found"))?;

        if from_balance < amount {
            return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Insufficient funds at approval time"));
        }

        s.accounts.get_mut(&from_id).unwrap().balance -= amount;
        s.accounts.get_mut(&to_id).unwrap().balance += amount;
        s.transfers.get_mut(&transfer_id).unwrap().status = TransferStatus::Approved;

        Ok(Json(serde_json::json!({ "status": "approved" })))
    } else {
        s.transfers.get_mut(&transfer_id).unwrap().status = TransferStatus::Rejected;

        Ok(Json(serde_json::json!({ "status": "rejected" })))
    }
}
