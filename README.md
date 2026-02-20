# Authorization Backend

A stub banking application backend built with Rust and Axum. This service provides REST APIs for user account management, fund transfers, and operator approval workflows, with all data stored in memory (no database required).

## Features

- **User Management**
  - User registration (create new users)
  - User authentication (login)
  - Multiple account support per user
  - Account balance tracking

- **Transfer Management**
  - Create transfer requests between accounts
  - Transfer approval workflow with operator oversight
  - Transfer history and status tracking
  - Support for one-time and monthly recurring transfers

- **Operator Management**
  - Operator registration and authentication
  - View pending transfer approvals
  - Approve or reject transfer requests
  - Authorization-based access control

- **Security Features**
  - CORS configuration for localhost development
  - Content Security Policy headers
  - Password-based authentication

## Technology Stack

- **Language**: Rust
- **Web Framework**: [Axum](https://github.com/tokio-rs/axum) 0.7
- **Async Runtime**: [Tokio](https://tokio.rs/) 1.0
- **Serialization**: [Serde](https://serde.rs/) with JSON support
- **UUID Generation**: UUID v4
- **Date/Time**: Chrono
- **Logging**: Tracing/Tracing-subscriber
- **HTTP Headers/CORS**: Tower-HTTP

## Project Structure

```
authorization-back/
├── src/
│   ├── main.rs              # Application entry point, router setup, CORS configuration
│   ├── models.rs            # Request/response DTOs for all endpoints
│   ├── state.rs             # Data models (User, Account, Transfer, Operator) and AppState
│   └── handlers/
│       ├── mod.rs           # Handler module exports
│       ├── users.rs         # User and account endpoints
│       └── operators.rs     # Operator endpoints
├── Cargo.toml               # Project configuration and dependencies
└── .env                      # Environment variables (PORT required)
```

## Getting Started

### Prerequisites

- Rust 1.70+ (with Cargo)
- A terminal/command line interface

### Installation

1. Clone the repository:
```bash
git clone <repository-url>
cd authorization-back
```

2. Create a `.env` file in the project root with the required environment variables:
```env
PORT=8000
```

3. Build the project:
```bash
cargo build
```

4. Run the application:
```bash
cargo run
```

The server will start listening on `0.0.0.0:8000` (or whatever port is configured in `.env`).

## API Documentation

### Base URL
```
http://localhost:8000
```

### User Endpoints

#### Create User
Create a new user account.
```
POST /users
Content-Type: application/json

{
  "username": "string",
  "password": "string"
}

Response (201):
{
  "user_id": "uuid"
}
```

#### Login User
Authenticate a user and receive their ID.
```
POST /users/login
Content-Type: application/json

{
  "username": "string",
  "password": "string"
}

Response (200):
{
  "id": "uuid"
}
```

#### Create Account
Create a new account for a user.
```
POST /users/{user_id}/accounts
Content-Type: application/json

{
  "account_name": "string",
  "account_type": "string",
  "initial_deposit": number
}

Response (201):
{
  "account_id": "uuid"
}
```

#### List User Accounts
Retrieve all accounts and their summaries for a user.
```
GET /users/{user_id}/accounts

Response (200):
[
  {
    "account_id": "uuid",
    "account_name": "string",
    "current_balance": number
  }
]
```

#### List Account Transfers
Get the transaction history for a specific account.
```
GET /users/{user_id}/accounts/{account_id}/transfers

Response (200):
[
  {
    "transfer_id": "uuid",
    "type": "string",
    "date": "2024-01-01T00:00:00Z",
    "amount": number,
    "status": "pending|approved|rejected"
  }
]
```

#### Create Transfer Request
Initiate a transfer request between accounts. The transfer will be pending operator approval.
```
POST /users/{user_id}/accounts/{account_id}/transfers
Content-Type: application/json

{
  "control": {
    "user_id": "uuid",
    "date": "2024-01-01"
  },
  "body": {
    "to_account": "uuid",
    "frequency": "One Time|Monthly",
    "transfer_date": "2024-01-01",
    "amount": number,
    "type": "string"
  }
}

Response (201):
{
  "transfer_id": "uuid",
  "status": "pending"
}

Error (400): Insufficient funds
```

### Operator Endpoints

#### Create Operator
Register a new operator account.
```
POST /operators
Content-Type: application/json

{
  "username": "string",
  "password": "string"
}

Response (201):
{
  "operator_id": "uuid"
}
```

#### Login Operator
Authenticate an operator.
```
POST /operators/login
Content-Type: application/json

{
  "username": "string",
  "password": "string"
}

Response (200):
{
  "id": "uuid"
}
```

#### List Pending Transfers
Retrieve all pending transfers awaiting approval.
```
GET /operators/{operator_id}/pending-transfers

Response (200):
{
  "data": [
    {
      "transfer_id": "uuid",
      "from_account_id": "uuid",
      "to_account_id": "uuid",
      "amount": number,
      "type": "string",
      "requested_at": "2024-01-01T00:00:00Z",
      "transfer_date": "2024-01-01"
    }
  ],
  "page": 0,
  "page_size": 10,
  "total": 1
}
```

#### Approve/Reject Transfer
Approve or reject a pending transfer request.
```
PATCH /operators/{operator_id}/pending-transfers/{transfer_id}
Content-Type: application/json

{
  "control": {
    "user_id": "uuid",
    "date": "2024-01-01"
  },
  "body": {
    "approve": boolean
  }
}

Response (200):
{
  "status": "approved|rejected"
}
```

## Architecture

### Data Flow

1. **User initiates transfer**: User creates a transfer request via `POST /users/{user_id}/accounts/{account_id}/transfers`
2. **Transfer stored as pending**: The transfer is validated (sufficient funds) and stored with status `Pending`
3. **Operator reviews**: Operator views pending transfers via `GET /operators/{operator_id}/pending-transfers`
4. **Operator approves/rejects**: Via `PATCH /operators/{operator_id}/pending-transfers/{transfer_id}`
5. **Funds transferred**: On approval, balances are updated for both accounts and transfer status becomes `Approved`

### State Management

- **In-Memory Storage**: All data (users, accounts, operators, transfers) is stored in HashMaps within `AppState`
- **Thread-Safe Access**: Uses `Arc<Mutex<AppState>>` for concurrent access
- **No Persistence**: Data is lost on application restart

### Default Operator

A default admin operator is created on startup:
- Username: `admin`
- Password: `password`

## Development Notes

### CORS Configuration

CORS is configured to allow only localhost origins:
- `http://localhost:*`
- `http://127.0.0.1:*`

Allowed methods: GET, POST, PUT, PATCH, DELETE, OPTIONS
Allowed headers: Content-Type, Authorization, Accept, Origin

### Logging

The application uses the `tracing` crate for structured logging. Logs will show startup information and request traces.

### Error Handling

- **400 Bad Request**: Missing fields, invalid data, or insufficient funds
- **404 Not Found**: Resource (user, account, transfer) not found
- **500 Internal Server Error**: Unexpected server errors

## Running Tests

Currently, the project does not include integrated tests. Tests can be added using Rust's built-in test framework or external testing libraries like `tokio-test`.

## Future Enhancements

- [ ] Database persistence (PostgreSQL/SQLite)
- [ ] JWT-based authentication
- [ ] Rate limiting
- [ ] Input validation and sanitization
- [ ] Comprehensive test suite
- [ ] API documentation with OpenAPI/Swagger
- [ ] Transaction rollback on approval failure
- [ ] Scheduled/cron job support for monthly recurring transfers

## License

See LICENSE file for details.
