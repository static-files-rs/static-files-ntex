# static-files-ntex

Ntex responder for embedding `static-files` resources.

## Usage

```toml
[dependencies]
ntex = "4.13"
static-files = "0.3.1"
static-files-ntex = "4.13"

[build-dependencies]
static-files = "0.3.1"
```

```rust, ignore
use ntex::web::{self, App};
use static_files_ntex::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

let files = ResourceFiles::new("/", generate());
let app = App::default().service(
    web::resource("/{path:.*}").to(move || {
        let files = files.clone();
        async move { files }
    }),
);
```

## Version compatibility

- Crate version tracks the `ntex` line (`4.13.x` for `ntex` `4.13.x`).
- `static-files` API lines are separate Cargo features: default `static-files-03`, optional legacy `static-files-02`.
- Adding a new `static-files` compatibility line is an additive feature; changing the default or removing a line is a breaking version change.
- Supports `do_not_resolve_defaults()`, `resolve_not_found_to(...)`, and `resolve_not_found_to_root()` with ETag/conditional request handling.
