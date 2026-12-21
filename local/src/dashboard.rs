//! Local browser dashboard. The browser credential is scoped to this process.
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::routing::post;
use axum::{Json, Router};
use base64::{engine::general_purpose::STANDARD, Engine};
use magicmtn_auth::{cookie, digest, secret, session_cookie};
use magicmtn_engine::{
    provider_connections::{dispatch_store, Binding},
    sandbox_images,
    sandbox_storage::{sqlite::Database, Store},
    sandboxes,
};
use magicmtn_provider_framework::host::Registry;
use magicmtn_sdk::plugin::{Operation, SandboxOperation, Value as ProviderValue};
use magicmtn_web_ui::{
    html, Computer, ComputerDetails, ComputerPage, Computers, ImageCatalog, ProviderRelease,
    Providers,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// A Pi session counts as working while its terminal produced output this recently.
const WORKING_WINDOW_SECONDS: u64 = 10;
/// Reads processes, load, memory, and disk from `/proc` inside a computer.
const PROCESSES: &str = include_str!("../runtime/processes.py");
/// Runs a base64 script split across arguments, since providers bound each argument to 2 KiB.
const LAUNCH: &str = "import base64,sys;exec(base64.b64decode(''.join(sys.argv[1:])))";

fn sampler_arguments() -> Vec<String> {
    let encoded = STANDARD.encode(PROCESSES);
    let mut args = vec!["-c".to_owned(), LAUNCH.to_owned()];
    args.extend(
        encoded
            .as_bytes()
            .chunks(1600)
            .map(|chunk| String::from_utf8(chunk.to_vec()).unwrap()),
    );
    args
}

use magicmtn_auth::SESSION_SECONDS as AGE;
const COOKIE: &str = "magicmtn_dashboard";

#[derive(Clone)]
pub(crate) struct Dashboard {
    database: Database,
    authority: String,
}

impl Dashboard {
    pub fn new(database: Database, address: std::net::SocketAddr) -> Self {
        let authority = if address.ip() == std::net::Ipv4Addr::LOCALHOST {
            format!(
                "magic-{}.localhost:{}",
                database.id.simple(),
                address.port()
            )
        } else {
            address.to_string()
        };
        Self {
            database,
            authority,
        }
    }

    pub fn origin(&self) -> String {
        format!("http://{}", self.authority)
    }

    pub async fn link(&self) -> Result<String, sqlx::Error> {
        let token = secret();
        sqlx::query("DELETE FROM dashboard_credentials WHERE expires_at <= unixepoch()")
            .execute(&self.database.pool)
            .await?;
        sqlx::query("INSERT INTO dashboard_credentials VALUES (?, 'link', unixepoch()+60)")
            .bind(digest(&token))
            .execute(&self.database.pool)
            .await?;
        Ok(format!("{}/auth/login#{token}", self.origin()))
    }

    pub fn controls(&self) -> Router {
        Router::new()
            .route("/dashboard/login", post(issue))
            .route("/dashboard/logout", post(revoke))
            .with_state(self.clone())
    }

    fn router(self, pages: Router) -> Router {
        pages
        .route("/auth/account",get(||async{Html("<!doctype html><title>MagicMtn</title><h1>Local dashboard</h1><p>Run <code>magic logout</code> on the host to revoke local sessions.</p><a href='/'>Back to dashboard</a>")}))
            .layer(middleware::from_fn_with_state(self.clone(), authenticate))
            .merge(
                Router::new()
                    .route(
                        "/auth/login",
                        get(|| async { Html(include_str!("signin.html")) }).post(exchange),
                    )
                    .with_state(self.clone()),
            )
            .layer(middleware::from_fn_with_state(self, protect))
    }
}

pub(super) struct Routes {
    pub public: Router,
    pub controls: Router,
    pub origin: String,
    pub startup: Option<String>,
}

pub(super) async fn assemble(
    database: Database,
    registry: Registry,
    address: std::net::SocketAddr,
    host: Option<crate::production::Host>,
    ttl_seconds: u32,
) -> anyhow::Result<Routes> {
    use std::io::IsTerminal;
    let pages = pages(database.clone(), registry.clone());
    let (public, controls, origin, startup) = if let Some(host) = host {
        let api = crate::production::api(database, registry, ttl_seconds);
        (host.router(pages, api), host.controls(), host.origin, None)
    } else {
        let local = Dashboard::new(database, address);
        let link = if std::io::stderr().is_terminal() {
            Some(local.link().await?)
        } else {
            None
        };
        let controls = local.controls();
        let origin = local.origin();
        (local.router(pages), controls, origin, link)
    };
    Ok(Routes {
        public: public.layer(middleware::from_fn(headers)),
        controls,
        origin,
        startup,
    })
}

pub(super) async fn headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

fn pages(database: Database, registry: Registry) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Redirect::temporary("/compute/computers") }),
        )
        .route(
            "/mcp",
            get(|| async {
                html(magicmtn_web_ui::McpPage {
                    services: magicmtn_web_ui::mcp::SERVICES,
                })
            }),
        )
        .route("/compute/computers", get(computers))
        .route("/compute/computers/:id", get(computer))
        .route("/compute/computers/:id/output", get(computer_output))
        .route("/compute/images", get(images))
        .with_state(database.clone())
        .merge(
            crate::templates::router(database.clone())
                .layer(axum::Extension(registry.package_registries().clone())),
        )
        .merge(
            Router::new()
                .route("/compute/computers/:id/processes", get(computer_processes))
                .with_state((database, registry.clone())),
        )
        .merge(
            Router::new()
                .route("/providers", get(providers))
                .with_state(registry),
        )
        .merge(magicmtn_web_ui::assets())
}

async fn issue(State(ui): State<Dashboard>) -> Result<Json<serde_json::Value>, StatusCode> {
    let url = ui.link().await.map_err(storage_error)?;
    Ok(Json(serde_json::json!({"url":url})))
}

async fn revoke(State(ui): State<Dashboard>) -> Result<Json<serde_json::Value>, StatusCode> {
    sqlx::query("DELETE FROM dashboard_credentials")
        .execute(&ui.database.pool)
        .await
        .map_err(storage_error)?;
    Ok(Json(serde_json::json!({"signed_out":true})))
}

fn storage_error(err: sqlx::Error) -> StatusCode {
    tracing::error!(%err,"dashboard storage failed");
    StatusCode::INTERNAL_SERVER_ERROR
}

#[derive(serde::Deserialize)]
struct Login {
    token: String,
}

async fn exchange(
    State(ui): State<Dashboard>,
    Json(login): Json<Login>,
) -> Result<Response, StatusCode> {
    let mut tx = ui.database.pool.begin().await.map_err(storage_error)?;
    let result=sqlx::query("DELETE FROM dashboard_credentials WHERE digest=? AND purpose='link' AND expires_at>unixepoch()").bind(digest(&login.token)).execute(&mut *tx).await.map_err(storage_error)?;
    if result.rows_affected() != 1 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let session = secret();
    sqlx::query("INSERT INTO dashboard_credentials VALUES (?, 'session', unixepoch()+?)")
        .bind(digest(&session))
        .bind(i64::from(AGE))
        .execute(&mut *tx)
        .await
        .map_err(storage_error)?;
    tx.commit().await.map_err(storage_error)?;
    Ok((
        StatusCode::NO_CONTENT,
        [(
            header::SET_COOKIE,
            session_cookie(COOKIE, &session, AGE, false),
        )],
    )
        .into_response())
}

async fn images(State(database): State<Database>) -> Result<Html<String>, StatusCode> {
    let catalog = sandbox_images::list(&database)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let catalog: ImageCatalog =
        serde_json::from_value(catalog).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    html(catalog)
}

async fn computers(State(database): State<Database>) -> Result<Html<String>, StatusCode> {
    let records = database.records(None).await.map_err(internal)?;
    let activity = pi_activity(&database).await?;
    let mut details = computer_details(&database).await?;
    let mut computers = records
        .into_iter()
        .map(|record| computer_from(record, &activity, &mut details))
        .collect::<Result<Vec<_>, _>>()?;
    // Running computers first; the sort is stable so each group stays newest first.
    computers.sort_by_key(|computer| computer.status != "running");
    html(Computers { computers })
}

async fn computer(
    State(database): State<Database>,
    Path(id): Path<Uuid>,
) -> Result<Html<String>, StatusCode> {
    let record = database
        .get(id)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let activity = pi_activity(&database).await?;
    let mut details = computer_details(&database).await?;
    let computer = computer_from(record, &activity, &mut details)?;
    html(ComputerPage { computer })
}

/// Loads expiry, end time, provider, pending cleanup, and template repositories
/// for every computer. Provider error text is left out because it can contain
/// credentials.
async fn computer_details(
    database: &Database,
) -> Result<HashMap<String, ComputerDetails>, StatusCode> {
    type Row = (
        String,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<i64>,
        Option<sqlx::types::Json<Vec<String>>>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id,
            unixepoch(s.expires_at)-unixepoch(),
            strftime('%Y-%m-%dT%H:%M:%SZ',json_extract(s.record,'$.end_time_ms')/1000,'unixepoch'),
            json_extract(s.record,'$.metadata._magicmtn_connection.pin.name'),
            json_extract(s.record,'$.metadata._magicmtn_connection.pin.version'),
            j.attempts,
            t.github_repos
        FROM sandboxes s
        LEFT JOIN sandbox_lifecycle_jobs j
            ON j.sandbox_id=s.id AND j.operation='terminate' AND j.completed_at IS NULL
        LEFT JOIN template_applications t ON t.sandbox_id=s.id",
    )
    .fetch_all(&database.pool)
    .await
    .map_err(internal)?;
    Ok(rows
        .into_iter()
        .map(
            |(id, expires_in, ended_at, name, version, attempts, repos)| {
                let provider = name.map(|name| match version {
                    Some(version) => format!("{name} {version}"),
                    None => name,
                });
                let details = ComputerDetails {
                    expires_in_seconds: expires_in,
                    ended_at,
                    provider,
                    cleanup_attempts: attempts,
                    repositories: repos.map(|repos| repos.0).unwrap_or_default(),
                };
                (id, details)
            },
        )
        .collect())
}

#[derive(Deserialize)]
struct OutputQuery {
    #[serde(default)]
    cursor: i64,
}

/// Returns Pi terminal output after `cursor` without attaching, so reading it
/// never takes over a CLI attachment or sends input.
async fn computer_output(
    State(database): State<Database>,
    Path(id): Path<Uuid>,
    Query(query): Query<OutputQuery>,
) -> Result<Json<Value>, StatusCode> {
    if query.cursor < 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let id = id.to_string();
    sqlx::query("SELECT 1 FROM local_pi_sessions WHERE id=?")
        .bind(&id)
        .fetch_optional(&database.pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let chunks: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT start,data FROM local_pi_output WHERE session_id=? AND start+length(data)>? ORDER BY start LIMIT 16",
    )
    .bind(&id)
    .bind(query.cursor)
    .fetch_all(&database.pool)
    .await
    .map_err(internal)?;
    let size: Option<(i64, i64)> =
        sqlx::query_as("SELECT cols,rows FROM local_pi_clients WHERE session_id=?")
            .bind(&id)
            .fetch_optional(&database.pool)
            .await
            .map_err(internal)?;
    let (cols, rows) = size
        .filter(|(cols, rows)| *cols > 0 && *rows > 0)
        .unwrap_or((80, 24));
    let mut cursor = query.cursor;
    let mut output = Vec::new();
    for (start, data) in chunks {
        // Skip ahead past output that has been pruned.
        cursor = cursor.max(start);
        let offset = usize::try_from(cursor - start).map_err(internal)?;
        output.extend_from_slice(&data[offset..]);
        cursor = start + data.len() as i64;
    }
    Ok(Json(json!({
        "output": STANDARD.encode(output),
        "cursor": cursor,
        "cols": cols,
        "rows": rows,
    })))
}

/// Samples the processes running inside a computer. The command only reads
/// `/proc`, so it never changes the computer.
async fn computer_processes(
    State((database, registry)): State<(Database, Registry)>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, StatusCode> {
    let record = database
        .get(id)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if record["status"] != "running" {
        return Err(StatusCode::CONFLICT);
    }
    let binding: Binding =
        serde_json::from_value(record["metadata"]["_magicmtn_connection"].clone())
            .map_err(|_| StatusCode::CONFLICT)?;
    if !binding
        .manifest
        .capabilities
        .sandbox_operations
        .contains(&SandboxOperation::ExecBounded)
    {
        return Err(StatusCode::CONFLICT);
    }
    let scope = record["metadata"]["_magicmtn_scope"]
        .as_str()
        .ok_or(StatusCode::CONFLICT)?;
    let sandbox = sandboxes::execution_sandbox(&record).map_err(|_| StatusCode::CONFLICT)?;
    let result = dispatch_store(
        &Store::Sqlite(database),
        &registry,
        &binding,
        scope,
        Operation::SandboxExecBounded {
            sandbox,
            command: "python3".into(),
            args: sampler_arguments(),
            timeout_ms: 10_000,
            // Providers cap bounded output at 16 KiB; the sampler stays well below.
            max_output_bytes: 16_384,
        },
        Duration::from_secs(30),
        false,
    )
    .await
    .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let ProviderValue::Exec(output) = result else {
        return Err(StatusCode::BAD_GATEWAY);
    };
    if output.timed_out || output.truncated || output.exit_code != Some(0) {
        return Err(StatusCode::BAD_GATEWAY);
    }
    serde_json::from_str(&output.stdout)
        .map(Json)
        .map_err(|_| StatusCode::BAD_GATEWAY)
}

/// Maps each Pi session id to its activity, or `None` when it is not running.
async fn pi_activity(
    database: &Database,
) -> Result<HashMap<String, Option<&'static str>>, StatusCode> {
    let sessions: Vec<(String, String, Value)> =
        sqlx::query_as("SELECT id,desired,snapshot FROM local_pi_sessions")
            .fetch_all(&database.pool)
            .await
            .map_err(internal)?;
    let now = now();
    Ok(sessions
        .into_iter()
        .map(|(id, desired, snapshot)| (id, activity_of(&desired, &snapshot, now)))
        .collect())
}

fn activity_of(desired: &str, snapshot: &Value, now: u64) -> Option<&'static str> {
    if desired != "running" || snapshot["status"] != "running" {
        return None;
    }
    let recent = snapshot["last_output_at"]
        .as_u64()
        .is_some_and(|at| now.saturating_sub(at) < WORKING_WINDOW_SECONDS);
    Some(if recent { "working" } else { "idle" })
}

fn computer_from(
    record: Value,
    activity: &HashMap<String, Option<&'static str>>,
    details: &mut HashMap<String, ComputerDetails>,
) -> Result<Computer, StatusCode> {
    let mut computer: Computer = serde_json::from_value(record).map_err(internal)?;
    computer.details = details.remove(&computer.id).unwrap_or_default();
    computer.pi_session = activity.contains_key(&computer.id);
    if computer.status == "running" {
        computer.activity = activity.get(&computer.id).copied().flatten();
    }
    Ok(computer)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

fn internal(_: impl std::fmt::Debug) -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

async fn providers(State(registry): State<Registry>) -> Result<Html<String>, StatusCode> {
    let releases = registry
        .list()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let installed = releases
        .into_iter()
        .map(|release| ProviderRelease {
            name: release.package.name,
            version: release.package.version,
            platform: format!("{} / {}", release.package.os, release.package.arch),
            active: release.active,
        })
        .collect();
    html(Providers { installed })
}

async fn authenticate(State(ui): State<Dashboard>, request: Request, next: Next) -> Response {
    if let Some(session) = cookie(request.headers(), COOKIE) {
        match sqlx::query("SELECT 1 FROM dashboard_credentials WHERE digest=? AND purpose='session' AND expires_at>unixepoch()").bind(digest(&session)).fetch_optional(&ui.database.pool).await{
            Ok(Some(_))=>return next.run(request).await,
            Ok(None)=>{},
            Err(err)=>return storage_error(err).into_response(),
        }
    }
    (StatusCode::UNAUTHORIZED, Html(include_str!("signin.html"))).into_response()
}

async fn protect(State(ui): State<Dashboard>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if host != Some(&ui.authority) {
        if request.method() == "GET" && request.uri().path() == "/" {
            Redirect::temporary(&format!("{}/", ui.origin())).into_response()
        } else {
            StatusCode::FORBIDDEN.into_response()
        }
    } else if !request.method().is_safe() && origin != Some(&ui.origin()) {
        StatusCode::FORBIDDEN.into_response()
    } else {
        next.run(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sessions_survive_restart_and_expired_links_fail() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.sqlite3");
        let addr = "127.0.0.1:1900".parse().unwrap();
        let ui = Dashboard::new(Database::open(&path).await.unwrap(), addr);
        let login = |url: String| {
            Json(Login {
                token: url.split_once('#').unwrap().1.to_owned(),
            })
        };
        let response = exchange(State(ui.clone()), login(ui.link().await.unwrap()))
            .await
            .unwrap();
        let expired = login(ui.link().await.unwrap());
        sqlx::query("UPDATE dashboard_credentials SET expires_at=unixepoch() WHERE purpose='link'")
            .execute(&ui.database.pool)
            .await
            .unwrap();
        assert_eq!(
            exchange(State(ui.clone()), expired).await.unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
        ui.database.pool.close().await;
        let restarted = Dashboard::new(Database::open(&path).await.unwrap(), addr);
        assert_eq!(ui.origin(), restarted.origin());
        let app =
            Router::new()
                .route("/", get(|| async { "ok" }))
                .layer(middleware::from_fn_with_state(
                    restarted.clone(),
                    authenticate,
                ));
        let request = || {
            Request::builder()
                .header(
                    header::COOKIE,
                    response.headers()[header::SET_COOKIE].clone(),
                )
                .body(axum::body::Body::empty())
                .unwrap()
        };
        use tower::ServiceExt;
        assert_eq!(app.clone().oneshot(request()).await.unwrap().status(), 200);
        sqlx::query("UPDATE dashboard_credentials SET expires_at=0")
            .execute(&restarted.database.pool)
            .await
            .unwrap();
        assert_eq!(app.clone().oneshot(request()).await.unwrap().status(), 401);
        restarted.database.pool.close().await;
        assert_eq!(app.oneshot(request()).await.unwrap().status(), 500);
    }

    #[tokio::test]
    async fn dashboard_redirects_only_root_and_checks_the_request_origin() {
        use tower::ServiceExt;
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("local.sqlite"))
            .await
            .unwrap();
        let ui = Dashboard::new(db, "[::1]:8010".parse().unwrap());
        assert_eq!(ui.origin(), "http://[::1]:8010");
        let app = Router::new()
            .route("/", get(|| async { "page" }).post(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(ui.clone(), protect));
        for (method, host, origin, status) in [
            ("GET", "other.test", "", StatusCode::TEMPORARY_REDIRECT),
            (
                "POST",
                "other.test",
                ui.origin().as_str(),
                StatusCode::FORBIDDEN,
            ),
            (
                "POST",
                &ui.authority,
                "http://other.test",
                StatusCode::FORBIDDEN,
            ),
            ("POST", &ui.authority, &ui.origin(), StatusCode::OK),
        ] {
            let request = Request::builder()
                .method(method)
                .header(header::HOST, host)
                .header(header::ORIGIN, origin)
                .body(axum::body::Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status);
            if status.is_redirection() {
                assert_eq!(
                    response.headers()[header::LOCATION],
                    format!("{}/", ui.origin())
                );
            }
        }
    }

    #[test]
    fn process_sampler_fits_provider_arguments() {
        // Providers bound bounded exec to 32 arguments of 2 KiB each.
        let args = sampler_arguments();
        assert!(args.len() <= 32, "{}", args.len());
        assert!(args.iter().all(|arg| arg.len() <= 2048));
    }

    #[test]
    fn activity_follows_recent_output() {
        let now = 1_000;
        let running = |at: u64| json!({"status": "running", "last_output_at": at});
        assert_eq!(activity_of("running", &running(995), now), Some("working"));
        assert_eq!(activity_of("running", &running(980), now), Some("idle"));
        assert_eq!(
            activity_of("running", &json!({"status": "running"}), now),
            Some("idle")
        );
        assert_eq!(activity_of("stopped", &running(999), now), None);
        assert_eq!(
            activity_of("running", &json!({"status": "starting"}), now),
            None
        );
    }

    async fn insert_sandbox(database: &Database, record: Value) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO sandboxes(id,record) VALUES(?,?)")
            .bind(record["id"].as_str().unwrap_or_default().to_owned())
            .bind(record)
            .execute(&database.pool)
            .await?;
        Ok(())
    }

    #[tokio::test]
    async fn computers_show_details_and_running_first() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let database = Database::open(&dir.path().join("local.sqlite3")).await?;
        sqlx::query("UPDATE workspace_template SET github_repos='[\"octo/repo\"]'")
            .execute(&database.pool)
            .await?;
        let (ended, running, model) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        insert_sandbox(
            &database,
            json!({
                "id": ended, "status": "ended", "template": "base",
                "shutdown_reason": "sandbox_ttl_expired", "end_time_ms": 1_700_000_000_000_i64,
                "metadata": {"_magicmtn_connection": {"pin": {"name": "native"}}},
            }),
        )
        .await?;
        insert_sandbox(
            &database,
            json!({
                "id": running, "status": "running", "template": "base",
                "ttl_seconds": 3600, "initiator_type": "cli",
                "expires_at": "2999-01-01T00:00:00Z",
                "metadata": {"_magicmtn_connection": {"pin": {"name": "native", "version": "1.2.3"}}},
            }),
        )
        .await?;
        sqlx::query("INSERT INTO sandbox_lifecycle_jobs(sandbox_id,operation,provider_scope,attempts) VALUES(?,'terminate','scope',2)")
            .bind(ended.to_string())
            .execute(&database.pool)
            .await?;
        sqlx::query("INSERT INTO local_models(id,binding,model) VALUES(?,'{}','{}')")
            .bind(model.to_string())
            .execute(&database.pool)
            .await?;
        sqlx::query(
            "INSERT INTO local_pi_sessions(id,model_id,provider,snapshot) VALUES(?,?,'test',?)",
        )
        .bind(running.to_string())
        .bind(model.to_string())
        .bind(json!({"status": "running", "last_output_at": now()}))
        .execute(&database.pool)
        .await?;

        let mut details = computer_details(&database).await.unwrap();
        let activity = pi_activity(&database).await.unwrap();
        let first = computer_from(
            database.get(running).await?.unwrap(),
            &activity,
            &mut details,
        )
        .unwrap();
        assert_eq!(first.activity, Some("working"));
        assert!(first.pi_session);
        assert_eq!(first.details.provider.as_deref(), Some("native 1.2.3"));
        assert_eq!(first.details.repositories, ["octo/repo"]);
        assert!(first.details.expires_in_seconds.unwrap() > 0);
        let second =
            computer_from(database.get(ended).await?.unwrap(), &activity, &mut details).unwrap();
        assert_eq!(second.activity, None);
        assert_eq!(second.details.provider.as_deref(), Some("native"));
        assert_eq!(second.details.cleanup_attempts, Some(2));
        assert!(second.details.ended_at.is_some());

        let Html(list) = computers(State(database.clone())).await.unwrap();
        assert!(list.find(&running.to_string()) < list.find(&ended.to_string()));
        let Html(page) = computer(State(database.clone()), Path(running))
            .await
            .unwrap();
        assert!(page.contains(&running.to_string()));
        assert_eq!(
            computer(State(database), Path(Uuid::new_v4())).await.err(),
            Some(StatusCode::NOT_FOUND)
        );
        Ok(())
    }

    #[tokio::test]
    async fn processes_require_a_running_capable_computer() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let database = Database::open(&dir.path().join("local.sqlite3")).await?;
        let registry = Registry::from_releases(vec![])?;
        let (ended, unbound) = (Uuid::new_v4(), Uuid::new_v4());
        insert_sandbox(&database, json!({"id": ended, "status": "ended"})).await?;
        insert_sandbox(
            &database,
            json!({"id": unbound, "status": "running", "metadata": {}}),
        )
        .await?;
        let sample = |id| computer_processes(State((database.clone(), registry.clone())), Path(id));
        assert_eq!(
            sample(Uuid::new_v4()).await.err(),
            Some(StatusCode::NOT_FOUND)
        );
        assert_eq!(sample(ended).await.err(), Some(StatusCode::CONFLICT));
        assert_eq!(sample(unbound).await.err(), Some(StatusCode::CONFLICT));
        Ok(())
    }

    #[tokio::test]
    async fn router_serves_computer_routes() -> anyhow::Result<()> {
        use tower::ServiceExt;
        let dir = tempfile::tempdir()?;
        let database = Database::open(&dir.path().join("local.sqlite3")).await?;
        let id = Uuid::new_v4();
        insert_sandbox(&database, json!({"id": id, "status": "ended"})).await?;
        let app = pages(database, Registry::from_releases(vec![])?);
        let authorization = format!("Basic {}", STANDARD.encode("magic:secret"));
        for (path, status) in [
            (format!("/compute/computers/{id}"), StatusCode::OK),
            (
                format!("/compute/computers/{id}/output"),
                StatusCode::NOT_FOUND,
            ),
            (
                format!("/compute/computers/{id}/processes"),
                StatusCode::CONFLICT,
            ),
        ] {
            let request = Request::builder()
                .uri(&path)
                .header(header::AUTHORIZATION, &authorization)
                .body(axum::body::Body::empty())?;
            assert_eq!(
                app.clone().oneshot(request).await?.status(),
                status,
                "{path}"
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn output_rejects_negative_cursor() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let database = Database::open(&dir.path().join("local.sqlite3")).await?;
        assert_eq!(
            computer_output(
                State(database),
                Path(Uuid::new_v4()),
                Query(OutputQuery { cursor: -1 })
            )
            .await
            .err(),
            Some(StatusCode::BAD_REQUEST)
        );
        Ok(())
    }

    #[tokio::test]
    async fn output_streams_from_cursor_without_attaching() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let database = Database::open(&dir.path().join("local.sqlite3")).await?;
        let (model, id) = (Uuid::new_v4(), Uuid::new_v4());
        sqlx::query("INSERT INTO local_models(id,binding,model) VALUES(?,'{}','{}')")
            .bind(model.to_string())
            .execute(&database.pool)
            .await?;
        sqlx::query(
            "INSERT INTO local_pi_sessions(id,model_id,provider,snapshot) VALUES(?,?,'test',?)",
        )
        .bind(id.to_string())
        .bind(model.to_string())
        .bind(json!({"status": "running", "last_output_at": now()}))
        .execute(&database.pool)
        .await?;
        for (start, data) in [(0, "hello "), (6, "world")] {
            sqlx::query("INSERT INTO local_pi_output VALUES(?,?,?)")
                .bind(id.to_string())
                .bind(start)
                .bind(data.as_bytes())
                .execute(&database.pool)
                .await?;
        }
        let read = |cursor| {
            computer_output(
                State(database.clone()),
                Path(id),
                Query(OutputQuery { cursor }),
            )
        };
        let Json(body) = read(3)
            .await
            .map_err(|status| anyhow::anyhow!("{status}"))?;
        assert_eq!(
            STANDARD.decode(body["output"].as_str().unwrap())?,
            b"lo world"
        );
        assert_eq!(body["cursor"], 11);
        assert_eq!(
            (body["cols"].as_i64(), body["rows"].as_i64()),
            (Some(80), Some(24))
        );
        let Json(body) = read(11)
            .await
            .map_err(|status| anyhow::anyhow!("{status}"))?;
        assert_eq!(body["output"], "");
        let clients: i64 = sqlx::query_scalar("SELECT count(*) FROM local_pi_clients")
            .fetch_one(&database.pool)
            .await?;
        assert_eq!(clients, 0);
        assert_eq!(
            read(0).await.err(),
            None,
            "a fresh viewer reads from the oldest retained output"
        );
        assert_eq!(
            computer_output(
                State(database),
                Path(Uuid::new_v4()),
                Query(OutputQuery { cursor: 0 })
            )
            .await
            .err(),
            Some(StatusCode::NOT_FOUND)
        );
        Ok(())
    }
}
