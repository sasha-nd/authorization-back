use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub password: String,
}

#[derive(Clone)]
pub struct Operator {
    pub id: Uuid,
    pub username: String,
    pub password: String,
}

#[derive(Clone)]
pub struct Account {
    pub id: Uuid,
    pub user_id: Uuid,
    pub account_name: String,
    pub balance: i64,
    pub account_type: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Clone)]
pub struct Transfer {
    pub id: Uuid,
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub user_id: Uuid,
    pub transfer_type: String,
    pub requested_at: DateTime<Utc>,
    pub transfer_date: String,
    pub amount: i64,
    pub frequency: String,
    pub status: TransferStatus,
}

pub struct AppState {
    pub users: HashMap<Uuid, User>,
    pub operators: HashMap<Uuid, Operator>,
    pub accounts: HashMap<Uuid, Account>,
    pub transfers: HashMap<Uuid, Transfer>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            users: HashMap::new(),
            operators: HashMap::new(),
            accounts: HashMap::new(),
            transfers: HashMap::new(),
        }
    }
}

pub type SharedState = Arc<Mutex<AppState>>;
