use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};
use crate::state::TransferStatus;

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

// ── User request/response DTOs ────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct CreateUserResponse {
    pub user_id: Uuid,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct CreateAccountRequest {
    pub account_name: String,
    pub account_type: String,
    pub initial_deposit: i64,
}

#[derive(Serialize)]
pub struct CreateAccountResponse {
    pub account_id: Uuid,
}

#[derive(Serialize)]
pub struct AccountSummary {
    pub account_id: Uuid,
    pub account_name: String,
    pub current_balance: i64,
}

#[derive(Serialize)]
pub struct TransferSummary {
    pub transfer_id: Uuid,
    #[serde(rename = "type")]
    pub transfer_type: String,
    pub date: DateTime<Utc>,
    /// Positive when this account received funds, negative when it sent them.
    pub amount: i64,
    pub status: TransferStatus,
}

#[derive(Debug, Deserialize)]
pub struct TransferControl {
    pub user_id: Uuid,
    pub date: String,
}

#[derive(Debug, Deserialize)]
pub struct TransferBody {
    pub to_account: Uuid,
    pub frequency: String,
    pub transfer_date: String,
    pub amount: i64,
    #[serde(rename = "type")]
    pub transfer_type: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferRequest {
    pub control: TransferControl,
    pub body: TransferBody,
}

#[derive(Serialize)]
pub struct CreateTransferResponse {
    pub transfer_id: Uuid,
    pub status: String,
}

// ── Operator request/response DTOs ───────────────────────────────────────────

#[derive(Serialize)]
pub struct CreateOperatorResponse {
    pub operator_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ApproveControl {
    pub user_id: Uuid,
    pub date: String,
}

#[derive(Debug, Deserialize)]
pub struct ApproveBody {
    pub approve: bool,
}

#[derive(Debug, Deserialize)]
pub struct ApproveTransferRequest {
    pub control: ApproveControl,
    pub body: ApproveBody,
}

#[derive(Debug, Deserialize)]
pub struct PaginationParams {
    pub page: Option<usize>,
    pub page_size: Option<usize>,
}

#[derive(Serialize)]
pub struct PendingTransferItem {
    pub transfer_id: Uuid,
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub amount: i64,
    #[serde(rename = "type")]
    pub transfer_type: String,
    pub requested_at: DateTime<Utc>,
    pub transfer_date: String,
}

#[derive(Serialize)]
pub struct PaginatedResponse<T: Serialize> {
    pub data: Vec<T>,
    pub page: usize,
    pub page_size: usize,
    pub total: usize,
}
