mod handlers;
mod models;
mod state;

use axum::{
    routing::{get, patch, post},
    http::{HeaderValue, request::Parts as RequestParts},
    Router,
};
use tower_http::{cors::CorsLayer, set_header::SetResponseHeaderLayer};
use std::sync::Arc;
use axum::http::{header, Method};
use axum::http::header::CONTENT_SECURITY_POLICY;
use tokio::sync::Mutex;
use uuid::Uuid;
use crate::state::Operator;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let mut app_state = state::AppState::new();
    let op = Operator { id: Uuid::new_v4(), username: "admin".to_string(), password: "password".to_string() };
    let id = op.id;
    app_state.operators.insert(id, op);

    let shared_state = Arc::new(Mutex::new(app_state));


    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::AllowOrigin::predicate(
            |origin: &HeaderValue, _parts: &RequestParts| {
                origin
                    .to_str()
                    .map(|s| {
                        s.starts_with("http://localhost:")
                            || s == "http://localhost"
                            || s.starts_with("http://127.0.0.1:")
                            || s == "http://127.0.0.1"
                    })
                    .unwrap_or(false)
            },
        ))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            header::ORIGIN,
        ])
        .allow_credentials(true);

    let csp = HeaderValue::from_static("default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'");

    let app = Router::new()
        // Users
        .route("/users", post(handlers::users::create_user))
        .route("/users/login", post(handlers::users::login_user))
        .route(
            "/users/:user_id/accounts",
            post(handlers::users::create_account).get(handlers::users::list_accounts),
        )
        .route(
            "/users/:user_id/accounts/:account_id/transfers",
            get(handlers::users::list_transfers).post(handlers::users::create_transfer),
        )
        // Operators
        .route("/operators", post(handlers::operators::create_operator))
        .route("/operators/login", post(handlers::operators::login_operator))
        .route(
            "/operators/:operator_id/pending-transfers",
            get(handlers::operators::list_pending_transfers),
        )
        .route(
            "/operators/:operator_id/pending-transfers/:transfer_id",
            patch(handlers::operators::approve_transfer),
        )
        .layer(cors)
        .layer(SetResponseHeaderLayer::if_not_present(
            CONTENT_SECURITY_POLICY,
            csp,
        ))
        .with_state(shared_state);

    // Start server
    let application_port =
        std::env::var("PORT").expect("PORT must be set in environment or .env file");
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", application_port))
        .await
        .unwrap();
    tracing::info!("Listening on 0.0.0.0:{}", application_port);
    axum::serve(listener, app).await.unwrap();
}
