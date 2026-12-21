use std::{convert::Infallible, process::Stdio, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use axum::{
    extract::{FromRequestParts, State},
    http::{header, request::Parts, StatusCode},
    response::{sse::{Event, KeepAlive, Sse}, Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{postgres::PgPoolOptions, PgPool};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, process::{Child, ChildStdin, Command}, sync::{broadcast, Mutex, Semaphore}};
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};
use clap_version_flag::colorful_version;

const CATALOG: &str = include_str!("catalog.txt");

/// One long-lived bluetoothctl process, so scan, agent and GATT state survive between requests.
struct Session {
    child: Child,
    stdin: ChildStdin,
    menu: String,
}

struct App {
    db: PgPool,
    session: Mutex<Option<Session>>,
    output: broadcast::Sender<String>,
    logins: Semaphore,
    secure_cookie: bool,
}
type Shared = Arc<App>;
type ApiResult<T> = Result<T, (StatusCode, String)>;

fn internal<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    tracing::error!("{e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
}

/// Removes ANSI escape sequences and control characters produced by readline.
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for n in chars.by_ref() {
                if n.is_ascii_alphabetic() { break; }
            }
        } else if c == '\n' || !c.is_control() {
            out.push(c);
        }
    }
    out
}

fn pipe(mut reader: impl AsyncReadExt + Unpin + Send + 'static, tx: broadcast::Sender<String>) {
    tokio::spawn(async move {
        let mut buf = [0u8; 4096];
        while let Ok(n @ 1..) = reader.read(&mut buf).await {
            let _ = tx.send(clean(&String::from_utf8_lossy(&buf[..n])));
        }
    });
}

impl App {
    async fn send(&self, menu: Option<&str>, line: &str) -> Result<()> {
        let mut guard = self.session.lock().await;
        let dead = match guard.as_mut() {
            Some(s) => s.child.try_wait()?.is_some(),
            None => true,
        };
        if dead {
            let mut child = Command::new("stdbuf")
                .args(["-oL", "-eL", "bluetoothctl"])
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .context("cannot start bluetoothctl")?;
            pipe(child.stdout.take().context("stdout")?, self.output.clone());
            pipe(child.stderr.take().context("stderr")?, self.output.clone());
            let stdin = child.stdin.take().context("stdin")?;
            *guard = Some(Session { child, stdin, menu: "main".into() });
        }
        let s = guard.as_mut().context("no session")?;
        let mut input = String::new();
        // `None` means a reply to a prompt: never inject menu navigation before it.
        if let Some(menu) = menu.filter(|m| *m != s.menu) {
            if s.menu != "main" { input.push_str("back\n"); }
            if menu != "main" { input.push_str(&format!("menu {menu}\n")); }
            s.menu = menu.into();
        }
        input.push_str(line);
        input.push('\n');
        s.stdin.write_all(input.as_bytes()).await?;
        Ok(())
    }
}

struct User(i64);

fn token(parts: &Parts) -> Option<String> {
    let cookies = parts.headers.get(header::COOKIE)?.to_str().ok()?;
    cookies.split(';').find_map(|c| c.trim().strip_prefix("sid=")).map(str::to_owned)
}

impl FromRequestParts<Shared> for User {
    type Rejection = (StatusCode, String);
    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> ApiResult<Self> {
        let denied = || (StatusCode::UNAUTHORIZED, "sign in required".to_string());
        let t = token(parts).ok_or_else(denied)?;
        let row: Option<(i64,)> = sqlx::query_as("SELECT user_id FROM sessions WHERE token::text = $1 AND expires_at > now()")
            .bind(t).fetch_optional(&app.db).await.map_err(internal)?;
        row.map(|r| User(r.0)).ok_or_else(denied)
    }
}

#[derive(Deserialize)]
struct Login { username: String, password: String }

async fn login(State(app): State<Shared>, Json(body): Json<Login>) -> ApiResult<impl IntoResponse> {
    let _permit = app.logins.acquire().await.map_err(internal)?;
    let row: Option<(i64, String)> = sqlx::query_as("SELECT id, password_hash FROM users WHERE username = $1")
        .bind(&body.username).fetch_optional(&app.db).await.map_err(internal)?;
    let id = row.and_then(|(id, hash)| {
        let parsed = PasswordHash::new(&hash).ok()?;
        Argon2::default().verify_password(body.password.as_bytes(), &parsed).ok().map(|_| id)
    });
    let Some(id) = id else {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Err((StatusCode::UNAUTHORIZED, "wrong username or password".into()));
    };
    let (t,): (String,) = sqlx::query_as("INSERT INTO sessions (user_id) VALUES ($1) RETURNING token::text")
        .bind(id).fetch_one(&app.db).await.map_err(internal)?;
    let secure = if app.secure_cookie { "; Secure" } else { "" };
    Ok([(header::SET_COOKIE, format!("sid={t}; HttpOnly; SameSite=Strict; Path=/; Max-Age=43200{secure}"))])
}

async fn logout(State(app): State<Shared>, parts: Parts) -> ApiResult<impl IntoResponse> {
    if let Some(t) = token(&parts) {
        sqlx::query("DELETE FROM sessions WHERE token::text = $1").bind(t).execute(&app.db).await.map_err(internal)?;
    }
    Ok([(header::SET_COOKIE, "sid=; Path=/; Max-Age=0")])
}

async fn catalog(_: User) -> impl IntoResponse {
    let list: Vec<_> = CATALOG.lines().map(|l| {
        let mut p = l.splitn(3, '|');
        json!({ "menu": p.next(), "cmd": p.next(), "args": p.next() })
    }).collect();
    Json(list)
}

#[derive(Deserialize)]
struct Run { menu: String, cmd: String, #[serde(default)] args: String }

fn safe(s: &str) -> bool {
    s.len() <= 512 && !s.chars().any(char::is_control)
}

async fn run(user: User, State(app): State<Shared>, Json(r): Json<Run>) -> ApiResult<StatusCode> {
    let known = CATALOG.lines().any(|l| {
        let mut p = l.split('|');
        p.next() == Some(&r.menu) && p.next() == Some(&r.cmd)
    });
    if !known || !safe(&r.args) {
        return Err((StatusCode::BAD_REQUEST, "unknown command or invalid arguments".into()));
    }
    let line = format!("{} {}", r.cmd, r.args.trim()).trim().to_string();
    sqlx::query("INSERT INTO audit_log (user_id, menu, command) VALUES ($1, $2, $3)")
        .bind(user.0).bind(&r.menu).bind(&line).execute(&app.db).await.map_err(internal)?;
    app.send(Some(&r.menu), &line).await.map_err(internal)?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
struct Reply { text: String }

async fn reply(_: User, State(app): State<Shared>, Json(r): Json<Reply>) -> ApiResult<StatusCode> {
    if r.text.len() > 16 || !r.text.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err((StatusCode::BAD_REQUEST, "reply with yes, no, a PIN or a passkey".into()));
    }
    app.send(None, &r.text).await.map_err(internal)?;
    Ok(StatusCode::ACCEPTED)
}

async fn one_shot(args: &[&str]) -> ApiResult<String> {
    let child = Command::new("bluetoothctl").args(args).kill_on_drop(true).output();
    let out = tokio::time::timeout(Duration::from_secs(5), child).await
        .map_err(|_| (StatusCode::GATEWAY_TIMEOUT, "bluetoothd did not answer".to_string()))?
        .map_err(internal)?;
    Ok(clean(&String::from_utf8_lossy(&out.stdout)))
}

async fn dashboard(_: User, State(app): State<Shared>) -> ApiResult<impl IntoResponse> {
    let controller = one_shot(&["show"]).await?;
    let devices = one_shot(&["devices"]).await?;
    let connected = one_shot(&["devices", "Connected"]).await?;
    let paired = one_shot(&["devices", "Paired"]).await?;
    let trusted = one_shot(&["devices", "Trusted"]).await?;
    let history: Vec<(String, String)> = sqlx::query_as("SELECT menu, command FROM audit_log ORDER BY id DESC LIMIT 10")
        .fetch_all(&app.db).await.map_err(internal)?;
    Ok(Json(json!({ "controller": controller, "devices": devices, "connected": connected, "paired": paired, "trusted": trusted, "history": history })))
}

async fn events(_: User, State(app): State<Shared>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = BroadcastStream::new(app.output.subscribe())
        .filter_map(|m| m.ok().and_then(|m| Event::default().json_data(m).ok()).map(Ok));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

fn hash(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut rand_core::OsRng);
    let hashed = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(hashed.to_string())
}

#[derive(Deserialize)]
struct Password { current: String, new: String }

/// Changes the signed-in user's password and ends all of their sessions.
async fn password(user: User, State(app): State<Shared>, Json(body): Json<Password>) -> ApiResult<StatusCode> {
    let _permit = app.logins.acquire().await.map_err(internal)?;
    let (old,): (String,) = sqlx::query_as("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.0).fetch_one(&app.db).await.map_err(internal)?;
    let valid = PasswordHash::new(&old)
        .is_ok_and(|p| Argon2::default().verify_password(body.current.as_bytes(), &p).is_ok());
    if !valid || body.new.len() < 12 {
        return Err((StatusCode::BAD_REQUEST, "check the current password; the new one needs 12+ characters".into()));
    }
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(hash(&body.new).map_err(internal)?).bind(user.0).execute(&app.db).await.map_err(internal)?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(user.0).execute(&app.db).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

#[tokio::main]
async fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("-V" | "--version") => {
            // println!("bluez-web {}", env!("CARGO_PKG_VERSION"));
            // return Ok(());
            let version = colorful_version!();
            version.print_and_exit();
        }
        Some(_) => {
            println!("Usage: bluez-web [--help | --version]\nSettings come from the environment or a .env file in the working directory:\n  DATABASE_URL (required), ADMIN_PASSWORD (first run), BIND, COOKIE_SECURE");
            return Ok(());
        }
    }
    match dotenvy::dotenv() {
        Ok(_) => {}
        Err(e) if e.not_found() => {}
        Err(e) => return Err(e).context("cannot read .env"),
    }
    tracing_subscriber::fmt::init();
    let db = PgPoolOptions::new().max_connections(5)
        .connect(&std::env::var("DATABASE_URL").context("DATABASE_URL is required")?).await?;
    sqlx::raw_sql(include_str!("../schema.sql")).execute(&db).await?;

    let (users,): (i64,) = sqlx::query_as("SELECT count(*) FROM users").fetch_one(&db).await?;
    if users == 0 {
        let password = std::env::var("ADMIN_PASSWORD").context("ADMIN_PASSWORD is required on first run")?;
        anyhow::ensure!(password.len() >= 12, "ADMIN_PASSWORD needs at least 12 characters");
        let hash = hash(&password)?;
        sqlx::query("INSERT INTO users (username, password_hash) VALUES ('admin', $1)").bind(hash).execute(&db).await?;
    }

    let app = Arc::new(App {
        db,
        session: Mutex::new(None),
        output: broadcast::channel(512).0,
        logins: Semaphore::new(2),
        secure_cookie: std::env::var("COOKIE_SECURE").is_ok_and(|v| v == "true"),
    });
    let router = Router::new()
        .route("/", get(|| async { Html(include_str!("../static/index.html")) }))
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/password", post(password))
        .route("/api/catalog", get(catalog))
        .route("/api/dashboard", get(dashboard))
        .route("/api/run", post(run))
        .route("/api/reply", post(reply))
        .route("/api/events", get(events))
        .with_state(app);

    let bind = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    tracing::info!("listening on {bind}");
    axum::serve(tokio::net::TcpListener::bind(bind).await?, router).await?;
    Ok(())
}
