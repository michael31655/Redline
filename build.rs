use std::{env, fs, path::PathBuf, process::Command};

fn resource(output: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    output.extend((data.len() as u32).to_le_bytes());
    output.extend(32_u32.to_le_bytes());
    for value in [u16::MAX, kind, u16::MAX, id] {
        output.extend(value.to_le_bytes());
    }
    output.extend([0; 16]);
    output.extend(data);
    output.resize(output.len().next_multiple_of(4), 0);
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/Oxanium-OFL.txt");
    println!("cargo:rerun-if-changed=assets/SpaceGrotesk-OFL.txt");
    println!("cargo:rerun-if-changed=assets/AutoEq-MIT.txt");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let icon = include_bytes!("assets/app.ico");
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut resources = Vec::new();
    let mut sizes = Vec::new();
    let mut group = icon[..6].to_vec();
    resource(&mut resources, 0, 0, &[]);
    for index in 0..usize::from(count) {
        let start = 6 + 16 * index;
        let entry = &icon[start..start + 16];
        let length =
            u32::from_le_bytes(entry[8..12].try_into().expect("icon frame length")) as usize;
        let offset =
            u32::from_le_bytes(entry[12..16].try_into().expect("icon frame offset")) as usize;
        let id = index as u16 + 1;
        resource(&mut resources, 3, id, &icon[offset..offset + length]);
        // LR_SHARED caches by name, so each size needs its own resource name.
        let mut exact = vec![0, 0, 1, 0, 1, 0];
        exact.extend(&entry[..12]);
        exact.extend(id.to_le_bytes());
        // A zero ICO dimension encodes 256 pixels.
        let size = if entry[0] == 0 { 256 } else { u16::from(entry[0]) };
        assert!(entry[0] == entry[1] && !sizes.contains(&size));
        sizes.push(size);
        resource(&mut resources, 14, 200 + size, &exact);
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    resource(&mut resources, 14, 101, &group);
    resource(
        &mut resources,
        10,
        102,
        include_bytes!("assets/Oxanium-OFL.txt"),
    );
    resource(
        &mut resources,
        10,
        103,
        include_bytes!("assets/SpaceGrotesk-OFL.txt"),
    );
    resource(&mut resources, 10, 104, include_bytes!("assets/AutoEq-MIT.txt"));
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    fs::write(out.join("icon_sizes.rs"), format!("{sizes:?}")).expect("icon size table");
    for source in ["src/eq_apo.rs", "src/eq_dsp.rs", "src/eq_parametric.rs", "src/eq_shared.rs"] {
        println!("cargo:rerun-if-changed={source}");
    }
    let target = env::var("TARGET").expect("Windows target");
    let effect = out.join("RedlineHeadsetEq.dll");
    let mut compiler = Command::new(env::var_os("RUSTC").expect("Rust compiler"));
    compiler
        .args(["--edition=2021", "--crate-name=redline_headset_eq", "--crate-type=cdylib", "--target"])
        .arg(&target)
        .args(["-C", "opt-level=s", "-C", "panic=abort", "-C", "strip=symbols"])
        .arg("src/eq_apo.rs").arg("-o").arg(&effect);
    let linker = format!("CARGO_TARGET_{}_LINKER", target.replace('-', "_").to_ascii_uppercase());
    println!("cargo:rerun-if-env-changed={linker}");
    if let Ok(linker) = env::var(linker) {
        compiler.arg("-C").arg(format!("linker={linker}"));
    }
    assert!(compiler.status().expect("compile the Redline audio effect").success(),
        "Could not compile the Redline audio effect");
    println!("cargo:rustc-env=REDLINE_EQ_DLL={}", effect.display());
    let resource_file = out.join("app-icon.res");
    fs::write(&resource_file, resources).expect("write app icon resource");

    let output = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        resource_file
    } else {
        let output = out.join("app-icon.o");
        let status = Command::new("windres.exe")
            .args(["-J", "res", "-O", "coff", "-i"])
            .arg(&resource_file)
            .arg("-o")
            .arg(&output)
            .status()
            .expect("Windows resource compiler");
        assert!(status.success(), "Could not compile the application icon");
        output
    };
    println!("cargo:rustc-link-arg={}", output.display());
}
