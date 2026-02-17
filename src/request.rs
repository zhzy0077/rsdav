//! Low-level HTTP/DAV request handling.

use crate::auth::build_auth_header;
use crate::types::DAVCredential;
use crate::util::xml::{parse_propfind_response, DAVResource};
use thiserror::Error;

/// DAV request errors.
#[derive(Error, Debug)]
pub enum DAVError {
    /// HTTP error.
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    /// Authentication error.
    #[error("Authentication error: {0}")]
    Auth(String),
    /// DAV protocol error.
    #[error("DAV error: {0}")]
    DAV(String),
    /// XML parsing error.
    #[error("XML parsing error: {0}")]
    Xml(String),
    /// URL parsing error.
    #[error("URL error: {0}")]
    Url(#[from] url::ParseError),
    /// Request failed with status code.
    #[error("Request failed with status {0}: {1}")]
    Status(u16, String),
}

/// HTTP client for DAV requests.
pub struct DAVHttpClient {
    client: reqwest::blocking::Client,
    credential: DAVCredential,
}

impl DAVHttpClient {
    /// Create a new DAV HTTP client.
    pub fn new(credential: DAVCredential) -> Result<Self, DAVError> {
        let client = reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(DAVHttpClient { client, credential })
    }

    /// Get the credential.
    pub fn credential(&self) -> &DAVCredential {
        &self.credential
    }

    /// Build a request with authentication.
    pub fn build_request(
        &self,
        method: &str,
        url: &str,
    ) -> Result<reqwest::blocking::RequestBuilder, DAVError> {
        let mut builder = self
            .client
            .request(reqwest::Method::from_bytes(method.as_bytes()).unwrap(), url);

        if let Some(auth) = build_auth_header(&self.credential) {
            builder = builder.header("Authorization", auth.as_str());
        }

        Ok(builder)
    }

    /// Perform a custom DAV request with a custom body.
    pub fn dav_request(
        &self,
        method: &str,
        url: &str,
        depth: Option<&str>,
        body: &str,
        content_type: &str,
    ) -> Result<String, DAVError> {
        let mut builder = self
            .build_request(method, url)?
            .header("Content-Type", content_type);

        if let Some(d) = depth {
            builder = builder.header("Depth", d);
        }

        builder = builder.body(body.to_string());

        let response = builder.send()?;
        let status = response.status();

        if !status.is_success() && status.as_u16() != 207 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        Ok(response.text()?)
    }

    /// Perform a PROPFIND request.
    pub fn propfind(
        &self,
        url: &str,
        depth: &str,
        props: Option<&[&str]>,
    ) -> Result<Vec<DAVResource>, DAVError> {
        let body = crate::util::xml::build_propfind_request(depth, props);
        let request = self
            .build_request("PROPFIND", url)?
            .header("Content-Type", "application/xml; charset=utf-8")
            .header("Depth", depth)
            .body(body);

        let response = request.send()?;

        let status = response.status();
        if !status.is_success() && status.as_u16() != 207 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        let body = response.text()?;
        let resources = parse_propfind_response(&body);
        Ok(resources)
    }

    /// Build a PROPFIND request body with custom properties.
    pub fn build_propfind_request_with_props(&self, _depth: &str, props: &[&str]) -> String {
        let props_xml = props
            .iter()
            .map(|p| {
                // Handle namespaced properties (keep their namespace)
                if p.contains(':') {
                    format!("<{} />", p)
                } else {
                    format!("<D:{} />", p)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:X3="http://calendarserver.org/ns/">
<D:prop>
{}
</D:prop>
</D:propfind>"#,
            props_xml
        )
    }

    /// Perform a PUT request to create/update a resource.
    pub fn put(
        &self,
        url: &str,
        data: &str,
        content_type: &str,
        etag: Option<&str>,
    ) -> Result<String, DAVError> {
        let mut builder = self
            .build_request("PUT", url)?
            .header("Content-Type", content_type)
            .body(data.to_string());

        if let Some(etag) = etag {
            builder = builder.header("If-Match", etag);
        }

        let response = builder.send()?;
        let status = response.status();

        if !status.is_success() && status.as_u16() != 201 && status.as_u16() != 204 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        // Return the ETag from the response
        Ok(response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_default())
    }

    /// Perform a DELETE request.
    pub fn delete(&self, url: &str, etag: Option<&str>) -> Result<(), DAVError> {
        let mut builder = self.build_request("DELETE", url)?;

        if let Some(etag) = etag {
            builder = builder.header("If-Match", etag);
        }

        let response = builder.send()?;
        let status = response.status();

        if !status.is_success() && status.as_u16() != 204 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        Ok(())
    }

    /// Perform a GET request.
    pub fn get(&self, url: &str) -> Result<(String, Option<String>), DAVError> {
        let request = self.build_request("GET", url)?;
        let response = request.send()?;

        let status = response.status();
        if !status.is_success() {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        let etag = response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let body = response.text()?;

        Ok((body, etag))
    }

    /// Perform a REPORT request (used for sync-collection).
    pub fn report(&self, url: &str, depth: &str, body: &str) -> Result<String, DAVError> {
        let request = self
            .build_request("REPORT", url)?
            .header("Content-Type", "application/xml; charset=utf-8")
            .header("Depth", depth)
            .body(body.to_string());

        let response = request.send()?;

        let status = response.status();
        if !status.is_success() && status.as_u16() != 207 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        Ok(response.text()?)
    }

    /// Perform an OPTIONS request to check server capabilities.
    pub fn options(&self, url: &str) -> Result<Vec<String>, DAVError> {
        let request = self.build_request("OPTIONS", url)?;
        let response = request.send()?;

        let status = response.status();
        if !status.is_success() {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        // Parse DAV header to determine supported features
        let dav_header = response
            .headers()
            .get("dav")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.split(',').map(|s| s.trim().to_string()).collect())
            .unwrap_or_default();

        Ok(dav_header)
    }

    /// Perform a MKCALENDAR request.
    pub fn mkcalendar(&self, url: &str) -> Result<(), DAVError> {
        let body = r#"<?xml version="1.0" encoding="utf-8"?>
<D:mkcalendar xmlns:D="DAV:">
<D:prop>
<D:displayname>Calendar</D:displayname>
</D:prop>
</D:mkcalendar>"#;

        let request = self
            .build_request("MKCALENDAR", url)?
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body);

        let response = request.send()?;
        let status = response.status();

        if !status.is_success() && status.as_u16() != 201 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        Ok(())
    }

    /// Perform a MKCOL request.
    pub fn mkcol(&self, url: &str) -> Result<(), DAVError> {
        let request = self.build_request("MKCOL", url)?;

        let response = request.send()?;
        let status = response.status();

        if !status.is_success() && status.as_u16() != 201 {
            return Err(DAVError::Status(
                status.as_u16(),
                response.text().unwrap_or_default(),
            ));
        }

        Ok(())
    }
}

/// Convenience function to perform a simple DAV request.
pub fn dav_request(
    url: &str,
    method: &str,
    credential: &DAVCredential,
    body: Option<&str>,
    headers: Option<&[(&str, &str)]>,
) -> Result<String, DAVError> {
    let client = DAVHttpClient::new(credential.clone())?;

    let mut builder = client.build_request(method, url)?;

    if let Some(headers) = headers {
        for (key, value) in headers {
            builder = builder.header(*key, *value);
        }
    }

    if let Some(body) = body {
        builder = builder.body(body.to_string());
    }

    let response = builder.send()?;
    let status = response.status();

    if !status.is_success() {
        return Err(DAVError::Status(
            status.as_u16(),
            response.text().unwrap_or_default(),
        ));
    }

    Ok(response.text()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dav_http_client_new() {
        let cred = DAVCredential::basic("user", "pass");
        let client = DAVHttpClient::new(cred);
        assert!(client.is_ok());
    }

    #[test]
    fn test_dav_http_client_anonymous() {
        let cred = DAVCredential::anonymous();
        let client = DAVHttpClient::new(cred);
        assert!(client.is_ok());
    }
}
