mod rooms;
mod ws;

use axum::routing::get;
use axum::Router;
use rooms::RoomRegistry;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;
use ws::{health_handler, ws_upgrade_handler, AppState};

fn resolve_bind_addr() -> SocketAddr {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--bind" || a == "-b") {
        if let Some(val) = args.get(pos + 1) {
            if let Ok(addr) = val.parse::<SocketAddr>() {
                return addr;
            }
        }
    }

    if let Ok(env_bind) = std::env::var("RELAY_BIND") {
        if let Ok(addr) = env_bind.parse::<SocketAddr>() {
            return addr;
        }
    }

    SocketAddr::from(([0, 0, 0, 0], 7878))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let bind_addr = resolve_bind_addr();
    let registry = RoomRegistry::new();

    // Background task sweeping idle single-player/stale rooms every 60 seconds
    let sweeper_registry = registry.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let removed = sweeper_registry.sweep_expired_rooms().await;
            if removed > 0 {
                info!(expired_rooms = removed, "Swept idle WAN rooms");
            }
        }
    });

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/ws", get(ws_upgrade_handler))
        .with_state(AppState { registry });

    let listener = TcpListener::bind(bind_addr)
        .await
        .expect("failed to bind relay-server TCP listener");

    info!(
        version = game_core::VERSION,
        addr = %bind_addr,
        "Battleship: Victory at Sea WAN Relay listening on /ws and /health"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("relay-server encountered a fatal runtime error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("Shutting down Battleship WAN relay server gracefully");
}
