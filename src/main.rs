mod error;
mod paths;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), error::AppError> {
    let _data = paths::ensure_data_dir_writable()?;
    Ok(())
}