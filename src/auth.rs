//! Authentication helpers for DAV operations.

use crate::types::DAVCredential;
use base64::Engine;
use urlencoding;

/// Build authentication headers from credentials.
pub fn build_auth_header(credential: &DAVCredential) -> Option<HeaderValue> {
    match credential {
        DAVCredential::Basic { username, password } => {
            let credentials = format!("{}:{}", username, password);
            let encoded = base64::engine::general_purpose::STANDARD.encode(credentials);
            Some(HeaderValue::from_str(&format!("Basic {}", encoded)).ok()?)
        }
        DAVCredential::Bearer { token } => {
            Some(HeaderValue::from_str(&format!("Bearer {}", token)).ok()?)
        }
        DAVCredential::OAuth2 { access_token, .. } => {
            if let Some(token) = access_token {
                Some(HeaderValue::from_str(&format!("Bearer {}", token)).ok()?)
            } else {
                None
            }
        }
        DAVCredential::Digest { .. } => {
            // Digest auth requires a challenge-response cycle, handled separately
            None
        }
        DAVCredential::Anonymous => None,
    }
}

/// HTTP header value wrapper.
#[derive(Debug, Clone)]
pub struct HeaderValue {
    value: String,
}

impl HeaderValue {
    /// Create a new header value.
    pub fn from_str(s: &str) -> Result<Self, std::convert::Infallible> {
        Ok(HeaderValue {
            value: s.to_string(),
        })
    }

    /// Get the header value as a string.
    pub fn as_str(&self) -> &str {
        &self.value
    }
}

impl From<HeaderValue> for reqwest::header::HeaderValue {
    fn from(h: HeaderValue) -> Self {
        reqwest::header::HeaderValue::from_str(h.as_str()).unwrap()
    }
}

/// Build OAuth2 authorization URL.
///
/// This builds the URL needed for OAuth2 authorization code flow.
pub fn build_oauth_authorization_url(
    client_id: &str,
    redirect_uri: &str,
    scope: Option<&str>,
    state: Option<&str>,
) -> String {
    let scope = scope.unwrap_or("https://www.googleapis.com/auth/calendar https://www.googleapis.com/auth/contacts");
    let state = state.unwrap_or("");

    format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&access_type=offline",
        urlencoding::encode(client_id),
        urlencoding::encode(redirect_uri),
        urlencoding::encode(scope),
        urlencoding::encode(state)
    )
}

/// OAuth2 token exchange.
///
/// Exchange an authorization code for access and refresh tokens.
/// This is typically done via an HTTP request to the token endpoint.
pub fn exchange_oauth_code(
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    token_url: Option<&str>,
) -> Result<OAuth2Token, AuthError> {
    // This is a placeholder - actual implementation would make HTTP request
    // to the token endpoint (e.g., https://oauth2.googleapis.com/token for Google)
    Err(AuthError::OAuth2Error(
        "Token exchange requires HTTP client. Use DAVClient with OAuth2 credentials.".to_string(),
    ))
}

/// OAuth2 token information.
#[derive(Debug, Clone)]
pub struct OAuth2Token {
    /// Access token.
    pub access_token: String,
    /// Refresh token (if available).
    pub refresh_token: Option<String>,
    /// Token type (usually "Bearer").
    pub token_type: String,
    /// Expiration time in seconds.
    pub expires_in: Option<i64>,
}

/// Authentication errors.
#[derive(Debug)]
pub enum AuthError {
    /// OAuth2 error.
    OAuth2Error(String),
    /// HTTP error.
    HttpError(String),
    /// Invalid credentials.
    InvalidCredentials(String),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::OAuth2Error(msg) => write!(f, "OAuth2 error: {}", msg),
            AuthError::HttpError(msg) => write!(f, "HTTP error: {}", msg),
            AuthError::InvalidCredentials(msg) => write!(f, "Invalid credentials: {}", msg),
        }
    }
}

impl std::error::Error for AuthError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_auth_header() {
        let cred = DAVCredential::basic("user", "pass");
        let header = build_auth_header(&cred).unwrap();
        assert!(header.as_str().starts_with("Basic "));
    }

    #[test]
    fn test_bearer_auth_header() {
        let cred = DAVCredential::bearer("mytoken");
        let header = build_auth_header(&cred).unwrap();
        assert_eq!(header.as_str(), "Bearer mytoken");
    }

    #[test]
    fn test_oauth2_auth_header() {
        let cred = DAVCredential::oauth2("client123", Some("accesstoken".to_string()), None);
        let header = build_auth_header(&cred).unwrap();
        assert_eq!(header.as_str(), "Bearer accesstoken");
    }

    #[test]
    fn test_oauth2_no_token() {
        let cred = DAVCredential::oauth2("client123", None, None);
        let header = build_auth_header(&cred);
        assert!(header.is_none());
    }

    #[test]
    fn test_anonymous_auth_header() {
        let cred = DAVCredential::anonymous();
        let header = build_auth_header(&cred);
        assert!(header.is_none());
    }

    #[test]
    fn test_build_oauth_url() {
        let url = build_oauth_authorization_url(
            "client-id",
            "http://localhost/callback",
            Some("calendar"),
            Some("state123"),
        );
        assert!(url.contains("client-id"));
        assert!(url.contains("calendar"));
        assert!(url.contains("state123"));
    }
}
