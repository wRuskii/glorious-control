//! Embeds the icon and the manifest in the executable. The resource file is written here
//! byte by byte, so no resource compiler or extra crate is needed.

#[path = "src/platform/icon.rs"]
#[allow(dead_code)]
mod icon;

use std::{env, fs, path::Path};

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_MANIFEST: u16 = 24;

/// Runs with the user's own rights, and draws at the real resolution of the screen.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/platform/icon.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    let mut file = Vec::new();
    resource(&mut file, 0, 0, &[]);
    // Header of the group: reserved, type 1 (icon), count.
    let sizes = [16, 24, 32, 48, 64];
    let mut group = [0, 1, sizes.len() as u16].map(u16::to_le_bytes).concat();
    for (id, size) in (1..).zip(sizes) {
        let image = icon::to_resource(&icon::draw(size, icon::Look::App));
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(u16::to_le_bytes(id));
        resource(&mut file, RT_ICON, id, &image);
    }
    resource(&mut file, RT_GROUP_ICON, 1, &group);
    resource(&mut file, RT_MANIFEST, 1, MANIFEST.as_bytes());

    let path = Path::new(&env::var_os("OUT_DIR").expect("set by cargo")).join("app.res");
    fs::write(&path, file).expect("the build directory is writable");
    println!("cargo::rustc-link-arg-bins={}", path.display());
    // A hash of the contents instead of the time of the build, so that builds can be compared.
    println!("cargo::rustc-link-arg-bins=/Brepro");
}

/// Appends one entry of a `.res` file.
fn resource(file: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const HEADER_LEN: u32 = 32;
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(HEADER_LEN.to_le_bytes());
    // The type and the name are numbers, which 0xFFFF announces.
    for word in [0xFFFF, kind, 0xFFFF, id] {
        file.extend(u16::to_le_bytes(word));
    }
    file.extend([0; 16]);
    file.extend(data);
    file.resize(file.len().next_multiple_of(4), 0);
}
