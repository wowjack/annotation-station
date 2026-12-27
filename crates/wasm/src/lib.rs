//! The core's JavaScript interface (`crates/core/ARCHITECTURE.md` §5.3). Converts values
//! at the boundary and nothing else: structured values cross as JSON strings, file
//! contents as byte arrays, and every error as the JSON of a `CoreError`.

use annotation_station_core::combine;
use annotation_station_core::error::CoreError;
use annotation_station_core::export;
use annotation_station_core::format::{ProjectFile, project};
use annotation_station_core::ids::CodebookId;
use annotation_station_core::import;
use annotation_station_core::session;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// Logs a panic's message before the module traps (`crates/core/ARCHITECTURE.md` §15).
#[wasm_bindgen(start)]
fn start() {
    std::panic::set_hook(Box::new(|info| {
        console_error(&format!("annotation-station core panicked: {info}"))
    }));
}

fn error(e: CoreError) -> JsError {
    JsError::new(&serde_json::to_string(&e).unwrap_or_else(|_| e.message.clone()))
}

fn request<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
    serde_json::from_str(json).map_err(|e| {
        error(CoreError::invalid_request(format!(
            "malformed request: {e}"
        )))
    })
}

fn json<T: Serialize>(value: &T) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(|e| error(CoreError::invalid_request(e.to_string())))
}

/// A time in milliseconds from JavaScript: a whole, non-negative number below 2^53.
fn time(ms: f64) -> Result<u64, JsError> {
    if ms.is_finite() && ms >= 0.0 && ms.fract() == 0.0 && ms <= 9_007_199_254_740_991.0 {
        Ok(ms as u64)
    } else {
        Err(error(CoreError::invalid_request(format!(
            "{ms} is not a time in milliseconds"
        ))))
    }
}

fn entropy(bytes: &[u8]) -> Result<[u8; 16], JsError> {
    <[u8; 16]>::try_from(bytes)
        .map_err(|_| error(CoreError::invalid_request("entropy must be 16 bytes")))
}

/// The core's version string.
#[wasm_bindgen]
pub fn version() -> String {
    annotation_station_core::VERSION.to_owned()
}

/// Every importer, as JSON `ImporterInfo[]`.
#[wasm_bindgen]
pub fn importers() -> Result<String, JsError> {
    json(&import::importer_infos())
}

/// What changed from `old` to `new`, line by line, as JSON `DiffLine[]`.
#[wasm_bindgen(js_name = diffLines)]
pub fn diff_lines(old: &str, new: &str) -> Result<String, JsError> {
    json(&annotation_station_core::diff::lines(old, new).map_err(error)?)
}

/// Panics, so tests can check how a core panic is handled.
#[cfg(feature = "test-hooks")]
#[wasm_bindgen(js_name = panicForTest)]
#[allow(clippy::panic)]
pub fn panic_for_test() {
    panic!("panic requested by a test");
}

/// The source file of a new project and what to do with it.
#[wasm_bindgen]
pub struct ImportJob(import::ImportJob);

#[wasm_bindgen]
impl ImportJob {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> ImportJob {
        ImportJob(import::ImportJob::new())
    }

    #[wasm_bindgen(js_name = addFile)]
    pub fn add_file(
        &mut self,
        name: &str,
        bytes: Vec<u8>,
        modified_ms: f64,
    ) -> Result<(), JsError> {
        self.0
            .add_file(name, bytes, time(modified_ms)?)
            .map_err(error)
    }

    /// The options form: JSON `OptionSpec[]`.
    pub fn options(&self, importer: &str, chosen_json: &str) -> Result<String, JsError> {
        json(
            &self
                .0
                .options(importer, &request(chosen_json)?)
                .map_err(error)?,
        )
    }

    /// JSON `Preview`.
    pub fn preview(&self, importer: &str, chosen_json: &str) -> Result<String, JsError> {
        json(
            &self
                .0
                .preview(importer, &request(chosen_json)?)
                .map_err(error)?,
        )
    }

    /// `setup_json` is a `Setup`: what the columns of the data are for.
    #[wasm_bindgen(js_name = createProject)]
    pub fn create_project(
        &self,
        importer: &str,
        chosen_json: &str,
        name: &str,
        setup_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<ProjectFiles, JsError> {
        let files = self
            .0
            .create_project(
                importer,
                &request(chosen_json)?,
                name,
                &request(setup_json)?,
                time(now_ms)?,
                entropy(entropy_bytes)?,
            )
            .map_err(error)?;
        Ok(ProjectFiles(files))
    }
}

/// Files of a project: paths relative to the project folder, and their bytes.
#[wasm_bindgen]
pub struct ProjectFiles(Vec<ProjectFile>);

#[wasm_bindgen]
impl ProjectFiles {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn path(&self, i: usize) -> Result<String, JsError> {
        self.0
            .get(i)
            .map(|f| f.path.clone())
            .ok_or_else(|| error(CoreError::invalid_request("no such file")))
    }

    pub fn bytes(&self, i: usize) -> Result<Vec<u8>, JsError> {
        self.0
            .get(i)
            .map(|f| f.bytes.clone())
            .ok_or_else(|| error(CoreError::invalid_request("no such file")))
    }
}

/// The files in a project bundle, after checking all of them. `project.json` comes first.
#[wasm_bindgen(js_name = unpackBundle)]
pub fn unpack_bundle(bytes: &[u8]) -> Result<ProjectFiles, JsError> {
    export::bundle::unpack(bytes)
        .map(ProjectFiles)
        .map_err(error)
}

/// Whether one `project.json` is in a newer version of the formats than another.
#[wasm_bindgen(js_name = isNewerProjectJson)]
pub fn is_newer_project_json(a: &[u8], b: &[u8]) -> Result<bool, JsError> {
    project::is_newer(a, b).map_err(error)
}

/// Files to put into a `.zip` exactly as they are, without reading them: the copy of a
/// project the app keeps before converting it from an older version.
#[wasm_bindgen]
#[derive(Default)]
pub struct FilePack(Vec<ProjectFile>);

#[wasm_bindgen]
impl FilePack {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, path: &str, bytes: &[u8]) {
        self.0.push(ProjectFile {
            path: path.to_owned(),
            bytes: bytes.to_vec(),
        });
    }

    /// The `.zip`, also of files that a project bundle could not hold.
    pub fn zip(&self) -> Result<Vec<u8>, JsError> {
        export::bundle::pack_as_is(&self.0).map_err(error)
    }
}

/// A file to download.
#[wasm_bindgen]
pub struct ExportedFile(export::Exported);

#[wasm_bindgen]
impl ExportedFile {
    pub fn name(&self) -> String {
        self.0.name.clone()
    }

    pub fn mime(&self) -> String {
        self.0.mime.to_owned()
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes.clone()
    }
}

/// Two copies of a project as one.
#[wasm_bindgen]
pub struct CombinedProject(combine::Combined);

#[wasm_bindgen]
impl CombinedProject {
    /// JSON `CombineReport`.
    pub fn report(&self) -> Result<String, JsError> {
        json(&self.0.report)
    }

    /// The merged project's `.zip`.
    pub fn file(&self) -> ExportedFile {
        ExportedFile(self.0.file.clone())
    }
}

/// Merges two project bundles, or says everything that stands in the way.
#[wasm_bindgen(js_name = combineProjects)]
pub fn combine_projects(
    first_name: &str,
    first: &[u8],
    second_name: &str,
    second: &[u8],
) -> Result<CombinedProject, JsError> {
    let named = |name, bytes| combine::NamedBundle { name, bytes };
    combine::combine(named(first_name, first), named(second_name, second))
        .map(CombinedProject)
        .map_err(error)
}

/// One opened project as seen by one coder.
#[wasm_bindgen]
pub struct Session(session::Session);

#[wasm_bindgen]
impl Session {
    pub fn open(project_json: &[u8], units_json: &[u8]) -> Result<Session, JsError> {
        session::Session::open(project_json, units_json)
            .map(Session)
            .map_err(error)
    }

    /// JSON `FileReport`.
    #[wasm_bindgen(js_name = putFile)]
    pub fn put_file(&mut self, name: &str, bytes: &[u8], now_ms: f64) -> Result<String, JsError> {
        json(&self.0.put_file(name, bytes, time(now_ms)?))
    }

    #[wasm_bindgen(js_name = fileUnreadable)]
    pub fn file_unreadable(&mut self, name: &str, why: &str) {
        self.0.file_unreadable(name, why);
    }

    #[wasm_bindgen(js_name = fileGone)]
    pub fn file_gone(&mut self, name: &str) {
        self.0.file_gone(name);
    }

    /// `identity_json` is an `Identity`; returns the coder id.
    #[wasm_bindgen(js_name = setIdentity)]
    pub fn set_identity(
        &mut self,
        identity_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<String, JsError> {
        let id = self
            .0
            .set_identity(
                request(identity_json)?,
                time(now_ms)?,
                entropy(entropy_bytes)?,
            )
            .map_err(error)?;
        Ok(id.to_string())
    }

    /// `command_json` is a `Command`; returns JSON `Executed`.
    pub fn execute(
        &mut self,
        command_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<String, JsError> {
        json(
            &self
                .0
                .execute(
                    request(command_json)?,
                    time(now_ms)?,
                    entropy(entropy_bytes)?,
                )
                .map_err(error)?,
        )
    }

    /// Sees the state through codebook `id`, or through the one the coder codes with when
    /// `id` is empty.
    #[wasm_bindgen(js_name = setViewing)]
    pub fn set_viewing(&mut self, id: &str) -> Result<(), JsError> {
        let codebook = match id {
            "" => None,
            id => Some(CodebookId::parse(id).map_err(error)?),
        };
        self.0.set_viewing(codebook).map_err(error)
    }

    /// `query_json` is a `Query`; returns JSON `QueryResult`.
    pub fn query(&self, query_json: &str) -> Result<String, JsError> {
        json(&self.0.query(&request(query_json)?).map_err(error)?)
    }

    /// `project.json`, `data/units.json` and one joined file per coder, as in a bundle.
    #[wasm_bindgen(js_name = projectFiles)]
    pub fn project_files(&self) -> ProjectFiles {
        ProjectFiles(self.0.project_files())
    }

    /// `request_json` is an `ExportRequest`.
    pub fn export(&self, request_json: &str) -> Result<ExportedFile, JsError> {
        self.0
            .export(&request(request_json)?)
            .map(ExportedFile)
            .map_err(error)
    }

    /// JSON `SavePlan`.
    #[wasm_bindgen(js_name = savePlan)]
    pub fn save_plan(&self) -> Result<String, JsError> {
        json(&self.0.save_plan())
    }

    #[wasm_bindgen(js_name = ownFileBytes)]
    pub fn own_file_bytes(&self) -> Vec<u8> {
        self.0.own_file_bytes()
    }

    /// The current coder's file name in `coders/`, once an identity is chosen.
    #[wasm_bindgen(js_name = ownFileName)]
    pub fn own_file_name(&self) -> Option<String> {
        self.0.own_file_name()
    }

    pub fn revision(&self) -> f64 {
        self.0.revision() as f64
    }

    /// The project id (from `project.json`).
    #[wasm_bindgen(js_name = projectId)]
    pub fn project_id(&self) -> String {
        self.0.project().project.to_string()
    }
}
