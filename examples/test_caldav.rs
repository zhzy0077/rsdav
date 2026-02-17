use rsdav::{DAVClient, DAVCredential};

#[tokio::main]
async fn main() {
    let url = "https://cal.zhzy.asia/dav.php/calendars/test@test.com/";
    let client = DAVClient::new(url, DAVCredential::basic("test@test.com", "test")).unwrap();
    
    println!("Getting calendars from URL: {}", url);
    match client.get_calendars_from_url(url, None).await {
        Ok(calendars) => {
            println!("Found {} calendars", calendars.len());
            for cal in &calendars {
                println!("  - {} at {}", cal.display_name.as_deref().unwrap_or("unnamed"), cal.url);
            }
            
            // Try getting events from the default calendar using FULL URL
            let base = client.base_url();
            let full_url = base.join("/dav.php/calendars/test@test.com/default/").unwrap();
            println!("\nGetting events from full URL: {}", full_url);
            match client.get_calendar_events(full_url.as_str()).await {
                Ok(events) => {
                    println!("Found {} events", events.len());
                    for event in &events {
                        println!("  - {} ({})", event.url.as_deref().unwrap_or("unknown"), event.etag.as_deref().unwrap_or("no-etag"));
                    }
                }
                Err(e) => {
                    println!("Error getting events: {}", e);
                }
            }
        }
        Err(e) => {
            println!("Error getting calendars: {}", e);
        }
    }
}
