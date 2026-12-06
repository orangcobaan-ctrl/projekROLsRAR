use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::archive;

// definisi rute web aplikasi
pub fn routes(route: &mut Router) {
    route.get("/", archive::index);

    route
        .post("/compress", archive::compress)
        .middleware(LimitUploads::megabytes(51200))
        .middleware(Throttle::per_minute(20).bucket("archive"));

    route
        .post("/inspect", archive::inspect)
        .middleware(LimitUploads::megabytes(51200))
        .middleware(Throttle::per_minute(30).bucket("archive"));

    route
        .post("/extract", archive::extract)
        .middleware(LimitUploads::megabytes(51200))
        .middleware(Throttle::per_minute(30).bucket("archive"));

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
