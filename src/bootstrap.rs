use crate::{
    AppRegistration, Client, Context, Error, Result, SecretString,
    http::{Body, Method, Request},
    protocol::{self, Endpoint},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use prost::Message;
use serde::Deserialize;
use url::Url;

const PACKAGE: &str = "com.dcinside.app.android";
const VERSION_CODE: &str = "100221";
const VERSION_NAME: &str = "5.3.40";
const SIGNATURE_SHA256_BASE64: &str = "5rJxRKJ2YLHgBgj6RdMZBl2X0KcftUuMoXVug0bsKd0=";
const CERT_SHA1: &str = "43bd70dfc365ec1749f0424d28174da44ee7659d";
const FIREBASE_API_KEY: &str = "AIzaSyDcbVof_4Bi2GwJ1H8NjSwSTaMPPZeCE38";
const FIREBASE_APP_ID: &str = "1:477369754343:android:d2ffdd960120a207727842";
const FIREBASE_PROJECT: &str = "dcinside-b3f40";
const FIREBASE_CLIENT: &str =
    "H4sIAAAAAAAAAKtWykhNLCpJSk0sKVayio7VUSpLLSrOzM9TslIyUqoFAFyivEQfAAAA";
const FCM_SENDER: &str = "477369754343";
const FCM_APP_NAME_HASH: &str = "R1dAH9Ui7M-ynoznwBdw01tLxhI";
const FCM_GMS_VERSION: &str = "232512022";
const FCM_INFO: &str = "Q2U3ar09NyAToOhBO1boBVw1nzmBjxg";

pub(crate) async fn registration(client: &Client) -> Result<AppRegistration> {
    let fid = random_fid()?;
    let installation = client.run(&CreateInstallation { fid }).await?;
    let checkin = client.run(&AndroidCheckin::new()?).await?;
    let token = client
        .run(&RegisterFcm {
            installation,
            checkin,
        })
        .await?;
    AppRegistration::for_app(SIGNATURE_SHA256_BASE64)?.with_client_token(token)
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|_| Error::Transport("system randomness unavailable".into()))?;
    Ok(bytes)
}

fn random_fid() -> Result<String> {
    let mut bytes = random::<17>()?;
    bytes[16] = bytes[0];
    bytes[0] = (bytes[0] & 0x0f) | 0x70;
    Ok(URL_SAFE_NO_PAD.encode(bytes)[..22].into())
}

fn url(value: &str) -> Url {
    Url::parse(value).expect("static bootstrap URL")
}

struct CreateInstallation {
    fid: String,
}

#[derive(Deserialize)]
struct InstallationResponse {
    fid: String,
    #[serde(rename = "authToken")]
    auth_token: InstallationAuthToken,
}

#[derive(Deserialize)]
struct InstallationAuthToken {
    token: String,
}

struct Installation {
    fid: String,
    auth_token: SecretString,
}

impl Endpoint for CreateInstallation {
    type Output = Installation;

    fn request(&self, _: &Context) -> Result<Request> {
        let body = serde_json::to_vec(&serde_json::json!({
            "fid": self.fid,
            "appId": FIREBASE_APP_ID,
            "authVersion": "FIS_v2",
            "sdkVersion": "a:18.0.0",
        }))?;
        Ok(Request {
            method: Method::Post,
            url: url(&format!(
                "https://firebaseinstallations.googleapis.com/v1/projects/{FIREBASE_PROJECT}/installations"
            )),
            headers: vec![
                ("X-Android-Package".into(), PACKAGE.into()),
                ("X-Android-Cert".into(), CERT_SHA1.to_ascii_uppercase()),
                ("X-firebase-client".into(), FIREBASE_CLIENT.into()),
                ("x-goog-api-key".into(), FIREBASE_API_KEY.into()),
                ("User-Agent".into(), "okhttp/4.12.0".into()),
            ],
            body: Body::Raw {
                content_type: "application/json".into(),
                data: body.into(),
            },
            response_limit: protocol::DEFAULT_RESPONSE_LIMIT,
        })
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value: InstallationResponse = serde_json::from_slice(body)?;
        if value.fid.trim().is_empty() || value.auth_token.token.trim().is_empty() {
            return Err(Error::Protocol(
                "Firebase installation is missing credentials",
            ));
        }
        Ok(Installation {
            fid: value.fid,
            auth_token: value.auth_token.token.into(),
        })
    }
}

#[derive(Clone, PartialEq, Message)]
struct CheckinRequest {
    #[prost(int64, optional, tag = "2")]
    android_id: Option<i64>,
    #[prost(message, optional, tag = "4")]
    checkin: Option<Checkin>,
    #[prost(string, optional, tag = "6")]
    locale: Option<String>,
    #[prost(int64, optional, tag = "7")]
    logging_id: Option<i64>,
    #[prost(string, repeated, tag = "9")]
    mac_address: Vec<String>,
    #[prost(string, optional, tag = "10")]
    meid: Option<String>,
    #[prost(string, optional, tag = "12")]
    time_zone: Option<String>,
    #[prost(int32, optional, tag = "14")]
    version: Option<i32>,
    #[prost(string, repeated, tag = "15")]
    ota_cert: Vec<String>,
    #[prost(string, repeated, tag = "19")]
    mac_address_type: Vec<String>,
    #[prost(int32, optional, tag = "20")]
    fragment: Option<i32>,
    #[prost(int32, optional, tag = "22")]
    user_serial_number: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
struct Checkin {
    #[prost(message, optional, tag = "1")]
    build: Option<CheckinBuild>,
    #[prost(int64, optional, tag = "2")]
    last_checkin_ms: Option<i64>,
    #[prost(string, optional, tag = "8")]
    roaming: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
struct CheckinBuild {
    #[prost(string, optional, tag = "1")]
    fingerprint: Option<String>,
    #[prost(string, optional, tag = "2")]
    hardware: Option<String>,
    #[prost(string, optional, tag = "3")]
    brand: Option<String>,
    #[prost(string, optional, tag = "4")]
    radio: Option<String>,
    #[prost(string, optional, tag = "6")]
    client_id: Option<String>,
    #[prost(int32, optional, tag = "8")]
    package_version_code: Option<i32>,
    #[prost(int32, optional, tag = "10")]
    sdk_version: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
struct CheckinResponse {
    #[prost(fixed64, optional, tag = "7")]
    android_id: Option<u64>,
    #[prost(fixed64, optional, tag = "8")]
    security_token: Option<u64>,
}

struct CheckinCredentials {
    android_id: u64,
    security_token: u64,
}

struct AndroidCheckin {
    request: CheckinRequest,
}

impl AndroidCheckin {
    fn new() -> Result<Self> {
        let mac = random::<6>()?
            .into_iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let meid = random::<14>()?
            .into_iter()
            .map(|byte| char::from(b'0' + byte % 10))
            .collect();
        let logging_id = i64::from_le_bytes(random::<8>()?);
        Ok(Self {
            request: CheckinRequest {
                android_id: Some(0),
                checkin: Some(Checkin {
                    build: Some(CheckinBuild {
                        fingerprint: Some(
                            "google/razor/flo:7.1.1/NMF26Q/1602158:user/release-keys".into(),
                        ),
                        hardware: Some("flo".into()),
                        brand: Some("google".into()),
                        radio: Some("FLO-04.04".into()),
                        client_id: Some("android-google".into()),
                        package_version_code: Some(100221),
                        sdk_version: Some(25),
                    }),
                    last_checkin_ms: Some(0),
                    roaming: Some("WIFI::".into()),
                }),
                locale: Some("ko_KR".into()),
                logging_id: Some(logging_id),
                mac_address: vec![mac],
                meid: Some(meid),
                time_zone: Some(std::env::var("TZ").unwrap_or_else(|_| "Asia/Seoul".into())),
                version: Some(3),
                ota_cert: vec!["71Q6Rn2DDZl1zPDVaaeEHItd".into()],
                mac_address_type: vec!["wifi".into()],
                fragment: Some(0),
                user_serial_number: Some(0),
            },
        })
    }
}

impl Endpoint for AndroidCheckin {
    type Output = CheckinCredentials;

    fn request(&self, _: &Context) -> Result<Request> {
        Ok(Request {
            method: Method::Post,
            url: url("https://android.clients.google.com/checkin"),
            headers: vec![("User-Agent".into(), "okhttp/4.12.0".into())],
            body: Body::Raw {
                content_type: "application/x-protobuf".into(),
                data: self.request.encode_to_vec().into(),
            },
            response_limit: protocol::DEFAULT_RESPONSE_LIMIT,
        })
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let value = CheckinResponse::decode(body)
            .map_err(|_| Error::Protocol("invalid Android checkin response"))?;
        Ok(CheckinCredentials {
            android_id: value
                .android_id
                .ok_or(Error::Protocol("checkin missing Android ID"))?,
            security_token: value
                .security_token
                .ok_or(Error::Protocol("checkin missing security token"))?,
        })
    }
}

struct RegisterFcm {
    installation: Installation,
    checkin: CheckinCredentials,
}

impl Endpoint for RegisterFcm {
    type Output = SecretString;

    fn request(&self, _: &Context) -> Result<Request> {
        let mut fields = Vec::new();
        let mut field = |key: &str, value: &str| fields.push((key.into(), value.into()));
        field("X-subtype", FCM_SENDER);
        field("sender", FCM_SENDER);
        field("X-app_ver", VERSION_CODE);
        field("X-osv", "25");
        field("X-cliv", "fcm-24.0.2");
        field("X-gmsv", FCM_GMS_VERSION);
        field("X-appid", &self.installation.fid);
        field("X-scope", "*");
        field(
            "X-Goog-Firebase-Installations-Auth",
            self.installation.auth_token.expose(),
        );
        field("X-gmp_app_id", FIREBASE_APP_ID);
        field("X-firebase-app-name-hash", FCM_APP_NAME_HASH);
        field("X-app_ver_name", VERSION_NAME);
        field("app", PACKAGE);
        field("device", &self.checkin.android_id.to_string());
        field("app_ver", VERSION_CODE);
        field("info", FCM_INFO);
        field("plat", "0");
        field("gcm_ver", FCM_GMS_VERSION);
        field("cert", CERT_SHA1);
        field("target_ver", "36");
        Ok(Request {
            method: Method::Post,
            url: url("https://android.apis.google.com/c2dm/register3"),
            headers: vec![
                (
                    "Authorization".into(),
                    format!(
                        "AidLogin {}:{}",
                        self.checkin.android_id, self.checkin.security_token
                    ),
                ),
                ("app".into(), PACKAGE.into()),
                ("gcm_ver".into(), FCM_GMS_VERSION.into()),
                ("app_ver".into(), VERSION_CODE.into()),
                (
                    "User-Agent".into(),
                    "Android-GCM/1.5 (generic_x86 KK)".into(),
                ),
            ],
            body: Body::Form { fields },
            response_limit: protocol::DEFAULT_RESPONSE_LIMIT,
        })
    }

    fn decode(&self, body: &[u8]) -> Result<Self::Output> {
        let response = std::str::from_utf8(body)
            .map_err(|_| Error::Protocol("invalid FCM registration response"))?;
        let token = response
            .trim()
            .strip_prefix("token=")
            .filter(|value| !value.is_empty())
            .ok_or(Error::Protocol("FCM registration did not return a token"))?;
        Ok(token.to_owned().into())
    }
}
