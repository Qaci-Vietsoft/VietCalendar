use super::*;
use roxmltree::{Document, Node};

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";
const PRINCIPAL: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:current-user-principal/><c:calendar-home-set/></d:prop></d:propfind>"#;
const CALENDARS: &str = r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:prop><d:displayname/><a:calendar-color/><d:resourcetype/><d:current-user-privilege-set/><c:supported-calendar-component-set/></d:prop></d:propfind>"#;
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
        let url = base.join(href).map_err(|_| StoreError::InvalidSource)?;
        #[cfg(test)]
        if self.server.host_str() == Some("127.0.0.1") && url.origin() == self.server.origin() {
            return Ok(url);
        }
        let url = https_url(url.as_str())?;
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
                color: props
                    .iter()
                    .find(|node| node.has_tag_name(("http://apple.com/ns/ical/", "calendar-color")))
                    .and_then(|node| node.text())
                    .and_then(|color| color.get(..7))
                    .map(str::to_owned),
                writable: props
                    .iter()
                    .find(|prop| prop.has_tag_name((DAV, "current-user-privilege-set")))
                    .is_some_and(|prop| {
                        prop.descendants().any(|node| {
                            node.has_tag_name((DAV, "write"))
                                || node.has_tag_name((DAV, "all"))
                                || node.has_tag_name((DAV, "write-content"))
                        })
                    }),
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
                version: get(DAV, "getetag").map(str::to_owned),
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
                    version: None,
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
                version: Some(version.to_owned()),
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

impl Session {
    fn edit_url(&self, edit: &Edit) -> Result<Url, StoreError> {
        if let Some(id) = &edit.remote_id {
            return self.href(&self.server, id);
        }
        let mut url = self.href(&self.server, &edit.locator)?;
        url.path_segments_mut()
            .map_err(|_| StoreError::InvalidSource)?
            .pop_if_empty()
            .push(&format!("{}.ics", edit.operation));
        Ok(url)
    }

    pub(super) async fn fetch_version(
        &self,
        http: &reqwest::Client,
        edit: &Edit,
    ) -> Result<Option<Written>, StoreError> {
        let url = self.edit_url(edit)?;
        let response = send(self.request(http, "GET", url.clone())).await?;
        match response.status() {
            StatusCode::NOT_FOUND => Ok(None),
            status if status.is_success() => Ok(Some(Written {
                remote_id: url.to_string(),
                version: response_version(&response),
            })),
            _ => Err(StoreError::InvalidSource),
        }
    }

    pub(super) async fn write(
        &self,
        http: &reqwest::Client,
        edit: &Edit,
    ) -> Result<WriteResult, StoreError> {
        let url = self.edit_url(edit)?;
        let creating = edit.remote_id.is_none();
        if creating && edit.snapshot.is_none() {
            return Ok(WriteResult::Applied(None));
        }
        let request = if let Some(snapshot) = &edit.snapshot {
            let body = snapshot.to_ics(&edit.event_id)?;
            self.request(http, "PUT", url.clone())
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "text/calendar; charset=utf-8",
                )
                .body(body)
        } else {
            self.request(http, "DELETE", url.clone())
        };
        let request = if creating {
            request.header(reqwest::header::IF_NONE_MATCH, "*")
        } else if let Some(version) = &edit.version {
            request.header(reqwest::header::IF_MATCH, version)
        } else {
            return Ok(WriteResult::Conflict);
        };
        let response = send(request).await?;
        match response.status() {
            StatusCode::PRECONDITION_FAILED if creating => {
                // Only this operation can have allocated its generated resource name.
                if let Some(existing) = self.fetch_version(http, edit).await? {
                    Ok(WriteResult::Applied(Some(existing)))
                } else {
                    Ok(WriteResult::Conflict)
                }
            }
            StatusCode::PRECONDITION_FAILED => Ok(WriteResult::Conflict),
            StatusCode::NOT_FOUND => Ok(WriteResult::Missing),
            StatusCode::FORBIDDEN => Err(StoreError::ReadOnly),
            status if status.is_success() => {
                let written = edit.snapshot.as_ref().map(|_| Written {
                    remote_id: url.to_string(),
                    version: response_version(&response),
                });
                Ok(WriteResult::Applied(written))
            }
            _ => Err(StoreError::InvalidSource),
        }
    }
}

fn response_version(response: &Response) -> Option<String> {
    response
        .headers()
        .get(reqwest::header::ETAG)?
        .to_str()
        .ok()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{providers::cloud::tests::mock, tests::event};

    #[tokio::test]
    async fn calendar_privileges_and_conditional_write() {
        let principal = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
          <d:response><d:propstat><d:prop><d:current-user-principal><d:href>/user/</d:href></d:current-user-principal>
           <c:calendar-home-set><d:href>/home/</d:href></c:calendar-home-set></d:prop><d:status>HTTP/1.1 200 OK</d:status>
          </d:propstat></d:response></d:multistatus>"#;
        let calendars = r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
          <d:response><d:href>/home/work/</d:href><d:propstat><d:prop><d:displayname>Work</d:displayname>
           <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
           <d:current-user-privilege-set><d:privilege><d:write/></d:privilege></d:current-user-privilege-set>
           </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
          <d:response><d:href>/home/holidays/</d:href><d:propstat><d:prop><d:displayname>Holidays</d:displayname>
           <d:resourcetype><d:collection/><c:calendar/></d:resourcetype>
           <d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>
           </d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        let (base, requests) = mock(vec![
            ("207 Multi-Status", principal.into()),
            ("207 Multi-Status", calendars.into()),
            ("412 Precondition Failed", String::new()),
            ("204 No Content", String::new()),
        ])
        .await;
        let http = reqwest::Client::new();
        let session = Session::new(base, "apple".into(), "test-password".into()).unwrap();
        let (_, discovered) = session.discover(&http).await.unwrap();
        assert!(discovered[0].writable);
        assert!(!discovered[1].writable);
        let edit = Edit {
            locator: discovered[0].locator.clone(),
            event_id: "stable-id".into(),
            operation: "attempt".into(),
            remote_id: Some("/home/work/original.ics".into()),
            version: Some("\"old\"".into()),
            previous: None,
            restoring: false,
            undoing: false,
            sent: Default::default(),
            snapshot: Some(Snapshot::new(event("Edit"))),
        };
        assert!(matches!(
            session.write(&http, &edit).await.unwrap(),
            WriteResult::Conflict
        ));
        let delete = Edit {
            previous: None,
            restoring: false,
            undoing: false,
            sent: Default::default(),
            snapshot: None,
            version: Some("\"fresh\"".into()),
            ..edit
        };
        assert!(matches!(
            session.write(&http, &delete).await.unwrap(),
            WriteResult::Applied(None)
        ));
        let requests = requests.await.unwrap();
        assert!(requests[2].starts_with("PUT /home/work/original.ics "));
        assert!(requests[2].contains("if-match: \"old\""));
        assert!(requests[2].contains("UID:stable-id"));
        assert!(requests[3].starts_with("DELETE /home/work/original.ics "));
        assert!(requests[3].contains("if-match: \"fresh\""));
    }
}
