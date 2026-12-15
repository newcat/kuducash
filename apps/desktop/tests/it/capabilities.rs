//! The main window's capability (NFR-SECURITY 6; plan decision 15): the API command and the
//! window calls the shell makes (title, close confirmation, zoom), nothing more.

#[test]
fn the_capability_grants_only_the_api_and_the_window_calls_the_shell_needs() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("../../capabilities/default.json")).unwrap();
    let mut perms: Vec<&str> = v["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    perms.sort_unstable();
    assert_eq!(
        perms,
        [
            "allow-api",
            "core:event:allow-listen",
            "core:event:allow-unlisten",
            "core:webview:allow-set-webview-zoom",
            "core:window:allow-destroy",
            "core:window:allow-set-title",
        ]
    );
    assert_eq!(v["windows"], serde_json::json!(["main", "book-*"]));
}
