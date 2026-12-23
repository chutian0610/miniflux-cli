use std::collections::HashMap;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone, Debug)]
pub struct MockResponse {
    pub status: u16,
    pub body: String,
}

impl MockResponse {
    pub fn json(status: u16, body: serde_json::Value) -> Self {
        Self {
            status,
            body: body.to_string(),
        }
    }

    pub fn no_content() -> Self {
        Self {
            status: 204,
            body: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MockRequest {
    pub method: String,
    pub path: String,
    pub query: String,
    pub body: String,
    pub auth_token: Option<String>,
    pub authorization: Option<String>,
}

#[derive(Debug)]
pub struct MockServer {
    pub base_url: String,
    requests: Arc<Mutex<Vec<MockRequest>>>,
    shutdown: Arc<Mutex<bool>>,
}

impl MockServer {
    pub fn start(responses: Vec<MockResponse>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let base_url = format!("http://{}", listener.local_addr().expect("local address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let shutdown = Arc::new(Mutex::new(false));
        let response_queue = Arc::new(Mutex::new(VecDeque::<MockResponse>::from(responses)));

        let server_requests = requests.clone();
        let server_shutdown = shutdown.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                if *server_shutdown.lock().unwrap() {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let Some(response) = response_queue.lock().unwrap().pop_front() else {
                    continue;
                };
                let request = serve_request(stream, response);
                server_requests.lock().unwrap().push(request);
            }
        });

        Self {
            base_url,
            requests,
            shutdown,
        }
    }

    pub fn request(&self, index: usize) -> MockRequest {
        self.requests
            .lock()
            .unwrap()
            .get(index)
            .cloned()
            .expect("mock request")
    }

    pub fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        *self.shutdown.lock().unwrap() = true;
    }
}

fn serve_request(stream: TcpStream, response: MockResponse) -> MockRequest {
    let mut reader = BufReader::new(stream.try_clone().expect("clone mock socket"));
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .expect("read request line");
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default().to_string();
    let target = request_parts.next().unwrap_or_default().to_string();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("read request header");
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or_default();
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body).expect("read request body");

    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path.to_string(), query.to_string()),
        None => (target, String::new()),
    };
    let request = MockRequest {
        method,
        path,
        query,
        body: String::from_utf8_lossy(&body).to_string(),
        auth_token: headers.get("x-auth-token").cloned(),
        authorization: headers.get("authorization").cloned(),
    };

    let mut stream = stream;
    if response.status == 204 {
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .expect("write 204 response");
    } else {
        let reason = match response.status {
            200 => "OK",
            401 => "Unauthorized",
            404 => "Not Found",
            500 => "Internal Server Error",
            _ => "Response",
        };
        let output = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response.status,
            reason,
            response.body.len(),
            response.body
        );
        stream.write_all(output.as_bytes()).expect("write response");
    }
    stream.flush().expect("flush response");
    request
}

pub fn query_values(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}
