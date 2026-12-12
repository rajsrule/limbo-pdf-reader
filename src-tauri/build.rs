fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The installer keeps the historical product name for in-place upgrades.
        // Only the embedded Windows executable resource gets the descriptive name.
        let mut config = std::env::var("TAURI_CONFIG")
            .ok()
            .map(|value| {
                serde_json::from_str::<serde_json::Value>(&value).expect("valid Tauri build config")
            })
            .unwrap_or_else(|| serde_json::json!({}));
        config["productName"] = "Limbo Document Reader".into();
        std::env::set_var("TAURI_CONFIG", config.to_string());
    }
    let manifest = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
      <assemblyIdentity type="win32" name="io.github.rajsrule.limbo" version="1.0.0.0" />
      <description>Limbo Document Reader</description>
      <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
        <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false" /></requestedPrivileges></security>
      </trustInfo>
      <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*" />
      </dependentAssembly></dependency>
    </assembly>"#;
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(manifest)),
    )
    .expect("failed to prepare Limbo resources");
}
