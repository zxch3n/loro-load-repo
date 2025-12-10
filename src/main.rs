use std::fs;
use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use flate2::{Compression, write::GzEncoder};
use ignore::WalkBuilder;
use loro::{ExportMode, LoroDoc, LoroText, LoroValue};
use path_slash::PathExt;
use rayon::prelude::*;

#[derive(Parser, Debug)]
#[command(
    name = "loro-load-repo",
    version,
    about = "Load a Git-tracked repo into a single Loro document and report snapshot sizes."
)]
struct Args {
    /// Repository root (defaults to current directory)
    #[arg(value_name = "PATH", default_value = ".")]
    path: PathBuf,

    /// Include hidden files (dotfiles) even if not ignored
    #[arg(long)]
    include_hidden: bool,

    /// Disable gitignore / global excludes
    #[arg(long)]
    no_gitignore: bool,

    /// Optional path to write the exported shallow snapshot bytes
    #[arg(long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Skip non-UTF-8 (binary) files instead of embedding as binary blobs
    #[arg(long)]
    skip_binary: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    run(args)
}

fn run(args: Args) -> Result<()> {
    let root = args
        .path
        .canonicalize()
        .with_context(|| format!("canonicalize {}", args.path.display()))?;

    let mut walker = WalkBuilder::new(&root);
    walker.git_ignore(!args.no_gitignore);
    walker.git_global(!args.no_gitignore);
    walker.git_exclude(!args.no_gitignore);
    walker.ignore(!args.no_gitignore);
    walker.hidden(!args.include_hidden);
    walker.follow_links(false);

    let entries: Vec<_> = walker
        .build()
        .filter_map(|res| res.ok())
        .filter(|e| e.file_type().map(|ft| ft.is_file()).unwrap_or(false))
        .map(|e| e.into_path())
        .collect();

    let file_results: Vec<FileData> = entries
        .par_iter()
        .map(|path| read_file(path, &root))
        .collect::<Result<Vec<_>>>()?;

    let doc = LoroDoc::new();
    let files_map = doc.get_map("files");

    let mut skipped_binary = 0usize;
    let filtered: Vec<&FileData> = file_results
        .iter()
        .filter(|f| {
            if args.skip_binary && matches!(f.content, Content::Binary(_)) {
                skipped_binary += 1;
                false
            } else {
                true
            }
        })
        .collect();

    let file_count = filtered.len();
    let raw_content_bytes: usize = filtered.iter().map(|f| f.len).sum();

    for file in filtered {
        match file.content {
            Content::Text(ref text) => {
                let text_container =
                    files_map.insert_container(&file.relative_path, LoroText::new())?;
                text_container.insert(0, text)?;
            }
            Content::Binary(ref bytes) => {
                files_map.insert(&file.relative_path, LoroValue::Binary(bytes.clone().into()))?;
            }
        }
    }

    doc.commit();

    let frontiers = doc.state_frontiers();
    let snapshot = doc.export(ExportMode::shallow_snapshot(&frontiers))?;

    let gzip_size = {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&snapshot)?;
        encoder.finish()?.len()
    };

    let zstd_size = zstd::stream::encode_all(&snapshot[..], 3)?.len();

    if let Some(output_path) = args.output.as_ref() {
        fs::write(output_path, &snapshot)
            .with_context(|| format!("write snapshot to {}", output_path.display()))?;
    }

    println!("Repository: {}", root.display());
    println!("Files ingested: {}", file_count);
    println!(
        "Total raw content: {} ({})",
        raw_content_bytes,
        human_bytes(raw_content_bytes)
    );
    println!(
        "Snapshot size (raw): {} ({})",
        snapshot.len(),
        human_bytes(snapshot.len())
    );
    println!(
        "Snapshot size (gzip): {} ({})",
        gzip_size,
        human_bytes(gzip_size)
    );
    println!(
        "Snapshot size (zstd): {} ({})",
        zstd_size,
        human_bytes(zstd_size)
    );
    if args.skip_binary && skipped_binary > 0 {
        println!("Binary files skipped: {}", skipped_binary);
    }
    if let Some(output_path) = args.output {
        println!("Snapshot written to: {}", output_path.display());
    }

    Ok(())
}

#[derive(Debug)]
struct FileData {
    relative_path: String,
    len: usize,
    content: Content,
}

#[derive(Debug)]
enum Content {
    Text(String),
    Binary(Vec<u8>),
}

fn read_file(path: &PathBuf, root: &PathBuf) -> Result<FileData> {
    let relative = path
        .strip_prefix(root)
        .with_context(|| format!("compute relative path for {}", path.display()))?;
    let relative_slash = relative.to_slash_lossy().into_owned();

    let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;

    let content = match std::str::from_utf8(&bytes) {
        Ok(text) => Content::Text(text.to_owned()),
        Err(_) => Content::Binary(bytes.clone()),
    };

    Ok(FileData {
        relative_path: relative_slash,
        len: bytes.len(),
        content,
    })
}

fn human_bytes(bytes: usize) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0} {}", value, UNITS[unit])
    } else if value >= 10.0 {
        format!("{:.1} {}", value, UNITS[unit])
    } else {
        format!("{:.2} {}", value, UNITS[unit])
    }
}
