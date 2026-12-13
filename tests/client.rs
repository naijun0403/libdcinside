#![cfg(not(target_arch = "wasm32"))]

#[path = "client/api.rs"]
mod api;

use libdcinside::{
    AppIdentity, Client, Error, MemberSession, Session,
    gallery::GalleryKind,
    http::{Request, Response, Transport},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Clone, Default)]
struct Recording {
    requests: Arc<Mutex<Vec<Request>>>,
    responses: Arc<Mutex<VecDeque<Response>>>,
}

impl Recording {
    fn with(body: &'static [u8]) -> Self {
        let transport = Self::default();
        transport
            .responses
            .lock()
            .unwrap()
            .push_back(Response::json(body));
        transport
    }
}

#[async_trait::async_trait]
impl Transport for Recording {
    async fn send(&self, request: Request) -> libdcinside::Result<Response> {
        self.requests.lock().unwrap().push(request);
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| Error::Transport("unexpected request".into()))
    }
}

#[tokio::test]
async fn high_level_browse_works_without_a_network_runtime_in_core() {
    let transport = Recording::with(include_bytes!("fixtures/posts.json"));
    let client = Client::builder(transport.clone())
        .identity(AppIdentity::new("identity").unwrap())
        .build()
        .unwrap();
    let page = client
        .gallery("programming")
        .unwrap()
        .posts()
        .send()
        .await
        .unwrap();
    assert_eq!(page.posts.len(), 1);
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn follows_the_read_gateway_to_its_original_endpoint() {
    let transport = Recording::default();
    transport.responses.lock().unwrap().extend([
        Response {
            status: 302,
            headers: vec![(
                "Location".into(),
                "https://app.dcinside.com/api/gall_list_new.php?id=programming&page=1&app_id=identity&hash=server-hash".into(),
            )],
            body: b"".as_slice().into(),
        },
        Response::json(include_bytes!("fixtures/posts.json").as_slice()),
    ]);
    let client = Client::builder(transport.clone())
        .identity(AppIdentity::new("identity").unwrap())
        .build()
        .unwrap();
    let page = client
        .gallery("programming")
        .unwrap()
        .posts()
        .send()
        .await
        .unwrap();
    assert_eq!(page.posts.len(), 1);
    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url.path(), "/api/redirect.php");
    assert_eq!(requests[1].url.path(), "/api/gall_list_new.php");
    assert!(
        requests[1]
            .url
            .query_pairs()
            .any(|(key, value)| key == "hash" && value == "server-hash")
    );
}

#[tokio::test]
async fn rejects_read_gateway_redirects_to_other_destinations() {
    for location in [
        "https://other.example/api/gall_list_new.php?id=programming&page=1&app_id=identity&hash=x",
        "https://app.dcinside.com/api/gall_view_new.php?id=programming&page=1&app_id=identity&hash=x",
        "https://app.dcinside.com/api/gall_list_new.php?id=programming&page=1&app_id=identity&other=x&hash=x",
    ] {
        let transport = Recording::default();
        transport.responses.lock().unwrap().push_back(Response {
            status: 302,
            headers: vec![("Location".into(), location.into())],
            body: b"".as_slice().into(),
        });
        let client = Client::builder(transport.clone())
            .identity(AppIdentity::new("identity").unwrap())
            .build()
            .unwrap();
        assert!(matches!(
            client.gallery("programming").unwrap().posts().send().await,
            Err(Error::Protocol("unexpected read redirect"))
        ));
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn invalid_requests_never_reach_transport() {
    let transport = Recording::default();
    let client = Client::builder(transport.clone()).build().unwrap();
    assert!(matches!(
        client.gallery("test").unwrap().posts().send().await,
        Err(Error::MissingAppIdentity)
    ));
    assert!(matches!(
        client.my_galleries().await,
        Err(Error::AuthenticationRequired)
    ));
    assert!(transport.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn successful_login_replaces_session_without_retaining_password() {
    let transport = Recording::with(
        br#"{"result":true,"user_id":"new-confirm","user_no":"12","name":"nick","stype":"N"}"#,
    );
    let mut client = Client::builder(transport.clone()).build().unwrap();
    let session = client
        .login("account-name", "account-password")
        .await
        .unwrap();
    assert_eq!(session.confirm_id(), "new-confirm");
    assert_eq!(session.nickname, "nick");
    assert_eq!(client.context().confirm_id(), Some("new-confirm"));
    assert!(!format!("{:?}", client.context()).contains("account-password"));
    client.clear_session();
    assert!(client.context().session.member().is_none());
}

#[tokio::test]
async fn failed_login_preserves_existing_session() {
    for body in [
        br#"{"result":false,"cause":"otp_required"}"#.as_slice(),
        br#"{"result":true,"user_id":""}"#,
    ] {
        let transport = Recording::with(body);
        let mut client = Client::builder(transport)
            .session(Session::Member(MemberSession::new("existing").unwrap()))
            .build()
            .unwrap();
        assert!(client.login("user", "password").await.is_err());
        assert_eq!(client.context().confirm_id(), Some("existing"));
    }
}

#[tokio::test]
async fn cloned_clients_share_transport_but_keep_sessions_independent() {
    let transport = Recording::with(b"[]");
    transport
        .responses
        .lock()
        .unwrap()
        .push_back(Response::json(b"[]".as_slice()));
    let first = Client::builder(transport.clone())
        .session(Session::Member(MemberSession::new("first").unwrap()))
        .build()
        .unwrap();
    let mut second = first.clone();
    second.set_session(Session::Member(MemberSession::new("second").unwrap()));
    assert_eq!(first.context().confirm_id(), Some("first"));
    assert_eq!(second.context().confirm_id(), Some("second"));
    let one = tokio::spawn(async move { first.rankings(GalleryKind::Major).await.unwrap() });
    let two = tokio::spawn(async move { second.rankings(GalleryKind::Mini).await.unwrap() });
    one.await.unwrap();
    two.await.unwrap();
    assert_eq!(transport.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn http_failure_surfaces_retry_after_and_is_not_retried() {
    let transport = Recording::default();
    transport.responses.lock().unwrap().push_back(Response {
        status: 429,
        headers: vec![("Retry-After".into(), "17".into())],
        body: b"not json".as_slice().into(),
    });
    let client = Client::builder(transport.clone()).build().unwrap();
    let error = client.rankings(GalleryKind::Major).await.unwrap_err();
    assert_eq!(error.retry_after(), Some(Duration::from_secs(17)));
    assert!(matches!(error, Error::Http { status: 429, .. }));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn client_enforces_size_limit_even_for_custom_transports() {
    let transport = Recording::with(b"[     ]");
    let client = Client::builder(transport.clone())
        .response_limit(4)
        .build()
        .unwrap();
    assert!(matches!(
        client.rankings(GalleryKind::Major).await,
        Err(Error::ResponseTooLarge { limit: 4 })
    ));
    assert_eq!(transport.requests.lock().unwrap()[0].response_limit, 4);
    assert!(matches!(
        Client::builder(Recording::default())
            .response_limit(0)
            .build(),
        Err(Error::InvalidInput { .. })
    ));
}

#[tokio::test]
async fn mutation_failure_is_a_typed_error_and_only_sent_once() {
    let transport = Recording::with(br#"[{"result":false,"cause":"permission_denied"}]"#);
    let client = Client::builder(transport.clone())
        .identity(AppIdentity::new("app").unwrap())
        .session(Session::Member(MemberSession::new("member").unwrap()))
        .build()
        .unwrap();
    let error = client
        .gallery("test")
        .unwrap()
        .create_post("title")
        .text("body")
        .send()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api { cause, .. } if cause == "permission_denied"));
    assert_eq!(transport.requests.lock().unwrap().len(), 1);
}
