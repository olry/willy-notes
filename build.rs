//! Puts the icon in the program, and asks Windows for its current control
//! style. Without the second one, buttons would look like Windows 95.

const MANIFEST: &str = r#"
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

/**
 * Runs before every build.
 */
fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=willy.ico");
    winresource::WindowsResource::new()
        .set_icon("willy.ico")
        .set_manifest(MANIFEST)
        .set("ProductName", "Willy Notes")
        .set("FileDescription", "Willy Notes")
        .compile()
}
