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
        kuducash_api::security::CONTENT_SECURITY_POLICY
    );
    assert_eq!(conf["app"]["withGlobalTauri"], false);
    assert_eq!(conf["build"]["frontendDist"], "../../ui/dist");
}

#[test]
fn capability_windows_are_main_and_book_windows() {
    // The permissions themselves are pinned in tests/capabilities.rs (plan decision 15).
    let cap = read("capabilities/default.json");
    assert_eq!(cap["windows"], serde_json::json!(["main", "book-*"]));
}

#[test]
fn config_registers_kuducash_file_association() {
    let conf = read("tauri.conf.json");
    assert_eq!(
        conf["bundle"]["fileAssociations"],
        serde_json::json!([{ "ext": ["kuducash"], "name": "KuduCash book", "role": "Editor" }])
    );
}
