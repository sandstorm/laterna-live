//! Where the server is reached: the machine's LAN address and name, and whether its port is free.

use std::time::{Duration, Instant};

/// Another server has the UI's port: the browser would go on showing that one, and both would write the same
/// layout and want the same cards. One that is just quitting gets `wait` for it.
pub fn port_free(addr: &str, wait: Duration) -> Result<(), String> {
    let until = Instant::now() + wait;
    loop {
        match std::net::TcpListener::bind(addr) {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if Instant::now() >= until {
                    let port = addr.rsplit(':').next().unwrap_or_default();
                    return Err(format!("another switcher is still running (port {port} is taken). End it: Ctrl+C in its terminal, or if it hangs: lsof -ti tcp:{port} -sTCP:LISTEN | xargs kill -9"));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            // (anything else: `start` says so, and the show runs without its UI)
            _ => return Ok(()),
        }
    }
}

/// The address other devices reach this machine at (the interface of the default route; nothing is sent).
pub(crate) fn lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

/// This machine's name on the LAN (Bonjour / mDNS: "<name>.local").
pub(crate) fn local_name() -> Option<String> {
    let mut buffer = [0u8; 256];
    if unsafe { libc::gethostname(buffer.as_mut_ptr() as *mut libc::c_char, buffer.len()) } != 0 {
        return None;
    }
    let name = std::ffi::CStr::from_bytes_until_nul(&buffer).ok()?.to_str().ok()?.trim().to_string();
    if name.is_empty() || name == "localhost" {
        return None;
    }
    Some(if name.contains('.') { name } else { format!("{}.local", name) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_beside_another_switcher() {
        // (a sandbox may allow no ports)
        let Ok(l) = std::net::TcpListener::bind("127.0.0.1:0") else { return };
        let addr = l.local_addr().unwrap().to_string();
        assert!(port_free(&addr, Duration::ZERO).unwrap_err().contains("another switcher"));
        let t = std::thread::spawn(move || port_free(&addr, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(300));
        drop(l);
        t.join().unwrap().unwrap();
    }
}
