use crate::{Error, Result, SecretString, Session};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use url::Url;

#[derive(Clone, Debug)]
pub struct AppIdentity {
    app_id: SecretString,
    pub client_token: Option<SecretString>,
}

impl AppIdentity {
    pub fn new(app_id: impl Into<SecretString>) -> Result<Self> {
        let app_id = app_id.into();
        if app_id.expose().trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "app id",
                reason: "must not be empty",
            });
        }
        Ok(Self {
            app_id,
            client_token: None,
        })
    }

    pub fn with_client_token(mut self, token: impl Into<SecretString>) -> Self {
        self.client_token = Some(token.into());
        self
    }

    pub fn app_id(&self) -> &str {
        self.app_id.expose()
    }
}

/// App verification requires a Base64-encoded SHA-256 digest of the DER signing certificate.
#[derive(Clone, Debug)]
pub struct AppRegistration {
    signature: SecretString,
    package: String,
    version_code: u32,
    version_name: String,
    client_token: Option<SecretString>,
}

impl AppRegistration {
    pub fn new(
        signature: impl Into<SecretString>,
        package: impl Into<String>,
        version_code: u32,
        version_name: impl Into<String>,
    ) -> Result<Self> {
        let signature = signature.into();
        if !STANDARD
            .decode(signature.expose())
            .is_ok_and(|digest| digest.len() == 32)
        {
            return Err(Error::InvalidInput {
                field: "app signature",
                reason: "expected Base64-encoded SHA-256 certificate digest",
            });
        }
        let package = package.into();
        if package.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "app package",
                reason: "must not be empty",
            });
        }
        if version_code == 0 {
            return Err(Error::InvalidInput {
                field: "app version code",
                reason: "must be greater than zero",
            });
        }
        let version_name = version_name.into();
        if version_name.trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "app version name",
                reason: "must not be empty",
            });
        }
        Ok(Self {
            signature,
            package,
            version_code,
            version_name,
            client_token: None,
        })
    }

    pub fn for_app(signature: impl Into<SecretString>) -> Result<Self> {
        Self::new(signature, "com.dcinside.app.android", 100221, "5.3.40")
    }

    pub fn from_certificate_der(
        certificate: &[u8],
        package: impl Into<String>,
        version_code: u32,
        version_name: impl Into<String>,
    ) -> Result<Self> {
        if certificate.is_empty() {
            return Err(Error::InvalidInput {
                field: "signing certificate",
                reason: "must not be empty",
            });
        }
        let signature = STANDARD.encode(Sha256::digest(certificate));
        Self::new(signature, package, version_code, version_name)
    }

    pub fn with_client_token(mut self, token: impl Into<SecretString>) -> Result<Self> {
        let token = token.into();
        if token.expose().trim().is_empty() {
            return Err(Error::InvalidInput {
                field: "client token",
                reason: "must not be empty",
            });
        }
        self.client_token = Some(token);
        Ok(self)
    }

    pub(crate) fn signature(&self) -> &str {
        self.signature.expose()
    }

    pub(crate) fn package(&self) -> &str {
        &self.package
    }

    pub(crate) fn version_code(&self) -> u32 {
        self.version_code
    }

    pub(crate) fn version_name(&self) -> &str {
        &self.version_name
    }

    pub(crate) fn client_token(&self) -> Option<&SecretString> {
        self.client_token.as_ref()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ReadRoute {
    #[default]
    Redirect,
    Direct,
}

#[derive(Clone, Debug)]
pub struct Endpoints {
    app: Url,
    upload: Url,
    auth: Url,
    main: Url,
    mobile: Url,
    movie: Url,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self::new(
            "https://app.dcinside.com/",
            "https://upload.dcinside.com/",
            "https://msign.dcinside.com/",
            "https://json2.dcinside.com/",
        )
        .expect("built-in endpoints are valid URLs")
    }
}

impl Endpoints {
    fn base(value: &str) -> Result<Url> {
        let invalid = || Error::InvalidInput {
            field: "endpoint",
            reason: "expected an HTTP(S) base URL ending in / without credentials, query or fragment",
        };
        let url = Url::parse(value).map_err(|_| invalid())?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.path().ends_with('/')
        {
            return Err(invalid());
        }
        Ok(url)
    }

    /// Mobile web and movie uploads still use their default URLs unless overridden.
    pub fn new(app: &str, upload: &str, auth: &str, main: &str) -> Result<Self> {
        Ok(Self {
            app: Self::base(app)?,
            upload: Self::base(upload)?,
            auth: Self::base(auth)?,
            main: Self::base(main)?,
            mobile: Self::base("https://m.dcinside.com/")?,
            movie: Self::base("https://m4up4.dcinside.com/")?,
        })
    }

    pub fn with_mobile_web(mut self, base: &str) -> Result<Self> {
        self.mobile = Self::base(base)?;
        Ok(self)
    }

    pub fn with_movie_upload(mut self, base: &str) -> Result<Self> {
        self.movie = Self::base(base)?;
        Ok(self)
    }

    pub(crate) fn app(&self, path: &str) -> Url {
        self.app.join(path).expect("static relative endpoint")
    }
    pub(crate) fn upload(&self, path: &str) -> Url {
        self.upload.join(path).expect("static relative endpoint")
    }
    pub(crate) fn auth(&self, path: &str) -> Url {
        self.auth.join(path).expect("static relative endpoint")
    }
    pub(crate) fn main(&self, path: &str) -> Url {
        self.main.join(path).expect("static relative endpoint")
    }
    pub(crate) fn mobile(&self, path: &str) -> Url {
        self.mobile.join(path).expect("validated relative endpoint")
    }
    pub(crate) fn movie(&self, path: &str) -> Url {
        self.movie.join(path).expect("static relative endpoint")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Context {
    pub identity: Option<AppIdentity>,
    pub session: Session,
    pub endpoints: Endpoints,
    pub read_route: ReadRoute,
}

impl Context {
    pub fn app_id(&self) -> Result<&str> {
        self.identity
            .as_ref()
            .map(AppIdentity::app_id)
            .ok_or(Error::MissingAppIdentity)
    }

    pub fn confirm_id(&self) -> Option<&str> {
        self.session.member().map(|value| value.confirm_id())
    }

    pub fn client_token(&self) -> Option<&str> {
        self.identity
            .as_ref()?
            .client_token
            .as_ref()
            .map(SecretString::expose)
            .filter(|value| !value.is_empty())
    }
}
