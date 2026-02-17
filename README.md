# rsdav

A Rust library for WebDAV client operations.

## Features

- WebDAV client implementation
- HTTP/HTTPS support with rustls
- XML parsing for WebDAV responses

## Usage

```rust
use rsdav::Client;

let client = Client::new("https://example.com/webdav/");
```

## License

MIT
