# Loro Load Repo CLI

Load all non-ignored files in a Git repository into a single Loro document, export a shallow snapshot, and report its size in raw, gzip, and zstd forms. Files are read in parallel; UTF-8 is stored as `LoroText`, non-UTF-8 as binary, with an option to skip binaries entirely. **This project is experimental and exists solely to measure the size characteristics of a Loro document when an entire repo is loaded; it is not intended for production use.**

## Features
- Respects `.gitignore`, `.ignore`, and global git excludes (can be disabled).
- Parallel file reads; UTF-8 → `LoroText`, otherwise binary value.
- Reports snapshot sizes (raw/gzip/zstd) with human-readable units alongside bytes.
- Optional `--skip-binary` to ignore non-UTF-8 files.
- Optional `--include-hidden`; can write snapshot bytes to a file via `--output`.

## Install & Build
Requires a Rust toolchain (edition 2024). Recommended:
```bash
cargo build --release
```
Binary will be at `target/release/loro-load-repo`.

## Usage
```bash
loro-load-repo [OPTIONS] [PATH]
```

Key options:
- `PATH`: repository root, defaults to current directory.
- `--include-hidden`: include dotfiles (when not ignored).
- `--no-gitignore`: disable gitignore/ignore rules.
- `--output <FILE>`: write the shallow snapshot to a file.
- `--skip-binary`: skip non-UTF-8 files instead of embedding as binary blobs.

Examples:
```bash
# Default run on current repo
loro-load-repo .

# Include hidden files and write snapshot
loro-load-repo --include-hidden --output snapshot.bin .

# Skip binaries, only ingest text
loro-load-repo --skip-binary /path/to/repo
```

## Output
- `Files ingested`: number of files inserted into the document (after filtering).
- `Total raw content`: total bytes of input files (also shown human-readable).
- `Snapshot size (raw/gzip/zstd)`: shallow snapshot sizes in three forms.
- `Binary files skipped`: shown when `--skip-binary` is set and binaries were ignored.
- When `--output` is provided, prints the snapshot file path.

## Behavior Notes
- Root container is a `Map`; keys are relative POSIX paths; values are `LoroText` (UTF-8) or binary.
- Only regular files are processed; directories, symlinks, and special files are skipped.
- Snapshot uses `ExportMode::shallow_snapshot(doc.frontiers())`.

## Non-goals
- No incremental sync or deep snapshotting.
- No parallelization of compression beyond default single-threaded steps (future optimization).***
