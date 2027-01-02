//! Optional listening-history sync through a private GitHub repository.
//!
//! Disabled unless `<data_dir>/sync.json` exists (see `docs/sync.md`).
//! Each device owns `devices/<device>.jsonl` in the data repository: one
//! serialized `Play` per line. A background thread downloads the other
//! devices' files, hands the plays to the UI thread, and the journal writer
//! merges them into the local history (see `journal::Change::Merge`), so
//! the single-writer rule for the local journal is preserved. The same
//! thread uploads a snapshot of the local journal as this device's file
//! whenever it changed since the last upload.
//!
//! The GitHub token is only read from `sync.json`, only sent to
//! `api.github.com`, and never written to the data repository or logged.

use super::{account_key, Play, KEEP};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Deserialize)]
struct Config {
    token: String,
    /// "owner/repository" of the private data repository.
    repo: String,
    /// This device's name; becomes `devices/<device>.jsonl`.
    device: String,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    interval_secs: Option<u64>,
    #[serde(default)]
    branch: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// SHA-256 (hex) of the device file content last uploaded from here.
    #[serde(default)]
    last_upload_hash: String,
    /// Newest clear tombstone already applied to the local history.
    #[serde(default)]
    applied_clear_ms: u64,
}

#[derive(Serialize, Deserialize)]
struct Tombstone {
    cleared_ms: u64,
    device: String,
}

/// Plays downloaded from other devices, for the journal writer to merge.
pub(super) struct Downloaded {
    pub plays: Vec<Play>,
    pub clear_before_ms: u64,
}

pub(super) struct Sync {
    pub events: mpsc::Receiver<Downloaded>,
    enabled: Arc<AtomicBool>,
    _worker: thread::JoinHandle<()>,
}

impl Sync {
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn data_dir() -> PathBuf {
    mystify_core::user_data::data_dir()
}

/// Records a local history clear so the next sync cycle can publish a
/// tombstone. Called from `Listening::clear`; best-effort, never panics.
pub(super) fn note_local_clear(user: &str) {
    let dir = data_dir().join("listening");
    let _ = fs::create_dir_all(&dir);
    let tombstone = Tombstone { cleared_ms: now_ms(), device: String::new() };
    if let Ok(bytes) = serde_json::to_vec(&tombstone) {
        let _ = fs::write(dir.join(format!("sync-clear-{}.json", account_key(user))), bytes);
    }
}

/// Starts the sync thread if `sync.json` exists and is valid. Returns
/// `None` (sync off, no error shown) otherwise.
pub(super) fn maybe_start(user: &str, enabled: bool) -> Option<Sync> {
    let raw = fs::read(data_dir().join("sync.json")).ok()?;
    // Windows PowerShell 5.1 writes UTF-8 with a BOM, which serde_json
    // rejects; strip it so a hand-written sync.json still parses.
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&raw);
    let config: Config = match serde_json::from_slice(raw) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("[mystify-sync] sync.json is not valid: {error}");
            return None;
        }
    };
    if !config.enabled || config.token.trim().is_empty() {
        return None;
    }
    let (owner, repo) = config.repo.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return None;
    }
    let device = config.device.trim().to_lowercase();
    if device.is_empty()
        || !device.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    let account = account_key(user);
    let journal_path = data_dir().join("listening").join(format!("{account}.jsonl"));
    let state_path = data_dir().join("listening").join(format!("sync-state-{account}.json"));
    let clear_path = data_dir().join("listening").join(format!("sync-clear-{account}.json"));
    let interval = Duration::from_secs(config.interval_secs.unwrap_or(300).clamp(60, 86_400));
    let flag = Arc::new(AtomicBool::new(enabled));
    let worker_flag = Arc::clone(&flag);
    let (tx, events) = mpsc::channel();
    let worker = thread::Builder::new()
        .name("listening-sync".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("[mystify-sync] could not start runtime: {error}");
                    return;
                }
            };
            loop {
                if worker_flag.load(Ordering::Relaxed) {
                    match runtime.block_on(cycle(
                        &config,
                        &device,
                        &journal_path,
                        &state_path,
                        &clear_path,
                    )) {
                        Ok(Some(downloaded)) => {
                            if tx.send(downloaded).is_err() {
                                return; // UI side is gone.
                            }
                        }
                        Ok(None) => {}
                        Err(error) => eprintln!("[mystify-sync] {error}"),
                    }
                }
                thread::sleep(interval);
            }
        })
        .ok()?;
    Some(Sync { events, enabled: flag, _worker: worker })
}

#[derive(Deserialize)]
struct RemoteFile {
    name: String,
    sha: String,
    #[serde(rename = "type")]
    kind: String,
}

struct Github<'a> {
    client: reqwest::Client,
    config: &'a Config,
}

impl Github<'_> {
    fn url(&self, path: &str) -> String {
        format!("https://api.github.com/repos/{}/contents/{path}", self.config.repo)
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut request = self
            .client
            .request(method, self.url(path))
            .bearer_auth(self.config.token.trim())
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "Mystify-sync");
        if let Some(branch) = &self.config.branch {
            request = request.query(&[("ref", branch.as_str())]);
        }
        request
    }

    /// Lists `devices/`; an absent directory (fresh data repo) is empty.
    async fn list_devices(&self) -> Result<Vec<RemoteFile>, String> {
        let response = self
            .request(reqwest::Method::GET, "devices")
            .send()
            .await
            .map_err(|e| format!("list devices: {e}"))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        let response = response.error_for_status().map_err(|e| format!("list devices: {e}"))?;
        response.json().await.map_err(|e| format!("list devices: {e}"))
    }

    /// Downloads one file as raw bytes (the JSON contents form caps at
    /// 1 MB, a long history is bigger than that).
    async fn download(&self, path: &str) -> Result<Vec<u8>, String> {
        let response = self
            .request(reqwest::Method::GET, path)
            .header("Accept", "application/vnd.github.raw+json")
            .send()
            .await
            .map_err(|e| format!("download {path}: {e}"))?;
        let response = response.error_for_status().map_err(|e| format!("download {path}: {e}"))?;
        response.bytes().await.map(|b| b.to_vec()).map_err(|e| format!("download {path}: {e}"))
    }

    /// Creates or updates one file. `sha` is the current blob SHA from the
    /// directory listing, or `None` to create.
    async fn upload(
        &self,
        path: &str,
        content: &[u8],
        sha: Option<&str>,
        message: &str,
    ) -> Result<(), String> {
        let mut body = serde_json::json!({
            "message": message,
            "content": STANDARD.encode(content),
        });
        if let Some(sha) = sha {
            body["sha"] = serde_json::Value::String(sha.to_owned());
        }
        if let Some(branch) = &self.config.branch {
            body["branch"] = serde_json::Value::String(branch.clone());
        }
        self.request(reqwest::Method::PUT, path)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("upload {path}: {e}"))?
            .error_for_status()
            .map_err(|e| format!("upload {path}: {e}"))?;
        Ok(())
    }
}

/// Mirror of the journal's line format, for reading the local journal
/// without touching the journal module's private types.
#[derive(Deserialize)]
enum LocalChange {
    Start(Box<Play>),
    Progress(u64, u64, bool),
    Clear,
}

/// Reads the local journal into deduplicated plays, oldest first.
fn read_local_plays(journal_path: &PathBuf) -> Vec<Play> {
    let Ok(bytes) = fs::read(journal_path) else {
        return Vec::new();
    };
    let mut plays: VecDeque<Play> = VecDeque::new();
    for line in bytes.split(|b| *b == b'\n') {
        let Ok(change) = serde_json::from_slice::<LocalChange>(line) else {
            continue;
        };
        match change {
            LocalChange::Start(play) => plays.push_back(*play),
            LocalChange::Progress(id, ms, skipped) => {
                if let Some(play) = plays.iter_mut().rev().find(|p| p.started_ms == id) {
                    play.heard_ms = play.heard_ms.max(ms);
                    play.skipped = skipped;
                }
            }
            LocalChange::Clear => plays.clear(),
        }
    }
    dedupe(plays.into_iter().collect())
}

/// One play per (started_ms, uri), keeping the longest heard time.
fn dedupe(plays: Vec<Play>) -> Vec<Play> {
    let mut by_key: HashMap<(u64, String), Play> = HashMap::new();
    for play in plays {
        match by_key.entry((play.started_ms, play.uri.clone())) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                let kept = entry.get_mut();
                if play.heard_ms > kept.heard_ms {
                    kept.heard_ms = play.heard_ms;
                    kept.skipped = play.skipped;
                }
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(play);
            }
        }
    }
    let mut plays: Vec<Play> = by_key.into_values().collect();
    plays.sort_by_key(|p| p.started_ms);
    if plays.len() > KEEP {
        plays.drain(..plays.len() - KEEP);
    }
    plays
}

fn sha256_hex(bytes: &[u8]) -> String {
    use ring::digest::{digest, SHA256};
    digest(&SHA256, bytes).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

async fn cycle(
    config: &Config,
    device: &str,
    journal_path: &PathBuf,
    state_path: &PathBuf,
    clear_path: &PathBuf,
) -> Result<Option<Downloaded>, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let github = Github { client, config };
    let mut state: State = fs::read(state_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let files = github.list_devices().await?;
    let sha_of = |name: &str| {
        files.iter().find(|f| f.kind == "file" && f.name == name).map(|f| f.sha.as_str())
    };

    // Publish a pending local clear as this device's tombstone first, so
    // other devices stop resurrecting the cleared plays.
    let mut clear_before_ms = state.applied_clear_ms;
    if let Ok(bytes) = fs::read(clear_path) {
        if let Ok(mut tombstone) = serde_json::from_slice::<Tombstone>(&bytes) {
            tombstone.device = device.to_owned();
            let name = format!("{device}.clear.json");
            let content = serde_json::to_vec(&tombstone).map_err(|e| e.to_string())?;
            github
                .upload(&format!("devices/{name}"), &content, sha_of(&name), "Mystify sync: clear")
                .await?;
            clear_before_ms = clear_before_ms.max(tombstone.cleared_ms);
            let _ = fs::remove_file(clear_path);
        }
    }

    // Download other devices' plays and tombstones.
    let mut remote: Vec<Play> = Vec::new();
    for file in &files {
        if file.kind != "file" {
            continue;
        }
        if let Some(owner) = file.name.strip_suffix(".clear.json") {
            if owner != device {
                if let Ok(bytes) = github.download(&format!("devices/{}", file.name)).await {
                    if let Ok(tombstone) = serde_json::from_slice::<Tombstone>(&bytes) {
                        clear_before_ms = clear_before_ms.max(tombstone.cleared_ms);
                    }
                }
            }
        } else if let Some(owner) = file.name.strip_suffix(".jsonl") {
            if owner != device {
                let bytes = github.download(&format!("devices/{}", file.name)).await?;
                for line in bytes.split(|b| *b == b'\n') {
                    if let Ok(play) = serde_json::from_slice::<Play>(line) {
                        remote.push(play);
                    }
                }
            }
        }
    }
    remote.retain(|p| p.started_ms > clear_before_ms);
    let downloaded = dedupe(remote);

    // Upload this device's snapshot (local journal union what was just
    // downloaded, so the files converge) when it changed.
    let mut snapshot: Vec<Play> = read_local_plays(journal_path)
        .into_iter()
        .filter(|p| p.started_ms > clear_before_ms)
        .collect();
    snapshot.extend(downloaded.iter().cloned());
    let snapshot = dedupe(snapshot);
    let mut content = Vec::new();
    for play in &snapshot {
        serde_json::to_writer(&mut content, play).map_err(|e| e.to_string())?;
        content.push(b'\n');
    }
    let hash = sha256_hex(&content);
    if hash != state.last_upload_hash {
        let name = format!("{device}.jsonl");
        github
            .upload(&format!("devices/{name}"), &content, sha_of(&name), "Mystify sync: history")
            .await?;
        state.last_upload_hash = hash;
    }

    let is_new_clear = clear_before_ms > state.applied_clear_ms;
    state.applied_clear_ms = clear_before_ms;
    if let Some(parent) = state_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(&state) {
        let _ = fs::write(state_path, bytes);
    }

    // Only bother the journal writer when there is something to merge.
    // (The writer itself skips the rewrite when nothing actually changed.)
    if downloaded.is_empty() && !is_new_clear {
        return Ok(None);
    }
    Ok(Some(Downloaded { plays: downloaded, clear_before_ms }))
}
