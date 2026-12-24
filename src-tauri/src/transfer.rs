//! One bounded download, used for subscriptions and routing data.
//!
//! The transfer runs on a thread of its own. A name lookup, a certificate check or a server that
//! never finishes can hold that thread, but not the caller: it has an answer by its deadline and
//! the thread ends by itself later.
use reqwest::{
    blocking::Client,
    header::HeaderMap,
    redirect::{Attempt, Policy},
};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// More than the ten seconds Windows may spend on a revocation server that does not answer. The
/// check runs inside this limit, and with TLS 1.2 a late but good result would be thrown away.
const CONNECT: Duration = Duration::from_secs(15);
const REDIRECTS: usize = 5;
/// Bytes that earn one more second. A slow line can finish; an endless trickle cannot.
const PACE: u64 = 16 * 1024;

pub struct Request {
    pub url: String,
    pub user_agent: Option<String>,
    /// Accepts any certificate. Only for a source the person marked this way.
    pub allow_insecure: bool,
    /// Accepts plain HTTP when the source itself uses it; never after an HTTPS address.
    pub allow_http: bool,
    pub limit: usize,
    /// The longest wait for the next bytes.
    pub silence: Duration,
    /// The end for a transfer that hardly moves. What has arrived extends it.
    pub deadline: Duration,
}
pub struct Reply {
    pub status: u16,
    pub headers: HeaderMap,
    /// The final answer came over HTTPS.
    pub https: bool,
    pub body: Vec<u8>,
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// No connection, no answer, or the answer broke off.
    Network,
    Size,
    Cancelled,
}

/// Follows a transfer and can end it.
pub trait Watch: Send + Sync + 'static {
    /// The bytes received so far and the announced size.
    fn received(&self, _bytes: u64, _total: Option<u64>) {}
    fn cancelled(&self) -> bool {
        false
    }
}
/// Nobody is looking.
pub struct Unwatched;
impl Watch for Unwatched {}

pub fn get(request: Request, watch: impl Watch) -> Result<Reply, Failure> {
    let deadline = request.deadline;
    detached(deadline, watch, move |watch, course| {
        run(&request, watch, course)
    })
}
/// What the caller and the working thread know of each other.
#[derive(Default)]
struct Course {
    /// Nobody waits any more.
    abandoned: AtomicBool,
    received: AtomicU64,
}

/// Runs `work` on its own thread. The caller waits until it is done, cancelled or overdue.
fn detached<W: Watch, T: Send + 'static>(
    deadline: Duration,
    watch: W,
    work: impl FnOnce(&W, &Course) -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    let started = Instant::now();
    let shared = Arc::new((watch, Course::default()));
    let (send, receive) = mpsc::sync_channel(1);
    let theirs = shared.clone();
    std::thread::Builder::new()
        .name("transfer".into())
        .spawn(move || {
            let _ = send.send(work(&theirs.0, &theirs.1));
        })
        .map_err(|_| Failure::Network)?;
    let failure = loop {
        match receive.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Disconnected) => break Failure::Network,
            Err(_) if shared.0.cancelled() => break Failure::Cancelled,
            Err(_) if started.elapsed() >= deadline + earned(&shared.1) => {
                break Failure::Network;
            }
            Err(_) => (),
        }
    };
    shared.1.abandoned.store(true, Ordering::Release);
    Err(failure)
}
fn earned(course: &Course) -> Duration {
    Duration::from_secs(course.received.load(Ordering::Relaxed) / PACE)
}

/// A redirect stays on the web, carries no account and never leaves HTTPS.
fn allowed(attempt: &Attempt, allow_http: bool) -> bool {
    let url = attempt.url();
    let secure = attempt.previous().iter().any(|u| u.scheme() == "https");
    attempt.previous().len() < REDIRECTS
        && (url.scheme() == "https" || (url.scheme() == "http" && allow_http && !secure))
        && url.username().is_empty()
        && url.password().is_none()
}

fn run(request: &Request, watch: &impl Watch, course: &Course) -> Result<Reply, Failure> {
    let allow_http = request.allow_http;
    let mut client = Client::builder()
        .referer(false)
        .timeout(request.silence)
        .connect_timeout(CONNECT)
        .redirect(Policy::custom(move |attempt| {
            if allowed(&attempt, allow_http) {
                attempt.follow()
            } else {
                attempt.error("redirect refused")
            }
        }))
        .tls_danger_accept_invalid_certs(request.allow_insecure);
    if let Some(agent) = &request.user_agent {
        client = client.user_agent(agent);
    }
    let client = client.build().map_err(|_| Failure::Network)?;
    let mut response = client
        .get(&request.url)
        .send()
        .map_err(|_| Failure::Network)?;
    let total = response.content_length();
    let mut reply = Reply {
        status: response.status().as_u16(),
        headers: response.headers().clone(),
        https: response.url().scheme() == "https",
        body: Vec::new(),
    };
    // The body of a refusal is never read.
    if !response.status().is_success() {
        return Ok(reply);
    }
    if total.is_some_and(|size| size > request.limit as u64) {
        return Err(Failure::Size);
    }
    let mut chunk = vec![0; 64 * 1024];
    loop {
        watch.received(reply.body.len() as u64, total);
        course
            .received
            .store(reply.body.len() as u64, Ordering::Relaxed);
        if course.abandoned.load(Ordering::Acquire) {
            return Err(Failure::Cancelled);
        }
        match response.read(&mut chunk).map_err(|_| Failure::Network)? {
            0 => return Ok(reply),
            size => reply.body.extend_from_slice(&chunk[..size]),
        }
        if reply.body.len() > request.limit {
            return Err(Failure::Size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        net::{TcpListener, TcpStream},
        sync::Mutex,
    };

    /// Answers every connection with `serve`, given the first line of the request.
    fn server(serve: impl Fn(&str, &mut TcpStream) + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (mut head, mut byte) = (Vec::new(), [0]);
                while !head.ends_with(b"\r\n\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
                    head.push(byte[0]);
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                serve(head.lines().next().unwrap_or_default(), &mut stream);
            }
        });
        format!("http://{address}")
    }
    fn request(url: &str) -> Request {
        Request {
            url: url.into(),
            user_agent: None,
            allow_insecure: false,
            allow_http: true,
            limit: 1024,
            silence: Duration::from_secs(5),
            deadline: Duration::from_secs(5),
        }
    }

    #[test]
    fn a_stage_that_never_returns_cannot_hold_the_caller() {
        // Stands for a resolver or a certificate check without a time limit of its own.
        let started = Instant::now();
        let overdue = detached(Duration::from_millis(300), Unwatched, |_, _| {
            std::thread::sleep(Duration::from_secs(20));
            Ok(())
        });
        assert_eq!(overdue, Err(Failure::Network));
        assert!(started.elapsed() < Duration::from_secs(2));
        // The same holds when the person gives up first.
        struct Impatient;
        impl Watch for Impatient {
            fn cancelled(&self) -> bool {
                true
            }
        }
        let started = Instant::now();
        let given_up = detached(Duration::from_secs(20), Impatient, |_, _| {
            std::thread::sleep(Duration::from_secs(20));
            Ok(())
        });
        assert_eq!(given_up, Err(Failure::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_server_that_accepts_and_stays_silent_ends_at_the_deadline() {
        let url = server(|_, _| std::thread::sleep(Duration::from_secs(20)));
        let started = Instant::now();
        let mut ask = request(&url);
        ask.silence = Duration::from_secs(20);
        ask.deadline = Duration::from_millis(500);
        assert_eq!(get(ask, Unwatched).err(), Some(Failure::Network));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_slow_line_that_moves_outlives_the_deadline_and_a_trickle_does_not() {
        let url = server(|line, stream| {
            let part = vec![b'x'; if line.contains("slow") { 24 * 1024 } else { 1 }];
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            for _ in 0..12 {
                if stream.write_all(&part).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let ask = |path: &str| Request {
            limit: 1024 * 1024,
            deadline: Duration::from_millis(500),
            ..request(&format!("{url}/{path}"))
        };
        let reply = get(ask("slow"), Unwatched).unwrap();
        assert_eq!(reply.body.len(), 12 * 24 * 1024);
        let started = Instant::now();
        assert_eq!(get(ask("trickle"), Unwatched).err(), Some(Failure::Network));
        assert!(started.elapsed() < Duration::from_millis(1000));
    }

    #[test]
    fn progress_follows_the_bytes_and_the_limit_holds_without_an_announced_size() {
        #[derive(Clone, Default)]
        struct Seen(Arc<Mutex<Vec<(u64, Option<u64>)>>>);
        impl Watch for Seen {
            fn received(&self, bytes: u64, total: Option<u64>) {
                self.0.lock().unwrap().push((bytes, total));
            }
        }
        let url = server(|line, stream| {
            let size = if line.contains("large") { 2000 } else { 900 };
            let _ = if line.contains("announced") {
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n")
            } else {
                write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
            };
            for part in vec![b'x'; size].chunks(300) {
                let _ = stream.write_all(part);
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let seen = Seen::default();
        let reply = get(request(&format!("{url}/announced")), seen.clone()).unwrap();
        assert_eq!((reply.status, reply.body.len()), (200, 900));
        assert!(!reply.https);
        let steps = seen.0.lock().unwrap().clone();
        assert_eq!(steps.first(), Some(&(0, Some(900))));
        assert_eq!(steps.last(), Some(&(900, Some(900))));
        for path in ["large-announced", "large"] {
            let result = get(request(&format!("{url}/{path}")), Unwatched);
            assert_eq!(result.err(), Some(Failure::Size), "{path}");
        }
    }

    #[test]
    fn redirects_stay_short_and_on_the_web_and_refusals_keep_their_status() {
        let url = server(|line, stream| {
            let target = line.split(' ').nth(1).unwrap_or_default();
            let _ = match target {
                "/gone" => write!(stream, "HTTP/1.1 410 Gone\r\nContent-Length: 0\r\n\r\n"),
                "/file" => write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nLocation: ftp://example.invalid/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                ),
                "/account" => write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nLocation: http://a:b@127.0.0.1:9/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                ),
                _ => write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nLocation: /again\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                ),
            };
        });
        assert_eq!(
            get(request(&format!("{url}/gone")), Unwatched)
                .unwrap()
                .status,
            410
        );
        for path in ["file", "account", "again"] {
            let result = get(request(&format!("{url}/{path}")), Unwatched);
            assert_eq!(result.err(), Some(Failure::Network), "{path}");
        }
        // Routing data must come over HTTPS from the first request on.
        let mut strict = request(&format!("{url}/again"));
        strict.allow_http = false;
        assert_eq!(get(strict, Unwatched).err(), Some(Failure::Network));
    }
}
