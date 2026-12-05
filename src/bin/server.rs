//! Entry point for the loopback REST server.
use actix_web::{App, HttpServer, web};
use finance_tracker::{
    ADDRESS,
    api::{Store, configure},
};
use std::{io, path::PathBuf};

#[actix_web::main]
async fn main() -> io::Result<()> {
    let demo = std::env::args().any(|arg| arg == "--demo");
    let path = if demo {
        PathBuf::from("data/demo.sqlite")
    } else {
        std::env::var_os("FINANCE_DB")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data/finance.sqlite"))
    };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let store = web::Data::new(
        (if demo {
            Store::open_demo(path)
        } else {
            Store::open(path)
        })
        .map_err(io::Error::other)?,
    );
    let address = std::env::var("FINANCE_ADDRESS").unwrap_or_else(|_| ADDRESS.into());
    let socket: std::net::SocketAddr = address.parse().map_err(io::Error::other)?;
    if !socket.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use a loopback address.",
        ));
    }
    let server = HttpServer::new(move || App::new().app_data(store.clone()).configure(configure))
        .workers(2)
        .bind(socket)?;
    println!("Finance API listening on http://{}/api", server.addrs()[0]);
    server.run().await
}
