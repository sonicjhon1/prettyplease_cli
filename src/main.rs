use rayon::iter::{ParallelBridge, ParallelIterator};
use rootcause::{hooks::Hooks, prelude::*};
use rootcause_backtrace::BacktraceCollector;
use std::{
    ffi::OsStr,
    fs::{self, canonicalize},
    time::Instant,
};
use tracing::*;
use tracing_subscriber::{EnvFilter, fmt};

fn main() -> Result<(), Report> {
    // Init rootcause
    Hooks::new()
        .report_creation_hook(BacktraceCollector::new_from_env())
        .install()
        .expect("failed to install hooks");

    // Init tracing
    let env_filter = std::env::var("RUST_LOG")
        .ok()
        .map(|s| EnvFilter::try_new(s).unwrap())
        .unwrap_or_else(|| EnvFilter::new("trace"));

    let subscriber = fmt()
        .with_env_filter(env_filter)
        .with_target(true)
        .compact();

    let _ = tracing::subscriber::set_global_default(subscriber.finish());

    // main
    let timer = Instant::now();
    let current_dir = std::env::current_dir()?;
    let dir_entries = fs::read_dir(&current_dir)
        .attach_with(|| format!("current_dir: {}", current_dir.display()))?
        .par_bridge()
        .filter_map(|dir_entry| dir_entry.map(|entry| entry.path()).ok())
        .filter(|entry_path| entry_path.is_file())
        .filter(|entry_path| entry_path.extension() == Some(OsStr::new("rs")));

    dir_entries
        .map(|entry_path| {
            let entry_path_canonicalized = canonicalize(&entry_path)
                .attach_with(|| format!("entry_path: {}", entry_path.display()))?;
            let entry_path_canonicalized_string_fn = || {
                format!(
                    "entry_path_canonicalized: {}",
                    entry_path_canonicalized.display()
                )
            };

            info!("Formatting: {}", entry_path_canonicalized.display());

            let file_string = fs::read_to_string(&entry_path_canonicalized)
                .attach_with(entry_path_canonicalized_string_fn)?;

            let file_parsed = syn::parse_file(&file_string)?;

            let file_formatted_string = prettyplease::unparse(&file_parsed);

            fs::write(&entry_path_canonicalized, file_formatted_string)
                .attach_with(entry_path_canonicalized_string_fn)?;

            return Ok(());
        })
        .collect::<Result<(), Report>>()?;

    info!("Completed in: {}s", timer.elapsed().as_secs_f64());

    Ok(())
}
