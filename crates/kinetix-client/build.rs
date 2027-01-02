// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Gives the program of Windows its icon and its name.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/icon/kinetix.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("../../packaging/icon/kinetix.ico")
        .set("ProductName", "Kinetix")
        .set("FileDescription", "Kinetix")
        .set("LegalCopyright", "Copyright (C) 2026 Lucas Giovanni, GPL-3.0-only")
        .compile()?;
    Ok(())
}
