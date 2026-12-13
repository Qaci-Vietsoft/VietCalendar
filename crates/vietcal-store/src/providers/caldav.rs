use super::*;
use roxmltree::{Document, Node};

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";
const PRINCIPAL: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/></d:prop></d:propfind>"#;
const CALENDARS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:displayname/><d:resourcetype/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;
const EVENTS: &str = r#"<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"/></c:comp-filter></c:filter></c:calendar-query>"#;

pub(crate) struct Session {
    pub server: Url,
    pub username: String,
    pub password: String,
}

impl Session {
    pub fn new(server: Url, username: String, password: String) -> Result<Self, StoreError> {
        if username.trim().is_empty() || password.is_empty() || server.query().is_some() {
            return Err(StoreError::InvalidSource);
        }
        Ok(Self {
            server,
            username,
            password,
        })
    }

    fn href(&self, base: &Url, href: &str) -> Result<Url, StoreError> {
        let url = https_url(
            base.join(href)
                .map_err(|_| StoreError::InvalidSource)?
                .as_str(),
        )?;
        // iCloud delegates calendar homes to its partition-specific CalDAV hosts.
        let apple = self.server.host_str() == Some("caldav.icloud.com")
            && url.port_or_known_default() == Some(443)
            && url
                .host_str()
                .and_then(|host| host.strip_suffix("-caldav.icloud.com"))
                .is_some_and(|prefix| {
                    prefix.strip_prefix('p').is_some_and(|partition| {
                        !partition.is_empty() && partition.bytes().all(|b| b.is_ascii_digit())
                    })
                });
        if (url.origin() != self.server.origin() && !apple) || url.query().is_some() {
            return Err(StoreError::InvalidSource);
        }
        Ok(url)
    }

    fn request(&self, http: &reqwest::Client, method: &str, url: Url) -> reqwest::RequestBuilder {
        http.request(
            reqwest::Method::from_bytes(method.as_bytes()).expect("DAV method"),
            url,
        )
        .basic_auth(&self.username, Some(&self.password))
    }

    async fn xml(
        &self,
        http: &reqwest::Client,
        method: &str,
        mut url: Url,
        depth: &'static str,
        document: &str,
    ) -> Result<(Url, String), StoreError> {
        for _ in 0..4 {
            let response = send(
                self.request(http, method, url.clone())
                    .header("depth", depth)
                    .header(
                        reqwest::header::CONTENT_TYPE,
                        "application/xml; charset=utf-8",
                    )
                    .body(document.to_owned()),
            )
            .await?;
            match response.status() {
                StatusCode::MULTI_STATUS => return Ok((url, bounded_text(response).await?)),
                StatusCode::FORBIDDEN => return Err(StoreError::ReauthRequired),
                StatusCode::NOT_FOUND => return Err(StoreError::StaleRevision),
                status if status.is_redirection() => {
                    let target = response
                        .headers()
                        .get(reqwest::header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .ok_or(StoreError::InvalidSource)?;
                    url = self.href(&url, target)?;
                }
                _ => return Err(StoreError::InvalidSource),
            }
        }
        Err(StoreError::InvalidSource)
    }

    pub async fn discover(
        &self,
        http: &reqwest::Client,
    ) -> Result<(Url, Vec<RemoteCalendar>), StoreError> {
        let (base, source) = match self
            .xml(http, "PROPFIND", self.server.clone(), "0", PRINCIPAL)
            .await
        {
            Err(StoreError::StaleRevision | StoreError::InvalidSource)
                if self.server.path() == "/" =>
            {
                self.xml(
                    http,
                    "PROPFIND",
                    self.href(&self.server, "/.well-known/caldav")?,
                    "0",
                    PRINCIPAL,
                )
                .await?
            }
            result => result?,
        };
        let doc = document(&source)?;
        let principal = self.href(
            &base,
            descendant_href(doc.root_element(), DAV, "current-user-principal")
                .ok_or(StoreError::ReauthRequired)?,
        )?;
        let home = if let Some(href) = descendant_href(doc.root_element(), CAL, "calendar-home-set")
        {
            self.href(&base, href)?
        } else {
            let (base, source) = self
                .xml(http, "PROPFIND", principal.clone(), "0", PRINCIPAL)
                .await?;
            let doc = document(&source)?;
            self.href(
                &base,
                descendant_href(doc.root_element(), CAL, "calendar-home-set")
                    .ok_or(StoreError::InvalidSource)?,
            )?
        };
        let (base, source) = self.xml(http, "PROPFIND", home, "1", CALENDARS).await?;
        let doc = document(&source)?;
        let mut calendars = Vec::new();
        for response in children(doc.root_element(), DAV, "response") {
            let props = properties(response);
            let calendar = props.iter().any(|prop| {
                prop.has_tag_name((DAV, "resourcetype"))
                    && children(*prop, CAL, "calendar").next().is_some()
            });
            let components = props
                .iter()
                .find(|prop| prop.has_tag_name((CAL, "supported-calendar-component-set")));
            if !calendar
                || components.is_some_and(|node| {
                    !children(*node, CAL, "comp")
                        .any(|comp| comp.attribute("name") == Some("VEVENT"))
                })
            {
                continue;
            }
            let href = self.href(
                &base,
                child_text(response, DAV, "href").ok_or(StoreError::InvalidSource)?,
            )?;
            let label = props
                .iter()
                .find(|prop| prop.has_tag_name((DAV, "displayname")))
                .and_then(|prop| prop.text())
                .unwrap_or("CalDAV");
            calendars.push(RemoteCalendar {
                locator: href.to_string(),
                label: label.to_owned(),
            });
        }
        Ok((principal, calendars))
    }

    pub async fn pull(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
    ) -> Result<Subscription, StoreError> {
        let url = self.href(&self.server, locator)?;
        if let Some(delta) = self.sync_collection(http, &url, cursor).await? {
            return Ok(delta);
        }
        let (base, source) = self.xml(http, "REPORT", url, "1", EVENTS).await?;
        let doc = document(&source)?;
        let mut changes = Vec::new();
        for response in children(doc.root_element(), DAV, "response") {
            let props = properties(response);
            let get = |namespace, name| {
                props
                    .iter()
                    .find(|node| node.has_tag_name((namespace, name)))
                    .and_then(|node| node.text())
            };
            let data = get(CAL, "calendar-data").ok_or(StoreError::InvalidSource)?;
            let href = self.href(
                &base,
                child_text(response, DAV, "href").ok_or(StoreError::InvalidSource)?,
            )?;
            let snapshot = parse_resource(data)?;
            changes.push(RemoteChange {
                remote_id: href.to_string(),
                snapshot: Some(snapshot),
            });
        }
        Ok(Subscription {
            changes,
            cursor: None,
            full: true,
        })
    }

    async fn sync_collection(
        &self,
        http: &reqwest::Client,
        url: &Url,
        cursor: Option<&str>,
    ) -> Result<Option<Subscription>, StoreError> {
        let token = cursor
            .unwrap_or("")
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let body = format!(
            r#"<d:sync-collection xmlns:d="DAV:"><d:sync-token>{token}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#
        );
        let response = send(
            self.request(http, "REPORT", url.clone())
                .header("depth", "1")
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/xml; charset=utf-8",
                )
                .body(body),
        )
        .await?;
        match response.status() {
            StatusCode::MULTI_STATUS => {}
            StatusCode::BAD_REQUEST
            | StatusCode::FORBIDDEN
            | StatusCode::NOT_FOUND
            | StatusCode::METHOD_NOT_ALLOWED
            | StatusCode::NOT_IMPLEMENTED
            | StatusCode::INSUFFICIENT_STORAGE => return Ok(None),
            _ => return Err(StoreError::InvalidSource),
        }
        let source = bounded_text(response).await?;
        let doc = document(&source)?;
        let root = doc.root_element();
        let Some(token) = child_text(root, DAV, "sync-token").filter(|value| !value.is_empty())
        else {
            return Ok(None);
        };
        let mut changes = Vec::new();
        for item in children(root, DAV, "response") {
            let href = self.href(
                url,
                child_text(item, DAV, "href").ok_or(StoreError::InvalidSource)?,
            )?;
            let status = child_text(item, DAV, "status")
                .and_then(|text| text.split_ascii_whitespace().nth(1));
            if status == Some("507") {
                return Ok(None);
            }
            if status == Some("404") {
                changes.push(RemoteChange {
                    remote_id: href.to_string(),
                    snapshot: None,
                });
                continue;
            }
            let Some(version) = properties(item)
                .into_iter()
                .find(|node| node.has_tag_name((DAV, "getetag")))
                .and_then(|node| node.text())
            else {
                return Ok(None);
            };
            let response = send(
                self.request(http, "GET", href.clone())
                    .header(reqwest::header::IF_MATCH, version),
            )
            .await?;
            if response.status() == StatusCode::PRECONDITION_FAILED
                || response.status() == StatusCode::NOT_FOUND
            {
                // An item changed during the staged pull. Keep the committed token for retry.
                return Err(StoreError::Offline);
            }
            if !response.status().is_success() {
                return Err(StoreError::InvalidSource);
            }
            let data = bounded_text(response).await?;
            let mut series = parse_ics(&data, "", "Asia/Ho_Chi_Minh")?;
            if series.len() > 1 {
                return Err(StoreError::InvalidSource);
            }
            changes.push(RemoteChange {
                remote_id: href.to_string(),
                snapshot: series.pop().map(|(_, snapshot)| snapshot),
            });
        }
        Ok(Some(Subscription {
            changes,
            cursor: Some(token.to_owned()),
            full: cursor.is_none(),
        }))
    }
}

fn document(source: &str) -> Result<Document<'_>, StoreError> {
    let doc = Document::parse(source).map_err(|_| StoreError::InvalidSource)?;
    if !doc.root_element().has_tag_name((DAV, "multistatus")) {
        return Err(StoreError::InvalidSource);
    }
    Ok(doc)
}

fn children<'a, 'b>(
    node: Node<'a, 'b>,
    namespace: &'static str,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'b>> {
    node.children()
        .filter(move |child| child.has_tag_name((namespace, name)))
}

fn child_text<'a, 'b>(
    node: Node<'a, 'b>,
    namespace: &'static str,
    name: &'static str,
) -> Option<&'a str> {
    children(node, namespace, name).find_map(|child| child.text())
}

fn descendant_href<'a, 'b>(
    node: Node<'a, 'b>,
    namespace: &'static str,
    name: &'static str,
) -> Option<&'a str> {
    node.descendants()
        .filter(|child| child.has_tag_name((namespace, name)))
        .find_map(|child| child_text(child, DAV, "href"))
}

fn properties<'a, 'b>(response: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
    children(response, DAV, "propstat")
        .filter(|propstat| {
            child_text(*propstat, DAV, "status")
                .and_then(|status| status.split_ascii_whitespace().nth(1))
                == Some("200")
        })
        .flat_map(|propstat| children(propstat, DAV, "prop"))
        .flat_map(|group| group.children())
        .filter(Node::is_element)
        .collect()
}

fn parse_resource(source: &str) -> Result<Snapshot, StoreError> {
    let mut series = parse_ics(source, "", "Asia/Ho_Chi_Minh")?;
    if series.len() != 1 {
        return Err(StoreError::InvalidSource);
    }
    Ok(series.remove(0).1)
}
