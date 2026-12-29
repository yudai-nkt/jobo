//! `jobo build`, run as a process (plan 6a, Task 7).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use jobo_bytecode::Bytecode;
use jobo_device::{Capacity, Descriptor};

const APP: u32 = 0x27000;
const REGION: u32 = 0xDD000;
const FAMILY: u32 = 0xADA5_2840;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn nape() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/programs/nape.jobo"),
    )
    .unwrap()
}

/// A fresh directory for one test.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("jobo-build-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn generous() -> Capacity {
    Capacity {
        words: 1 << 14,
        activations: 64,
        claims: 256,
        deferred: 128,
        scoped: 128,
        slots: 64,
        layouts: 512,
        keys: 64,
        encoders: 8,
        held: 1024,
        backlog: 1024,
        depth: 128,
    }
}

fn descriptor(capacity: Capacity) -> Descriptor {
    Descriptor {
        mcu: 1,
        bootloader: 1,
        app_address: APP,
        bytecode_address: REGION,
        bytecode_len: 0x10000,
        capacity,
    }
}

/// A fake engine binary: filler, the descriptor's words at 0x400, more
/// filler.
fn engine(d: Option<Descriptor>) -> Vec<u8> {
    let mut bin = vec![0xAA; 0x400];
    if let Some(d) = d {
        bin.extend(d.to_words().iter().flat_map(|w| w.to_le_bytes()));
    }
    bin.extend([0x55; 300]);
    bin
}

/// Writes `program` and `engine` into `d`, runs `jobo build`, and gives
/// its output and the UF2 path.
fn build(d: &Path, program: &str, engine: &[u8]) -> (Output, PathBuf) {
    let src = d.join("prog.jobo");
    let bin = d.join("engine.bin");
    let out = d.join("prog.uf2");
    std::fs::write(&src, program).unwrap();
    std::fs::write(&bin, engine).unwrap();
    let std_dir = repo_root().join("std");
    let o = Command::new(env!("CARGO_BIN_EXE_jobo"))
        .args([
            "build",
            src.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--engine",
            bin.to_str().unwrap(),
            "--std",
            std_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    (o, out)
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
}

#[test]
fn builds_a_uf2() {
    let d = dir("ok");
    let eng = engine(Some(descriptor(generous())));
    let (o, out) = build(&d, &nape(), &eng);
    assert!(o.status.success(), "{}", stderr(&o));
    let uf2 = std::fs::read(out).unwrap();
    assert_eq!(uf2.len() % 512, 0);
    let blocks: Vec<&[u8]> = uf2.chunks(512).collect();
    let mut app = Vec::new();
    let mut region = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        assert_eq!(word(b, 0), 0x0A32_4655);
        assert_eq!(word(b, 1), 0x9E5D_5157);
        assert_eq!(word(b, 2) & 0x2000, 0x2000);
        assert_eq!(word(b, 4), 256);
        assert_eq!(word(b, 5) as usize, i);
        assert_eq!(word(b, 6) as usize, blocks.len());
        assert_eq!(word(b, 7), FAMILY);
        assert_eq!(word(b, 127), 0x0AB1_6F30);
        let addr = word(b, 3);
        let payload = &b[32..32 + 256];
        if addr >= REGION {
            assert_eq!(addr, REGION + region.len() as u32);
            region.extend_from_slice(payload);
        } else {
            assert_eq!(addr, APP + app.len() as u32);
            app.extend_from_slice(payload);
        }
    }
    assert_eq!(&app[..eng.len()], &eng[..]);
    let code = Bytecode::in_region(&region).unwrap();
    assert_eq!(code.target(), (1, 1));
}

#[test]
fn a_program_with_errors_writes_nothing() {
    let d = dir("errors");
    let (o, out) = build(
        &d,
        &nape().replace("K5 => F;", "K5 => Nope;"),
        &engine(Some(descriptor(generous()))),
    );
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("error["), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn a_device_limit_writes_nothing() {
    let d = dir("matrix");
    let program = nape().replace(
        "  keys {\n    K0 = direct(D0, active: Low); K1 = direct(D1, active: Low); K2 = direct(D2, active: Low);\n    K3 = direct(D3, active: Low); K4 = direct(D4, active: Low); K5 = direct(D5, active: Low);\n  };",
        "  matrix M = matrix(rows: [D0, D1], cols: [D2, D3, D4], diodes: RowToCol);\n  keys {\n    K0 = M(D0, D2); K1 = M(D0, D3); K2 = M(D0, D4);\n    K3 = M(D1, D2); K4 = M(D1, D3); K5 = M(D1, D4);\n  };",
    );
    assert_ne!(program, nape());
    let (o, out) = build(&d, &program, &engine(Some(descriptor(generous()))));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("device_cannot"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn a_short_pool_is_named() {
    let d = dir("short");
    let mut c = generous();
    c.claims = 1;
    let (o, out) = build(&d, &nape(), &engine(Some(descriptor(c))));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let e = stderr(&o);
    assert!(e.contains("claims") && e.contains("has 1"), "{e}");
    assert!(!out.exists());
}

#[test]
fn a_deep_program_is_short_of_nesting_levels() {
    let d = dir("depth");
    let mut c = generous();
    c.depth = 5;
    let (o, out) = build(&d, &nape(), &engine(Some(descriptor(c))));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    let e = stderr(&o);
    assert!(
        e.contains("nesting levels") && e.contains("needs 6") && e.contains("has 5"),
        "{e}"
    );
    assert!(!out.exists());
}

#[test]
fn engine_without_descriptor() {
    let d = dir("nodesc");
    let (o, out) = build(&d, &nape(), &engine(None));
    assert!(!o.status.success());
    assert!(stderr(&o).contains("descriptor"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn engine_for_another_pair() {
    let d = dir("pair");
    let mut desc = descriptor(generous());
    desc.bootloader = 7;
    let (o, out) = build(&d, &nape(), &engine(Some(desc)));
    assert!(!o.status.success());
    let e = stderr(&o);
    assert!(
        e.contains("the engine is for nRF52840 with bootloader 7, but the program is for nRF52840 with bootloader adafruit_nrf52"),
        "{e}"
    );
    assert!(!out.exists());
}

#[test]
fn a_bytecode_too_large_for_its_region() {
    let d = dir("region");
    let mut desc = descriptor(generous());
    desc.bytecode_len = 16;
    let (o, out) = build(&d, &nape(), &engine(Some(desc)));
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert!(stderr(&o).contains("region"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn an_engine_that_runs_into_the_bytecode_region() {
    let d = dir("overlap");
    let mut desc = descriptor(generous());
    desc.bytecode_address = APP + 0x200;
    let (o, out) = build(&d, &nape(), &engine(Some(desc)));
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(stderr(&o).contains("region"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn an_engine_past_the_end_of_memory() {
    let d = dir("wrap");
    let mut desc = descriptor(generous());
    desc.app_address = 0xFFFF_FF00;
    let (o, out) = build(&d, &nape(), &engine(Some(desc)));
    assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
    assert!(!out.exists());
}
