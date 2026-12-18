//! `GET /api/version`: Core's version and the protocol versions it serves,
//! answered in every mode, and the same numbers in the OpenAPI document.

use serde_json::{Value, json};
use shadows_core::testing::acp;

#[path = "fixtures/app.rs"]
mod app;

use app::{call, test_app};

#[tokio::test]
async fn the_version_route_answers_without_a_desktop_runtime() {
    let app = test_app().await;
    let (status, version) = call(&app, "GET", "/api/version", None).await;
    assert_eq!(status, 200, "{version}");
    assert_eq!(version["product"], "shadows");
    assert_eq!(version["core"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        version["protocols"],
        json!({
            "api": [1],
            "events": [1],
            "streams": [1],
            "entry_pages": [1],
            "external_wait": [1],
        })
    );
    let (runtime, _) = call(&app, "GET", "/api/runtime", None).await;
    assert_eq!(
        runtime, 404,
        "the runtime route needs a desktop; the version does not"
    );
    app::shut_down_app(app).await;
}

#[tokio::test]
async fn the_openapi_document_names_the_routes_protocols() {
    let app = test_app().await;
    let (_, version) = call(&app, "GET", "/api/version", None).await;
    let document: Value = serde_json::from_str(&shadows_http::openapi_document()).unwrap();
    let announced = &document["info"]["x-shadows-protocols"];
    for name in ["api", "events", "streams", "entry_pages", "external_wait"] {
        assert_eq!(announced[name], version["protocols"][name][0], "{name}");
    }
    app::shut_down_app(app).await;
}
