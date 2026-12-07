//! The shell's configuration (NFR-SECURITY 6).

use serde_json::Value;

fn read(path: &str) -> Value {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/").to_owned() + path)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn nfr_security_csp_matches_the_server() {
    let conf = read("tauri.conf.json");
    assert_eq!(
        conf["app"]["security"]["csp"],
        ocash_api::security::CONTENT_SECURITY_POLICY
    );
    assert_eq!(conf["app"]["withGlobalTauri"], false);
    assert_eq!(conf["build"]["frontendDist"], "../../ui/dist");
}

#[test]
fn the_capability_applies_to_the_main_window_only() {
    // The permissions themselves are pinned in tests/capabilities.rs (plan decision 15).
    let cap = read("capabilities/default.json");
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
}
