use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use uuid::Uuid;

use crate::{
    models::*,
    state::{Account, SharedState, Transfer, TransferStatus, User},
};

type ApiError = (StatusCode, Json<ErrorResponse>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[tracing::instrument]
fn err(status: StatusCode, msg: &str) -> ApiError {
    (status, Json(ErrorResponse { error: msg.to_string() }))
}

#[tracing::instrument(skip(state, req))]
pub async fn create_user(
    State(state): State<SharedState>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<CreateUserResponse>), ApiError> {
    let mut s = state.lock().await;

    if s.users.values().any(|u| u.username == req.username) {
        return Err(err(StatusCode::CONFLICT, "Username already taken"));
    }

    let user = User { id: Uuid::new_v4(), username: req.username, password: req.password };
    let id = user.id;
    s.users.insert(id, user);

    Ok((StatusCode::CREATED, Json(CreateUserResponse { user_id: id })))
}

#[tracing::instrument(skip(state, req))]
pub async fn login_user(
    State(state): State<SharedState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<LoginResponse> {
    let s = state.lock().await;

    s.users
        .values()
        .find(|u| u.username == req.username && u.password == req.password)
        .map(|u| Json(LoginResponse { id: u.id }))
        .ok_or_else(|| err(StatusCode::UNAUTHORIZED, "Invalid credentials"))
}

#[tracing::instrument(skip(state))]
pub async fn create_account(
    State(state): State<SharedState>,
    Path(user_id): Path<Uuid>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<(StatusCode, Json<CreateAccountResponse>), ApiError> {
    let mut s = state.lock().await;
    // for now just create use if does not exist yet.
    if !s.users.contains_key(&user_id)  {
        let user = User { id: user_id, username: "rachel".to_string(), password: "secret".to_string() };
        let id = user.id;
        s.users.insert(id, user);
    }

    let account = Account {
        id: Uuid::new_v4(),
        user_id,
        account_name: req.account_name,
        balance: req.initial_deposit,
        account_type: req.account_type,
    };
    let id = account.id;
    s.accounts.insert(id, account);

    Ok((StatusCode::CREATED, Json(CreateAccountResponse { account_id: id })))
}

#[tracing::instrument(skip(state))]
pub async fn list_accounts(
    State(state): State<SharedState>,
    Path(user_id): Path<Uuid>,
) -> ApiResult<Vec<AccountSummary>> {
    let s = state.lock().await;

    if !s.users.contains_key(&user_id) {
        return Err(err(StatusCode::NOT_FOUND, "User not found"));
    }

    let accounts: Vec<AccountSummary> = s
        .accounts
        .values()
        .filter(|a| a.user_id == user_id)
        .map(|a| AccountSummary {
            account_id: a.id,
            account_name: a.account_name.clone(),
            current_balance: a.balance,
        })
        .collect();

    Ok(Json(accounts))
}

#[tracing::instrument(skip(state))]
pub async fn list_transfers(
    State(state): State<SharedState>,
    Path((user_id, account_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Vec<TransferSummary>> {
    let s = state.lock().await;

    if !s.users.contains_key(&user_id) {
        return Err(err(StatusCode::NOT_FOUND, "User not found"));
    }

    let account = s
        .accounts
        .get(&account_id)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "Account not found"))?;

    if account.user_id != user_id {
        return Err(err(StatusCode::FORBIDDEN, "Account does not belong to user"));
    }

    let mut transfers: Vec<TransferSummary> = s
        .transfers
        .values()
        .filter(|t| t.from_account_id == account_id || t.to_account_id == account_id)
        .map(|t| {
            let amount = if t.to_account_id == account_id { t.amount } else { -t.amount };
            TransferSummary {
                transfer_id: t.id,
                transfer_type: t.transfer_type.clone(),
                date: t.requested_at,
                amount,
                status: t.status.clone(),
            }
        })
        .collect();

    transfers.sort_by_key(|t| t.date);

    Ok(Json(transfers))
}

#[tracing::instrument(skip(state))]
pub async fn create_transfer(
    State(state): State<SharedState>,
    Path((user_id, account_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CreateTransferRequest>,
) -> Result<(StatusCode, Json<CreateTransferResponse>), ApiError> {
    let mut s = state.lock().await;

    if !s.users.contains_key(&user_id) {
        return Err(err(StatusCode::NOT_FOUND, "User not found"));
    }

    let from_account = s
        .accounts
        .get(&account_id)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "Source account not found"))?;

    if from_account.user_id != user_id {
        return Err(err(StatusCode::FORBIDDEN, "Source account does not belong to user"));
    }

    let to_account = s
        .accounts
        .get(&req.body.to_account)
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "Destination account not found"))?;

    if to_account.user_id != user_id {
        return Err(err(StatusCode::FORBIDDEN, "Destination account does not belong to user"));
    }

    if from_account.balance < req.body.amount {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "Insufficient funds"));
    }

    let transfer = Transfer {
        id: Uuid::new_v4(),
        from_account_id: account_id,
        to_account_id: req.body.to_account,
        user_id,
        transfer_type: req.body.transfer_type,
        requested_at: Utc::now(),
        transfer_date: req.body.transfer_date,
        amount: req.body.amount,
        frequency: req.body.frequency,
        status: TransferStatus::Pending,
    };
    let id = transfer.id;
    s.transfers.insert(id, transfer);

    Ok((StatusCode::CREATED, Json(CreateTransferResponse {
        transfer_id: id,
        status: "pending".to_string(),
    })))
}
