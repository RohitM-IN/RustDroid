use super::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection};
use std::net::TcpListener;
use std::thread;

/// What a server says to one request, and then closes.
fn serve(replies: Vec<&'static str>) -> (u16, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = thread::spawn(move || {
        replies
            .into_iter()
            .map(|reply| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 512];
                let length = stream.read(&mut request).unwrap();
                stream.write_all(reply.as_bytes()).unwrap();
                String::from_utf8_lossy(&request[..length]).into_owned()
            })
            .collect()
    });
    (port, asked)
}

fn plain(address: &str, proxy: Option<&Proxy>) -> Result<Vec<u8>, String> {
    fetch(address, proxy, RootCertStore::empty(), 16)
}

#[test]
fn an_address_is_taken_apart() {
    let url = Url::parse("https://Example.org/a/b?c=1#d").unwrap();
    assert_eq!((url.secure, url.port), (true, 443));
    assert_eq!(
        (url.host.as_str(), url.path.as_str()),
        ("Example.org", "/a/b?c=1")
    );
    let url = Url::parse("http://[::1]:8080").unwrap();
    assert_eq!(
        (url.host.as_str(), url.port, url.path.as_str()),
        ("::1", 8080, "/")
    );
    assert_eq!(url.server(), "[::1]:8080");
    for bad in [
        "example.org",
        "ftp://a/",
        "http://",
        "http://a b/",
        "http://u@a/",
        "http://a:0/",
        "http://a/\r\nX: 1",
    ] {
        assert!(Url::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_page_is_fetched_and_followed() {
    let (port, asked) = serve(vec![
        "HTTP/1.0 302 Found\r\nLocation: /there\r\n\r\n",
        "HTTP/1.0 200 OK\r\nContent-Length: 3\r\n\r\nyes",
    ]);
    let got = plain(&format!("http://127.0.0.1:{port}/here"), None);
    assert_eq!(got.unwrap(), b"yes");
    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("GET /here HTTP/1.0\r\n"));
    assert!(asked[1].starts_with("GET /there HTTP/1.0\r\n"));
}

#[test]
fn what_is_short_large_or_refused_is_an_error() {
    for reply in [
        "HTTP/1.0 404 No\r\n\r\n",
        "HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\nshort",
        "HTTP/1.0 200 OK\r\n\r\nmore than sixteen bytes",
        "HTTP/1.0 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        "nonsense",
    ] {
        let (port, _) = serve(vec![reply]);
        assert!(
            plain(&format!("http://127.0.0.1:{port}/"), None).is_err(),
            "{reply}"
        );
    }
}

#[test]
fn a_proxy_is_asked_for_the_whole_address() {
    let (port, asked) = serve(vec!["HTTP/1.0 200 OK\r\n\r\nyes"]);
    let proxy = Proxy {
        host: "127.0.0.1".into(),
        port,
        bypass: Vec::new(),
    };
    let got = plain("http://store.test:8000/index.toml", Some(&proxy));
    assert_eq!(got.unwrap(), b"yes");
    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("GET http://store.test:8000/index.toml HTTP/1.0\r\n"));
}

/// An HTTPS server for `localhost` that answers once, and the authority that vouches for it.
fn secure(say_goodbye: bool, reply: &'static str) -> (u16, RootCertStore) {
    let mut roots = RootCertStore::empty();
    let authority = include_bytes!("../testdata/authority.der").to_vec();
    roots.add(CertificateDer::from(authority)).unwrap();
    let certificate = CertificateDer::from(include_bytes!("../testdata/localhost.der").to_vec());
    let key = include_bytes!("../testdata/localhost.key.der").to_vec();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key));
    let config = ServerConfig::builder_with_provider(Arc::new(rustls_graviola::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let connection = ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = StreamOwned::new(connection, stream);
        let mut request = [0; 512];
        // Fails when the client will not have the certificate.
        if stream.read(&mut request).is_err() {
            return;
        }
        stream.write_all(reply.as_bytes()).unwrap();
        if say_goodbye {
            stream.conn.send_close_notify();
        }
        let _ = stream.flush();
    });
    (port, roots)
}

#[test]
fn https_is_fetched_from_a_server_vouched_for() {
    let (port, roots) = secure(true, "HTTP/1.0 200 OK\r\n\r\nsecret");
    let got = fetch(&format!("https://localhost:{port}/"), None, roots, 16);
    assert_eq!(got.unwrap(), b"secret");
}

#[test]
fn a_server_not_vouched_for_or_of_another_name_is_refused() {
    let (port, _) = secure(true, "HTTP/1.0 200 OK\r\n\r\nno");
    let none = RootCertStore::empty();
    assert!(fetch(&format!("https://localhost:{port}/"), None, none, 16).is_err());
    let (port, roots) = secure(true, "HTTP/1.0 200 OK\r\n\r\nno");
    assert!(fetch(&format!("https://127.0.0.1:{port}/"), None, roots, 16).is_err());
}

#[test]
fn https_cut_off_is_not_taken_for_whole() {
    let (port, roots) = secure(false, "HTTP/1.0 200 OK\r\n\r\nhalf");
    assert!(fetch(&format!("https://localhost:{port}/"), None, roots, 16).is_err());
}

#[test]
fn https_is_never_left_for_http() {
    let from = Url::parse("https://a.test/").unwrap();
    assert!(from.moved("http://a.test/").is_err());
    assert!(from.moved("//b.test/").is_err());
    assert_eq!(from.moved("https://b.test/x").unwrap().host, "b.test");
}

/// Against a real server, so not run with the others: `cargo test -p rd-http -- --ignored`.
#[test]
#[ignore = "needs the internet"]
fn a_real_site_is_trusted() {
    let got = get("https://example.com/", None, 1 << 20).unwrap();
    assert!(!got.is_empty());
}

#[test]
fn the_rest_of_something_is_asked_for_and_read() {
    let (port, asked) = serve(vec![
        "HTTP/1.0 206 Partial\r\nContent-Length: 2\r\nContent-Range: bytes 3-4/5\r\n\r\nlo",
    ]);
    let roots = Arc::new(RootCertStore::empty());
    let address = format!("http://127.0.0.1:{port}/");
    let mut reply = request(&address, None, &roots, Some((3, "\"v1\"")), None).unwrap();
    assert_eq!((reply.from, reply.size), (3, Some(5)));
    let mut body = String::new();
    reply.body.read_to_string(&mut body).unwrap();
    assert_eq!(body, "lo");
    let asked = asked.join().unwrap();
    assert!(asked[0].contains("Range: bytes=3-\r\nIf-Range: \"v1\"\r\n"));
}

#[test]
fn what_will_not_change_is_told_from_what_may() {
    let (port, _) = serve(vec!["HTTP/1.0 404 No\r\n\r\n", "HTTP/1.0 503 Busy\r\n\r\n"]);
    let roots = Arc::new(RootCertStore::empty());
    let address = format!("http://127.0.0.1:{port}/");
    let failed = |address: &str| request(address, None, &roots, None, None).err();
    assert!(matches!(failed(&address), Some(Failure::Refused(_))));
    assert!(matches!(failed(&address), Some(Failure::Broken(_))));
}
