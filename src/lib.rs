//! rsdav - A Rust implementation of a WebDAV/CALDAV/CARDDAV client library.
//!
//! This library provides a simple interface for interacting with DAV servers
//! (WebDAV, CALDAV, CARDDAV) similar to the TypeScript tsdav library.
//!
//! # Features
//!
//! - **WebDAV**: Standard WebDAV protocol operations (PROPFIND, PUT, DELETE, MKCOL, REPORT)
//! - **CALDAV**: Calendar access (list calendars, CRUD for iCalendar events, time-range queries)
//! - **CARDDAV**: Contact/address book access (list addressbooks, CRUD for vCards)
//! - **Service Discovery**: Automatic discovery of CALDAV/CARDDAV services via .well-known
//! - **Principal Discovery**: Find user's principal URL and home URLs
//! - **Multiple Authentication**: Basic auth, Bearer token, OAuth2, Digest, Anonymous
//! - **Sync Support**: Collection sync with ctag and sync-token
//! - **Queries**: calendar-query, calendar-multiget, addressbook-query, addressbook-multiget
//!
//! # Example
//!
//! ```rust,no_run
//! use rsdav::{DAVClient, DAVCredential};
//!
//! // Create a client with basic authentication
//! let client = DAVClient::new(
//!     "https://example.com/dav/",
//!     DAVCredential::basic("username", "password")
//! );
//!
//! match client {
//!     Ok(c) => println!("Client created successfully"),
//!     Err(e) => println!("Error: {}", e),
//! }
//! ```

pub mod auth;
pub mod client;
pub mod request;
pub mod types;
pub mod util;

pub use client::{build_url, url_contains, url_equals, DAVClient};
pub use request::DAVError;
pub use types::{DAVAccount, DAVAccountType, DAVCollection, DAVCredential, DAVObject};
pub use util::xml::DAVResource;
