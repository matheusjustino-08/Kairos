use std::net::SocketAddr;

use kairos_signal::{SignalState, build_router};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let bind_addr: SocketAddr = std::env::var("KAIROS_SIGNAL_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .or_else(|| {
            std::env::var("PORT")
                .ok()
                .and_then(|p| p.parse::<u16>().ok())
                .map(|port| SocketAddr::from(([0, 0, 0, 0], port)))
        })
        .unwrap_or_else(|| SocketAddr::from(([0, 0, 0, 0], 3536)));

    let listener = TcpListener::bind(bind_addr)
        .await
        .expect("failed to bind KAIROS signaling server TCP listener");
    let app = build_router(SignalState::from_env());
    println!("KAIROS signaling server listening on ws://{bind_addr}");
    axum::serve(listener, app)
        .await
        .expect("signaling server exited unexpectedly");
}
