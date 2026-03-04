mod handlers;
mod models;
mod state;

use axum::{
    extract::{Request, State},
    routing::{get, patch, post},
    http::{header, Method, StatusCode, HeaderValue, request::Parts as RequestParts},
    response::Response,
    Extension,
    Router,
    Json,
    middleware,
    middleware::Next,
};
use tower_http::{cors::CorsLayer, set_header::SetResponseHeaderLayer};
use std::sync::Arc;
use axum::http::header::CONTENT_SECURITY_POLICY;
use tokio::sync::Mutex;
use uuid::Uuid;
use crate::state::Operator;

use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

#[derive(Debug, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Jwk {
    kid: Option<String>,
    n: String,
    e: String,
}

fn deserialize_aud<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::{self, SeqAccess, Visitor};
    use std::fmt;

    struct AudVisitor;
    impl<'de> Visitor<'de> for AudVisitor {
        type Value = Vec<String>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a string or array of strings")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Vec<String>, E> {
            Ok(vec![v.to_owned()])
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<String>, A::Error> {
            let mut v = Vec::new();
            while let Some(s) = seq.next_element()? { v.push(s); }
            Ok(v)
        }
    }
    deserializer.deserialize_any(AudVisitor)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    // Standard JWT claims RFC 7519
    pub sub: String,
    pub iss: String,
    #[serde(deserialize_with = "deserialize_aud")]
    pub aud: Vec<String>,
    pub exp: usize,
    pub iat: usize,
    // Standard OAuth2 claims RFC 6749/8693
    pub scope: Option<String>,
    // WSO2-specific claims
    #[serde(rename = "http://wso2.org/claims/role")]
    pub roles: Option<Vec<String>>,
}

#[derive(Clone)]
pub struct AuthState {
    pub jwks: Arc<RwLock<Vec<Jwk>>>,
    pub issuer: String,
    pub audience: String,
    pub jwks_uri: String,
}

impl AuthState {
    #[tracing::instrument(skip_all)]
    pub async fn new(identity_server_base_url: &str, audience: &str) -> Self {
        let jwks_uri = format!("{}/oauth2/jwks", identity_server_base_url);
        let issuer = format!("{}/oauth2/token", identity_server_base_url);

        let state = Self {
            jwks: Arc::new(RwLock::new(vec![])),
            issuer,
            audience: audience.to_string(),
            jwks_uri,
        };

        state.refresh_jwks().await.expect("Failed to load JWKS");
        state
    }

    #[tracing::instrument(skip_all)]
    pub async fn refresh_jwks(&self) -> anyhow::Result<()> {
        let jwks: Jwks = reqwest::get(&self.jwks_uri).await?.json().await?;
        let mut w = self.jwks.write().await;
        *w = jwks.keys;
        Ok(())
    }
}

/// Auth Middleware
#[tracing::instrument(skip_all)]
pub async fn auth_middleware(
    State(auth): State<AuthState>,
    mut req: Request,
    next: Next,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    let token = extract_bearer_token(&req).ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "missing or invalid Authorization header"})),
        )
    })?;

    let claims = validate_token(&token, &auth).await.map_err(|e| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": e.to_string()})),
        )
    })?;

    // Inject claims into request extensions for handlers to access
    req.extensions_mut().insert(claims);
    Ok(next.run(req).await)
}

#[tracing::instrument(skip_all)]
fn extract_bearer_token(req: &Request) -> Option<String> {
    let auth_header = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    auth_header.strip_prefix("Bearer ").map(|s| s.to_string())
}

#[tracing::instrument(skip_all)]
async fn validate_token(token: &str, auth: &AuthState) -> anyhow::Result<Claims> {
    // Decode header to get `kid` for key selection
    let header = decode_header(token)?;
    let kid = header.kid;

    let jwks = auth.jwks.read().await;
    let jwk = jwks
        .iter()
        .find(|k| kid.as_deref() == k.kid.as_deref() || kid.is_none())
        .ok_or_else(|| anyhow::anyhow!("No matching JWK found for kid"))?;

    let decoding_key = DecodingKey::from_rsa_components(&jwk.n, &jwk.e)?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[&auth.issuer]);
    validation.set_audience(&[&auth.audience]);

    let token_data = match decode::<Claims>(token, &decoding_key, &validation) {
        Ok(data) => data,
        Err(e) => {
            tracing::error!("JWT validation error: {}", e);
            return Err(anyhow::anyhow!("JWT validation error: {}", e));
        }
    };
    // let token_data = decode::<Claims>(token, &decoding_key, &validation)?;
    Ok(token_data.claims)
}

pub fn require_scope(required_scope: &'static str) -> impl Fn(Request, Next) -> std::pin::Pin<Box<dyn Future<Output = Result<Response, (StatusCode, Json<serde_json::Value>)>> + Send>> + Clone {
    move |req: Request, next: Next| {
        Box::pin(async move {
            let claims = req
                .extensions()
                .get::<Claims>()
                .ok_or_else(|| (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "no claims"}))))?;

            let has_scope = claims
                .scope
                .as_deref()
                .map(|s| s.split_whitespace().any(|s| s == required_scope))
                .unwrap_or(false);

            if !has_scope {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({"error": format!("missing required scope: {}", required_scope)})),
                ));
            }

            Ok(next.run(req).await)
        })
    }
}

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
    let identity_server_base_url = std::env::var("IDENTITY_SERVER_BASE_URL").expect("IDENTITY_SERVER_BASE_URL must be set");
    let audience = std::env::var("CLIENT_SECRET").expect("CLIENT_SECRET must be set");
    let auth_state = AuthState::new(&identity_server_base_url, &audience).await;

    let app = Router::new()
        // Users
        .route("/users", post(handlers::users::create_user))
        .route("/users/login", post(handlers::users::login_user))
        .route(
            "/users/:user_id/accounts",
            get(handlers::users::list_accounts).route_layer(middleware::from_fn(require_scope("read:accounts"))),
        )
        .route(
            "/users/:user_id/accounts",
            post(handlers::users::create_account).route_layer(middleware::from_fn(require_scope("create:accounts"))),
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
        .layer(SetResponseHeaderLayer::if_not_present(
            CONTENT_SECURITY_POLICY,
            csp,
        ))
        .route_layer(middleware::from_fn_with_state(
            auth_state.clone(),
            auth_middleware,
        ))
        .layer(cors)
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
