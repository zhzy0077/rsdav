//! DAV client for WebDAV, CALDAV, and CARDDAV operations.

use crate::request::{DAVError, DAVHttpClient};
use crate::types::{DAVAccount, DAVCollection, DAVCredential, DAVObject};
use crate::util::xml::{
    build_addressbook_multiget, build_addressbook_query, build_calendar_multiget,
    build_calendar_query, build_freebusy_query, build_sync_request, parse_propfind_response,
};
use url::Url;

/// DAV client for performing WebDAV, CALDAV, and CARDDAV operations.
pub struct DAVClient {
    http_client: DAVHttpClient,
    base_url: Url,
}

impl DAVClient {
    /// Create a new DAV client.
    pub fn new(base_url: &str, credential: DAVCredential) -> Result<Self, DAVError> {
        let base_url = Url::parse(base_url)?;
        let http_client = DAVHttpClient::new(credential)?;
        Ok(DAVClient {
            http_client,
            base_url,
        })
    }

    /// Get the base URL.
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Get credentials.
    pub fn credential(&self) -> &DAVCredential {
        self.http_client.credential()
    }

    /// Discover DAV service URL using .well-known or common paths.
    ///
    /// This tries multiple discovery methods:
    /// 1. .well-known/<service> URLs
    /// 2. Common path patterns
    /// 3. OPTIONS request to root
    pub fn discover_url(&self, service: &str) -> Result<Option<String>, DAVError> {
        // First try .well-known
        let well_known = format!("{}.well-known/{}", self.base_url, service);
        if let Ok(resources) = self.http_client.propfind(&well_known, "0", None) {
            if !resources.is_empty() {
                return Ok(Some(well_known));
            }
        }

        // Try different common paths based on service type
        let paths: Vec<&str> = match service {
            "caldav" => vec!["calendar/", "calendars/", "CALENDAR/", "Calendars/"],
            "carddav" => vec!["addressbook/", "contacts/", "ADDRESSBOOK/", "Contacts/"],
            _ => vec!["dav/", "DAV/"],
        };

        for path in paths {
            let url = self.base_url.join(path).map_err(|e| DAVError::Url(e))?;
            let url_str = url.to_string();
            if let Ok(resources) = self.http_client.propfind(&url_str, "0", None) {
                if !resources.is_empty() {
                    return Ok(Some(url_str));
                }
            }
        }

        // Try OPTIONS on base URL
        if let Ok(features) = self.http_client.options(self.base_url.as_str()) {
            let features_str = features.join(" ");
            if features_str.to_lowercase().contains(service) {
                return Ok(Some(self.base_url.to_string()));
            }
        }

        Ok(None)
    }

    /// Discover CALDAV service URL.
    pub fn discover_caldav(&self) -> Result<Option<String>, DAVError> {
        self.discover_url("caldav")
    }

    /// Discover CARDDAV service URL.
    pub fn discover_carddav(&self) -> Result<Option<String>, DAVError> {
        self.discover_url("carddav")
    }

    /// Get principal URL using PROPFIND with current-user-principal property.
    pub fn get_current_user_principal(&self) -> Result<Option<String>, DAVError> {
        // Try PROPFIND with current-user-principal
        let props = vec!["current-user-principal", "principal-URL", "owner"];
        let resources = self
            .http_client
            .propfind(self.base_url.as_str(), "0", Some(&props))?;

        for resource in resources {
            // The current-user-principal is typically returned as a href
            if !resource.href.is_empty() {
                // Check if this looks like a principal URL
                if resource.href.contains("principals") || resource.href.contains("users") {
                    return Ok(Some(resource.href));
                }
            }
        }

        // Try common principal paths
        let principal_paths = [
            "principals/users/",
            "principals/",
            "users/",
            ".well-known/principal",
        ];

        for path in principal_paths {
            let url = self.base_url.join(path).map_err(|e| DAVError::Url(e))?;
            let url_str = url.to_string();
            if let Ok(resources) = self.http_client.propfind(&url_str, "0", None) {
                if !resources.is_empty() {
                    return Ok(Some(url_str));
                }
            }
        }

        Ok(None)
    }

    /// Discover DAV account information (principal URL, calendar home, address book home).
    pub fn discover_account(&self) -> Result<DAVAccount, DAVError> {
        // Try to find principal URL and service home URLs
        let mut account = DAVAccount::new(self.base_url.as_str());
        account.root_url = Some(self.base_url.to_string());

        // First try to find principal URL via PROPFIND on root
        if let Ok(principal) = self.get_current_user_principal() {
            account.principal_url = principal;
        }

        // Try common well-known paths for CALDAV and CARDDAV
        if let Ok(caldav_url) = self.discover_caldav() {
            account.home_url = caldav_url;
        }

        if let Ok(carddav_url) = self.discover_carddav() {
            // Prefer CALDAV home URL, but store CARDDAV if not found
            if account.home_url.is_none() {
                account.home_url = carddav_url;
            }
        }

        Ok(account)
    }

    /// Get all calendars from CALDAV home.
    ///
    /// Filters by supported components (VEVENT, VTODO, etc.) if specified.
    pub fn get_calendars(
        &self,
        components: Option<&[&str]>,
    ) -> Result<Vec<DAVCollection>, DAVError> {
        let caldav_url = match self.discover_caldav()? {
            Some(url) => url,
            None => return Ok(Vec::new()),
        };

        // Build custom props including CALDAV-specific ones
        let props = vec![
            "displayname",
            "resourcetype",
            "getetag",
            "getcontenttype",
            "getctag",
            "sync-token",
            "calendar-description",
            "calendar-timezone",
            "calendar-color",
            "supported-calendar-component-set",
        ];

        let body = self
            .http_client
            .build_propfind_request_with_props("1", &props);

        let response = self.http_client.dav_request(
            "PROPFIND",
            &caldav_url,
            Some("1"),
            &body,
            "application/xml; charset=utf-8",
        )?;

        let resources = crate::util::xml::parse_propfind_response(&response);

        let calendars: Vec<DAVCollection> = resources
            .into_iter()
            .filter(|r| r.is_collection || r.resource_type.as_deref() == Some("calendar"))
            .filter(|r| {
                // Filter by components if specified
                if let Some(comps) = components {
                    if let Some(ref supported) = r.components {
                        return comps.iter().any(|c| supported.contains(&c.to_string()));
                    }
                    // If components specified but we can't parse, include calendar anyway
                    return true;
                }
                true
            })
            .map(|r| {
                let mut calendar = DAVCollection::new(r.href.clone());
                calendar.display_name = r.display_name;
                calendar.description = r.calendar_description.or(r.content_type.clone());
                calendar.ctag = r.ctag.or(r.etag);
                calendar.sync_token = r.sync_token;
                calendar.id = Some(r.href.clone());
                calendar.timezone = r.timezone;
                calendar.calendar_color = r.calendar_color;
                calendar.resourcetype = r.resource_type.map(|rt| vec![rt]);
                calendar.components = r.components;
                calendar
            })
            .collect();

        Ok(calendars)
    }

    /// Get all calendars from a specific URL.
    ///
    /// Filters by supported components (VEVENT, VTODO, etc.) if specified.
    pub fn get_calendars_from_url(
        &self,
        url: &str,
        components: Option<&[&str]>,
    ) -> Result<Vec<DAVCollection>, DAVError> {
        let props = vec![
            "displayname",
            "resourcetype",
            "getetag",
            "getcontenttype",
            "getctag",
            "sync-token",
            "calendar-description",
            "calendar-timezone",
            "calendar-color",
            "supported-calendar-component-set",
        ];

        let body = self
            .http_client
            .build_propfind_request_with_props("1", &props);

        let response = self.http_client.dav_request(
            "PROPFIND",
            url,
            Some("1"),
            &body,
            "application/xml; charset=utf-8",
        )?;

        let resources = crate::util::xml::parse_propfind_response(&response);

        let calendars: Vec<DAVCollection> = resources
            .into_iter()
            .filter(|r| r.is_collection || r.resource_type.as_deref() == Some("calendar"))
            .filter(|r| {
                // Filter by components if specified
                if let Some(comps) = components {
                    if let Some(ref supported) = r.components {
                        return comps.iter().any(|c| supported.contains(&c.to_string()));
                    }
                    return true;
                }
                true
            })
            .map(|r| {
                let mut calendar = DAVCollection::new(r.href.clone());
                calendar.display_name = r.display_name;
                calendar.description = r.calendar_description.or(r.content_type.clone());
                calendar.ctag = r.ctag.or(r.etag);
                calendar.sync_token = r.sync_token;
                calendar.id = Some(r.href.clone());
                calendar.timezone = r.timezone;
                calendar.calendar_color = r.calendar_color;
                calendar.resourcetype = r.resource_type.map(|rt| vec![rt]);
                calendar.components = r.components;
                calendar
            })
            .collect();

        Ok(calendars)
    }

    /// Fetch the calendar user addresses from the principal.
    ///
    /// This fetches the calendar-user-address-set property from the principal
    /// to get the user's own addresses.
    pub fn fetch_calendar_user_addresses(
        &self,
        principal_url: &str,
    ) -> Result<Vec<String>, DAVError> {
        // Build a PROPFIND request for calendar-user-address-set
        let props_xml =
            r#"<C:calendar-user-address-set xmlns:C="urn:ietf:params:xml:ns:caldav" />"#;

        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
<D:prop>
{}
</D:prop>
</D:propfind>"#,
            props_xml
        );

        let response = self.http_client.dav_request(
            "PROPFIND",
            principal_url,
            Some("0"),
            &body,
            "application/xml; charset=utf-8",
        )?;

        let resources = parse_propfind_response(&response);

        // Extract hrefs from the response
        let addresses: Vec<String> = resources
            .iter()
            .filter(|r| !r.href.is_empty())
            .map(|r| r.href.clone())
            .collect();

        Ok(addresses)
    }

    /// Get all address books from CARDDAV home.
    pub fn get_addressbooks(&self) -> Result<Vec<DAVCollection>, DAVError> {
        let carddav_url = match self.discover_carddav()? {
            Some(url) => url,
            None => return Ok(Vec::new()),
        };

        let resources = self.http_client.propfind(&carddav_url, "1", None)?;

        let addressbooks: Vec<DAVCollection> = resources
            .into_iter()
            .filter(|r| r.is_collection || r.resource_type.as_deref() == Some("addressbook"))
            .map(|r| {
                let mut addressbook = DAVCollection::new(r.href.clone());
                addressbook.display_name = r.display_name;
                addressbook.description = r.content_type.clone();
                addressbook.ctag = r.etag;
                addressbook.id = Some(r.href.clone());
                addressbook
            })
            .collect();

        Ok(addressbooks)
    }

    /// Get all collections at a given URL.
    pub fn get_collections(&self, url: &str) -> Result<Vec<DAVCollection>, DAVError> {
        let resources = self.http_client.propfind(url, "1", None)?;

        let collections: Vec<DAVCollection> = resources
            .into_iter()
            .filter(|r| r.is_collection)
            .map(|r| {
                let mut collection = DAVCollection::new(r.href.clone());
                collection.display_name = r.display_name;
                collection.ctag = r.etag;
                collection
            })
            .collect();

        Ok(collections)
    }

    /// Get all resources (non-collections) in a collection.
    pub fn get_objects(&self, url: &str) -> Result<Vec<DAVObject>, DAVError> {
        let resources = self.http_client.propfind(url, "1", None)?;

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(String::new());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type;
                object
            })
            .collect();

        Ok(objects)
    }

    /// Get the content of a specific object.
    pub fn get_object(&self, url: &str) -> Result<DAVObject, DAVError> {
        let (data, etag) = self.http_client.get(url)?;

        let mut object = DAVObject::new(data);
        object.url = Some(url.to_string());
        object.etag = etag;

        Ok(object)
    }

    /// Get calendar events from a calendar URL.
    pub fn get_calendar_events(&self, calendar_url: &str) -> Result<Vec<DAVObject>, DAVError> {
        self.get_objects(calendar_url)
    }

    /// Get contacts from an addressbook URL.
    pub fn get_contacts(&self, addressbook_url: &str) -> Result<Vec<DAVObject>, DAVError> {
        self.get_objects(addressbook_url)
    }

    /// Query calendar events with optional time range filter.
    ///
    /// This performs a CALDAV calendar-query REPORT.
    pub fn calendar_query(
        &self,
        calendar_url: &str,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<Vec<DAVObject>, DAVError> {
        let body = build_calendar_query(start, end, None);
        let response = self.http_client.report(calendar_url, "1", &body)?;
        let resources = parse_propfind_response(&response);

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(r.content_type.clone().unwrap_or_default());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type.clone();
                object
            })
            .collect();

        Ok(objects)
    }
    /// Fetch calendar events using calendar-multiget REPORT.
    ///
    /// This fetches specific events by their URLs efficiently.
    pub fn calendar_multiget(
        &self,
        calendar_url: &str,
        object_urls: &[String],
    ) -> Result<Vec<DAVObject>, DAVError> {
        let urls: Vec<&str> = object_urls.iter().map(|s| s.as_str()).collect();
        let body = build_calendar_multiget(&urls);
        let response = self.http_client.report(calendar_url, "1", &body)?;
        let resources = parse_propfind_response(&response);

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(r.content_type.clone().unwrap_or_default());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type.clone();
                object
            })
            .collect();

        Ok(objects)
    }

    /// Query contacts from an addressbook using addressbook-query REPORT.
    pub fn addressbook_query(&self, addressbook_url: &str) -> Result<Vec<DAVObject>, DAVError> {
        let body = build_addressbook_query();
        let response = self.http_client.report(addressbook_url, "1", &body)?;
        let resources = parse_propfind_response(&response);

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(r.content_type.clone().unwrap_or_default());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type.clone();
                object
            })
            .collect();

        Ok(objects)
    }

    /// Fetch contacts using addressbook-multiget REPORT.
    pub fn addressbook_multiget(
        &self,
        addressbook_url: &str,
        object_urls: &[String],
    ) -> Result<Vec<DAVObject>, DAVError> {
        let urls: Vec<&str> = object_urls.iter().map(|s| s.as_str()).collect();
        let body = build_addressbook_multiget(&urls);
        let response = self.http_client.report(addressbook_url, "1", &body)?;
        let resources = parse_propfind_response(&response);

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(r.content_type.clone().unwrap_or_default());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type.clone();
                object
            })
            .collect();

        Ok(objects)
    }

    /// Query free/busy time from a calendar.
    pub fn freebusy_query(
        &self,
        calendar_url: &str,
        start: &str,
        end: &str,
    ) -> Result<String, DAVError> {
        let body = build_freebusy_query(start, end);
        let response = self.http_client.report(calendar_url, "1", &body)?;
        Ok(response)
    }

    /// Create or update an object.
    pub fn put_object(
        &self,
        url: &str,
        data: &str,
        content_type: &str,
    ) -> Result<String, DAVError> {
        self.http_client.put(url, data, content_type, None)
    }

    /// Create or update a calendar event.
    pub fn put_calendar_event(
        &self,
        calendar_url: &str,
        event_id: &str,
        data: &str,
    ) -> Result<String, DAVError> {
        let url = format!("{}{}.ics", calendar_url.trim_end_matches('/'), event_id);
        self.http_client.put(&url, data, "text/calendar", None)
    }

    /// Create or update a contact.
    pub fn put_contact(
        &self,
        addressbook_url: &str,
        contact_id: &str,
        data: &str,
    ) -> Result<String, DAVError> {
        let url = format!(
            "{}{}.vcf",
            addressbook_url.trim_end_matches('/'),
            contact_id
        );
        self.http_client.put(&url, data, "text/vcard", None)
    }

    /// Delete an object.
    pub fn delete_object(&self, url: &str) -> Result<(), DAVError> {
        self.http_client.delete(url, None)
    }

    /// Delete a calendar event.
    pub fn delete_calendar_event(
        &self,
        calendar_url: &str,
        event_id: &str,
    ) -> Result<(), DAVError> {
        let url = format!("{}{}.ics", calendar_url.trim_end_matches('/'), event_id);
        self.http_client.delete(&url, None)
    }

    /// Delete a contact.
    pub fn delete_contact(&self, addressbook_url: &str, contact_id: &str) -> Result<(), DAVError> {
        let url = format!(
            "{}{}.vcf",
            addressbook_url.trim_end_matches('/'),
            contact_id
        );
        self.http_client.delete(&url, None)
    }

    /// Check server capabilities via OPTIONS request.
    pub fn get_capabilities(&self) -> Result<Vec<String>, DAVError> {
        self.http_client.options(self.base_url.as_str())
    }

    /// Check if a collection has changed (is dirty) based on ctag.
    pub fn is_collection_dirty(
        &self,
        url: &str,
        current_ctag: Option<&str>,
    ) -> Result<(bool, Option<String>), DAVError> {
        let props = vec!["getctag"];
        let resources = self.http_client.propfind(url, "0", Some(&props))?;

        if let Some(resource) = resources.first() {
            let new_ctag = resource.ctag.clone();
            let is_dirty = match (current_ctag, &new_ctag) {
                (Some(old), Some(new)) => old != new,
                (None, Some(_)) => true,
                _ => false,
            };
            return Ok((is_dirty, new_ctag));
        }

        Ok((false, None))
    }

    /// Get supported reports for a collection.
    pub fn supported_reports(&self, url: &str) -> Result<Vec<String>, DAVError> {
        let props = vec!["supported-report-set"];
        let body = self
            .http_client
            .build_propfind_request_with_props("0", &props);

        let response = self.http_client.dav_request(
            "PROPFIND",
            url,
            Some("0"),
            &body,
            "application/xml; charset=utf-8",
        )?;

        let resources = parse_propfind_response(&response);

        if let Some(_resource) = resources.first() {
            // Parse supported-report-set from the response
            // This is a simplified implementation - full parsing would need XML namespace handling
            let reports_xml = &response;
            let mut supported_reports = Vec::new();

            // Simple string parsing for common reports
            let report_types = vec![
                "calendar-query",
                "calendar-multiget",
                "addressbook-query",
                "addressbook-multiget",
                "sync-collection",
                "expand-property",
                "principal-property-search",
            ];

            for report in report_types {
                if reports_xml.contains(report) {
                    supported_reports.push(report.to_string());
                }
            }

            Ok(supported_reports)
        } else {
            Ok(vec![])
        }
    }

    /// Sync collection using sync-collection REPORT.
    pub fn sync_collection(
        &self,
        url: &str,
        sync_token: Option<&str>,
    ) -> Result<(Vec<DAVObject>, Option<String>), DAVError> {
        let body = build_sync_request(sync_token, None);
        let response = self.http_client.report(url, "1", &body)?;

        let resources = parse_propfind_response(&response);

        let sync_token = resources.first().and_then(|r| r.sync_token.clone());

        let objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(String::new());
                object.url = Some(r.href.clone());
                object.etag = r.etag;
                object.content_type = r.content_type;
                object
            })
            .collect();

        Ok((objects, sync_token))
    }

    /// Smart sync collection with detailed results.
    ///
    /// This compares local objects with remote objects and returns:
    /// - created: objects that exist remotely but not locally
    /// - updated: objects that exist both locally and remotely but have different etags
    /// - deleted: objects that exist locally but not remotely
    /// - unchanged: objects that exist both locally and remotely with same etag
    pub fn smart_sync_collection(
        &self,
        url: &str,
        local_objects: &[DAVObject],
        sync_token: Option<&str>,
    ) -> Result<(crate::types::SyncResult, Option<String>), DAVError> {
        let body = build_sync_request(sync_token, None);
        let response = self.http_client.report(url, "1", &body)?;

        let resources = parse_propfind_response(&response);

        let new_sync_token = resources.first().and_then(|r| r.sync_token.clone());

        // Parse remote objects
        let remote_objects: Vec<DAVObject> = resources
            .into_iter()
            .filter(|r| !r.is_collection)
            .map(|r| {
                let mut object = DAVObject::new(String::new());
                object.url = Some(r.href.clone());
                object.etag = r.etag.clone();
                object.content_type = r.content_type.clone();
                object
            })
            .collect();

        // Compare with local objects
        let mut created = Vec::new();
        let mut updated = Vec::new();
        let mut deleted = Vec::new();
        let mut unchanged = Vec::new();

        for remote in &remote_objects {
            if let Some(local) = local_objects.iter().find(|l| {
                l.url
                    .as_ref()
                    .map(|u| u.contains(remote.url.as_ref().unwrap_or(&String::new())))
                    .unwrap_or(false)
            }) {
                // Object exists locally too
                if local.etag.as_ref() != remote.etag.as_ref() {
                    // Etag different - updated
                    updated.push(remote.clone());
                } else {
                    // Same etag - unchanged
                    unchanged.push(remote.clone());
                }
            } else {
                // Object doesn't exist locally - created
                created.push(remote.clone());
            }
        }

        // Find deleted objects (exist locally but not remotely)
        for local in local_objects {
            if !remote_objects.iter().any(|r| {
                local
                    .url
                    .as_ref()
                    .map(|u| r.url.as_ref().map(|ru| u.contains(ru)).unwrap_or(false))
                    .unwrap_or(false)
            }) {
                deleted.push(local.clone());
            }
        }

        let result = crate::types::SyncResult {
            created,
            updated,
            deleted,
            unchanged,
        };

        Ok((result, new_sync_token))
    }

    /// Get the underlying HTTP client for advanced operations.
    pub fn http_client(&self) -> &DAVHttpClient {
        &self.http_client
    }

    /// Create a calendar collection.
    pub fn create_calendar(&self, url: &str) -> Result<(), DAVError> {
        self.http_client.mkcalendar(url)
    }

    /// Create a calendar collection with custom properties.
    ///
    /// Properties can include:
    /// - displayname: The display name of the calendar
    /// - timezone: The calendar timezone (IANA timezone ID)
    /// - color: The calendar color (hex color code)
    /// - description: The calendar description
    pub fn make_calendar(
        &self,
        url: &str,
        display_name: Option<&str>,
        timezone: Option<&str>,
        color: Option<&str>,
        description: Option<&str>,
    ) -> Result<(), DAVError> {
        let mut props = String::new();

        if let Some(name) = display_name {
            props.push_str(&format!("<D:displayname>{}</D:displayname>\n", name));
        }

        if let Some(tz) = timezone {
            props.push_str(&format!(
                "<C:calendar-timezone>{}</C:calendar-timezone>\n",
                tz
            ));
        }

        if let Some(c) = color {
            props.push_str(&format!("<X3:calendar-color>{}</X3:calendar-color>\n", c));
        }

        if let Some(desc) = description {
            props.push_str(&format!(
                "<C:calendar-description>{}</C:calendar-description>\n",
                desc
            ));
        }

        let body = if props.is_empty() {
            r#"<?xml version="1.0" encoding="utf-8"?>
<D:mkcalendar xmlns:D="DAV:">
<D:prop>
<D:displayname>Calendar</D:displayname>
</D:prop>
</D:mkcalendar>"#
                .to_string()
        } else {
            format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<D:mkcalendar xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:X3="http://calendarserver.org/ns/">
<D:prop>
{}
</D:prop>
</D:mkcalendar>"#,
                props
            )
        };

        let request = self
            .http_client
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

    /// Create a collection (directory).
    pub fn create_collection(&self, url: &str) -> Result<(), DAVError> {
        self.http_client.mkcol(url)
    }

    /// Create a collection with custom properties.
    ///
    /// Properties can include:
    /// - displayname: The display name of the collection
    pub fn make_collection(&self, url: &str, display_name: Option<&str>) -> Result<(), DAVError> {
        let body = match display_name {
            Some(name) => format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<D:mkcol xmlns:D="DAV:">
<D:prop>
<D:displayname>{}</D:displayname>
</D:prop>
</D:mkcol>"#,
                name
            ),
            None => String::new(),
        };

        let request = if body.is_empty() {
            self.http_client.build_request("MKCOL", url)?
        } else {
            self.http_client
                .build_request("MKCOL", url)?
                .header("Content-Type", "application/xml; charset=utf-8")
                .body(body)
        };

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

    /// Create a complete DAV account with all discovery and optional data loading.
    ///
    /// This is a convenience method that:
    /// 1. Discovers the root URL via service discovery
    /// 2. Fetches the principal URL
    /// 3. Fetches the home URL (calendar-home-set or addressbook-home-set)
    /// 4. Optionally loads collections (calendars or addressbooks)
    /// 5. Optionally loads objects (events or contacts)
    pub fn create_account(
        &self,
        account_type: crate::types::DAVAccountType,
        load_collections: bool,
        load_objects: bool,
    ) -> Result<DAVAccount, DAVError> {
        let mut account = DAVAccount {
            account_type,
            display_name: None,
            server_url: self.base_url.to_string(),
            root_url: Some(self.base_url.to_string()),
            principal_url: None,
            home_url: None,
            calendars: None,
            address_books: None,
        };

        // Fetch principal URL
        if let Ok(principal) = self.get_current_user_principal() {
            account.principal_url = principal;
        }

        // Fetch home URL based on account type
        match account.account_type {
            crate::types::DAVAccountType::CalDav => {
                // Try principal URL first
                if let Some(ref principal) = account.principal_url {
                    // Try to get calendar-home-set from principal
                    let props_xml =
                        r#"<C:calendar-home-set xmlns:C="urn:ietf:params:xml:ns:caldav" />"#;
                    let body = format!(
                        r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
<D:prop>
{}
</D:prop>
</D:propfind>"#,
                        props_xml
                    );

                    if let Ok(response) = self.http_client.dav_request(
                        "PROPFIND",
                        principal,
                        Some("0"),
                        &body,
                        "application/xml; charset=utf-8",
                    ) {
                        let resources = parse_propfind_response(&response);
                        if let Some(resource) = resources.first() {
                            if !resource.href.is_empty() {
                                account.home_url = Some(resource.href.clone());
                            }
                        }
                    }
                }

                // Fallback to service discovery
                if account.home_url.is_none() {
                    if let Some(url) = self.discover_caldav()? {
                        account.home_url = Some(url);
                    }
                }

                // Load calendars if requested
                if load_collections {
                    if let Some(ref home_url) = account.home_url {
                        account.calendars = Some(self.get_calendars_from_url(home_url, None)?);
                    }
                }

                // Load calendar events if requested
                if load_objects {
                    if let Some(ref mut calendars) = account.calendars {
                        for calendar in calendars.iter_mut() {
                            let events = self.get_calendar_events(&calendar.url)?;
                            calendar.objects = events;
                        }
                    }
                }
            }
            crate::types::DAVAccountType::CardDav => {
                // Try principal URL first
                if let Some(ref principal) = account.principal_url {
                    let props_xml =
                        r#"<AB:addressbook-home-set xmlns:AB="urn:ietf:params:xml:ns:carddav" />"#;
                    let body = format!(
                        r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:AB="urn:ietf:params:xml:ns:carddav">
<D:prop>
{}
</D:prop>
</D:propfind>"#,
                        props_xml
                    );

                    if let Ok(response) = self.http_client.dav_request(
                        "PROPFIND",
                        principal,
                        Some("0"),
                        &body,
                        "application/xml; charset=utf-8",
                    ) {
                        let resources = parse_propfind_response(&response);
                        if let Some(resource) = resources.first() {
                            if !resource.href.is_empty() {
                                account.home_url = Some(resource.href.clone());
                            }
                        }
                    }
                }

                // Fallback to service discovery
                if account.home_url.is_none() {
                    if let Some(url) = self.discover_carddav()? {
                        account.home_url = Some(url);
                    }
                }

                // Load addressbooks if requested
                if load_collections {
                    if let Some(ref home_url) = account.home_url {
                        account.address_books = Some(self.get_addressbooks_from_url(home_url)?);
                    }
                }

                // Load contacts if requested
                if load_objects {
                    if let Some(ref mut address_books) = account.address_books {
                        for ab in address_books.iter_mut() {
                            let contacts = self.get_contacts(&ab.url)?;
                            ab.objects = contacts;
                        }
                    }
                }
            }
        }

        Ok(account)
    }

    /// Get addressbooks from a specific URL.
    fn get_addressbooks_from_url(&self, url: &str) -> Result<Vec<DAVCollection>, DAVError> {
        let resources = self.http_client.propfind(url, "1", None)?;

        let addressbooks: Vec<DAVCollection> = resources
            .into_iter()
            .filter(|r| r.is_collection || r.resource_type.as_deref() == Some("addressbook"))
            .map(|r| {
                let mut ab = DAVCollection::new(r.href.clone());
                ab.display_name = r.display_name;
                ab.description = r.content_type.clone();
                ab.ctag = r.etag.clone();
                ab.sync_token = r.sync_token.clone();
                ab.id = Some(r.href.clone());
                ab
            })
            .collect();

        Ok(addressbooks)
    }
}

/// Build a full URL from base and path.
pub fn build_url(base: &Url, path: &str) -> Result<Url, DAVError> {
    let mut url = base.clone();
    if !path.is_empty() {
        url = url.join(path)?;
    }
    Ok(url)
}

/// Check if a URL contains another URL (for matching relative URLs).
///
/// This is useful for matching URLs that may have different base paths
/// but point to the same resource.
pub fn url_contains(container: &str, url: &str) -> bool {
    // Normalize by removing trailing slashes
    let container = container.trim_end_matches('/');
    let url = url.trim_end_matches('/');

    // Direct match
    if url.contains(container) {
        return true;
    }

    // Try comparing the pathname
    if let (Ok(container_url), Ok(url_url)) = (Url::parse(container), Url::parse(url)) {
        // Check if url's path starts with container's path
        if let (Some(container_path), Some(url_path)) =
            (container_url.path_segments(), url_url.path_segments())
        {
            let container_parts: Vec<&str> = container_path.collect();
            let url_parts: Vec<&str> = url_path.collect();

            if url_parts.len() >= container_parts.len() {
                return url_parts[..container_parts.len()] == container_parts[..];
            }
        }
    }

    false
}

/// Check if two URLs are equal (ignoring trailing slashes).
pub fn url_equals(url1: &str, url2: &str) -> bool {
    let url1 = url1.trim_end_matches('/');
    let url2 = url2.trim_end_matches('/');

    if url1 == url2 {
        return true;
    }

    // Try comparing as parsed URLs
    if let (Ok(u1), Ok(u2)) = (Url::parse(url1), Url::parse(url2)) {
        return u1 == u2;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_url() {
        let base = Url::parse("https://example.com/dav").unwrap();
        let url = build_url(&base, "calendar/").unwrap();
        assert_eq!(url.as_str(), "https://example.com/calendar/");
    }

    #[test]
    fn test_build_url_with_file() {
        let base = Url::parse("https://example.com/dav").unwrap();
        let url = build_url(&base, "calendar/event.ics").unwrap();
        assert_eq!(url.as_str(), "https://example.com/calendar/event.ics");
    }
}
