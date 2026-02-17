//! Data types for DAV operations.

use serde::{Deserialize, Serialize};

/// Authentication credential types.
#[derive(Debug, Clone)]
pub enum DAVCredential {
    /// Basic authentication with username and password.
    Basic { username: String, password: String },
    /// Bearer token authentication.
    Bearer { token: String },
    /// OAuth2 authentication.
    OAuth2 {
        client_id: String,
        client_secret: Option<String>,
        access_token: Option<String>,
        refresh_token: Option<String>,
        token_url: Option<String>,
        authorization_code: Option<String>,
        redirect_url: Option<String>,
    },
    /// Digest authentication.
    Digest { username: String, password: String },
    /// No authentication (anonymous access).
    Anonymous,
}

impl DAVCredential {
    /// Create basic authentication credentials.
    pub fn basic(username: impl Into<String>, password: impl Into<String>) -> Self {
        DAVCredential::Basic {
            username: username.into(),
            password: password.into(),
        }
    }

    /// Create bearer token authentication credentials.
    pub fn bearer(token: impl Into<String>) -> Self {
        DAVCredential::Bearer {
            token: token.into(),
        }
    }

    /// Create OAuth2 authentication credentials.
    pub fn oauth2(
        client_id: impl Into<String>,
        access_token: Option<String>,
        refresh_token: Option<String>,
    ) -> Self {
        DAVCredential::OAuth2 {
            client_id: client_id.into(),
            client_secret: None,
            access_token,
            refresh_token,
            token_url: None,
            authorization_code: None,
            redirect_url: None,
        }
    }

    /// Create OAuth2 authentication credentials with full options.
    pub fn oauth2_with_options(
        client_id: impl Into<String>,
        client_secret: Option<String>,
        access_token: Option<String>,
        refresh_token: Option<String>,
        token_url: Option<String>,
        authorization_code: Option<String>,
        redirect_url: Option<String>,
    ) -> Self {
        DAVCredential::OAuth2 {
            client_id: client_id.into(),
            client_secret,
            access_token,
            refresh_token,
            token_url,
            authorization_code,
            redirect_url,
        }
    }

    /// Get access token if available.
    pub fn access_token(&self) -> Option<&str> {
        match self {
            DAVCredential::OAuth2 { access_token, .. } => access_token.as_deref(),
            _ => None,
        }
    }

    /// Get refresh token if available.
    pub fn refresh_token(&self) -> Option<&str> {
        match self {
            DAVCredential::OAuth2 { refresh_token, .. } => refresh_token.as_deref(),
            _ => None,
        }
    }

    /// Check if credentials need refresh.
    pub fn needs_refresh(&self) -> bool {
        matches!(self, DAVCredential::OAuth2 { refresh_token, .. } if refresh_token.is_some() && self.access_token().is_none())
    }

    /// Check if credentials are OAuth2.
    pub fn is_oauth2(&self) -> bool {
        matches!(self, DAVCredential::OAuth2 { .. })
    }

    /// Get client ID for OAuth2.
    pub fn client_id(&self) -> Option<&str> {
        match self {
            DAVCredential::OAuth2 { client_id, .. } => Some(client_id),
            _ => None,
        }
    }

    /// Get client secret for OAuth2.
    pub fn client_secret(&self) -> Option<&str> {
        match self {
            DAVCredential::OAuth2 { client_secret, .. } => client_secret.as_deref(),
            _ => None,
        }
    }

    /// Get token URL for OAuth2.
    pub fn token_url(&self) -> Option<&str> {
        match self {
            DAVCredential::OAuth2 { token_url, .. } => token_url.as_deref(),
            _ => None,
        }
    }

    /// Clone credentials with a new access token.
    pub fn with_access_token(&self, access_token: String) -> Self {
        match self {
            DAVCredential::OAuth2 {
                client_id,
                client_secret,
                refresh_token,
                token_url,
                authorization_code,
                redirect_url,
                ..
            } => DAVCredential::OAuth2 {
                client_id: client_id.clone(),
                client_secret: client_secret.clone(),
                access_token: Some(access_token),
                refresh_token: refresh_token.clone(),
                token_url: token_url.clone(),
                authorization_code: authorization_code.clone(),
                redirect_url: redirect_url.clone(),
            },
            _ => self.clone(),
        }
    }

    /// Create digest authentication credentials.
    pub fn digest(username: impl Into<String>, password: impl Into<String>) -> Self {
        DAVCredential::Digest {
            username: username.into(),
            password: password.into(),
        }
    }

    /// Create anonymous authentication credentials.
    pub fn anonymous() -> Self {
        DAVCredential::Anonymous
    }
}

/// Account type for DAV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DAVAccountType {
    /// CALDAV account (calendar).
    CalDav,
    /// CARDDAV account (contacts).
    CardDav,
}

impl Default for DAVAccountType {
    fn default() -> Self {
        DAVAccountType::CalDav
    }
}

/// DAV account information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DAVAccount {
    /// Account type (caldav or carddav).
    pub account_type: DAVAccountType,
    /// Display name of the user.
    pub display_name: Option<String>,
    /// Base URL for the DAV server.
    pub server_url: String,
    /// Root URL of the DAV server.
    pub root_url: Option<String>,
    /// Principal URL of the user.
    pub principal_url: Option<String>,
    /// Home URL for calendars (CALDAV).
    pub home_url: Option<String>,
    /// Calendars (for CALDAV accounts).
    pub calendars: Option<Vec<DAVCollection>>,
    /// Address books (for CARDDAV accounts).
    pub address_books: Option<Vec<DAVCollection>>,
}

impl DAVAccount {
    /// Create a new CALDAV account (backward compatible).
    pub fn new(server_url: impl Into<String>) -> Self {
        DAVAccount::new_caldav(server_url)
    }

    /// Create a new CALDAV account.
    pub fn new_caldav(server_url: impl Into<String>) -> Self {
        DAVAccount {
            account_type: DAVAccountType::CalDav,
            display_name: None,
            server_url: server_url.into(),
            root_url: None,
            principal_url: None,
            home_url: None,
            calendars: None,
            address_books: None,
        }
    }

    /// Create a new CARDDAV account.
    pub fn new_carddav(server_url: impl Into<String>) -> Self {
        DAVAccount {
            account_type: DAVAccountType::CardDav,
            display_name: None,
            server_url: server_url.into(),
            root_url: None,
            principal_url: None,
            home_url: None,
            calendars: None,
            address_books: None,
        }
    }
}

/// DAV collection (calendar, address book, or generic collection).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DAVCollection {
    /// Unique ID of the collection.
    pub id: Option<String>,
    /// Display name of the collection.
    pub display_name: Option<String>,
    /// URL of the collection.
    pub url: String,
    /// Description of the collection.
    pub description: Option<String>,
    /// Whether the collection supports sync-collection (DeltaV).
    pub supports_sync: bool,
    /// Content type (calendar, addressbook, etc.).
    pub ctag: Option<String>,
    /// Sync token for change tracking.
    pub sync_token: Option<String>,
    /// Resource type (calendar, addressbook, etc.).
    pub resourcetype: Option<Vec<String>>,
    /// Reports supported by this collection.
    pub reports: Option<Vec<String>>,
    /// Calendar-specific: supported components (VEVENT, VTODO, etc.).
    pub components: Option<Vec<String>>,
    /// Calendar-specific: timezone.
    pub timezone: Option<String>,
    /// Calendar-specific: color.
    pub calendar_color: Option<String>,
    /// Objects in this collection (loaded on demand).
    #[serde(default)]
    pub objects: Vec<DAVObject>,
}

impl DAVCollection {
    /// Create a new DAV collection.
    pub fn new(url: impl Into<String>) -> Self {
        DAVCollection {
            id: None,
            display_name: None,
            url: url.into(),
            description: None,
            supports_sync: false,
            ctag: None,
            sync_token: None,
            resourcetype: None,
            reports: None,
            components: None,
            timezone: None,
            calendar_color: None,
            objects: Vec::new(),
        }
    }

    /// Check if this is a calendar collection.
    pub fn is_calendar(&self) -> bool {
        self.resourcetype
            .as_ref()
            .map(|rt| rt.contains(&"calendar".to_string()))
            .unwrap_or(false)
    }

    /// Check if this is an addressbook collection.
    pub fn is_addressbook(&self) -> bool {
        self.resourcetype
            .as_ref()
            .map(|rt| rt.contains(&"addressbook".to_string()))
            .unwrap_or(false)
    }
}

/// DAV object (calendar event or contact).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DAVObject {
    /// Unique ID of the object.
    pub id: Option<String>,
    /// URL of the object.
    pub url: Option<String>,
    /// ETag of the object.
    pub etag: Option<String>,
    /// Raw data (iCalendar or vCard).
    pub data: String,
    /// Content type.
    pub content_type: Option<String>,
}

impl DAVObject {
    /// Create a new DAV object.
    pub fn new(data: impl Into<String>) -> Self {
        DAVObject {
            id: None,
            url: None,
            etag: None,
            data: data.into(),
            content_type: None,
        }
    }
}

/// DAV sync token for change tracking.
#[derive(Debug, Clone)]
pub struct DAVSyncToken {
    /// The sync token URL.
    pub token: String,
    /// The sync collection URL.
    pub sync_url: String,
}

/// Calendar query filter for time-range queries.
#[derive(Debug, Clone)]
pub struct CalendarQuery {
    /// Start time (ISO 8601).
    pub start: Option<String>,
    /// End time (ISO 8601).
    pub end: Option<String>,
    /// Filter by component type (VEVENT, VTODO, etc.).
    pub component: Option<String>,
}

impl CalendarQuery {
    /// Create a new calendar query for a time range.
    pub fn time_range(start: &str, end: &str) -> Self {
        CalendarQuery {
            start: Some(start.to_string()),
            end: Some(end.to_string()),
            component: None,
        }
    }

    /// Create a new calendar query for events only.
    pub fn events() -> Self {
        CalendarQuery {
            start: None,
            end: None,
            component: Some("VEVENT".to_string()),
        }
    }
}

/// Sync result for collections.
#[derive(Debug, Clone)]
pub struct SyncResult {
    /// Created objects.
    pub created: Vec<DAVObject>,
    /// Updated objects.
    pub updated: Vec<DAVObject>,
    /// Deleted objects.
    pub deleted: Vec<DAVObject>,
    /// Unchanged objects.
    pub unchanged: Vec<DAVObject>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_credential_basic() {
        let cred = DAVCredential::basic("user", "pass");
        match cred {
            DAVCredential::Basic { username, password } => {
                assert_eq!(username, "user");
                assert_eq!(password, "pass");
            }
            _ => panic!("Expected Basic credential"),
        }
    }

    #[test]
    fn test_credential_bearer() {
        let cred = DAVCredential::bearer("token123");
        match cred {
            DAVCredential::Bearer { token } => {
                assert_eq!(token, "token123");
            }
            _ => panic!("Expected Bearer credential"),
        }
    }

    #[test]
    fn test_credential_anonymous() {
        let cred = DAVCredential::anonymous();
        matches!(cred, DAVCredential::Anonymous);
    }

    #[test]
    fn test_account_new() {
        let account = DAVAccount::new("https://example.com/dav");
        assert_eq!(account.server_url, "https://example.com/dav");
        assert!(account.display_name.is_none());
    }

    #[test]
    fn test_collection_new() {
        let coll = DAVCollection::new("https://example.com/dav/cal");
        assert_eq!(coll.url, "https://example.com/dav/cal");
        assert!(!coll.supports_sync);
    }

    #[test]
    fn test_object_new() {
        let obj = DAVObject::new("BEGIN:VCALENDAR\nEND:VCALENDAR");
        assert_eq!(obj.data, "BEGIN:VCALENDAR\nEND:VCALENDAR");
    }
}
