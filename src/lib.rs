//! [`ntex`] responder for [`static-files`](https://docs.rs/static-files/0.3.3/static_files/) embedded resources.
//!
//! Mount the responder on a catch-all resource:
//!
//! ```rust, ignore
//! use static_files_ntex::ResourceFiles;
//!
//! include!(concat!(env!("OUT_DIR"), "/generated.rs"));
//!
//! let files = ResourceFiles::new("/", generate());
//! let app = ntex::web::App::default().service(
//!     ntex::web::resource("/{path:.*}").to(move || {
//!         let files = files.clone();
//!         async move { files }
//!     }),
//! );
//! ```
//!
//! # Compatibility
//!
//! Incompatible `static-files` releases are supported through additive Cargo
//! features (`static-files-02`, `static-files-03`, ...). The crate version
//! tracks the supported [`ntex`] major/minor line.

mod compat;

use std::sync::Arc;

use ntex::{
    http::{header, Method, StatusCode},
    web::{HttpRequest, Responder, State},
};

pub use compat::{
    decide_response, if_match_matches, if_none_match_matches, normalize_path, resolve_resource,
    DefaultResourceFiles, PathError, ResourceFile, ResourceFilesCollection, ResponseDecision,
    INDEX_HTML, METHOD_NOT_ALLOWED_BODY, NOT_FOUND_BODY,
};

/// [`ntex`] responder serving embedded static resources.
pub struct ResourceFiles<C = DefaultResourceFiles> {
    path: String,
    files: Arc<C>,
    resolve_defaults: bool,
    not_found_resolves_to: Option<String>,
}

impl<C> Clone for ResourceFiles<C> {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            files: Arc::clone(&self.files),
            resolve_defaults: self.resolve_defaults,
            not_found_resolves_to: self.not_found_resolves_to.clone(),
        }
    }
}

impl<C> ResourceFiles<C> {
    /// Creates a responder mounted at `path` (for example `/` or `/static`).
    #[must_use]
    pub fn new(path: &str, files: C) -> Self {
        Self {
            path: path.trim_end_matches('/').to_string(),
            files: Arc::new(files),
            resolve_defaults: true,
            not_found_resolves_to: None,
        }
    }

    /// Disables resolving `.../` to `.../index.html`.
    #[must_use]
    pub fn do_not_resolve_defaults(mut self) -> Self {
        self.resolve_defaults = false;
        self
    }

    /// Resolves missing resources to `path`.
    #[must_use]
    pub fn resolve_not_found_to<S: Into<String>>(mut self, path: S) -> Self {
        self.not_found_resolves_to = Some(path.into());
        self
    }

    /// Resolves missing resources to `index.html`.
    #[must_use]
    pub fn resolve_not_found_to_root(self) -> Self {
        self.resolve_not_found_to(INDEX_HTML)
    }
}

impl<C> ResourceFiles<C>
where
    C: ResourceFilesCollection,
{
    fn relative_path<'a>(&self, request_path: &'a str) -> Option<&'a str> {
        if self.path.is_empty() {
            return Some(request_path);
        }
        if request_path == self.path {
            return Some("/");
        }
        let rest = request_path.strip_prefix(&self.path)?;
        rest.starts_with('/').then_some(rest)
    }

    fn handle(&self, req: &HttpRequest) -> ntex::http::Response {
        let head = *req.method() == Method::HEAD;
        if *req.method() != Method::GET && !head {
            return build_response(
                StatusCode::METHOD_NOT_ALLOWED,
                if head { &[] } else { METHOD_NOT_ALLOWED_BODY },
                Some("text/plain"),
                None,
                Some(("allow", "GET, HEAD")),
            );
        }

        let Some(request_path) = self.relative_path(req.path()) else {
            return not_found(head);
        };
        let if_match = req
            .headers()
            .get(header::IF_MATCH)
            .and_then(|value| value.to_str().ok());
        let if_none_match = req
            .headers()
            .get(header::IF_NONE_MATCH)
            .and_then(|value| value.to_str().ok());

        match resolve_resource(
            self.files.as_ref(),
            request_path,
            self.resolve_defaults,
            self.not_found_resolves_to.as_deref(),
        ) {
            Ok(Some(resource)) => {
                let decision = decide_response(resource, if_match, if_none_match);
                let body = if head { &[] } else { decision.body };
                let status = StatusCode::from_u16(decision.status).unwrap_or(StatusCode::OK);
                build_response(
                    status,
                    body,
                    Some(decision.content_type),
                    Some(decision.etag.as_str()),
                    None,
                )
            }
            Ok(None) => not_found(head),
            Err(_) => build_response(
                StatusCode::BAD_REQUEST,
                if head { &[] } else { b"Bad request" },
                Some("text/plain"),
                None,
                None,
            ),
        }
    }
}

fn not_found(head: bool) -> ntex::http::Response {
    build_response(
        StatusCode::NOT_FOUND,
        if head { &[] } else { NOT_FOUND_BODY },
        Some("text/plain"),
        None,
        None,
    )
}

fn build_response(
    status: StatusCode,
    body: &'static [u8],
    content_type: Option<&str>,
    etag: Option<&str>,
    extra_header: Option<(&'static str, &'static str)>,
) -> ntex::http::Response {
    let mut builder = ntex::http::Response::builder(status);
    if let Some(content_type) = content_type {
        builder.content_type(content_type);
    }
    if let Some(etag) = etag {
        builder.set_header(header::ETAG, etag);
    }
    if let Some((name, value)) = extra_header {
        builder.set_header(name, value);
    }
    builder.body(body)
}

impl<St, C> Responder<St> for ResourceFiles<C>
where
    St: State,
    C: ResourceFilesCollection + Send + Sync + 'static,
{
    async fn respond_to(self, _state: &St, req: &HttpRequest) -> ntex::http::Response {
        self.handle(req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ntex::web::{self, test, App};

    #[cfg(all(feature = "static-files-02", not(feature = "static-files-03")))]
    use static_files_02::Resource;
    #[cfg(feature = "static-files-03")]
    use static_files_03::Resource;

    fn files() -> DefaultResourceFiles {
        let mut files = DefaultResourceFiles::new();
        files.insert(
            "index.html",
            Resource {
                data: b"<h1>Hello</h1>",
                modified: 7,
                mime_type: "text/html",
            },
        );
        files
    }

    #[ntex::test]
    async fn serves_root_and_rejects_methods() {
        let resource_files = ResourceFiles::new("/", files());
        let mut app = test::init_service(App::default().service(web::resource("/{path:.*}").to(
            move || {
                let resource_files = resource_files.clone();
                async move { resource_files }
            },
        )))
        .await;

        let request = test::TestRequest::get().uri("/").to_request();
        let response = test::call_service(&mut app, request).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html"
        );
        assert_eq!(response.headers().get(header::ETAG).unwrap(), "\"e:7\"");

        let post = test::TestRequest::post().uri("/").to_request();
        let post = test::call_service(&mut app, post).await;
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);
    }
}
