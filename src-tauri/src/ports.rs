//! Is a port in use, who holds it, and which port a log line announces.
//!
//! Owner: T4. Reads `/proc/net/tcp`, `/proc/net/tcp6` and `/proc/*/fd`.

use apron_shared::PortHolder;

/// True when something listens on TCP `port` (IPv4 or IPv6).
pub fn is_listening(port: u16) -> bool {
    let _ = port;
    false
}

/// The process listening on `port`, if it can be found.
pub fn holder(port: u16) -> Option<PortHolder> {
    let _ = port;
    None
}

/// A port announced in a log line: `http://127.0.0.1:NNNN`, `localhost:NNNN`,
/// `0.0.0.0:NNNN`. ANSI codes in `line` are ignored.
pub fn port_from_log(line: &str) -> Option<u16> {
    let _ = line;
    None
}
