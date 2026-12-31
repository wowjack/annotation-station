//! Project bundles (FORMATS §9): a project folder as one `.zip`, which says who made it. Reading
//! one treats it as hostile (SECURITY.md T2): only the folder's own paths are accepted, sizes are
//! checked before anything is inflated, and inflation stops at the limit whatever the archive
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

use crate::data::MAX_BATCHES;
use crate::error::{CoreError, ErrorCode, Result};
use crate::format::export::{self, Origin};
use crate::format::{ProjectFile, batch, coder, project};
use crate::ids::truncate;
use crate::project::Project;

/// Coder files in a bundle (FORMATS §1.6).
pub const MAX_CODERS: usize = 100;
/// All files of a bundle together, uncompressed (FORMATS §1.6): 500 MB, counted as
/// 500 × 2^20 bytes.
pub const MAX_BYTES: u64 = 500 * 1024 * 1024;

/// A bundle, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    pub project: Project,
    /// Who made it and when; `None` for a folder zipped by hand.
    pub origin: Option<Origin>,
}

/// The most of a `project.json` that is read only to see whether a newer version wrote it.
const MAX_NEWER_BYTES: u64 = 2 * 1024 * 1024;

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

/// What systems add to a folder when they show or zip it. Never read.
fn is_litter(path: &[u8]) -> bool {
    path.starts_with(b"__MACOSX/")
        || matches!(
            path.rsplit(|b| *b == b'/').next(),
            Some(b".DS_Store" | b"Thumbs.db" | b"desktop.ini")
        )
}

/// The folder around the project's files, as `<name>/`, or nothing if they are at the top. In
/// bytes, as the archive has them: the name can be in any encoding.
fn folder_around(paths: &[Vec<u8>]) -> &[u8] {
    if paths.iter().any(|p| p == project::PATH.as_bytes()) {
        return b"";
    }
    let folders = (paths.iter().filter(|p| !is_litter(p)))
        .filter_map(|p| p.strip_suffix(project::PATH.as_bytes()));
    let mut named = folders.filter(|folder| folder.strip_suffix(b"/").is_some_and(is_folder_name));
    named.next().unwrap_or_default()
}

/// Whether this is what one folder can be called: not a path, nor what leads out of where it is.
fn is_folder_name(name: &[u8]) -> bool {
    let separates = |b: &u8| matches!(b, b'/' | b'\\') || b.is_ascii_control();
    !name.is_empty() && name != b".." && !name.iter().any(separates)
}

fn damaged(e: impl std::fmt::Display) -> CoreError {
    CoreError::invalid_file(format!("not a readable project .zip: {e}"))
}

/// The checks shared by packing and unpacking, over paths and uncompressed sizes: every
/// path is one of the folder's, and the counts and sizes are within the limits.
fn check<'a>(files: impl Iterator<Item = (&'a str, u64)>, limits: Limits) -> Result<()> {
    let (mut coders, mut batches) = (0, 0);
    let mut total: u64 = 0;
    for (path, size) in files {
        if coder::of_path(path).is_some() {
            coders += 1;
            if size > limits.coder_file {
                return Err(too_big(path));
            }
        } else if batch::of_path(path).is_some() {
            batches += 1;
        } else if ![project::PATH, export::PATH].contains(&path) {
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
    if batches > MAX_BATCHES {
        return Err(CoreError::limit(format!(
            "the .zip has {batches} data files; at most {MAX_BATCHES} are allowed"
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

/// Packs a project. Fails if [`unpack`] would refuse the result.
pub fn pack(project: &Project, origin: &Origin) -> Result<Vec<u8>> {
    let mut files = project.files();
    files.push(ProjectFile {
        path: export::PATH.to_owned(),
        bytes: export::write(origin),
    });
    let sizes = files
        .iter()
        .map(|f| (f.path.as_str(), f.bytes.len() as u64));
    check(sizes, LIMITS)?;
    pack_as_is(&files)
}

/// Packs files whatever they are, for a copy that must not be refused: a project that this
/// version cannot open, or that is damaged. No two may have the same path.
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

/// Reads a bundle. Any problem with any file refuses all of it.
pub fn unpack(bytes: &[u8]) -> Result<Bundle> {
    let (about, files): (Vec<_>, Vec<_>) =
        (read(bytes, LIMITS)?.into_iter()).partition(|f| f.path == export::PATH);
    let project = Project::read(&files)?;
    let origin = match about.first() {
        None => None,
        Some(file) => {
            let origin = export::parse(&file.bytes).map_err(|e| e.in_file(export::PATH))?;
            if origin.project != project.info.project {
                let why = CoreError::invalid_file("it is about another project");
                return Err(why.in_file(export::PATH));
            }
            Some(origin)
        }
    };
    Ok(Bundle { project, origin })
}

fn read(bytes: &[u8], limits: Limits) -> Result<Vec<ProjectFile>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(damaged)?;
    if zip.has_duplicate_names() {
        return Err(damaged("two files have the same name"));
    }
    // Everything the archive declares, before inflating any of it.
    let mut names: Vec<Vec<u8>> = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        // The raw name: no other encoding and no extra field may rename it.
        let entry = zip.by_index(i).map_err(damaged)?;
        names.push(entry.name_raw().to_vec());
    }
    let folder = folder_around(&names);
    let mut declared: Vec<(usize, String, u64)> = Vec::with_capacity(zip.len());
    for (i, name) in names.iter().enumerate() {
        if is_litter(name) {
            continue;
        }
        let entry = zip.by_index(i).map_err(damaged)?;
        // What is outside the folder keeps its name, which is then not one of a project. Those are
        // ASCII, so what is not UTF-8 is none either.
        let path = String::from_utf8_lossy(name.strip_prefix(folder).unwrap_or(name)).into_owned();
        let of_project = matches!(path.as_str(), "" | "data/" | "coders/");
        if entry.is_dir() && !entry.is_symlink() && of_project {
            continue;
        }
        if !entry.is_file() || entry.is_symlink() {
            return Err(CoreError::invalid_file(format!(
                "the .zip contains {:?}, which is not a file",
                truncate(&path)
            )));
        }
        declared.push((i, path, entry.size()));
    }
    let sizes = declared.iter().map(|(_, p, size)| (p.as_str(), *size));
    if let Err(e) = check(sizes, limits) {
        return Err(of_newer_version(&mut zip, &declared).unwrap_or(e));
    }

    let mut left = limits.total;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (i, path, _) in declared {
        let is_coder = coder::of_path(&path).is_some();
        let limit = if is_coder {
            left.min(limits.coder_file)
        } else {
            left
        };
        let Some(bytes) = inflate(&mut zip, i, limit)? else {
            return Err(if is_coder && limit == limits.coder_file {
                too_big(&path)
            } else {
                too_big_together()
            });
        };
        left -= bytes.len() as u64;
        if files.insert(path, bytes).is_some() {
            return Err(damaged("two files have the same name"));
        }
    }

    Ok(files
        .into_iter()
        .map(|(path, bytes)| ProjectFile { path, bytes })
        .collect())
}

/// Inflates one file; `None` if it has more than `limit` bytes, whatever the archive claims.
fn inflate(zip: &mut ZipArchive<Cursor<&[u8]>>, i: usize, limit: u64) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let entry = zip.by_index(i).map_err(damaged)?;
    let read = entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(damaged)? as u64;
    Ok((read <= limit).then_some(bytes))
}

/// That a newer version made the bundle, if its `project.json` says so. Such a bundle can have other
/// paths and sizes, and this is why. The bundle is already refused, so little is read for that.
fn of_newer_version(
    zip: &mut ZipArchive<Cursor<&[u8]>>,
    declared: &[(usize, String, u64)],
) -> Option<CoreError> {
    let (i, path, size) = declared.iter().find(|(_, path, _)| path == project::PATH)?;
    if *size > MAX_NEWER_BYTES {
        return None;
    }
    let bytes = inflate(zip, *i, MAX_NEWER_BYTES).ok()??;
    let e = project::parse(&bytes).err()?;
    (e.code == ErrorCode::NewerVersion).then(|| e.in_file(path))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// `project.json` and a data file of these sizes, and these coder files.
    fn sizes(project: usize, data: usize, coders: &[usize]) -> Vec<u8> {
        let names: Vec<String> = (0..coders.len())
            .map(|i| format!("coders/c-{i:04x}.json"))
            .collect();
        let mut files = vec![
            (project::PATH, vec![b' '; project]),
            ("data/d_0000000000.json", vec![b' '; data]),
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

    /// What a newer version made is told by `project.json`, which is small: one that is not is not
    /// inflated for that, whatever it declares.
    #[test]
    fn a_huge_project_json_is_not_read_to_see_its_version() {
        let project = |padding: usize| {
            let newer = r#"{"format":"annotation-station/project","version":"99.0"}"#;
            let padding = " ".repeat(padding);
            zip(&[
                (project::PATH, format!("{newer}{padding}").into_bytes()),
                ("media/1.png", Vec::new()),
            ])
        };
        let refused = |bytes: &[u8]| read(bytes, LIMITS).unwrap_err().code;
        assert_eq!(refused(&project(1000)), ErrorCode::NewerVersion);
        assert_eq!(refused(&project(3_000_000)), ErrorCode::InvalidFile);
        let lie = lie_about_sizes(project(3_000_000), 100);
        assert_eq!(refused(&lie), ErrorCode::InvalidFile);
    }

    #[test]
    fn too_many_data_files_are_refused_before_any_is_read() {
        let batches = |n: usize| {
            let names: Vec<String> = (0..n).map(|i| format!("data/d_{i:010}.json")).collect();
            let files = names.iter().map(|name| (name.as_str(), Vec::new()));
            zip(&files.collect::<Vec<_>>())
        };
        assert!(read(&batches(MAX_BATCHES), SMALL).is_ok());
        let e = read(&batches(MAX_BATCHES + 1), SMALL).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert!(e.message.contains("101 data files"), "{}", e.message);
    }

    #[test]
    fn too_many_coder_files_are_refused() {
        assert!(read(&sizes(1, 1, &[1; MAX_CODERS]), SMALL).is_ok());
        let e = read(&sizes(1, 1, &[1; MAX_CODERS + 1]), SMALL).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
    }
}
