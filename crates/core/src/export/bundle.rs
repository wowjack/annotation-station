//! Project bundles (FORMATS §9): a project folder as one `.zip`. Reading one treats it as
//! hostile (SECURITY.md T2): only the folder's own paths are accepted, sizes are checked
//! before anything is inflated, and inflation stops at the limit whatever the archive
//! claims.
//!
//! A folder zipped by hand is a bundle too. That adds a folder around the files, entries for
//! the folders, and files of the operating system; these are looked through or left alone, and
//! everything else still has to be a file of a project.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use crate::error::{CoreError, Result};
use crate::format::{ProjectFile, coder, project, units};
use crate::ids::{CoderId, truncate};
use crate::session::Session;

/// Coder files in a bundle (FORMATS §1.6).
pub const MAX_CODERS: usize = 100;
/// All files of a bundle together, uncompressed (FORMATS §1.6): 500 MB, counted as
/// 500 × 2^20 bytes.
pub const MAX_BYTES: u64 = 500 * 1024 * 1024;

/// The limits, so that tests can check them without half a gigabyte of data.
#[derive(Debug, Clone, Copy)]
struct Limits {
    coder_file: u64,
    total: u64,
}

const LIMITS: Limits = Limits {
    coder_file: coder::MAX_FILE_BYTES as u64,
    total: MAX_BYTES,
};

/// The coder whose file `path` is.
fn coder_of(path: &str) -> Option<CoderId> {
    let id = path.strip_prefix("coders/")?.strip_suffix(".json")?;
    CoderId::parse(id).ok()
}

/// What systems add to a folder when they show or zip it. Never read.
fn is_litter(path: &str) -> bool {
    path.starts_with("__MACOSX/")
        || matches!(
            path.rsplit('/').next(),
            Some(".DS_Store" | "Thumbs.db" | "desktop.ini")
        )
}

/// The folder around the project's files, as `"<name>/"`, or nothing if they are at the top.
fn folder_around(paths: &[String]) -> String {
    if paths.iter().any(|p| p == project::PATH) {
        return String::new();
    }
    paths
        .iter()
        .filter(|p| !is_litter(p))
        .filter_map(|p| p.strip_suffix(project::PATH))
        .find(|folder| folder.find('/') == Some(folder.len().wrapping_sub(1)))
        .unwrap_or_default()
        .to_owned()
}

fn damaged(e: impl std::fmt::Display) -> CoreError {
    CoreError::invalid_file(format!("not a readable project .zip: {e}"))
}

/// The checks shared by packing and unpacking, over paths and uncompressed sizes: every
/// path is one of the folder's, and the counts and sizes are within the limits.
fn check<'a>(files: impl Iterator<Item = (&'a str, u64)>, limits: Limits) -> Result<()> {
    let mut coders = 0;
    let mut total: u64 = 0;
    for (path, size) in files {
        if coder_of(path).is_some() {
            coders += 1;
            if size > limits.coder_file {
                return Err(too_big(path));
            }
        } else if path != project::PATH && path != units::PATH {
            return Err(CoreError::invalid_file(format!(
                "the .zip contains {:?}, which is not part of a project",
                truncate(path)
            )));
        }
        total = total.saturating_add(size);
    }
    if coders > MAX_CODERS {
        return Err(CoreError::limit(format!(
            "the .zip has {coders} coder files; at most {MAX_CODERS} are allowed"
        )));
    }
    if total > limits.total {
        return Err(too_big_together());
    }
    Ok(())
}

fn too_big(path: &str) -> CoreError {
    CoreError::limit(format!("{path} is larger than 20 MB")).with("file", path)
}

fn too_big_together() -> CoreError {
    CoreError::limit("the .zip's files are larger than 500 MB together")
}

/// Packs a project folder's files. Fails if [`unpack`] would refuse the result.
pub fn pack(files: &[ProjectFile]) -> Result<Vec<u8>> {
    check(
        files
            .iter()
            .map(|f| (f.path.as_str(), f.bytes.len() as u64)),
        LIMITS,
    )?;
    pack_as_is(files)
}

/// Packs files whatever they are, for a copy that must not be refused: the originals kept
/// before a conversion can have several copies of a coder file beside each other, as a
/// folder can, which [`unpack`] does not accept. No two may have the same path.
pub fn pack_as_is(files: &[ProjectFile]) -> Result<Vec<u8>> {
    // A fixed time, so that the same project always gives the same bytes.
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    let failed = |e: ZipError| CoreError::invalid_request(format!("the .zip failed: {e}"));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for file in files {
        zip.start_file(file.path.as_str(), options)
            .map_err(failed)?;
        zip.write_all(&file.bytes)
            .map_err(|e| failed(ZipError::Io(e)))?;
    }
    Ok(zip.finish().map_err(failed)?.into_inner())
}

/// Unpacks and validates a bundle: the files of a project folder, `project.json` first.
/// Any problem with any file refuses the whole bundle.
pub fn unpack(bytes: &[u8]) -> Result<Vec<ProjectFile>> {
    let files = read(bytes, LIMITS)?;
    validate(&files)?;
    Ok(files)
}

fn read(bytes: &[u8], limits: Limits) -> Result<Vec<ProjectFile>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    if zip.has_duplicate_names() {
        return Err(damaged("two files have the same name"));
    }
    // Everything the archive declares, before inflating any of it.
    let mut names: Vec<String> = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        // The raw name: no other encoding and no extra field may rename it.
        let entry = zip.by_index(i).map_err(damaged)?;
        names.push(String::from_utf8_lossy(entry.name_raw()).into_owned());
    }
    let folder = folder_around(&names);
    let mut declared: Vec<(usize, String, u64)> = Vec::with_capacity(zip.len());
    for (i, name) in names.into_iter().enumerate() {
        if is_litter(&name) {
            continue;
        }
        let entry = zip.by_index(i).map_err(damaged)?;
        // What is outside the folder keeps its name, which is then not one of a project.
        let path = name.strip_prefix(&folder).unwrap_or(&name).to_owned();
        if entry.is_dir() && matches!(path.as_str(), "" | "data/" | "coders/") {
            continue;
        }
        if !entry.is_file() {
            return Err(CoreError::invalid_file(format!(
                "the .zip contains {:?}, which is not a file",
                truncate(&path)
            )));
        }
        declared.push((i, path, entry.size()));
    }
    check(
        declared.iter().map(|(_, p, size)| (p.as_str(), *size)),
        limits,
    )?;

    let mut left = limits.total;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (i, path, _) in declared {
        let is_coder = coder_of(&path).is_some();
        let limit = if is_coder {
            left.min(limits.coder_file)
        } else {
            left
        };
        let mut out = Vec::new();
        let entry = zip.by_index(i).map_err(damaged)?;
        let read = entry
            .take(limit + 1)
            .read_to_end(&mut out)
            .map_err(damaged)? as u64;
        if read > limit {
            return Err(if is_coder && limit == limits.coder_file {
                too_big(&path)
            } else {
                too_big_together()
            });
        }
        left -= read;
        if files.insert(path, out).is_some() {
            return Err(damaged("two files have the same name"));
        }
    }

    let mut ordered = Vec::with_capacity(files.len());
    for path in [project::PATH, units::PATH] {
        let bytes = files
            .remove(path)
            .ok_or_else(|| CoreError::invalid_file(format!("the .zip has no {path}")))?;
        ordered.push(ProjectFile {
            path: path.to_owned(),
            bytes,
        });
    }
    ordered.extend(
        files
            .into_iter()
            .map(|(path, bytes)| ProjectFile { path, bytes }),
    );
    Ok(ordered)
}

/// Checks every file as if it had been read from a folder.
fn validate(files: &[ProjectFile]) -> Result<()> {
    let [project, units, coders @ ..] = files else {
        return Err(damaged("files are missing"));
    };
    let session = Session::open(&project.bytes, &units.bytes)?;
    for file in coders {
        let doc = coder::parse(&file.bytes, &session.project().project, session.dataset())
            .map_err(|e| {
                CoreError::new(e.code, format!("{}: {}", file.path, e.message))
                    .with("file", &file.path)
            })?;
        if Some(&doc.coder) != coder_of(&file.path).as_ref() {
            return Err(CoreError::invalid_file(format!(
                "{} holds the work of {}",
                file.path, doc.coder
            ))
            .with("file", &file.path));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    const SMALL: Limits = Limits {
        coder_file: 1000,
        total: 2500,
    };

    fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (path, bytes) in files {
            zip.start_file(*path, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// `project.json` and `data/units.json` of these sizes, and these coder files.
    fn sizes(project: usize, units: usize, coders: &[usize]) -> Vec<u8> {
        let names: Vec<String> = (0..coders.len())
            .map(|i| format!("coders/c-{i:04x}.json"))
            .collect();
        let mut files = vec![
            (project::PATH, vec![b' '; project]),
            (units::PATH, vec![b' '; units]),
        ];
        files.extend(
            names
                .iter()
                .zip(coders)
                .map(|(n, size)| (n.as_str(), vec![b' '; *size])),
        );
        zip(&files)
    }

    #[test]
    fn declared_sizes_are_checked_against_both_limits() {
        assert!(read(&sizes(500, 1000, &[1000]), SMALL).is_ok());
        for (bytes, message) in [
            (sizes(1, 1, &[1001]), "coders/c-0000.json is larger"),
            (sizes(500, 1001, &[1000]), "together"),
            (sizes(2501, 0, &[]), "together"),
        ] {
            let e = read(&bytes, SMALL).unwrap_err();
            assert_eq!(e.code, ErrorCode::LimitExceeded);
            assert!(e.message.contains(message), "{}", e.message);
        }
    }

    /// Rewrites every declared uncompressed size (local and central headers) to `size`.
    fn lie_about_sizes(mut bytes: Vec<u8>, size: u32) -> Vec<u8> {
        for (signature, at) in [(b"PK\x03\x04", 22), (b"PK\x01\x02", 24)] {
            let found: Vec<usize> = bytes
                .windows(4)
                .enumerate()
                .filter(|(_, w)| w == signature)
                .map(|(i, _)| i)
                .collect();
            assert!(!found.is_empty());
            for i in found {
                bytes[i + at..i + at + 4].copy_from_slice(&size.to_le_bytes());
            }
        }
        bytes
    }

    #[test]
    fn inflation_stops_at_the_limit_whatever_the_sizes_claim() {
        for bomb in [sizes(1, 1, &[5_000_000]), sizes(1, 5_000_000, &[])] {
            assert!(bomb.len() < 20_000, "it is a small archive");
            let e = read(&lie_about_sizes(bomb, 1), SMALL).unwrap_err();
            // Either the library notices the lie or our limit stops it.
            assert!(
                matches!(e.code, ErrorCode::LimitExceeded | ErrorCode::InvalidFile),
                "{e:?}"
            );
        }
    }

    #[test]
    fn too_many_coder_files_are_refused() {
        assert!(read(&sizes(1, 1, &[1; MAX_CODERS]), SMALL).is_ok());
        let e = read(&sizes(1, 1, &[1; MAX_CODERS + 1]), SMALL).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
    }
}
