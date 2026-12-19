//! Shared HTTP RTT contract: one warm-up, then median of three complete responses.
//! Core startup, SOCKS/TLS setup and a reused single sample are not comparable RTTs.
use reqwest::Client;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const ENDPOINT: &str = "https://speed.cloudflare.com/__down";
pub const METHOD: &str = "http-warm-median-3-v1";
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub async fn sample(client: &Client, endpoint: &str) -> Result<f64, String> {
    let started = Instant::now();
    let mut response = client
        .get(format!("{endpoint}?bytes=0&r={}", now_ms()))
        .header("Cache-Control", "no-cache")
        .header("Accept-Encoding", "identity")
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "E_TIMEOUT"
            } else if e.is_connect() {
                "E_CONNECT"
            } else {
                "E_REQUEST"
            }
            .to_owned()
        })?;
    if !response.status().is_success() {
        return Err(format!("E_HTTP_{}", response.status().as_u16()));
    }
    let mut size = 0;
    while let Some(bytes) = response.chunk().await.map_err(|_| "E_RESPONSE")? {
        size += bytes.len();
        if size > 4096 {
            return Err("E_RESPONSE_SIZE".into());
        }
    }
    Ok(started.elapsed().as_secs_f64() * 1000.)
}
pub async fn measure(client: &Client) -> Result<f64, String> {
    measure_at(client, ENDPOINT).await
}
async fn measure_at(client: &Client, endpoint: &str) -> Result<f64, String> {
    measure_with(|| sample(client, endpoint)).await
}

async fn measure_with<F, Fut>(mut sample_once: F) -> Result<f64, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<f64, String>>,
{
    sample_once().await?;
    let mut samples = [0.; 3];
    for value in &mut samples {
        *value = sample_once().await?;
    }
    samples.sort_by(f64::total_cmp);
    Ok(samples[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    #[tokio::test]
    async fn discards_warmup_and_selects_median() {
        let values = Arc::new(Mutex::new(std::collections::VecDeque::from([
            240., 15., 100., 25.,
        ])));
        let result = measure_with({
            let values = values.clone();
            move || {
                let values = values.clone();
                async move { Ok(values.lock().unwrap().pop_front().unwrap()) }
            }
        })
        .await
        .unwrap();
        assert_eq!(result, 25.);
        assert!(values.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn real_http_measure_discards_warmup_and_completes_three_samples() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let worker_requests = requests.clone();
        let worker = std::thread::spawn(move || {
            for delay in [240, 15, 100, 25] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 2048];
                let n = stream.read(&mut request).unwrap();
                assert!(String::from_utf8_lossy(&request[..n]).contains("bytes=0"));
                worker_requests.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(delay));
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .unwrap();
            }
        });
        let client = Client::builder().no_proxy().build().unwrap();
        let result = measure_at(&client, &format!("http://{address}/__down"))
            .await
            .unwrap();
        worker.join().unwrap();
        assert_eq!(requests.load(Ordering::SeqCst), 4);
        assert!(result > 0., "latency {result}");
    }
}
