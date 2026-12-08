//! Async client for the VietCalendar desktop API.
//!
//! Construct a client with the server base URL. After login, use
//! `Client::with_session` to attach a VietCalendar bearer session to requests.

mod endpoints;
mod models;

pub use models::*;
use reqwest::{Method, RequestBuilder, Response as HttpResponse, StatusCode, header};
use serde::{Serialize, de::DeserializeOwned};
use std::time::Duration;
use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid VietCalendar server URL")]
    InvalidBaseUrl,
    #[error("VietCalendar HTTP request failed")]
    Transport(#[source] reqwest::Error),
    #[error("VietCalendar returned HTTP {status}")]
    Http {
        status: StatusCode,
        detail: Option<ApiError>,
    },
    #[error("VietCalendar did not return a session token")]
    MissingSession,
}

fn transport(error: reqwest::Error) -> Error {
    Error::Transport(error.without_url())
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: Url,
    token: Option<String>,
}

impl Client {
    /// The server URL may include a deployment path prefix.
    pub fn new(server: &str) -> Result<Self, Error> {
        let base = Url::parse(server).map_err(|_| Error::InvalidBaseUrl)?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host().is_none()
            || base.query().is_some()
            || base.fragment().is_some()
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err(Error::InvalidBaseUrl);
        }
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(transport)?;
        Ok(Self {
            http,
            base,
            token: None,
        })
    }

    pub fn with_session(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    fn request(&self, method: Method, segments: &[&str]) -> RequestBuilder {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("HTTP URL")
            .pop_if_empty()
            .extend(["api", "v1"])
            .extend(segments);
        let request = self.http.request(method, url);
        match &self.token {
            Some(token) => request.bearer_auth(token),
            None => request,
        }
    }

    async fn send(request: RequestBuilder) -> Result<HttpResponse, Error> {
        let response = request.send().await.map_err(transport)?;
        let status = response.status();
        if status.is_success() {
            Ok(response)
        } else {
            let detail = response.json().await.ok();
            Err(Error::Http { status, detail })
        }
    }

    async fn json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, Error> {
        Self::send(request).await?.json().await.map_err(transport)
    }

    /// Obtain a VietCalendar session using the access token from F-SDK.
    /// Set `link_existing` on a client with an active local session to link accounts.
    pub async fn exchange_feco(
        &self,
        access_token: &str,
        link_existing: bool,
    ) -> Result<BearerSession, Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Exchange<'a> {
            access_token: &'a str,
            link_existing: bool,
        }
        Self::json(
            self.request(Method::POST, &["auth", "feco", "exchange"])
                .json(&Exchange {
                    access_token,
                    link_existing,
                }),
        )
        .await
    }

    /// Authenticate against a server with local password login enabled.
    pub async fn login(&self, credentials: &Credentials) -> Result<BearerSession, Error> {
        self.local_session("login", credentials).await
    }

    pub async fn register(&self, registration: &Register) -> Result<BearerSession, Error> {
        self.local_session("register", registration).await
    }

    async fn local_session(
        &self,
        route: &str,
        payload: &impl Serialize,
    ) -> Result<BearerSession, Error> {
        let response =
            Self::send(self.request(Method::POST, &["auth", route]).json(payload)).await?;
        let access_token = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .filter_map(|cookie| cookie.split(';').next())
            .find_map(|cookie| cookie.strip_prefix("vc_session="))
            .filter(|token| !token.is_empty())
            .ok_or(Error::MissingSession)?
            .to_owned();
        let user = response.json().await.map_err(transport)?;
        Ok(BearerSession { user, access_token })
    }

    pub async fn logout(&self) -> Result<(), Error> {
        Self::send(self.request(Method::POST, &["auth", "logout"])).await?;
        Ok(())
    }

    pub async fn occurrences(
        &self,
        range: &Range,
        calendar_ids: &[String],
        search: Option<&str>,
    ) -> Result<Vec<Occurrence>, Error> {
        if calendar_ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut request = self.request(Method::GET, &["occurrences"]).query(range);
        for id in calendar_ids {
            request = request.query(&[("calendarIds", id)]);
        }
        if let Some(search) = search {
            request = request.query(&[("search", search)]);
        }
        Self::json(request).await
    }

    pub async fn import_ics(&self, calendar_id: &str, source: &str) -> Result<ImportResult, Error> {
        Self::json(
            self.request(Method::POST, &["calendars", calendar_id, "import"])
                .header(header::CONTENT_TYPE, "text/calendar")
                .body(source.to_owned()),
        )
        .await
    }

    pub async fn export_ics(&self, calendar_id: &str) -> Result<String, Error> {
        Self::send(self.request(Method::GET, &["calendars", calendar_id, "export"]))
            .await?
            .text()
            .await
            .map_err(transport)
    }
}
