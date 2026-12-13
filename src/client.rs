use crate::{
    AppIdentity, AppRegistration, Context, Endpoints, Error, GalleryClient, GalleryId,
    MemberSession, ReadRoute, Result, SecretString, Session,
    http::{Method, Transport},
    model::*,
    protocol::{self, Endpoint},
};
#[cfg(target_arch = "wasm32")]
use std::rc::Rc as SharedTransport;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as SharedTransport;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Changing the session or app identity invalidates this client's handles. Clones are independent.
pub struct Client {
    pub(crate) connection: Connection,
}

#[derive(Clone, Debug)]
pub(crate) struct HandleScope(Arc<AtomicBool>);

impl HandleScope {
    fn new() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    fn invalidate(&mut self) {
        self.0.store(false, Ordering::Release);
        *self = Self::new();
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(Error::StaleHandle)
        }
    }
}

#[derive(Clone)]
pub(crate) struct Connection {
    transport: SharedTransport<dyn Transport>,
    context: Arc<Context>,
    pub(crate) scope: HandleScope,
    response_limit: usize,
}

impl Connection {
    pub(crate) fn context(&self) -> Result<&Context> {
        self.scope.check()?;
        Ok(&self.context)
    }

    pub(crate) async fn run<E: Endpoint>(&self, endpoint: &E) -> Result<E::Output> {
        let mut request = endpoint.request(self.context()?)?;
        request.response_limit = self.response_limit;
        let read_gateway_request = (request.method == Method::Get
            && request.url.path().ends_with("/api/redirect.php"))
        .then(|| request.clone());
        let mut response = self.transport.send(request).await?;
        if response.status == 302 {
            if let Some(mut request) = read_gateway_request {
                if let Some(url) = protocol::read_redirect(&request, &response)? {
                    self.context()?;
                    request.url = url;
                    response = self.transport.send(request).await?;
                }
            }
        }
        if !(200..300).contains(&response.status) {
            return Err(Error::Http {
                status: response.status,
                retry_after: response.retry_after(),
            });
        }
        if response.body.len() > self.response_limit {
            return Err(Error::ResponseTooLarge {
                limit: self.response_limit,
            });
        }
        endpoint.decode(&response.body)
    }
}

impl Clone for Client {
    fn clone(&self) -> Self {
        Self {
            connection: Connection {
                scope: HandleScope::new(),
                ..self.connection.clone()
            },
        }
    }
}

impl Client {
    pub fn builder(transport: impl Transport + 'static) -> ClientBuilder {
        ClientBuilder {
            transport: SharedTransport::new(transport),
            context: Context::default(),
            response_limit: protocol::DEFAULT_RESPONSE_LIMIT,
        }
    }

    pub fn context(&self) -> &Context {
        &self.connection.context
    }

    fn change_context(&mut self) -> &mut Context {
        self.connection.scope.invalidate();
        Arc::make_mut(&mut self.connection.context)
    }

    pub fn set_identity(&mut self, identity: AppIdentity) {
        self.change_context().identity = Some(identity);
    }

    pub fn set_session(&mut self, session: Session) {
        self.change_context().session = session;
    }

    pub fn clear_session(&mut self) {
        self.set_session(Session::Anonymous);
    }

    pub async fn register_app_with(
        &mut self,
        registration: &AppRegistration,
    ) -> Result<AppIdentity> {
        let check = self.run(&protocol::ReadAppCheck).await?;
        self.verify_app(registration, check.date).await
    }

    async fn verify_app(
        &mut self,
        registration: &AppRegistration,
        date: String,
    ) -> Result<AppIdentity> {
        let identity = self
            .run(&protocol::VerifyApp { registration, date })
            .await?;
        self.set_identity(identity.clone());
        Ok(identity)
    }

    #[cfg(all(feature = "app-registration", not(target_arch = "wasm32")))]
    pub async fn register_app(&mut self) -> Result<AppIdentity> {
        let check = self.run(&protocol::ReadAppCheck).await?;
        let registration = crate::bootstrap::registration(self).await?;
        self.verify_app(&registration, check.date).await
    }

    pub fn gallery(&self, id: impl AsRef<str>) -> Result<GalleryClient> {
        Ok(GalleryClient {
            client: self.connection.clone(),
            gallery: GalleryId::new(id.as_ref())?,
        })
    }

    #[cfg(feature = "raw")]
    pub async fn execute<E: Endpoint>(&self, endpoint: &E) -> Result<E::Output> {
        self.connection.run(endpoint).await
    }

    pub(crate) async fn run<E: Endpoint>(&self, endpoint: &E) -> Result<E::Output> {
        self.connection.run(endpoint).await
    }

    pub async fn login(
        &mut self,
        username: impl Into<String>,
        password: impl Into<SecretString>,
    ) -> Result<MemberSession> {
        let result = self
            .run(&protocol::Login {
                username: username.into(),
                password: password.into(),
            })
            .await?;
        let session = result.into_session()?;
        self.set_session(Session::Member(session.clone()));
        Ok(session)
    }

    pub async fn rankings(&self, kind: GalleryKind) -> Result<Vec<RankingItem>> {
        self.run(&protocol::Rankings { kind }).await
    }

    pub async fn dccon_list(&self) -> Result<DcconList> {
        self.run(&protocol::ListDccon).await
    }

    pub async fn dccon_detail(&self, package: u64) -> Result<DcconDetail> {
        self.run(&protocol::ReadDccon { package }).await
    }

    pub async fn insert_dccon(&self, package: u64, detail: u64) -> Result<crate::dccon::DcconTag> {
        let inserted = self.run(&protocol::InsertDccon { package, detail }).await?;
        if inserted.img_tag.trim().is_empty() {
            return Err(Error::Protocol("missing dccon image tag"));
        }
        Ok(crate::dccon::DcconTag {
            html: inserted.img_tag,
            detail_id: detail,
        })
    }

    /// May spend account credit.
    pub async fn buy_dccon(&self, package: u64) -> Result<MutationResult> {
        self.run(&protocol::BuyDccon { package }).await
    }

    pub async fn my_galleries(&self) -> Result<MyGalleries> {
        self.run(&protocol::ReadMyGalleries).await
    }

    pub async fn home(&self) -> Result<HomePage> {
        self.run(&protocol::ReadHome).await
    }

    pub async fn finish_poll(
        &self,
        prompt: PollFinishPrompt,
        password: impl Into<SecretString>,
    ) -> Result<MutationResult> {
        self.run(&protocol::FinishPoll {
            prompt,
            password: password.into(),
        })
        .await
    }

    pub async fn managed_galleries(&self) -> Result<ManagedGalleries> {
        self.run(&protocol::ReadManagedGalleries).await
    }

    pub async fn joined_mini_galleries(&self) -> Result<JoinedMiniGalleries> {
        self.run(&protocol::ReadJoinedMiniGalleries).await
    }

    pub async fn add_favorite(
        &self,
        gallery: GalleryId,
        title: impl Into<String>,
    ) -> Result<MutationResult> {
        self.run(&protocol::AddFavorite {
            gallery,
            title: title.into(),
        })
        .await
    }
}

#[cfg(feature = "reqwest")]
impl Client {
    pub fn new() -> Result<Self> {
        Self::builder(crate::http::ReqwestTransport::new()?).build()
    }
}

pub struct ClientBuilder {
    transport: SharedTransport<dyn Transport>,
    context: Context,
    response_limit: usize,
}

impl ClientBuilder {
    pub fn identity(mut self, identity: AppIdentity) -> Self {
        self.context.identity = Some(identity);
        self
    }

    pub fn session(mut self, session: Session) -> Self {
        self.context.session = session;
        self
    }

    pub fn endpoints(mut self, endpoints: Endpoints) -> Self {
        self.context.endpoints = endpoints;
        self
    }

    pub fn read_route(mut self, route: ReadRoute) -> Self {
        self.context.read_route = route;
        self
    }

    pub fn response_limit(mut self, bytes: usize) -> Self {
        self.response_limit = bytes;
        self
    }

    pub fn build(self) -> Result<Client> {
        if self.response_limit == 0 {
            return Err(Error::InvalidInput {
                field: "response limit",
                reason: "must be greater than zero",
            });
        }
        Ok(Client {
            connection: Connection {
                transport: self.transport,
                context: Arc::new(self.context),
                scope: HandleScope::new(),
                response_limit: self.response_limit,
            },
        })
    }
}
