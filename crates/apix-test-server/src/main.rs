use apix_test_server::{bind, bind_tls, bind_tls_mtls};

#[tokio::main]
async fn main() {
    let mut tls = false;
    let mut mtls = false;
    let mut port: u16 = 8787;
    for arg in std::env::args().skip(1) {
        if arg == "--tls" {
            tls = true;
        } else if arg == "--tls-mtls" {
            tls = true;
            mtls = true;
        } else if let Ok(parsed) = arg.parse::<u16>() {
            port = parsed;
        }
    }
    let addr = format!("127.0.0.1:{port}");
    let result = if mtls {
        bind_tls_mtls(&addr).await
    } else if tls {
        bind_tls(&addr).await
    } else {
        bind(&addr).await
    };
    match result {
        Ok((local_addr, _handle)) => {
            let scheme = if mtls {
                "https-mtls"
            } else if tls {
                "https"
            } else {
                "http"
            };
            println!("APIX test server listening on {scheme}://{local_addr}");
            std::future::pending::<()>().await;
        }
        Err(error) => {
            eprintln!("failed to bind {addr}: {error}");
            std::process::exit(1);
        }
    }
}
