#![cfg(all(feature = "reqwest", not(target_arch = "wasm32")))]

use libdcinside::{
    AppIdentity, Client, Endpoints, Error, MemberSession, ReadRoute, Session,
    gallery::GalleryKind,
    http::{ReqwestOptions, ReqwestTransport},
};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

async fn server(
    response: Vec<u8>,
    delay: Duration,
) -> (Endpoints, tokio::task::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let endpoints = Endpoints::new(&url, &url, &url, &url).unwrap();
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut data = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = socket.read(&mut buffer).await.unwrap();
            if count == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..count]);
            if let Some(index) = data.windows(4).position(|v| v == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&data[..index]);
                let length = header
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length: ")
                            .and_then(|value| value.parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if data.len() >= index + 4 + length {
                    break;
                }
            }
        }
        tokio::time::sleep(delay).await;
        let _ = socket.write_all(&response).await;
        data
    });
    (endpoints, task)
}

fn ok(body: &[u8]) -> Vec<u8> {
    let mut response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
    response.extend_from_slice(body);
    response
}

#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn sends_real_http_read_and_decodes_fixture() {
    let (endpoints, task) = server(ok(include_bytes!("fixtures/posts.json")), Duration::ZERO).await;
    let client = Client::builder(ReqwestTransport::new().unwrap())
        .identity(AppIdentity::new("identity").unwrap())
        .endpoints(endpoints)
        .read_route(ReadRoute::Direct)
        .build()
        .unwrap();
    let page = client
        .gallery("programming")
        .unwrap()
        .posts()
        .send()
        .await
        .unwrap();
    assert_eq!(page.posts[0].id.get(), 4294967300);
    let request = String::from_utf8(task.await.unwrap()).unwrap();
    assert!(request.starts_with("GET /api/gall_list_new.php?"));
    assert!(request.contains("app_id=identity"));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("user-agent: dcinside.app")
    );
}

#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn sends_real_multipart_without_double_encoding_content() {
    let (endpoints, task) = server(ok(br#"[{"result":true,"cause":"42"}]"#), Duration::ZERO).await;
    let client = Client::builder(ReqwestTransport::new().unwrap())
        .identity(AppIdentity::new("app").unwrap())
        .session(Session::Member(MemberSession::new("member").unwrap()))
        .endpoints(endpoints)
        .build()
        .unwrap();
    let result = client
        .gallery("test")
        .unwrap()
        .create_post("한글 & +")
        .text("<body>")
        .send()
        .await
        .unwrap();
    assert_eq!(result.post_id().unwrap().get(), 42);
    let request = String::from_utf8(task.await.unwrap()).unwrap();
    assert!(request.starts_with("POST /_app_write_api.php "));
    assert!(request.contains("multipart/form-data; boundary="));
    assert!(request.contains("name=\"subject\"\r\n\r\n%ED%95%9C%EA%B8%80+%26+%2B"));
    assert!(request.contains("%3Cdiv%3E%26lt%3Bbody%26gt%3B%3C%2Fdiv%3E"));
    assert!(!request.contains("%253Cdiv"));
}

#[cfg(feature = "raw")]
#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn sends_url_encoded_verification_form() {
    use libdcinside::{AppRegistration, protocol::VerifyApp};
    let (endpoints, task) =
        server(ok(br#"{"result":true,"app_id":"issued"}"#), Duration::ZERO).await;
    let client = Client::builder(ReqwestTransport::new().unwrap())
        .endpoints(endpoints)
        .build()
        .unwrap();
    let registration =
        AppRegistration::for_app("rJeOY/Jzup7hEyv+zBA8dnxSUS/VsGXMDuIk+exJ1qI=").unwrap();
    let identity = client
        .execute(&VerifyApp {
            registration: &registration,
            date: "date with spaces".into(),
        })
        .await
        .unwrap();
    assert_eq!(identity.app_id(), "issued");
    let request = String::from_utf8(task.await.unwrap()).unwrap();
    assert!(request.starts_with("POST /auth/mobile_app_verification "));
    assert!(
        request
            .to_ascii_lowercase()
            .contains("referer: http://www.dcinside.com")
    );
    assert!(
        request
            .to_ascii_lowercase()
            .contains("content-type: application/x-www-form-urlencoded")
    );
    assert!(request.contains("signature=rJeOY%2FJzup7hEyv%2BzBA8dnxSUS%2FVsGXMDuIk%2BexJ1qI%3D"));
    assert!(request.contains("vName=5.3.40"));
    assert!(request.contains("client_token="));
}

#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn surfaces_rate_limit_and_does_not_follow_http_redirects() {
    for status in [302, 429] {
        let response = format!("HTTP/1.1 {status} Rejected\r\nContent-Length: 0\r\nRetry-After: 9\r\nLocation: http://127.0.0.1:1/never\r\nConnection: close\r\n\r\n").into_bytes();
        let (endpoints, task) = server(response, Duration::ZERO).await;
        let client = Client::builder(ReqwestTransport::new().unwrap())
            .endpoints(endpoints)
            .build()
            .unwrap();
        let error = client.rankings(GalleryKind::Major).await.unwrap_err();
        assert_eq!(error.retry_after(), Some(Duration::from_secs(9)));
        assert!(matches!(error, Error::Http { status: code, .. } if code == status));
        task.await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn rejects_known_and_chunked_oversized_bodies() {
    let responses = [ok(b"[1234567890]"), b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n6\r\n[12345\r\n6\r\n67890]\r\n0\r\n\r\n".to_vec()];
    for response in responses {
        let (endpoints, task) = server(response, Duration::ZERO).await;
        let client = Client::builder(ReqwestTransport::new().unwrap())
            .endpoints(endpoints)
            .response_limit(8)
            .build()
            .unwrap();
        assert!(matches!(
            client.rankings(GalleryKind::Major).await,
            Err(Error::ResponseTooLarge { limit: 8 })
        ));
        task.await.unwrap();
    }
}

#[tokio::test]
#[ignore = "requires loopback sockets; run with --ignored"]
async fn timeouts_are_typed_and_request_urls_are_removed_from_errors() {
    let (endpoints, task) = server(ok(b"[]"), Duration::from_millis(150)).await;
    let transport = ReqwestTransport::with_options(ReqwestOptions {
        timeout: Duration::from_millis(20),
        ..Default::default()
    })
    .unwrap();
    let client = Client::builder(transport)
        .endpoints(endpoints)
        .build()
        .unwrap();
    assert!(matches!(
        client.rankings(GalleryKind::Major).await,
        Err(Error::Timeout)
    ));
    task.await.unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    drop(listener);
    let endpoints = Endpoints::new(&url, &url, &url, &url).unwrap();
    let client = Client::builder(ReqwestTransport::new().unwrap())
        .identity(AppIdentity::new("private-app-token").unwrap())
        .endpoints(endpoints)
        .build()
        .unwrap();
    let error = client
        .gallery("test")
        .unwrap()
        .posts()
        .send()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Transport(_)));
    assert!(!format!("{error:?}").contains("private-app-token"));
    assert!(!error.to_string().contains("http://"));
}
