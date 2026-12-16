use ntex::{
    web::{self, App, HttpServer},
    SharedCfg,
};
use static_files_ntex::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[ntex::main]
async fn main() -> std::io::Result<()> {
    let bind = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let files = ResourceFiles::new("/", generate()).resolve_not_found_to_root();
    println!("Listening on http://{bind}");
    HttpServer::new(async move |_| {
        let files = files.clone();
        App::default().service(web::resource("/{path:.*}").to(move || {
            let files = files.clone();
            async move { files }
        }))
    })
    .bind(bind, SharedCfg::new("static-files-demo"))?
    .run()
    .await
}
