//! One update round, run on its own thread: asks the server for each list
//! that is due, checks what arrives (`vb_shield::verify`), keeps accepted
//! lists in the profile and builds the blocking engine from the three texts.
//!
//! Network access goes through [`Fetch`], so rounds are tested without it.

use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use vb_shield::{CompiledEngine, FilterList, ListError, ListFacts, ListVersion, Verdict, verify};

/// File name of the engine built from the lists, in the filters directory.
pub(crate) const ENGINE_FILE: &str = "engine.dat";

/// What the server said identifies the copy it sent, to ask next time for
/// a copy only if it changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Validators {
    pub(crate) etag: Option<String>,
    pub(crate) last_modified: Option<String>,
}

/// The server's answer.
#[derive(Debug)]
pub(crate) enum Fetched {
    /// The copy we have is current (`304 Not Modified`).
    NotModified,
    /// A copy of the list.
    Body {
        bytes: Vec<u8>,
        validators: Validators,
    },
}

/// Why a list could not be downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FetchError {
    /// No answer: offline, name resolution, TLS, connection lost...
    Network(String),
    /// The server answered with another status than 200 or 304.
    Status(u16),
    /// Larger than `vb_shield::MAX_LIST_BYTES`.
    TooLarge,
    /// No complete answer in time.
    Timeout,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(error) => write!(f, "network error: {error}"),
            Self::Status(status) => write!(f, "the server answered {status}"),
            Self::TooLarge => f.write_str("the list is too large"),
            Self::Timeout => f.write_str("no answer in time"),
        }
    }
}

/// Downloads one list.
pub(crate) trait Fetch {
    /// Asks for `url`, only if it changed since `validators` when given.
    fn fetch(&mut self, url: &str, validators: Option<&Validators>) -> Result<Fetched, FetchError>;
}

/// What the round should do with one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListPlan {
    pub(crate) list: FilterList,
    /// The copy in use, which a download must not be older than.
    pub(crate) current: ListFacts,
    /// Validators of the stored copy, when there is one.
    pub(crate) validators: Option<Validators>,
    /// Whether the profile has a usable copy (not older than the bundled one).
    pub(crate) stored: bool,
    /// Whether to ask the server for it.
    pub(crate) fetch: bool,
}

/// Everything a round needs, sent to its thread.
#[derive(Debug, Clone)]
pub(crate) struct RoundPlan {
    /// Where lists and the engine are kept.
    pub(crate) dir: PathBuf,
    /// One entry per list, in `FilterList::ALL` order.
    pub(crate) lists: Vec<ListPlan>,
    /// Build the engine even when no list changes (the stored one is missing
    /// or unusable).
    pub(crate) build: bool,
}

/// What happened to one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListOutcome {
    /// Not due: the server was not asked.
    NotAsked,
    /// Accepted and written to the profile.
    Kept(KeptList),
    /// The stored copy is current. New validators when the server sent the
    /// list again instead of `304`.
    Unchanged(Option<Validators>),
    /// Not updated; the copy in use stays.
    Failed(Failure),
}

/// A list accepted and written to the profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeptList {
    pub(crate) version: ListVersion,
    pub(crate) rules: u32,
    pub(crate) sha256: String,
    pub(crate) expires: Duration,
    pub(crate) validators: Validators,
    /// Newer than the copy in use (not the same version, kept for the first time).
    pub(crate) newer: bool,
}

/// Why a list was not updated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    Fetch(FetchError),
    Invalid(ListError),
    Save(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fetch(error) => error.fmt(f),
            Self::Invalid(error) => write!(f, "refused: {error}"),
            Self::Save(error) => write!(f, "could not be saved: {error}"),
        }
    }
}

/// What happened to the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EngineOutcome {
    /// Nothing changed, so the engine in use stays.
    NotNeeded,
    /// Built from the three lists. Written to the profile too, or, if that
    /// failed, the stale engine file was removed so the next start builds
    /// it again from the lists.
    Built(CompiledEngine),
    /// A list has no usable copy yet (its download failed), so no engine
    /// could be built; the accepted lists wait in the profile.
    Incomplete,
    /// A stored list file is gone or unreadable: the profile's lists must be
    /// downloaded again.
    LostFiles,
}

/// Everything a round did, sent back to the UI thread.
#[derive(Debug)]
pub(crate) struct RoundReport {
    /// One entry per planned list, in plan order.
    pub(crate) outcomes: Vec<(FilterList, ListOutcome)>,
    pub(crate) engine: EngineOutcome,
}

/// Runs `plan`, downloading through `fetch`.
pub(crate) fn run(plan: &RoundPlan, fetch: &mut impl Fetch) -> RoundReport {
    let mut texts: Vec<Option<String>> = Vec::with_capacity(plan.lists.len());
    let mut outcomes = Vec::with_capacity(plan.lists.len());
    for list in &plan.lists {
        let (outcome, text) = update_list(&plan.dir, list, fetch);
        match &outcome {
            ListOutcome::Failed(failure) => {
                tracing::warn!(list = list.list.id(), %failure, "filter list not updated");
            }
            ListOutcome::Kept(kept) => {
                tracing::info!(list = list.list.id(), version = %kept.version, "filter list updated");
            }
            ListOutcome::NotAsked | ListOutcome::Unchanged(_) => {}
        }
        texts.push(text);
        outcomes.push((list.list, outcome));
    }
    let changed = outcomes
        .iter()
        .any(|(_, outcome)| matches!(outcome, ListOutcome::Kept(_)));
    let engine = if plan.build || changed {
        build_engine(plan, texts)
    } else {
        EngineOutcome::NotNeeded
    };
    RoundReport { outcomes, engine }
}

/// Updates one list; the text is returned when it was accepted now.
fn update_list(
    dir: &Path,
    plan: &ListPlan,
    fetch: &mut impl Fetch,
) -> (ListOutcome, Option<String>) {
    if !plan.fetch {
        return (ListOutcome::NotAsked, None);
    }
    let validators = plan.validators.as_ref().filter(|_| plan.stored);
    let (bytes, validators) = match fetch.fetch(plan.list.url(), validators) {
        Err(error) => return (ListOutcome::Failed(Failure::Fetch(error)), None),
        Ok(Fetched::NotModified) if plan.stored => return (ListOutcome::Unchanged(None), None),
        // Asked without validators: a 304 makes no sense.
        Ok(Fetched::NotModified) => {
            let failure = Failure::Fetch(FetchError::Status(304));
            return (ListOutcome::Failed(failure), None);
        }
        Ok(Fetched::Body { bytes, validators }) => (bytes, validators),
    };
    let (verified, newer) = match verify(plan.list, bytes, plan.current) {
        Err(error) => return (ListOutcome::Failed(Failure::Invalid(error)), None),
        Ok(Verdict::Same(_)) if plan.stored => {
            return (ListOutcome::Unchanged(Some(validators)), None);
        }
        Ok(Verdict::Same(verified)) => (verified, false),
        Ok(Verdict::Newer(verified)) => (verified, true),
    };
    let path = dir.join(plan.list.file_name());
    if let Err(error) = write_atomic(&path, verified.text.as_bytes()) {
        return (ListOutcome::Failed(Failure::Save(error.to_string())), None);
    }
    let kept = KeptList {
        version: verified.version,
        rules: verified.rules,
        sha256: verified.sha256,
        expires: verified.expires,
        validators,
        newer,
    };
    (ListOutcome::Kept(kept), Some(verified.text))
}

/// Builds the engine from the lists accepted now and the stored ones.
fn build_engine(plan: &RoundPlan, accepted: Vec<Option<String>>) -> EngineOutcome {
    let mut texts = Vec::with_capacity(plan.lists.len());
    for (list, text) in plan.lists.iter().zip(accepted) {
        let text = match text {
            Some(text) => text,
            None if list.stored => match fs::read_to_string(plan.dir.join(list.list.file_name())) {
                Ok(text) => text,
                Err(error) => {
                    tracing::warn!(list = list.list.id(), %error, "stored filter list unreadable");
                    return EngineOutcome::LostFiles;
                }
            },
            None => return EngineOutcome::Incomplete,
        };
        texts.push(text);
    }
    let lists: Vec<&str> = texts.iter().map(String::as_str).collect();
    let engine = CompiledEngine::compile(&lists);
    let path = plan.dir.join(ENGINE_FILE);
    if let Err(error) = write_atomic(&path, engine.as_bytes()) {
        tracing::warn!(%error, "could not store the filter engine");
        if let Err(error) = fs::remove_file(&path)
            && error.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "could not remove the stale filter engine");
        }
    }
    EngineOutcome::Built(engine)
}

/// Writes `bytes` to `path` through a temporary file, so a crash never
/// leaves half a file behind.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("part");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}

#[cfg(test)]
#[path = "round_tests.rs"]
mod tests;
