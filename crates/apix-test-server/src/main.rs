use apix_test_server::bind;

#[tokio::main]
async fn main() {
    let port = std::env::args()
        .nth(1)
        .and_then(|raw| raw.parse::<u16>().ok())
        .unwrap_or(8787);
    let addr = format!("127.0.0.1:{port}");
    match bind(&addr).await {
        Ok((local_addr, _handle)) => {
            println!("APIX test server listening on http://{local_addr}");
            std::future::pending::<()>().await;
        }
        Err(error) => {
            eprintln!("failed to bind {addr}: {error}");
            std::process::exit(1);
        }
    }
}
