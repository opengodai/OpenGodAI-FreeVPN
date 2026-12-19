//! Method negotiation on the generated SOCKS listener. Never issue a CONNECT.
use serde::Deserialize;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

// Profiles and network settings each allow 32 MiB. Generated DNS and
// routing rules can both contain the same domains.
const MAX_INPUT: usize = 128 * 1024 * 1024;
const STEP: Duration = Duration::from_millis(150);

#[derive(Deserialize)]
struct LocalConfig<'a> {
    #[serde(borrow)]
    inbounds: Vec<Inbound<'a>>,
}

#[derive(Deserialize)]
struct Inbound<'a> {
    protocol: &'a str,
    listen: &'a str,
    port: u16,
}

fn read_config(mut reader: impl Read, limit: usize) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut chunk = Zeroizing::new([0u8; 8192]);
    let mut bytes = Zeroizing::new(Vec::with_capacity(chunk.len().min(limit)));
    loop {
        let len = match reader.read(&mut chunk[..]) {
            Ok(0) => return Ok(bytes),
            Ok(len) => len,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        if len > limit - bytes.len() {
            return Err(io::Error::other("E_PROXY_CONFIG"));
        }
        if bytes.len() + len > bytes.capacity() {
            // Vec growth alone could leave credentials in the old allocation.
            let mut larger = Zeroizing::new(Vec::with_capacity((bytes.capacity() * 2).min(limit)));
            larger.extend_from_slice(&bytes);
            bytes = larger;
        }
        bytes.extend_from_slice(&chunk[..len]);
    }
}

// Do not deserialize outbound credentials or expose them in process arguments.
// The input file was detached before the supervisor started.
pub(super) fn input(reader: impl Read) -> io::Result<(Zeroizing<Vec<u8>>, u16)> {
    let bytes = read_config(reader, MAX_INPUT)?;
    let config: LocalConfig<'_> =
        serde_json::from_slice(&bytes).map_err(|_| io::Error::other("E_PROXY_CONFIG"))?;
    let mut listeners = config.inbounds.iter().filter(|i| i.protocol == "socks");
    let Some(listener) = listeners.next() else {
        return Err(io::Error::other("E_PROXY_CONFIG"));
    };
    if listeners.next().is_some() || listener.listen != "127.0.0.1" || listener.port < 1024 {
        return Err(io::Error::other("E_PROXY_CONFIG"));
    }
    let port = listener.port;
    Ok((bytes, port))
}

pub(super) fn ensure_vacant(port: u16) -> io::Result<()> {
    // Do not mistake an already running proxy for the child being started.
    drop(TcpListener::bind((Ipv4Addr::LOCALHOST, port))?);
    Ok(())
}

fn negotiate(port: u16) -> io::Result<()> {
    let endpoint = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&endpoint, STEP)?;
    stream.set_read_timeout(Some(STEP))?;
    stream.set_write_timeout(Some(STEP))?;
    stream.write_all(&[5, 1, 0])?;
    let mut reply = [0; 2];
    stream.read_exact(&mut reply)?;
    if reply != [5, 0] {
        return Err(io::Error::other("E_PROXY_HANDSHAKE"));
    }
    Ok(())
}

pub(super) fn wait_ready(
    port: u16,
    timeout: Duration,
    input_sent: impl Fn() -> bool,
    mut active: impl FnMut() -> io::Result<bool>,
) -> io::Result<bool> {
    let deadline = Instant::now() + timeout;
    while active()? {
        if Instant::now() >= deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "E_PROXY_READY"));
        }
        if input_sent() && negotiate(port).is_ok() {
            if !active()? {
                return Ok(false);
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "E_PROXY_READY"));
            }
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_local_socks_port_can_supply_readiness() {
        let valid = br#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":17777},{"protocol":"dokodemo-door","listen":"127.0.0.1","port":20000}],"outbounds":[{"settings":{"id":"fixture"}}]}"#;
        let (original, port) = input(&valid[..]).unwrap();
        assert_eq!(port, 17777);
        assert_eq!(&original[..], valid);
        for invalid in [
            r#"{"inbounds":[]}"#,
            r#"{"inbounds":[{"protocol":"socks","listen":"0.0.0.0","port":1090}]}"#,
            r#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":80}]}"#,
            r#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":1090},{"protocol":"socks","listen":"127.0.0.1","port":1091}]}"#,
        ] {
            assert!(input(invalid.as_bytes()).is_err());
        }
    }

    #[test]
    fn large_routing_config_grows_on_demand_with_a_hard_limit() {
        assert_eq!(read_config(&b"123"[..], 3).unwrap().len(), 3);
        assert!(read_config(io::repeat(0), 3).is_err());
        let head = br#"{"inbounds":[{"protocol":"socks","listen":"127.0.0.1","port":17777}],"routing":{"domain":""#;
        let tail = br#""}}"#;
        let length = 16 * 1024 * 1024;
        let stream = (&head[..])
            .chain(io::repeat(b'a').take(length))
            .chain(&tail[..]);
        let (bytes, port) = input(stream).unwrap();
        assert_eq!(port, 17777);
        assert_eq!(bytes.len(), head.len() + length as usize + tail.len());
    }

    #[test]
    fn generated_config_with_private_stats_uses_the_selected_proxy_port() {
        let settings = ai_free_vpn_model::NetworkSettings {
            socks_port: 17777,
            ..Default::default()
        };
        let mut config = super::super::build_config(
            serde_json::json!({"tag":"proxy","protocol":"freedom"}),
            false,
        );
        crate::network::apply(&mut config, &settings);
        crate::traffic_stats::configure(&mut config).unwrap();
        let bytes = serde_json::to_vec(&config).unwrap();
        let (forwarded, port) = input(&bytes[..]).unwrap();
        assert_eq!(port, settings.socks_port);
        assert_eq!(&forwarded[..], bytes);
    }

    #[test]
    fn blocked_config_delivery_does_not_probe_or_wait_without_a_deadline() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let err = wait_ready(port, Duration::from_millis(80), || false, || Ok(true)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn delayed_socks_handshake_cannot_publish_ready_on_a_timer() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(ensure_vacant(port).is_err());
        let started = Instant::now();
        let server = std::thread::spawn(move || {
            while started.elapsed() < Duration::from_secs(4) {
                let (mut peer, _) = listener.accept().unwrap();
                peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut greeting = [0; 3];
                peer.read_exact(&mut greeting).unwrap();
                assert_eq!(greeting, [5, 1, 0]);
                if started.elapsed() < Duration::from_millis(620) {
                    peer.write_all(&[5, 255]).unwrap();
                    continue;
                }
                peer.write_all(&[5, 0]).unwrap();
                assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
                return;
            }
            panic!("no SOCKS negotiation");
        });
        assert!(wait_ready(port, Duration::from_secs(4), || true, || Ok(true)).unwrap());
        assert!(started.elapsed() >= Duration::from_millis(600));
        server.join().unwrap();
    }

    #[test]
    fn stop_exit_and_timeout_do_not_advertise_a_listener() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut checks = 0;
        let stopped = wait_ready(
            port,
            Duration::from_secs(3),
            || true,
            || {
                checks += 1;
                Ok(checks == 1)
            },
        )
        .unwrap();
        assert!(!stopped);
        assert_eq!(checks, 2);
        assert_eq!(
            wait_ready(
                port,
                Duration::from_secs(1),
                || true,
                || Err(io::Error::other("E_CORE_EXIT"))
            )
            .unwrap_err()
            .to_string(),
            "E_CORE_EXIT"
        );
        assert_eq!(
            wait_ready(port, Duration::from_millis(80), || true, || Ok(true))
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
    }
}
