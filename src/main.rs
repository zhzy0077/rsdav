//! rsdav - Example usage of the WebDAV/CALDAV/CARDDAV client library.

use rsdav::{DAVClient, DAVCredential};

fn main() {
    println!("rsdav - WebDAV/CALDAV/CARDDAV client library\n");

    // Example 1: Create a client with basic authentication
    println!("Example 1: Creating client with basic authentication");
    let client = DAVClient::new(
        "https://example.com/dav/",
        DAVCredential::basic("username", "password"),
    );
    match client {
        Ok(_c) => println!("  Client created successfully"),
        Err(e) => println!("  Error: {}", e),
    }

    // Example 2: Create a client with bearer token
    println!("\nExample 2: Creating client with bearer token");
    let client = DAVClient::new(
        "https://example.com/dav/",
        DAVCredential::bearer("my-oauth-token"),
    );
    match client {
        Ok(_c) => println!("  Client created successfully"),
        Err(e) => println!("  Error: {}", e),
    }

    // Example 3: Create an anonymous client
    println!("\nExample 3: Creating anonymous client");
    let client = DAVClient::new(
        "https://example.com/dav/",
        DAVCredential::anonymous(),
    );
    match client {
        Ok(_c) => println!("  Client created successfully"),
        Err(e) => println!("  Error: {}", e),
    }

    println!("\nTo use with a real DAV server, provide the server URL and credentials.");
}
