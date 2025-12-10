# Loro Load Repo CLI

## Objective

Build a Rust CLI that walks a Git-tracked repository, loads all non-ignored files into a single Loro document, exports a shallow snapshot, and reports its size in three forms: raw bytes, gzip-compressed bytes, and zstd-compressed bytes.

## Scope

- Input: filesystem path to a repository (default: current working directory).
- Honor ignore rules: `.gitignore`, `.ignore`, global git excludes; optional hidden-file handling.
- Data ingestion: include regular files only; skip directories, symlinks, sockets, and other special nodes.
- Output: CLI prints counts and sizes; optionally writes snapshot bytes to a file (future flag).

## High-Level Flow

1. Parse CLI args: `loro-load-repo [PATH]` with flags `--include-hidden`, `--no-gitignore`, `--output <file>` (optional).
2. Walk files with `ignore::WalkBuilder`, configured per flags.
3. For each file:
   - Read bytes.
   - Detect UTF-8; store textual content as LoroText, otherwise store raw bytes in a binary field.
   - Insert into Loro root map under the relative path key; value is the text or binary content as above.
     - `let text = doc.getMap("files").setContainer(path, LoroText::new()); text.update(textFileContent);`
4. Commit the document, then export a shallow snapshot using `ExportMode::shallow_snapshot(doc.frontiers())`.
5. Measure sizes over the snapshot bytes:
   - Raw: `snapshot.len()`.
   - Gzip: compress snapshot bytes via `flate2` (gzip) and record compressed length.
   - Zstd: compress snapshot bytes via `zstd` and record compressed length.
6. Print summary: file count, total raw content bytes, snapshot raw size, gzip size, zstd size, and output path if written.

## Data Model (Loro)

- Root container: Map.
- Key: relative POSIX-style path string.
- Value: LoroText for UTF-8 files; binary value for non-UTF-8 files. No base64 encoding for binaries—store the bytes directly in the document.

## CLI Surface

- Positional `path`: repository root (default `.`).
- Flags:
  - `--include-hidden` (default false): whether to include dotfiles when not already covered by gitignore.
  - `--no-gitignore` (default false): disable loading git ignore rules.
  - `--output <file>`: write snapshot bytes to a file; if omitted, keep in memory only.
- Exit codes: 0 on success; non-zero on I/O or serialization errors.

## Size Reporting Semantics

- All three sizes are computed on the exported shallow snapshot bytes:
  - Raw size: snapshot byte length.
  - Gzip size: length after gzip compression (default level 6).
  - Zstd size: length after zstd compression (default level 3).
- Rationale: these represent realistic payload sizes for transport/persistence while preserving CRDT state.

## Non-Goals

- Incremental sync or update export beyond the shallow snapshot.
- Parallelized traversal or compression (can be a future optimization).
- Filtering by file patterns beyond existing ignore rules and `--include-hidden`.
