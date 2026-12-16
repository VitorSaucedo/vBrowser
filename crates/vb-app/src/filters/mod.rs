//! Filter list updates (SEG-04, ADR 0016): which engine blocking starts
//! with, when to check for new lists, and applying what a check brings back.
//!
//! Checks run on their own thread ([`round`]); the UI thread plans them
//! ([`schedule`]), loads the engine they build and records the lists in the
//! profile's database.

mod api;
mod download;
mod round;
mod schedule;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use vb_shield::{CompiledEngine, Shield};
use vb_storage::{Blocking, Database, FilterUpdates, Timestamp};

use self::download::Downloader;
use self::round::{EngineOutcome, Fetch, FetchError, Fetched, RoundPlan, RoundReport, Validators};
use self::schedule::{Lists, RETRY_AFTER, Source};
use crate::history::now;
use crate::settings_api::SettingsStore;
use crate::shield::ShieldBlocker;

/// Delay before the first automatic check, so it never competes with the
/// first pages.
const STARTUP_DELAY: Duration = Duration::from_secs(30);

/// Makes a function that wakes the UI thread, to call from a round's thread.
pub(crate) type MakeWake = Box<dyn Fn() -> Box<dyn FnOnce() + Send>>;

/// Filter list updates, shared by the window (scheduling) and the settings
/// page (state and "update now"). Used on the UI thread only.
#[derive(Clone)]
pub(crate) struct Filters(Rc<RefCell<State>>);

struct State {
    /// The profile's filters directory; `None` for a temporary profile,
    /// which keeps the bundled lists.
    dir: Option<PathBuf>,
    database: Option<Rc<Database>>,
    settings: Rc<SettingsStore>,
    blocker: ShieldBlocker,
    make_wake: MakeWake,
    lists: Lists,
    source: Source,
    /// The stored engine is missing or unusable though every list is
    /// stored: build it again, without downloading.
    needs_build: bool,
    /// No automatic check before this moment.
    not_before: Instant,
    /// The running round's report, once it arrives.
    round: Option<Receiver<RoundReport>>,
    /// The thread rounds run on, started with the first one.
    worker: Option<Worker>,
}

/// A round for the worker thread, with where to send its report.
struct Job {
    plan: RoundPlan,
    reports: Sender<RoundReport>,
    wake: Box<dyn FnOnce() + Send>,
}

/// The one thread every round runs on. Reusing it keeps the memory it
/// allocates in one allocator arena: a new thread per round would leave
/// freed memory behind in a different arena each time (Servo's threads
/// already use as many arenas as glibc allows), which grew the browser by
/// ~13 MiB per round. Stops when the browser drops its sender.
struct Worker {
    jobs: Sender<Job>,
}

impl Worker {
    fn start() -> std::io::Result<Self> {
        let (jobs, received) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("filter-updates".to_owned())
            .spawn(move || {
                for job in received {
                    let report = run_round(&job.plan);
                    // The receiver is gone only when the browser is closing.
                    if job.reports.send(report).is_ok() {
                        (job.wake)();
                    }
                }
            })?;
        Ok(Self { jobs })
    }
}

impl std::fmt::Debug for Filters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Filters").finish_non_exhaustive()
    }
}

impl Filters {
    /// Updates for the lists kept in `dir` (`None`: none, temporary
    /// profile), recorded in `database`.
    pub(crate) fn new(
        dir: Option<PathBuf>,
        database: Option<Rc<Database>>,
        settings: Rc<SettingsStore>,
        blocker: ShieldBlocker,
        make_wake: MakeWake,
    ) -> Self {
        let stored = match (&dir, &database) {
            (Some(_), Some(database)) => database.stored_lists().unwrap_or_else(|error| {
                tracing::warn!(%error, "could not read the downloaded filter lists");
                Vec::new()
            }),
            _ => Vec::new(),
        };
        Self(Rc::new(RefCell::new(State {
            dir,
            database,
            settings,
            blocker,
            make_wake,
            lists: Lists::new(stored),
            source: Source::Bundled,
            needs_build: false,
            not_before: Instant::now() + STARTUP_DELAY,
            round: None,
            worker: None,
        })))
    }

    /// Turns blocking on with the newest engine: the one built from the
    /// downloaded lists when every list is stored and none is older than the
    /// bundled copy, else the bundled one. Returns how long loading took.
    pub(crate) fn start_blocking(&self) -> anyhow::Result<Duration> {
        let started = Instant::now();
        let mut state = self.0.borrow_mut();
        let shield = match state.stored_shield() {
            Some(shield) => {
                state.source = Source::Downloaded;
                shield
            }
            None => {
                state.source = Source::Bundled;
                Shield::bundled().context("could not start ad and tracker blocking")?
            }
        };
        state.blocker.set(Some(shield));
        Ok(started.elapsed())
    }

    /// Whether blocking uses the lists downloaded into the profile (else the
    /// bundled ones).
    pub(crate) fn uses_downloaded_lists(&self) -> bool {
        self.0.borrow().source == Source::Downloaded
    }

    /// When an automatic check or build should start (`None`: none planned).
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.0.borrow().next_deadline(Instant::now(), now())
    }

    /// Starts the automatic check if it is due, and applies a finished
    /// round's report. Call after every event loop turn.
    pub(crate) fn run_due(&self) {
        self.poll();
        let due = self
            .next_deadline()
            .is_some_and(|deadline| deadline <= Instant::now());
        if due {
            self.0.borrow_mut().start_round(false);
        }
    }

    /// Applies the report of a finished round, if one arrived.
    fn poll(&self) {
        let mut state = self.0.borrow_mut();
        let Some(receiver) = &state.round else {
            return;
        };
        match receiver.try_recv() {
            Ok(report) => {
                state.round = None;
                state.apply(report);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                tracing::error!("the filter update stopped without a report");
                state.round = None;
                state.not_before = Instant::now() + RETRY_AFTER;
            }
        }
    }
}

impl State {
    /// The engine built from the downloaded lists, if it can be used.
    fn stored_shield(&mut self) -> Option<Shield> {
        let dir = self.dir.as_ref()?;
        if !self.lists.all_usable() {
            return None;
        }
        let loaded = std::fs::read(dir.join(round::ENGINE_FILE))
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                Shield::load(&CompiledEngine::from_bytes(bytes)).map_err(|e| e.to_string())
            });
        match loaded {
            Ok(shield) => Some(shield),
            Err(error) => {
                tracing::info!(%error, "stored filter engine unusable; building it again");
                self.needs_build = true;
                None
            }
        }
    }

    fn next_deadline(&self, instant: Instant, now: Timestamp) -> Option<Instant> {
        if self.round.is_some()
            || self.dir.is_none()
            || self.settings.current().blocking == Blocking::Off
        {
            return None;
        }
        let auto = self.settings.current().filter_updates == FilterUpdates::On;
        let build = self.needs_build && self.lists.all_usable();
        let at = match (auto, build) {
            (_, true) => now,
            (true, false) => self.lists.earliest_due(),
            (false, false) => return None,
        };
        let wait = u64::try_from(at.0.saturating_sub(now.0)).unwrap_or(0);
        Some((instant + Duration::from_millis(wait)).max(self.not_before))
    }

    /// Starts a round on its own thread: every list when `forced`, else the
    /// due ones. Returns whether one is running.
    fn start_round(&mut self, forced: bool) -> bool {
        if self.round.is_some() {
            return true;
        }
        let Some(dir) = &self.dir else {
            return false;
        };
        let auto = self.settings.current().filter_updates == FilterUpdates::On;
        let Some(plan) = self.lists.plan(dir, now(), forced, auto, self.needs_build) else {
            return false;
        };
        let (reports, receiver) = mpsc::channel();
        let job = Job {
            plan,
            reports,
            wake: (self.make_wake)(),
        };
        match self.send_job(job) {
            Ok(()) => {
                tracing::debug!(forced, "checking filter lists");
                self.round = Some(receiver);
                true
            }
            Err(error) => {
                tracing::error!(%error, "could not start the filter update");
                self.not_before = Instant::now() + RETRY_AFTER;
                false
            }
        }
    }

    /// Hands `job` to the worker thread, starting it (again, if it stopped)
    /// as needed.
    fn send_job(&mut self, job: Job) -> std::io::Result<()> {
        let job = match &self.worker {
            Some(worker) => match worker.jobs.send(job) {
                Ok(()) => return Ok(()),
                Err(mpsc::SendError(job)) => job,
            },
            None => job,
        };
        let worker = Worker::start()?;
        let sent = worker
            .jobs
            .send(job)
            .map_err(|_| std::io::Error::other("the filter update thread stopped at once"));
        self.worker = Some(worker);
        sent
    }

    fn apply(&mut self, report: RoundReport) {
        let changed = self.lists.apply(&report.outcomes, now());
        if let Some(database) = &self.database
            && let Err(error) = database.save_stored_lists(&changed)
        {
            tracing::error!(%error, "could not record the downloaded filter lists");
        }
        match report.engine {
            EngineOutcome::NotNeeded | EngineOutcome::Incomplete => {}
            EngineOutcome::Built(engine) => {
                self.needs_build = false;
                self.source = Source::Downloaded;
                if self.blocker.is_on() {
                    self.swap_engine(&engine);
                }
            }
            EngineOutcome::LostFiles => {
                self.lists.forget();
                if let Some(database) = &self.database
                    && let Err(error) = database.forget_stored_lists()
                {
                    tracing::error!(%error, "could not forget the lost filter lists");
                }
            }
        }
    }
}

impl State {
    /// Replaces the engine in use with `engine`. The old one is freed first,
    /// so the new one can reuse its memory instead of growing the heap by a
    /// whole engine; no request is checked in between, as both happen on the
    /// UI thread. If `engine` cannot be loaded, the bundled one is used.
    fn swap_engine(&mut self, engine: &CompiledEngine) {
        self.blocker.set(None);
        match Shield::load(engine) {
            Ok(shield) => {
                self.blocker.set(Some(shield));
                tracing::info!("updated filter lists in use");
            }
            Err(error) => {
                tracing::error!(%error, "could not use the updated lists");
                self.source = Source::Bundled;
                match Shield::bundled() {
                    Ok(shield) => self.blocker.set(Some(shield)),
                    Err(error) => tracing::error!(%error, "could not restore blocking"),
                }
            }
        }
    }
}

/// Runs `plan` with a real downloader, or reports every download failed
/// when none can be made.
fn run_round(plan: &RoundPlan) -> RoundReport {
    match Downloader::new() {
        Ok(mut downloader) => round::run(plan, &mut downloader),
        Err(error) => round::run(plan, &mut Unavailable(error)),
    }
}

/// Fails every download with the reason the downloader could not start.
struct Unavailable(FetchError);

impl Fetch for Unavailable {
    fn fetch(&mut self, _: &str, _: Option<&Validators>) -> Result<Fetched, FetchError> {
        Err(self.0.clone())
    }
}

#[cfg(test)]
#[path = "filters_tests.rs"]
mod tests;
