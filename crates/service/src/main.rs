//! Servicio HTTP delgado (E6). Solo traduce HTTP a llamadas de traze-core.
//! Rutas previstas: POST /v1/embed y POST /v1/detect, autenticadas por cliente.
//! Recibe y devuelve el token opaco del comprador; nunca datos personales.

use axum::{routing::get, Router};

#[tokio::main]
async fn main() {
    let app = Router::new().route("/salud", get(|| async { "ok" }));
    let direccion = std::env::var("TRAZE_DIRECCION").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let escucha = tokio::net::TcpListener::bind(&direccion)
        .await
        .expect("no se pudo escuchar");
    axum::serve(escucha, app)
        .await
        .expect("el servidor se detuvo");
}
