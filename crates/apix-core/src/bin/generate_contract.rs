use std::{env, error::Error, fs, io, path::PathBuf};

use apix_core::contract::typescript_bindings;

fn main() -> Result<(), Box<dyn Error>> {
    let canonical_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/contract/generated.ts");
    let generated = typescript_bindings();
    let mut args = env::args().skip(1);
    let first = args.next();
    let check = first.as_deref() == Some("--check");
    if first.is_some() && !check {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "expected --check [path]").into());
    }
    let output_path = if check {
        args.next().map(PathBuf::from).unwrap_or(canonical_path)
    } else {
        canonical_path
    };
    if args.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "too many arguments").into());
    }

    if check {
        let current = fs::read_to_string(&output_path)?;
        if current != generated {
            return Err(io::Error::other(format!(
                "Rust/TS contract drift: regenerate {}",
                output_path.display()
            ))
            .into());
        }
        println!("Contract current: {}", output_path.display());
    } else {
        fs::write(&output_path, generated)?;
        println!("Generated: {}", output_path.display());
    }
    Ok(())
}
