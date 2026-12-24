//! Additional loopback routes for Cookie Jar smoke assertions (names only, never values).

use super::*;

pub(super) async fn handle<S>(stream: &mut S, request: &ParsedRequest) -> Option<io::Result<()>>
where
    S: AsyncWrite + Unpin,
{
    if request.path != "/cookie-names" {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for (key, value) in &request.headers {
        if !key.eq_ignore_ascii_case("cookie") {
            continue;
        }
        for pair in value.split(';') {
            if let Some((name, _)) = pair.trim().split_once('=') {
                names.push(name.trim().to_owned());
            }
        }
    }
    let body = json!({
        "names": names,
        "count": names.len(),
        "present": !names.is_empty(),
    })
    .to_string();
    Some(write_simple(stream, "200 OK", "application/json", body.as_bytes()).await)
}
