//! Is a port in use, who holds it, and which port a log line announces.
//!
//! Owner: T4. Reads `/proc/net/tcp`, `/proc/net/tcp6` and `/proc/*/fd`.

use apron_shared::PortHolder;
use std::collections::HashSet;
use std::fs;

const TCP_LISTEN_STATE: &str = "0A";
const PROC_TCP_PATHS: [&str; 2] = ["/proc/net/tcp", "/proc/net/tcp6"];

/// True when something listens on TCP `port` (IPv4 or IPv6).
pub fn is_listening(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    PROC_TCP_PATHS.iter().any(|path| {
        fs::read_to_string(path)
            .map(|content| !parse_listening_inodes(&content, port).is_empty())
            .unwrap_or(false)
    })
}

/// The process listening on `port`, if it can be found.
pub fn holder(port: u16) -> Option<PortHolder> {
    if port == 0 {
        return None;
    }
    let mut inodes = HashSet::new();
    for path in PROC_TCP_PATHS {
        if let Ok(content) = fs::read_to_string(path) {
            inodes.extend(parse_listening_inodes(&content, port));
        }
    }
    if inodes.is_empty() {
        return None;
    }

    let proc_entries = fs::read_dir("/proc").ok()?;
    for entry in proc_entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid_str) = file_name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };

        let fd_dir = entry.path().join("fd");
        let Ok(fds) = fs::read_dir(fd_dir) else {
            continue;
        };

        for fd in fds.flatten() {
            let Ok(target) = fs::read_link(fd.path()) else {
                continue;
            };
            let target_str = target.to_string_lossy();
            let Some(inode) = parse_socket_inode(&target_str) else {
                continue;
            };
            if inodes.contains(&inode) {
                let name = fs::read_to_string(entry.path().join("comm"))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                return Some(PortHolder { pid, name });
            }
        }
    }
    None
}

/// A port announced in a log line: `http://127.0.0.1:NNNN`, `localhost:NNNN`,
/// `0.0.0.0:NNNN`. ANSI codes in `line` are ignored.
pub fn port_from_log(line: &str) -> Option<u16> {
    let clean = strip_ansi(line);
    let bytes = clean.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if !clean.is_char_boundary(i) {
            i += 1;
            continue;
        }
        let rest = &clean[i..];

        if let Some(after_scheme) = rest
            .strip_prefix("http://")
            .or_else(|| rest.strip_prefix("https://"))
        {
            if let Some(port) = parse_url_authority_port(after_scheme) {
                return Some(port);
            }
            i += if rest.starts_with("https://") { 8 } else { 7 };
            continue;
        }

        let at_boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if at_boundary {
            for prefix in ["localhost:", "127.0.0.1:", "0.0.0.0:", "[::]:"] {
                if let Some(after_colon) = rest.strip_prefix(prefix)
                    && let Some(port) = parse_port_digits(after_colon)
                {
                    return Some(port);
                }
            }
        }

        i += 1;
    }

    None
}

fn parse_listening_inodes(content: &str, target_port: u16) -> Vec<u64> {
    let mut inodes = Vec::new();
    for line in content.lines().skip(1) {
        let mut cols = line.split_whitespace();
        let _sl = cols.next();
        let Some(local_addr) = cols.next() else {
            continue;
        };
        let _rem_addr = cols.next();
        let Some(state) = cols.next() else {
            continue;
        };
        if !state.eq_ignore_ascii_case(TCP_LISTEN_STATE) {
            continue;
        }
        let Some((_, port_hex)) = local_addr.split_once(':') else {
            continue;
        };
        let Ok(port) = u16::from_str_radix(port_hex, 16) else {
            continue;
        };
        if port != target_port {
            continue;
        }
        // Column 9 is the socket inode (we already consumed 0..=3, so skip 4..=8).
        if let Some(inode_str) = cols.nth(5)
            && let Ok(inode) = inode_str.parse::<u64>()
            && inode > 0
        {
            inodes.push(inode);
        }
    }
    inodes
}

fn parse_socket_inode(target: &str) -> Option<u64> {
    target
        .strip_prefix("socket:[")
        .and_then(|s| s.strip_suffix(']'))
        .and_then(|s| s.parse::<u64>().ok())
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // CSI sequence ends at a final byte in 0x40..=0x7e ('@'..='~').
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC sequence ends at BEL (\x07) or ST (\x1b\\).
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_url_authority_port(after_scheme: &str) -> Option<u16> {
    let auth_end = after_scheme
        .find(|c: char| matches!(c, '/' | '?' | '#') || c.is_whitespace())
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..auth_end];

    let port_part = if authority.starts_with('[') {
        let close = authority.find(']')?;
        authority[close + 1..].strip_prefix(':')?
    } else {
        authority.split_once(':')?.1
    };

    parse_port_digits(port_part)
}

fn parse_port_digits(s: &str) -> Option<u16> {
    let digit_len = s
        .as_bytes()
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return None;
    }
    if s.as_bytes()
        .get(digit_len)
        .is_some_and(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    let port: u16 = s[..digit_len].parse().ok()?;
    (port >= 1).then_some(port)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::{Duration, Instant};

    #[test]
    fn parse_proc_net_tcp_extracts_listen_inodes() {
        let sample = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:14E9 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 987654 1 00000000 100 0 0 10 0
   1: 0100007F:14E9 0100007F:9999 01 00000000:00000000 00:00000000 00000000  1000        0 111111 1 00000000 100 0 0 10 0
   2: 00000000:10D6 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 222222 1 00000000 100 0 0 10 0
";
        assert_eq!(parse_listening_inodes(sample, 5353), vec![987654]);
        assert_eq!(parse_listening_inodes(sample, 4310), vec![222222]);
        assert!(parse_listening_inodes(sample, 9999).is_empty());
    }

    #[test]
    fn tcp_listener_toggles_is_listening() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local_addr").port();
        assert!(is_listening(port));

        drop(listener);
        let deadline = Instant::now() + Duration::from_secs(2);
        while is_listening(port) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!is_listening(port));
    }

    #[test]
    fn holder_finds_python_http_server() {
        if Command::new("python3")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
        {
            eprintln!("skipping holder_finds_python_http_server: python3 not found");
            return;
        }

        let free_listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = free_listener.local_addr().expect("local_addr").port();
        drop(free_listener);

        let mut child = Command::new("python3")
            .args([
                "-m",
                "http.server",
                &port.to_string(),
                "--bind",
                "127.0.0.1",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn python3 http.server");

        let deadline = Instant::now() + Duration::from_secs(5);
        while !is_listening(port) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(30));
        }

        let found = holder(port);
        let _ = child.kill();
        let _ = child.wait();

        let holder_info = found.expect("expected PortHolder for python3 http.server");
        assert_eq!(holder_info.pid, child.id());
        assert!(
            holder_info.name.contains("python"),
            "expected name containing 'python', got {:?}",
            holder_info.name
        );
    }
}

#[cfg(test)]
mod from_log {
    use super::port_from_log;

    #[test]
    fn vite_plain_and_ansi() {
        assert_eq!(
            port_from_log("  ➜  Local:   http://127.0.0.1:5373/"),
            Some(5373)
        );
        assert_eq!(
            port_from_log(
                "  \x1b[32m➜\x1b[39m  \x1b[1mLocal:\x1b[22m   \x1b[36mhttp://127.0.0.1:\x1b[1m5373\x1b[22m/\x1b[39m"
            ),
            Some(5373)
        );
    }

    #[test]
    fn api_and_host_port_variants() {
        assert_eq!(
            port_from_log("English Study: http://127.0.0.1:4310"),
            Some(4310)
        );
        assert_eq!(port_from_log("listening on localhost:4000"), Some(4000));
        assert_eq!(port_from_log("bound 0.0.0.0:8080"), Some(8080));
        assert_eq!(port_from_log("bound [::]:3000"), Some(3000));
    }

    #[test]
    fn missing_or_invalid_ports_return_none() {
        assert_eq!(port_from_log("ready in 120 ms"), None);
        assert_eq!(port_from_log("http://localhost/"), None);
        assert_eq!(port_from_log("http://127.0.0.1:0/"), None);
        assert_eq!(port_from_log("localhost:99999"), None);
    }
}
