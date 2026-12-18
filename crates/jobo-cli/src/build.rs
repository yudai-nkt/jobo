//! `jobo build`: a UF2 file of the prebuilt engine and the program's
//! bytecode (milestone 4 design, §5.6; `docs/implementation/engine.md`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use jobo_bytecode::{Bytecode, Layout};
use jobo_device::{Descriptor, DescriptorError, Pool, need};

use crate::check::{Positions, StdDir, report};
use crate::uf2;

/// The nRF52840's UF2 family ID.
const NRF52840_FAMILY: u32 = 0xADA5_2840;

/// `jobo build`'s arguments.
pub struct Args {
    pub file: String,
    pub out: Option<PathBuf>,
    pub engine: Option<PathBuf>,
    pub std_dir: Option<PathBuf>,
}

/// Parses what follows `build`: the file, then `-o OUT`, `--engine
/// PATH` and `--std DIR` in any order.
pub fn parse(rest: &[String]) -> Option<Args> {
    let (file, mut opts) = rest.split_first()?;
    let mut args = Args {
        file: file.clone(),
        out: None,
        engine: None,
        std_dir: None,
    };
    while let [flag, value, more @ ..] = opts {
        let slot = match flag.as_str() {
            "-o" => &mut args.out,
            "--engine" => &mut args.engine,
            "--std" => &mut args.std_dir,
            _ => return None,
        };
        if slot.replace(PathBuf::from(value)).is_some() {
            return None;
        }
        opts = more;
    }
    opts.is_empty().then_some(args)
}

/// Where the engine is built in this repository (design §5.6).
fn default_engine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../engine/target/thumbv7em-none-eabihf/release/jobo-engine.bin")
}

fn pool_name(p: Pool) -> &'static str {
    match p {
        Pool::Words => "words",
        Pool::Activations => "activations",
        Pool::Claims => "claims",
        Pool::Deferred => "deferred-event slots",
        Pool::Scoped => "scoped-write slots",
        Pool::Slots => "interpreter slots",
        Pool::Layouts => "type layouts",
        Pool::Keys => "keys",
        Pool::Encoders => "encoders",
        Pool::Held => "held input events",
        Pool::Backlog => "backlog report slots",
        Pool::Depth => "nesting levels",
    }
}

/// Header words 4 and 5 as names, or as numbers this compiler does not
/// know.
fn target_name((mcu, bootloader): (u32, u32)) -> String {
    use jobo_bytecode::target::{Bootloader, Mcu, NO_BOOTLOADER};
    let mcu = match Mcu::from_word(mcu) {
        Some(m) => m.name().to_string(),
        None => format!("MCU {mcu}"),
    };
    let boot = match (bootloader, Bootloader::from_word(bootloader)) {
        (NO_BOOTLOADER, _) => "no bootloader".to_string(),
        (_, Some(b)) => format!("bootloader {}", b.name()),
        (n, None) => format!("bootloader {n}"),
    };
    format!("{mcu} with {boot}")
}

/// `jobo build`: exit 0 with the file written; 1 when the program cannot
/// be built for the engine (its diagnostics, or what does not fit); 2
/// (an `Err`) when a file cannot be read or the engine is unusable.
pub fn build_file(args: &Args) -> Result<ExitCode, String> {
    let file = &args.file;
    let std_dir = StdDir::locate(args.std_dir.as_deref());
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let analysis = jobo_sema::check_bytes(&bytes, &std_dir);
    let r = report(file, &bytes, &analysis);
    for line in &r.lines {
        eprintln!("{line}");
    }
    if !r.accepted {
        eprintln!("{}", r.summary);
        return Ok(ExitCode::from(1));
    }
    // What the device back end cannot build (design §5.7).
    let text = String::from_utf8_lossy(&bytes);
    let device = analysis.device_lines(&text);
    if !device.is_empty() {
        let positions = Positions::new(&bytes);
        for l in &device {
            eprintln!("{file}:{}", positions.render(l));
        }
        eprintln!("{file}: the device back end cannot build this program");
        return Ok(ExitCode::from(1));
    }
    let Some(ir) = &analysis.ir else {
        eprintln!("{file}: the program has no `main` to build");
        return Ok(ExitCode::from(1));
    };
    let engine_path = args.engine.clone().unwrap_or_else(default_engine);
    let engine = std::fs::read(&engine_path).map_err(|e| {
        format!(
            "{}: {e}; build the engine first, or name it with --engine",
            engine_path.display()
        )
    })?;
    let (d, _) = Descriptor::find(&engine).map_err(|e| {
        let why = match e {
            DescriptorError::Missing => "has no engine descriptor",
            DescriptorError::Twice => "has more than one engine descriptor",
            DescriptorError::Truncated => "ends inside its engine descriptor",
            DescriptorError::Version => "has an engine descriptor of another version",
        };
        format!("{}: {why}", engine_path.display())
    })?;
    // The engine must end where the bytecode region begins, and both
    // must lie inside the 32-bit address space and on word boundaries:
    // otherwise the UF2 would write one over the other.
    let engine_end = u32::try_from(engine.len())
        .ok()
        .and_then(|n| d.app_address.checked_add(n));
    let region_end = d.bytecode_address.checked_add(d.bytecode_len);
    let aligned = d.app_address % 4 == 0 && d.bytecode_address % 4 == 0;
    match (engine_end, region_end) {
        (Some(end), Some(region))
            if aligned && (end <= d.bytecode_address || region <= d.app_address) => {}
        _ => {
            return Err(format!(
                "{}: the engine's descriptor places it at {:#x} ({} bytes) and the bytecode region at {:#x} ({} bytes), which overlap, are not word-aligned, or pass the end of memory",
                engine_path.display(),
                d.app_address,
                engine.len(),
                d.bytecode_address,
                d.bytecode_len
            ));
        }
    }
    if ir.target.words() != (d.mcu, d.bootloader) {
        return Err(format!(
            "{}: the engine is for {}, but the program is for {}",
            engine_path.display(),
            target_name((d.mcu, d.bootloader)),
            target_name(ir.target.words())
        ));
    }
    let code_bytes = match jobo_ir::to_bytecode(ir) {
        Ok(b) => b,
        Err(limit) => {
            eprintln!("{file}: the program passes a limit of the bytecode format: {limit:?}");
            return Ok(ExitCode::from(1));
        }
    };
    let code = Bytecode::new(&code_bytes).map_err(|e| format!("{file}: bytecode: {e:?}"))?;
    let mut layouts = vec![Layout::default(); code.types_len() as usize];
    let needs = need(&code, &mut layouts).map_err(|e| format!("{file}: bytecode: {e:?}"))?;
    if let Err(s) = d.capacity.fits(&needs) {
        eprintln!(
            "{file}: the program needs {} {}; the engine has {}",
            s.need,
            pool_name(s.pool),
            s.have
        );
        return Ok(ExitCode::from(1));
    }
    if code_bytes.len() as u64 > u64::from(d.bytecode_len) {
        eprintln!(
            "{file}: the bytecode is {} bytes; the engine's bytecode region holds {}",
            code_bytes.len(),
            d.bytecode_len
        );
        return Ok(ExitCode::from(1));
    }
    let uf2 = uf2::write(
        &[(d.app_address, &engine), (d.bytecode_address, &code_bytes)],
        NRF52840_FAMILY,
    );
    let out = args
        .out
        .clone()
        .unwrap_or_else(|| Path::new(file).with_extension("uf2"));
    std::fs::write(&out, uf2).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("wrote {}", out.display());
    Ok(ExitCode::SUCCESS)
}
