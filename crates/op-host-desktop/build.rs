//! Embeds the app icon and version details into the Windows executable.
//!
//! Explorer, the Start menu, the taskbar and shortcuts read both from the exe
//! itself, and the zip / Scoop builds ship nothing else to read them from.

const WINDOWS_ICON: &str = "assets/icon.ico";

/// ComCtl32 v6 is required for rfd custom message-dialog button labels
/// (`TaskDialogIndirect`). Windows loads v5 unless the exe manifest
/// requests Common-Controls 6.0.
const WINDOWS_MANIFEST: &str = r#"
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={WINDOWS_ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // FileVersion / ProductVersion default to the Cargo package version.
    // `set_icon` stores the icon under id 1, which `src/windows_icon.rs` loads.
    winresource::WindowsResource::new()
        .set_icon(WINDOWS_ICON)
        .set_manifest(WINDOWS_MANIFEST)
        .set("ProductName", "OP Studio")
        .set("FileDescription", "OP Studio")
        .set("OriginalFilename", "openpencil-desktop.exe")
        .compile()
        .expect("compile the Windows icon and version resources");
}
