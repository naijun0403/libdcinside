#![cfg(not(target_arch = "wasm32"))]

use libdcinside::{
    AppIdentity, AppRegistration, Client, Error,
    http::{Body, Method, Request, Response, Transport},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
struct Recording {
    requests: Arc<Mutex<Vec<Request>>>,
    responses: Arc<Mutex<VecDeque<Response>>>,
}

impl Recording {
    fn with(responses: &[&'static [u8]]) -> Self {
        let transport = Self::default();
        transport
            .responses
            .lock()
            .unwrap()
            .extend(responses.iter().copied().map(Response::json));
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
async fn register_app_uses_app_check_date_and_installs_identity() {
    let transport = Recording::with(&[
        br#"{"result":true,"date":"Fri332295548112911"}"#,
        br#"{"result":true,"app_id":"issued-id"}"#,
    ]);
    let registration = AppRegistration::from_certificate_der(
        b"test-cert",
        "com.dcinside.app.android",
        100221,
        "5.3.40",
    )
    .unwrap()
    .with_client_token("fcm-secret")
    .unwrap();
    let mut client = Client::builder(transport.clone()).build().unwrap();
    let identity = client.register_app_with(&registration).await.unwrap();
    assert_eq!(identity.app_id(), "issued-id");
    assert_eq!(client.context().app_id().unwrap(), "issued-id");
    assert_eq!(client.context().client_token(), Some("fcm-secret"));

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, Method::Get);
    assert_eq!(
        requests[0].url.as_str(),
        "https://json2.dcinside.com/json0/app_check_A_rina_new.php"
    );
    assert_eq!(requests[1].method, Method::Post);
    assert!(
        requests[1]
            .headers
            .iter()
            .any(|(key, value)| key.eq_ignore_ascii_case("referer")
                && value == "http://www.dcinside.com")
    );
    assert_eq!(
        requests[1].url.as_str(),
        "https://msign.dcinside.com/auth/mobile_app_verification"
    );
    let Body::Form { fields } = &requests[1].body else {
        panic!("expected URL-encoded form")
    };
    assert_eq!(
        fields,
        &[
            (
                "value_token".into(),
                "386ff9b9c0bd8996303e118f8154fa75258ef95a5e4521ff4a5a2deaf99388d8".into()
            ),
            (
                "signature".into(),
                "rJeOY/Jzup7hEyv+zBA8dnxSUS/VsGXMDuIk+exJ1qI=".into()
            ),
            ("pkg".into(), "com.dcinside.app.android".into()),
            ("vCode".into(), "100221".into()),
            ("vName".into(), "5.3.40".into()),
            ("client_token".into(), "fcm-secret".into()),
        ]
    );
    assert!(!format!("{registration:?}").contains("fcm-secret"));
    assert!(!format!("{:?}", requests[1]).contains("fcm-secret"));
}

#[tokio::test]
async fn registration_failure_preserves_existing_identity() {
    for (responses, expected_count) in [
        (vec![br#"{"result":false,"cause":"denied"}"#.as_slice()], 1),
        (vec![br#"{"result":true}"#.as_slice()], 1),
        (
            vec![
                br#"{"result":true,"date":"date"}"#.as_slice(),
                br#"{"result":false,"cause":"bad_signature"}"#.as_slice(),
            ],
            2,
        ),
        (
            vec![
                br#"{"result":true,"date":"date"}"#.as_slice(),
                br#"{"result":true}"#.as_slice(),
            ],
            2,
        ),
    ] {
        let transport = Recording::with(&responses);
        let mut client = Client::builder(transport.clone())
            .identity(AppIdentity::new("old-id").unwrap())
            .build()
            .unwrap();
        let registration =
            AppRegistration::for_app("rJeOY/Jzup7hEyv+zBA8dnxSUS/VsGXMDuIk+exJ1qI=").unwrap();
        assert!(client.register_app_with(&registration).await.is_err());
        assert_eq!(client.context().app_id().unwrap(), "old-id");
        assert_eq!(transport.requests.lock().unwrap().len(), expected_count);
    }
}

#[test]
fn rejects_invalid_registration_inputs_before_network() {
    assert!(AppRegistration::for_app("wrong").is_err());
    assert!(AppRegistration::from_certificate_der(b"", "pkg", 1, "1").is_err());
    let signature = "rJeOY/Jzup7hEyv+zBA8dnxSUS/VsGXMDuIk+exJ1qI=";
    assert!(AppRegistration::new(signature, "", 1, "1").is_err());
    assert!(AppRegistration::new(signature, "pkg", 0, "1").is_err());
    assert!(AppRegistration::new(signature, "pkg", 1, "").is_err());
    assert!(
        AppRegistration::new(signature, "pkg", 1, "1")
            .unwrap()
            .with_client_token(" ")
            .is_err()
    );
}

#[cfg(feature = "raw")]
#[test]
fn registration_form_checks_date_and_includes_client_token() {
    use libdcinside::protocol::{Endpoint, VerifyApp};
    let signature = "rJeOY/Jzup7hEyv+zBA8dnxSUS/VsGXMDuIk+exJ1qI=";
    let registration = AppRegistration::for_app(signature).unwrap();
    let endpoint = VerifyApp {
        registration: &registration,
        date: "".into(),
    };
    assert!(endpoint.request(&Default::default()).is_err());
    let endpoint = VerifyApp {
        registration: &registration,
        date: "date".into(),
    };
    let request = endpoint.request(&Default::default()).unwrap();
    let Body::Form { fields } = request.body else {
        panic!("expected URL-encoded form")
    };
    assert_eq!(fields.last().unwrap(), &("client_token".into(), "".into()));
}

#[cfg(feature = "app-registration")]
fn checkin_response() -> Vec<u8> {
    let mut bytes = vec![0x39];
    bytes.extend_from_slice(&1234_u64.to_le_bytes());
    bytes.push(0x41);
    bytes.extend_from_slice(&5678_u64.to_le_bytes());
    bytes
}

#[cfg(feature = "app-registration")]
#[tokio::test]
async fn automatic_5_3_40_registration_supplies_every_input() {
    let transport = Recording::default();
    transport.responses.lock().unwrap().extend([
        Response::json(br#"{"result":true,"date":"Fri332295548112911"}"#.as_slice()),
        Response::json(
            br#"{"fid":"issued-fid","authToken":{"token":"installation-secret"}}"#.as_slice(),
        ),
        Response::json(checkin_response()),
        Response::json(b"token=fcm-secret".as_slice()),
        Response::json(br#"{"result":true,"app_id":"issued-id"}"#.as_slice()),
    ]);
    let mut client = Client::builder(transport.clone()).build().unwrap();
    let identity = client.register_app().await.unwrap();
    assert_eq!(identity.app_id(), "issued-id");
    assert_eq!(client.context().client_token(), Some("fcm-secret"));

    let requests = transport.requests.lock().unwrap();
    assert_eq!(requests.len(), 5);
    assert_eq!(requests[0].url.host_str(), Some("json2.dcinside.com"));
    assert_eq!(
        requests[1].url.host_str(),
        Some("firebaseinstallations.googleapis.com")
    );
    assert_eq!(
        requests[2].url.as_str(),
        "https://android.clients.google.com/checkin"
    );
    assert_eq!(
        requests[3].url.as_str(),
        "https://android.apis.google.com/c2dm/register3"
    );
    assert_eq!(requests[4].url.host_str(), Some("msign.dcinside.com"));
    let Body::Raw { content_type, data } = &requests[1].body else {
        panic!("expected Firebase JSON body")
    };
    assert_eq!(content_type, "application/json");
    let fis: serde_json::Value = serde_json::from_slice(data).unwrap();
    assert_eq!(fis["fid"].as_str().unwrap().len(), 22);
    assert_eq!(
        fis["appId"],
        "1:477369754343:android:d2ffdd960120a207727842"
    );
    let Body::Raw { content_type, data } = &requests[2].body else {
        panic!("expected protobuf checkin body")
    };
    assert_eq!(content_type, "application/x-protobuf");
    assert!(!data.is_empty());
    let Body::Form { fields } = &requests[3].body else {
        panic!("expected FCM form")
    };
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "X-Goog-Firebase-Installations-Auth" && v == "installation-secret")
    );
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "X-app_ver_name" && v == "5.3.40")
    );
    let Body::Form { fields } = &requests[4].body else {
        panic!("expected app verification form")
    };
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "client_token" && v == "fcm-secret")
    );
    assert!(fields.iter().any(|(k, v)| k == "vCode" && v == "100221"));
    assert!(fields.iter().any(|(k, v)| k == "vName" && v == "5.3.40"));
    assert!(!format!("{:?}", requests[3]).contains("installation-secret"));
    assert!(!format!("{:?}", requests[4]).contains("fcm-secret"));
}

#[cfg(feature = "app-registration")]
#[tokio::test]
async fn automatic_registration_failure_keeps_existing_identity() {
    let transport = Recording::default();
    transport.responses.lock().unwrap().extend([
        Response::json(br#"{"result":true,"date":"Fri332295548112911"}"#.as_slice()),
        Response::json(
            br#"{"fid":"issued-fid","authToken":{"token":"installation-secret"}}"#.as_slice(),
        ),
        Response::json(checkin_response()),
        Response::json(b"Error=SERVICE_NOT_AVAILABLE".as_slice()),
    ]);
    let mut client = Client::builder(transport.clone())
        .identity(AppIdentity::new("old-id").unwrap())
        .build()
        .unwrap();
    assert!(matches!(
        client.register_app().await,
        Err(Error::Protocol("FCM registration did not return a token"))
    ));
    assert_eq!(client.context().app_id().unwrap(), "old-id");
    assert_eq!(transport.requests.lock().unwrap().len(), 4);
}
