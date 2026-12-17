# static-files-ntex

[Ntex](https://docs.rs/ntex/4.13/ntex/) responder integration for embedding and serving [`static-files`](https://docs.rs/static-files/0.3.3/static_files/) resources.

## Features

- Compile-time embedded resources via `static-files` and `build.rs`.
- Implements [`ntex::web::Responder`](https://docs.rs/ntex/4.13/ntex/web/trait.Responder.html) for direct use in `web::resource` handlers.
- ETag/conditional request handling, `GET`/`HEAD`, index resolution, and SPA fallback.
- Explicit `static-files` 0.2/0.3 compatibility features.

## Installation

```toml
[dependencies]
ntex = { version = "4.13", features = ["tokio"] }
static-files = "0.3.3"
static-files-ntex = "4.13"

[build-dependencies]
static-files = "0.3.3"
```

Legacy compatibility selection:

```toml
static-files-ntex = { version = "4.13", default-features = false, features = ["static-files-02"] }
```

## Quick start

Add `build.rs`:

```rust, no_run
use static_files::resource_dir;

fn main() -> std::io::Result<()> {
    resource_dir("./static").build()
}
```

Serve resources from `src/main.rs`:

```rust, ignore
use ntex::{
    web::{self, App, HttpServer},
    SharedCfg,
};
use static_files_ntex::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[ntex::main]
async fn main() -> std::io::Result<()> {
    let files = ResourceFiles::new("/", generate()).resolve_not_found_to_root();
    HttpServer::new(async move |_| {
        let files = files.clone();
        App::default().service(web::resource("/{path:.*}").to(move || {
            let files = files.clone();
            async move { files }
        }))
    })
    .bind("127.0.0.1:8080", SharedCfg::new("static-files-demo"))?
    .run()
    .await
}
```

## Runnable example

A complete runnable project is in [`examples/demo`](https://github.com/kilork/static-files-ntex/tree/main/examples/demo):

```bash
cd examples/demo
cargo run
```

The demo listens on `http://127.0.0.1:8080` (override with `BIND`):

```bash
curl -i http://127.0.0.1:8080/
curl -i http://127.0.0.1:8080/app.js
curl -i http://127.0.0.1:8080/missing-page   # SPA fallback
curl -i -X POST http://127.0.0.1:8080/       # 405 Method Not Allowed
```

## Configuration and behavior

- `ResourceFiles::new(path, generate())` mounts embedded resources at `path`.
- `.do_not_resolve_defaults()` disables directory-to-`index.html` resolution.
- `.resolve_not_found_to("app.html")` or `.resolve_not_found_to_root()` configures SPA fallback.
- Responses include `ETag` and `Content-Type`; conditional requests return `304`/`412`.
- Unsupported methods return `405` with `Allow: GET, HEAD`; malformed paths return `400`.

## Version compatibility

- Crate version tracks the [`ntex`](https://docs.rs/ntex/4.13/ntex/) line (`4.13.x` for [`ntex`](https://docs.rs/ntex/4.13/ntex/) `4.13.x`).
- Default feature: `static-files-03`; optional legacy feature: `static-files-02`.
- Incompatible `static-files` API lines are additive features; changing the default or removing a line is a breaking version change.

## License

Dual-licensed under `MIT` or the [Unlicense](http://unlicense.org/).
