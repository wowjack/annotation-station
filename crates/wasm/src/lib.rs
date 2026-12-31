//! The core's JavaScript interface (`crates/core/ARCHITECTURE.md` §5.3). Converts values
//! at the boundary and nothing else: structured values cross as JSON strings, file
//! contents as byte arrays, and every error as the JSON of a `CoreError`.

use annotation_station_core::error::CoreError;
use annotation_station_core::export;
use annotation_station_core::format::ProjectFile;
use annotation_station_core::ids::CodebookId;
use annotation_station_core::import;
use annotation_station_core::incoming;
use annotation_station_core::session;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::{JsError, JsValue, wasm_bindgen};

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

/// An error of the core: its JSON is the message that JavaScript gets.
pub struct Error(CoreError);

impl From<CoreError> for Error {
    fn from(e: CoreError) -> Self {
        Self(e)
    }
}

impl From<Error> for JsValue {
    fn from(Error(e): Error) -> Self {
        JsError::new(&serde_json::to_string(&e).unwrap_or(e.message)).into()
    }
}

type Result<T> = std::result::Result<T, Error>;

fn invalid<T>(message: String) -> Result<T> {
    Err(CoreError::invalid_request(message).into())
}

fn request<T: DeserializeOwned>(json: &str) -> Result<T> {
    serde_json::from_str(json).or_else(|e| invalid(format!("malformed request: {e}")))
}

fn json<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    serde_json::to_string(value).or_else(|e| invalid(e.to_string()))
}

/// A time in milliseconds from JavaScript: a whole, non-negative number below 2^53.
fn time(ms: f64) -> Result<u64> {
    if ms.is_finite() && ms >= 0.0 && ms.fract() == 0.0 && ms <= 9_007_199_254_740_991.0 {
        Ok(ms as u64)
    } else {
        invalid(format!("{ms} is not a time in milliseconds"))
    }
}

fn entropy(bytes: &[u8]) -> Result<[u8; 16]> {
    <[u8; 16]>::try_from(bytes).or_else(|_| invalid("entropy must be 16 bytes".into()))
}

/// The core's version string.
#[wasm_bindgen]
pub fn version() -> String {
    annotation_station_core::VERSION.to_owned()
}

/// Every importer, as JSON `ImporterInfo[]`.
#[wasm_bindgen]
pub fn importers() -> Result<String> {
    json(&import::IMPORTERS)
}

/// What changed from `old` to `new`, line by line, as JSON `DiffLine[]`.
#[wasm_bindgen(js_name = diffLines)]
pub fn diff_lines(old: &str, new: &str) -> Result<String> {
    json(&annotation_station_core::diff::lines(old, new)?)
}

/// Where two texts differ, word by word, as JSON `DiffWords`.
#[wasm_bindgen(js_name = diffWords)]
pub fn diff_words(old: &str, new: &str) -> Result<String> {
    json(&annotation_station_core::diff::words(old, new)?)
}

/// Panics, so tests can check how a core panic is handled.
#[cfg(feature = "test-hooks")]
#[wasm_bindgen(js_name = panicForTest)]
#[allow(clippy::panic)]
pub fn panic_for_test() {
    panic!("panic requested by a test");
}

/// A source file and what to do with it.
#[wasm_bindgen]
pub struct ImportJob(import::ImportJob);

#[wasm_bindgen]
impl ImportJob {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, bytes: Vec<u8>, modified_ms: f64) -> Result<ImportJob> {
        let job = import::ImportJob::new(name, bytes, time(modified_ms)?);
        Ok(ImportJob(job?))
    }

    /// The options form: JSON `OptionSpec[]`.
    pub fn options(&self, importer: &str, chosen_json: &str) -> Result<String> {
        json(&self.0.options(importer, &request(chosen_json)?)?)
    }

    /// JSON `Preview`.
    pub fn preview(&self, importer: &str, chosen_json: &str) -> Result<String> {
        json(&self.0.preview(importer, &request(chosen_json)?)?)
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
    ) -> Result<ProjectFiles> {
        let files = self.0.create_project(
            importer,
            &request(chosen_json)?,
            name,
            &request(setup_json)?,
            time(now_ms)?,
            entropy(entropy_bytes)?,
        )?;
        Ok(ProjectFiles(files))
    }

    /// Those of the answers given for another file that fit this one: JSON `Options`.
    #[wasm_bindgen(js_name = optionsLike)]
    pub fn options_like(&self, importer: &str, answers_json: &str) -> Result<String> {
        let answers = request(answers_json)?;
        json(&self.0.options_like(importer, &answers)?)
    }

    /// What of the file is new to the session's project: JSON `Addition`.
    pub fn compare(&self, session: &Session, importer: &str, chosen_json: &str) -> Result<String> {
        let chosen = request(chosen_json)?;
        json(&self.0.compare(&session.0, importer, &chosen)?)
    }

    /// Every file of the session's project with these units added. `how_json` is an `Adding`. The
    /// session does not change.
    #[wasm_bindgen(js_name = addTo)]
    pub fn add_to(
        &self,
        session: &Session,
        importer: &str,
        chosen_json: &str,
        how_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<ProjectFiles> {
        let files = self.0.add_to(
            &session.0,
            importer,
            &request(chosen_json)?,
            request(how_json)?,
            time(now_ms)?,
            entropy(entropy_bytes)?,
        )?;
        Ok(ProjectFiles(files))
    }
}

/// Files by their path in a project, and their bytes.
#[wasm_bindgen]
#[derive(Default)]
pub struct ProjectFiles(Vec<ProjectFile>);

#[wasm_bindgen]
impl ProjectFiles {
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

    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn get(&self, i: usize) -> Result<&ProjectFile> {
        self.0
            .get(i)
            .ok_or_else(|| CoreError::invalid_request("no such file").into())
    }

    pub fn path(&self, i: usize) -> Result<String> {
        Ok(self.get(i)?.path.clone())
    }

    pub fn bytes(&self, i: usize) -> Result<Vec<u8>> {
        Ok(self.get(i)?.bytes.clone())
    }

    /// A `.zip` of the files exactly as they are, without reading them: for a project that
    /// this version cannot open.
    pub fn zip(&self) -> Result<Vec<u8>> {
        Ok(export::bundle::pack_as_is(&self.0)?)
    }
}

/// The files in a project bundle, after checking all of them. `project.json` comes first.
#[wasm_bindgen(js_name = unpackBundle)]
pub fn unpack_bundle(bytes: &[u8]) -> Result<ProjectFiles> {
    let bundle = export::bundle::unpack(bytes)?;
    Ok(ProjectFiles(bundle.project.files()))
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

/// One opened project as seen by one coder.
#[wasm_bindgen]
pub struct Session(session::Session);

#[wasm_bindgen]
impl Session {
    /// Opens a project from all of its files; none of them may be damaged.
    pub fn open(files: &ProjectFiles, now_ms: f64) -> Result<Session> {
        Ok(Session(session::Session::open(&files.0, time(now_ms)?)?))
    }

    /// `identity_json` is an `Identity`; returns the coder id.
    #[wasm_bindgen(js_name = setIdentity)]
    pub fn set_identity(
        &mut self,
        identity_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<String> {
        let id = self.0.set_identity(
            request(identity_json)?,
            time(now_ms)?,
            entropy(entropy_bytes)?,
        )?;
        Ok(id.to_string())
    }

    /// Which of their copies of the project this is, for the `copy` of the identity next time.
    #[wasm_bindgen(js_name = copyNumber)]
    pub fn copy_number(&self) -> u32 {
        self.0.copy().into()
    }

    /// `command_json` is a `Command`; returns JSON `Executed`.
    pub fn execute(
        &mut self,
        command_json: &str,
        now_ms: f64,
        entropy_bytes: &[u8],
    ) -> Result<String> {
        json(&self.0.execute(
            request(command_json)?,
            time(now_ms)?,
            entropy(entropy_bytes)?,
        )?)
    }

    /// Sees the state through codebook `id`, or through the one the coder codes with when
    /// `id` is empty.
    #[wasm_bindgen(js_name = setViewing)]
    pub fn set_viewing(&mut self, id: &str) -> Result<()> {
        let codebook = match id {
            "" => None,
            id => Some(CodebookId::parse(id)?),
        };
        Ok(self.0.set_viewing(codebook)?)
    }

    /// `query_json` is a `Query`; returns JSON `QueryResult`.
    pub fn query(&self, query_json: &str) -> Result<String> {
        json(&self.0.query(&request(query_json)?)?)
    }

    /// Every file of the project, with what was done since it was opened.
    pub fn files(&self) -> ProjectFiles {
        ProjectFiles(self.0.project().files())
    }

    /// `request_json` is an `ExportRequest`.
    pub fn export(&self, request_json: &str) -> Result<ExportedFile> {
        Ok(ExportedFile(self.0.export(&request(request_json)?)?))
    }

    /// The current coder's file, as it is to be saved; nothing before an identity is chosen.
    #[wasm_bindgen(js_name = ownFile)]
    pub fn own_file(&self) -> ProjectFiles {
        ProjectFiles(self.0.own_file().into_iter().collect())
    }

    pub fn revision(&self) -> f64 {
        self.0.revision() as f64
    }

    /// The project id (from `project.json`).
    #[wasm_bindgen(js_name = projectId)]
    pub fn project_id(&self) -> String {
        self.0.project().info.project.to_string()
    }
}

/// Another copy of the project on its way into mine (`crates/core/ARCHITECTURE.md` §8.1).
#[wasm_bindgen]
pub struct Incoming(incoming::Incoming);

#[wasm_bindgen]
impl Incoming {
    /// Compares a project `.zip` with the session's project, which stays as it is.
    /// `decisions_json` is a `Decisions`: those made earlier about the same file.
    pub fn open(session: &Session, zip: &[u8], decisions_json: &str) -> Result<Incoming> {
        let incoming = incoming::Incoming::open(&session.0, zip, request(decisions_json)?);
        Ok(Incoming(incoming?))
    }

    /// JSON `MergeOverview`.
    pub fn overview(&self, now_ms: f64) -> Result<String> {
        json(&self.0.overview(time(now_ms)?))
    }

    /// `filter_json` is a `MergeFilter`; returns JSON `MergeList`.
    pub fn list(&self, filter_json: &str, page: usize) -> Result<String> {
        json(&self.0.list(&request(filter_json)?, page))
    }

    /// `about_json` is an `About`; returns JSON `MergeDetail | null`.
    pub fn detail(&self, about_json: &str) -> Result<String> {
        json(&self.0.detail(&request(about_json)?))
    }

    /// `which_json` is a `Which[]`, `choice_json` an `IncomingChoice | null`.
    pub fn decide(&mut self, which_json: &str, choice_json: &str) -> Result<()> {
        let which: Vec<incoming::Which> = request(which_json)?;
        self.0.decide(which, request(choice_json)?);
        Ok(())
    }

    /// `on_json` is a `CommentedOn`. An empty text takes the note back.
    pub fn note(&mut self, on_json: &str, text: String) -> Result<()> {
        Ok(self.0.note(request(on_json)?, text)?)
    }

    /// JSON `Decisions`, to open the same file again with.
    pub fn decisions(&self) -> Result<String> {
        json(self.0.decisions())
    }

    /// The project that comes out. The session does not change.
    pub fn accept(&self, now_ms: f64, entropy_bytes: &[u8]) -> Result<Merged> {
        Ok(Merged(
            self.0.accept(time(now_ms)?, entropy(entropy_bytes)?)?,
        ))
    }
}

/// The project that comes out of a merge.
#[wasm_bindgen]
pub struct Merged(incoming::Merged);

#[wasm_bindgen]
impl Merged {
    /// Every file of it.
    pub fn files(&self) -> ProjectFiles {
        ProjectFiles(self.0.project.files())
    }

    /// The units that somebody's codes or flag came in on, as JSON `string[]`.
    pub fn coded(&self) -> Result<String> {
        json(&self.0.coded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_a_whole_number_that_javascript_can_count_to() {
        const LAST: f64 = 9_007_199_254_740_991.0;
        for (ms, expected) in [
            (0.0, 0),
            (-0.0, 0),
            (1_796_400_000_000.0, 1_796_400_000_000),
            (LAST, 9_007_199_254_740_991),
        ] {
            assert_eq!(time(ms).ok(), Some(expected), "{ms}");
        }
        for ms in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            -1.0,
            1.5,
            LAST + 1.0,
        ] {
            assert!(time(ms).is_err(), "{ms}");
        }
    }

    #[test]
    fn entropy_is_sixteen_bytes() {
        assert_eq!(entropy(&[7; 16]).ok(), Some([7; 16]));
        for length in [0, 15, 17] {
            assert!(entropy(&vec![7; length]).is_err(), "{length}");
        }
    }

    #[test]
    fn a_request_that_is_malformed_says_so() {
        let Err(Error(e)) = request::<Vec<u8>>("{") else {
            panic!("it is not a list");
        };
        assert!(
            e.message.starts_with("malformed request: "),
            "{}",
            e.message
        );
        // What JavaScript reads (web/src/lib/core/index.ts).
        let json: serde_json::Value = serde_json::from_str(&json(&e).ok().unwrap()).unwrap();
        assert_eq!(json["code"], "invalid_request");
        assert_eq!(json["message"], e.message.as_str());
        assert!(json["detail"].is_object());
    }

    #[test]
    fn files_are_given_in_the_order_they_were_added() {
        let mut files = ProjectFiles::new();
        files.add("a", b"1");
        files.add("b", b"");
        assert_eq!(files.0.len(), 2);
        assert_eq!(files.0[0].bytes, b"1");
        assert_eq!(files.0[1].path, "b");
    }
}
