//! XML parsing utilities for DAV responses.

use quick_xml::events::Event;
use quick_xml::reader::Reader;

/// Parse a DAV PROPFIND response and extract resource information.
pub fn parse_propfind_response(xml: &str) -> Vec<DAVResource> {
    let mut resources = Vec::new();
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut current_resource: Option<DAVResource> = None;
    let mut current_element = String::new();
    let mut in_resourcetype = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                // Strip namespace prefix for easier matching (e.g., "d:href" -> "href")
                let name = name.split(':').last().unwrap_or(&name).to_string();

                // Check if this is a DAV:response element
                if name == "response" {
                    current_resource = Some(DAVResource::default());
                    in_resourcetype = false;
                } else if name == "resourcetype" {
                    in_resourcetype = true;
                }
                current_element = name;
            }
            Ok(Event::Empty(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let name = name.split(':').last().unwrap_or(&name).to_string();

                // Check if this is a DAV:response element
                if name == "response" {
                    current_resource = Some(DAVResource::default());
                } else if name == "resourcetype" {
                    in_resourcetype = true;
                } else if let Some(ref mut resource) = current_resource {
                    // Handle empty elements inside resourcetype
                    if in_resourcetype {
                        match name.as_str() {
                            "collection" => {
                                resource.is_collection = true;
                            }
                            "calendar" => {
                                resource.resource_type = Some("calendar".to_string());
                                resource.is_collection = true;
                            }
                            "addressbook" => {
                                resource.resource_type = Some("addressbook".to_string());
                                resource.is_collection = true;
                            }
                            _ => {}
                        }
                    }
                }
                current_element = name;
            }
            Ok(Event::Text(ref e)) => {
                if let Some(ref mut resource) = current_resource {
                    if let Ok(text) = e.unescape() {
                        let text = text.trim().to_string();
                        if !text.is_empty() {
                            parse_dav_text(resource, &current_element, &text, in_resourcetype);
                        }
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let name = name.split(':').last().unwrap_or(&name).to_string();

                if name == "response" {
                    if let Some(resource) = current_resource.take() {
                        if !resource.href.is_empty() {
                            resources.push(resource);
                        }
                    }
                } else if name == "resourcetype" {
                    in_resourcetype = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                eprintln!("XML parse error: {:?}", e);
                break;
            }
            _ => {}
        }
        buf.clear();
    }

    resources
}

/// Handle empty elements (like <collection/>) which indicate boolean properties.
#[allow(dead_code)]
fn parse_dav_empty_element(resource: &mut DAVResource, element: &str) {
    match element {
        "collection" => {
            resource.is_collection = true;
        }
        "calendar" => {
            resource.resource_type = Some("calendar".to_string());
            resource.is_collection = true;
        }
        "addressbook" => {
            resource.resource_type = Some("addressbook".to_string());
            resource.is_collection = true;
        }
        _ => {}
    }
}

/// Parse text content of DAV elements.
fn parse_dav_text(resource: &mut DAVResource, element: &str, text: &str, in_resourcetype: bool) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }

    // Strip namespace prefix
    let element = element.split(':').last().unwrap_or(element);

    // Handle nested elements inside resourcetype
    if in_resourcetype {
        match element {
            "collection" => {
                resource.is_collection = true;
                return;
            }
            "calendar" => {
                resource.resource_type = Some("calendar".to_string());
                resource.is_collection = true;
                return;
            }
            "addressbook" => {
                resource.resource_type = Some("addressbook".to_string());
                resource.is_collection = true;
                return;
            }
            _ => {}
        }
    }

    match element {
        "href" => {
            if resource.href.is_empty() {
                resource.href = text.to_string();
            }
        }
        "displayname" => {
            if resource.display_name.is_none() {
                resource.display_name = Some(text.to_string());
            }
        }
        "getetag" => {
            if resource.etag.is_none() {
                resource.etag = Some(text.trim_matches('"').to_string());
            }
        }
        "getcontenttype" => {
            if resource.content_type.is_none() {
                resource.content_type = Some(text.to_string());
            }
        }
        "getlastmodified" => {
            if resource.last_modified.is_none() {
                resource.last_modified = Some(text.to_string());
            }
        }
        "getcontentlength" => {
            if resource.content_length.is_none() {
                resource.content_length = text.parse().ok();
            }
        }
        "sync-token" => {
            resource.sync_token = Some(text.to_string());
        }
        "getctag" | "CTAG" => {
            resource.ctag = Some(text.to_string());
        }
        "collection" => {
            resource.is_collection = true;
        }
        "calendar" => {
            resource.resource_type = Some("calendar".to_string());
            resource.is_collection = true;
        }
        "addressbook" => {
            resource.resource_type = Some("addressbook".to_string());
            resource.is_collection = true;
        }
        _ => {}
    }
}

/// Build a PROPFIND request body.
pub fn build_propfind_request(_depth: &str, props: Option<&[&str]>) -> String {
    let props_xml = match props {
        Some(props) => props
            .iter()
            .map(|p| format!("<D:{} />", p))
            .collect::<Vec<_>>()
            .join("\n"),
        None => {
            // Default props to fetch
            r#"<D:displayname />
<D:resourcetype />
<D:getetag />
<D:getcontenttype />
<D:getcontentlength />
<D:getlastmodified />
<D:sync-token />"#
                .to_string()
        }
    };

    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:">
<D:prop>
{}
</D:prop>
</D:propfind>"#,
        props_xml
    )
}

/// Build a REPORT request body for sync-collection.
pub fn build_sync_request(sync_token: Option<&str>, limit: Option<usize>) -> String {
    let sync_token_xml = sync_token
        .map(|t| format!("<d:sync-token>{}</d:sync-token>", t))
        .unwrap_or_default();

    let limit_xml = limit
        .map(|l| format!("<d:limit><d:nresults>{}</d:nresults></d:limit>", l))
        .unwrap_or_default();

    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<D:sync-collection xmlns:D="DAV:">
{}
{}
<D:sync-level>1</D:sync-level>
<D:prop>
<D:displayname />
<D:resourcetype />
<D:getetag />
<D:getcontenttype />
</D:prop>
</D:sync-collection>"#,
        sync_token_xml, limit_xml
    )
}

/// Build a CALDAV calendar-query REPORT request body.
pub fn build_calendar_query(
    start: Option<&str>,
    end: Option<&str>,
    component: Option<&str>,
) -> String {
    let filter = match (start, end, component) {
        (Some(start), Some(end), comp) => {
            let comp_filter = match comp {
                Some(c) => format!(
                    r#"<C:comp-filter name="{}">
<C:time-range start="{}" end="{}"/>
</C:comp-filter>"#,
                    c, start, end
                ),
                None => format!(
                    r#"<C:comp-filter name="VCALENDAR">
<C:comp-filter name="VEVENT">
<C:time-range start="{}" end="{}"/>
</C:comp-filter>
</C:comp-filter>"#,
                    start, end
                ),
            };
            format!(
                r#"<C:filter>
{}
</C:filter>"#,
                comp_filter
            )
        }
        (None, None, comp) => {
            let comp_filter = match comp {
                Some(c) => format!(r#"<C:comp-filter name="{}" />"#, c),
                None => r#"<C:comp-filter name="VCALENDAR"><C:comp-filter name="VEVENT" /></C:comp-filter>"#.to_string(),
            };
            format!(
                r#"<C:filter>
{}
</C:filter>"#,
                comp_filter
            )
        }
        _ => String::new(),
    };

    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:D="DAV:">
<D:prop>
<D:getetag />
<C:calendar-data />
</D:prop>
{}
</C:calendar-query>"#,
        filter
    )
}

/// Build a CALDAV calendar-multiget REPORT request body.
pub fn build_calendar_multiget(object_urls: &[&str]) -> String {
    let hrefs = object_urls
        .iter()
        .map(|url| format!("<D:href>{}</D:href>", url))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-multiget xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:D="DAV:">
<D:prop>
<D:getetag />
<C:calendar-data />
</D:prop>
{}
</C:calendar-multiget>"#,
        hrefs
    )
}

/// Build a CARDDAV addressbook-query REPORT request body.
pub fn build_addressbook_query() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<AB:addressbook-query xmlns:AB="urn:ietf:params:xml:ns:carddav" xmlns:D="DAV:">
<D:prop>
<D:getetag />
<AB:address-data />
</D:prop>
<AB:filter>
<AB:prop-filter name="FN" />
</AB:filter>
</AB:addressbook-query>"#
    )
}

/// Build a CARDDAV addressbook-multiget REPORT request body.
pub fn build_addressbook_multiget(object_urls: &[&str]) -> String {
    let hrefs = object_urls
        .iter()
        .map(|url| format!("<D:href>{}</D:href>", url))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<AB:addressbook-multiget xmlns:AB="urn:ietf:params:xml:ns:carddav" xmlns:D="DAV:">
<D:prop>
<D:getetag />
<AB:address-data />
</D:prop>
{}
</AB:addressbook-multiget>"#,
        hrefs
    )
}

/// Build a CALDAV free-busy-query REPORT request body.
pub fn build_freebusy_query(start: &str, end: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<C:free-busy-query xmlns:C="urn:ietf:params:xml:ns:caldav">
<C:time-range start="{}" end="{}"/>
</C:free-busy-query>"#,
        start, end
    )
}

/// DAV resource representation from PROPFIND/RREPORT responses.
#[derive(Debug, Default, Clone)]
pub struct DAVResource {
    /// URL of the resource.
    pub href: String,
    /// Display name.
    pub display_name: Option<String>,
    /// Whether this is a collection.
    pub is_collection: bool,
    /// Resource type (calendar, addressbook, etc.).
    pub resource_type: Option<String>,
    /// ETag.
    pub etag: Option<String>,
    /// Content type.
    pub content_type: Option<String>,
    /// Content length.
    pub content_length: Option<u64>,
    /// Last modified date.
    pub last_modified: Option<String>,
    /// Sync token for change tracking.
    pub sync_token: Option<String>,
    /// Collection ctag (calendar-server).
    pub ctag: Option<String>,
    /// Calendar-specific: supported components (VEVENT, VTODO, etc.).
    pub components: Option<Vec<String>>,
    /// Calendar-specific: timezone.
    pub timezone: Option<String>,
    /// Calendar-specific: color.
    pub calendar_color: Option<String>,
    /// Calendar-specific: description.
    pub calendar_description: Option<String>,
    /// Supported reports.
    pub supported_reports: Option<Vec<String>>,
}

/// Serialize to XML.
pub fn to_xml(_element_name: &str, content: &str) -> String {
    content.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_propfind_request() {
        let request = build_propfind_request("1", None);
        assert!(request.contains("propfind"));
        assert!(request.contains("displayname"));
    }

    #[test]
    fn test_build_propfind_request_with_props() {
        let request = build_propfind_request("1", Some(&["displayname", "resourcetype"]));
        assert!(request.contains("displayname"));
        assert!(request.contains("resourcetype"));
    }

    #[test]
    fn test_build_sync_request() {
        let request = build_sync_request(Some("http://example.com/sync/123"), Some(100));
        assert!(request.contains("sync-collection"));
        assert!(request.contains("sync-token"));
        assert!(request.contains("limit"));
    }

    #[test]
    fn test_parse_propfind_response() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<multistatus xmlns:D="DAV:">
  <response>
    <href>/dav/</href>
    <displayname>Root</displayname>
    <resourcetype><collection/></resourcetype>
  </response>
  <response>
    <href>/dav/calendars/</href>
    <displayname>Calendars</displayname>
    <resourcetype><collection/></resourcetype>
  </response>
</multistatus>"#;

        let resources = parse_propfind_response(xml);
        assert_eq!(resources.len(), 2);
        assert_eq!(resources[0].href, "/dav/");
        assert_eq!(resources[0].display_name, Some("Root".to_string()));
        assert!(resources[0].is_collection);
        assert_eq!(resources[1].href, "/dav/calendars/");
    }

    #[test]
    fn test_parse_propfind_response_with_calendar() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<multistatus xmlns:D="DAV:">
  <response>
    <href>/dav/calendars/work/</href>
    <displayname>Work Calendar</displayname>
    <resourcetype>
      <collection/>
      <calendar xmlns="http://calendarserver.org/ns/"/>
    </resourcetype>
    <getetag>"abc123"</getetag>
  </response>
</multistatus>"#;

        let resources = parse_propfind_response(xml);
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0].href, "/dav/calendars/work/");
        assert_eq!(resources[0].display_name, Some("Work Calendar".to_string()));
        assert!(resources[0].is_collection);
    }

    #[test]
    fn test_parse_propfind_response_with_namespace_prefix() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/calendars/work/</d:href>
    <d:displayname>Work Calendar</d:displayname>
    <d:resourcetype>
      <d:collection/>
      <cal:calendar xmlns:cal="urn:ietf:params:xml:ns:caldav"/>
    </d:resourcetype>
    <d:getetag>"abc123"</d:getetag>
  </d:response>
</d:multistatus>"#;

        let resources = parse_propfind_response(xml);
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0].href, "/dav/calendars/work/");
        assert_eq!(resources[0].display_name, Some("Work Calendar".to_string()));
        assert!(resources[0].is_collection);
        assert_eq!(resources[0].resource_type, Some("calendar".to_string()));
        assert_eq!(resources[0].etag, Some("abc123".to_string()));
    }

    #[test]
    fn test_parse_propfind_response_with_sync_token() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response>
    <d:href>/dav/calendars/work/</d:href>
    <d:displayname>Work Calendar</d:displayname>
    <d:resourcetype>
      <d:collection/>
      <cal:calendar xmlns:cal="urn:ietf:params:xml:ns:caldav"/>
    </d:resourcetype>
    <d:sync-token>http://sabre.io/ns/sync/1</d:sync-token>
  </d:response>
</d:multistatus>"#;

        let resources = parse_propfind_response(xml);
        assert_eq!(resources.len(), 1);
        assert_eq!(
            resources[0].sync_token,
            Some("http://sabre.io/ns/sync/1".to_string())
        );
    }

    #[test]
    fn test_build_calendar_query() {
        let request =
            build_calendar_query(Some("20260220T000000Z"), Some("20260228T235959Z"), None);
        assert!(request.contains("calendar-query"));
        assert!(request.contains("filter"));
        assert!(request.contains("comp-filter"));
        assert!(request.contains("time-range"));
    }

    #[test]
    fn test_build_calendar_multiget() {
        let request = build_calendar_multiget(&["/cal/event1.ics", "/cal/event2.ics"]);
        assert!(request.contains("calendar-multiget"));
        assert!(request.contains("href"));
        assert!(request.contains("event1.ics"));
    }

    #[test]
    fn test_build_addressbook_query() {
        let request = build_addressbook_query();
        assert!(request.contains("addressbook-query"));
        assert!(request.contains("filter"));
    }

    #[test]
    fn test_build_addressbook_multiget() {
        let request = build_addressbook_multiget(&["/ab/contact1.vcf"]);
        assert!(request.contains("addressbook-multiget"));
        assert!(request.contains("contact1.vcf"));
    }

    #[test]
    fn test_build_freebusy_query() {
        let request = build_freebusy_query("20260220T000000Z", "20260228T235959Z");
        assert!(request.contains("free-busy-query"));
        assert!(request.contains("time-range"));
    }
}
