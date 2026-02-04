use mcp_agent_mail::server::MyServer;
use mcp_agent_mail::storage::Settings;
use sqlx::sqlite::{SqlitePoolOptions, SqliteConnectOptions};
use std::env;
use std::path::PathBuf;
use anyhow::Result;
use dotenvy::dotenv;
use tracing_subscriber;
use std::net::SocketAddr;
use std::sync::Arc;
use axum::Router;
use rmcp::transport::streamable_http_server::tower::{StreamableHttpService, StreamableHttpServerConfig};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use std::str::FromStr;

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:storage.db".to_string());

    // Parse connection options to enable foreign keys
    let connection_options = SqliteConnectOptions::from_str(&database_url)?
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .connect_with(connection_options)
        .await?;

    // Run migrations
    sqlx::migrate!("./migrations").run(&pool).await?;

    let settings = Settings {
        storage_root: PathBuf::from(env::var("STORAGE_ROOT").unwrap_or_else(|_| "mailbox_storage".to_string())),
        git_author_name: env::var("GIT_AUTHOR_NAME").unwrap_or_else(|_| "MCP Agent".to_string()),
        git_author_email: env::var("GIT_AUTHOR_EMAIL").unwrap_or_else(|_| "mcp@example.com".to_string()),
    };

    let server_factory = move || {
        Ok(MyServer::new(pool.clone(), settings.clone()))
    };

    let session_manager = Arc::new(LocalSessionManager::default());
    let config = StreamableHttpServerConfig::default();

    let service = StreamableHttpService::new(
        server_factory,
        session_manager,
        config
    );

    let app = Router::new().nest_service("/mcp", service);

    let port = env::var("HTTP_PORT").unwrap_or_else(|_| "8765".to_string()).parse::<u16>()?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    println!("Starting MCP server on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
