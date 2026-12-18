//! What the browser proxy may reach: a port on this machine's loopback, nothing else (no other host, no DNS).
//! Pure, so the SSRF rules are unit-tested.

/// A dev server on loopback: its port and the path (with query) to open first, always starting with `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub port: u16,
    pub path: String,
}

/// Parse what the user typed: `3000`, `:3000`, `localhost:3000/x`, `http://127.0.0.1:3000/x?y`, `[::1]:5173`.
/// Anything that names another host, another scheme or no port is refused with a short reason.
pub fn parse_target(input: &str) -> Result<Target, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("type a port, e.g. 3000 or localhost:5173".into());
    }
    let rest = match s.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => rest,
        Some(_) => return Err("only http:// dev servers on this machine can be opened".into()),
        None => s,
    };
    let rest = rest.strip_prefix(':').map(|r| format!("localhost:{r}")).unwrap_or_else(|| rest.to_string());
    let rest = if rest.bytes().all(|b| b.is_ascii_digit()) { format!("localhost:{rest}") } else { rest };
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(split);
    if authority.contains('@') {
        return Err("addresses with a user name are not allowed".into());
    }
    let (host, port) = split_host_port(authority).ok_or("add the port, e.g. localhost:3000")?;
    if !is_loopback_name(host) {
        return Err(format!("only this machine can be opened (localhost, 127.0.0.1, ::1), not {host}"));
    }
    let port: u16 = port.parse().ok().filter(|p| *p > 0).ok_or("the port must be 1-65535")?;
    let path = path.split('#').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(Target { port, path })
}

/// `host:port` or `[v6]:port`.
fn split_host_port(authority: &str) -> Option<(&str, &str)> {
    if let Some(v6) = authority.strip_prefix('[') {
        let (host, rest) = v6.split_once(']')?;
        return Some((host, rest.strip_prefix(':')?));
    }
    authority.rsplit_once(':')
}

/// Literal loopback names only. `127.0.0.2` etc. are refused too: one address keeps the rule obvious.
fn is_loopback_name(host: &str) -> bool {
    matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1")
}

/// `Location` of a redirect that points at the dev server itself becomes a path, so the browser stays on the proxy.
/// Any other absolute URL is left alone: the browser follows it outside the proxy, the daemon never fetches it.
pub fn rewrite_location(location: &str, target_port: u16) -> String {
    for host in ["localhost", "127.0.0.1", "[::1]"] {
        let prefix = format!("http://{host}:{target_port}");
        if let Some(rest) = strip_prefix_ci(location, &prefix)
            && (rest.is_empty() || rest.starts_with(['/', '?', '#']))
        {
            return if rest.is_empty() { "/".into() } else { rest.to_string() };
        }
    }
    location.to_string()
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> (u16, String) {
        let t = parse_target(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        (t.port, t.path)
    }

    #[test]
    fn accepts_loopback_forms() {
        assert_eq!(ok("3000"), (3000, "/".into()));
        assert_eq!(ok(":5173"), (5173, "/".into()));
        assert_eq!(ok("localhost:3000/checkout?x=1#top"), (3000, "/checkout?x=1".into()));
        assert_eq!(ok("http://127.0.0.1:8080"), (8080, "/".into()));
        assert_eq!(ok("HTTP://LOCALHOST:8080/a"), (8080, "/a".into()));
        assert_eq!(ok("[::1]:4000?q"), (4000, "/?q".into()));
    }

    #[test]
    fn refuses_other_hosts_and_schemes() {
        for bad in ["", "example.com:80", "http://169.254.169.254:80/latest", "10.0.0.5:3000", "127.0.0.2:3000",
                    "https://localhost:3000", "file:///etc/passwd", "localhost", "localhost:0", "localhost:99999",
                    "http://user@localhost:3000", "localhost.evil.com:3000", "0.0.0.0:3000", "[::ffff:10.0.0.1]:80"] {
            assert!(parse_target(bad).is_err(), "should refuse {bad:?}");
        }
    }

    #[test]
    fn rewrites_only_self_redirects() {
        assert_eq!(rewrite_location("http://localhost:3000/login?n=1", 3000), "/login?n=1");
        assert_eq!(rewrite_location("http://127.0.0.1:3000", 3000), "/");
        assert_eq!(rewrite_location("/plain", 3000), "/plain");
        assert_eq!(rewrite_location("http://localhost:30001/x", 3000), "http://localhost:30001/x");
        assert_eq!(rewrite_location("https://accounts.example.com/", 3000), "https://accounts.example.com/");
    }
}
