use std::borrow::Cow;
use std::fs;
use std::path::Path;

use vb_engine::{
    ApiCall, ApiMethod, ApiReply, FilterDecision, InternalApi as _, RequestFilter as _,
    ResourceKind, ResourceRequest, Url,
};
use vb_shield::{FilterList, ListVersion, bundled_facts};
use vb_storage::{Settings, StoredList};

use super::*;

/// A fresh directory under the system temporary directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vb-filters-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn host(list: FilterList) -> &'static str {
    match list {
        FilterList::Ads => "stored-ads.example",
        FilterList::Trackers => "stored-tracker.example",
        FilterList::PortugueseAds => "stored-anuncio.example",
    }
}

/// Stores every list in `dir`, newer than the bundled copies, recorded in
/// `database` as checked at `checked_at`; with the engine when `engine`.
fn store_lists(dir: &Path, database: &Database, checked_at: Timestamp, engine: bool) {
    let mut records = Vec::new();
    let mut texts = Vec::new();
    for list in FilterList::ALL {
        let bundled = bundled_facts(list).version.get();
        let version = ListVersion::new(bundled + 1).unwrap();
        let text = format!(
            "[Adblock Plus 2.0]\n! Title: {}\n! Version: {version}\n||{}^\n",
            list.title(),
            host(list)
        );
        fs::write(dir.join(list.file_name()), &text).unwrap();
        texts.push(text);
        records.push(StoredList {
            list: list.id().to_owned(),
            version: version.get(),
            rules: 1,
            sha256: "00".repeat(32),
            etag: None,
            last_modified: None,
            expires_secs: 4 * 24 * 3600,
            downloaded_at: checked_at,
            checked_at,
        });
    }
    database.save_stored_lists(&records).unwrap();
    if engine {
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let compiled = CompiledEngine::compile(&texts);
        fs::write(dir.join(round::ENGINE_FILE), compiled.as_bytes()).unwrap();
    }
}

fn filters(dir: Option<&Path>, database: Option<Rc<Database>>, settings: Settings) -> Filters {
    Filters::new(
        dir.map(Path::to_owned),
        database,
        Rc::new(SettingsStore::new(settings, None)),
        ShieldBlocker::off(),
        Box::new(|| Box::new(|| {})),
    )
}

fn blocks(filters: &Filters, url: &str) -> bool {
    let url = Url::parse(url).unwrap();
    let page = Url::parse("https://news.example/").unwrap();
    let blocker = filters.0.borrow().blocker.clone();
    let decision = blocker.check(&ResourceRequest {
        url: &url,
        page_url: Some(&page),
        kind: ResourceKind::Script,
    });
    decision == FilterDecision::Block
}

fn api_call<'a>(endpoint: &'a str, method: ApiMethod) -> ApiCall<'a> {
    ApiCall {
        page: "settings",
        endpoint,
        method,
        params: Vec::<(Cow<'a, str>, Cow<'a, str>)>::new(),
    }
}

#[test]
fn without_downloaded_lists_the_bundled_engine_is_used() {
    let scratch = Scratch::new("bundled");
    let database = Rc::new(Database::in_memory().unwrap());
    let filters = filters(Some(&scratch.0), Some(database), Settings::default());
    filters.start_blocking().unwrap();
    assert!(blocks(&filters, "https://www.googletagmanager.com/gtm.js"));
    assert_eq!(filters.0.borrow().source, Source::Bundled);
    // Every list is due, after the startup delay.
    let deadline = filters.next_deadline().unwrap();
    assert!(deadline >= filters.0.borrow().not_before);
}

#[test]
fn the_stored_engine_is_used_when_every_list_is_stored() {
    let scratch = Scratch::new("stored");
    let database = Rc::new(Database::in_memory().unwrap());
    store_lists(&scratch.0, &database, now(), true);
    let filters = filters(Some(&scratch.0), Some(database), Settings::default());
    filters.start_blocking().unwrap();
    assert_eq!(filters.0.borrow().source, Source::Downloaded);
    assert!(blocks(&filters, "https://stored-anuncio.example/a.js"));
    // Checked just now: nothing due for days.
    let deadline = filters.next_deadline().unwrap();
    assert!(deadline > Instant::now() + Duration::from_secs(24 * 3600));
}

#[test]
fn an_unusable_stored_engine_is_built_again_without_downloading() {
    let scratch = Scratch::new("rebuild");
    let database = Rc::new(Database::in_memory().unwrap());
    store_lists(&scratch.0, &database, now(), false);
    fs::write(scratch.0.join(round::ENGINE_FILE), b"damaged").unwrap();
    let settings = Settings {
        filter_updates: FilterUpdates::Off,
        ..Settings::default()
    };
    let filters = filters(Some(&scratch.0), Some(Rc::clone(&database)), settings);
    filters.start_blocking().unwrap();
    assert_eq!(filters.0.borrow().source, Source::Bundled);
    assert!(filters.next_deadline().is_some(), "a build is planned");

    // Run the build round on its thread, as the window would.
    let mut state = filters.0.borrow_mut();
    assert!(state.start_round(false));
    let report = state.round.take().unwrap().recv().unwrap();
    assert!(
        report
            .outcomes
            .iter()
            .all(|(_, outcome)| *outcome == round::ListOutcome::NotAsked),
        "nothing downloaded"
    );
    state.apply(report);
    drop(state);
    assert_eq!(filters.0.borrow().source, Source::Downloaded);
    assert!(blocks(&filters, "https://stored-tracker.example/p"));
    assert!(scratch.0.join(round::ENGINE_FILE).metadata().unwrap().len() > 7);
    assert!(filters.next_deadline().is_none(), "updates are off");

    // A second round runs on the same worker thread.
    let mut state = filters.0.borrow_mut();
    state.needs_build = true;
    assert!(state.start_round(false));
    let report = state.round.take().unwrap().recv().unwrap();
    assert!(matches!(report.engine, EngineOutcome::Built(_)));
}

#[test]
fn nothing_is_planned_without_a_profile_or_with_blocking_off() {
    let temporary = filters(None, None, Settings::default());
    assert_eq!(temporary.next_deadline(), None);
    let reply = temporary.call(&api_call("update_filters", ApiMethod::Post));
    assert_eq!(reply, ApiReply::Failed);

    let scratch = Scratch::new("off");
    let off = Settings {
        blocking: Blocking::Off,
        ..Settings::default()
    };
    let filters = filters(Some(&scratch.0), None, off);
    assert_eq!(filters.next_deadline(), None);
}

#[test]
fn lost_list_files_are_forgotten() {
    let scratch = Scratch::new("lost");
    let database = Rc::new(Database::in_memory().unwrap());
    store_lists(&scratch.0, &database, now(), true);
    let filters = filters(
        Some(&scratch.0),
        Some(Rc::clone(&database)),
        Settings::default(),
    );
    filters.0.borrow_mut().apply(RoundReport {
        outcomes: Vec::new(),
        engine: EngineOutcome::LostFiles,
    });
    assert!(database.stored_lists().unwrap().is_empty());
    assert!(!filters.0.borrow().lists.all_usable());
}

#[test]
fn the_settings_page_sees_the_lists_in_use() {
    let scratch = Scratch::new("api");
    let filters = filters(Some(&scratch.0), None, Settings::default());
    let ApiReply::Json(json) = filters.call(&api_call("filter_lists", ApiMethod::Get)) else {
        panic!("expected JSON");
    };
    assert!(json.starts_with(
        r#"{"state":"idle","source":"bundled","lists":[{"title":"EasyList","version":""#
    ));
    let version = bundled_facts(FilterList::PortugueseAds).version;
    assert!(json.contains(&format!(
        r#"{{"title":"EasyList Portuguese","version":"{version}","checked":null,"last":""}}"#
    )));
    for (endpoint, method) in [
        ("filter_lists", ApiMethod::Post),
        ("update_filters", ApiMethod::Get),
    ] {
        assert_eq!(
            filters.call(&api_call(endpoint, method)),
            ApiReply::BadRequest
        );
    }
    assert_eq!(
        filters.call(&api_call("other", ApiMethod::Get)),
        ApiReply::NotFound
    );
}

#[test]
fn an_engine_that_cannot_load_falls_back_to_the_bundled_one() {
    let scratch = Scratch::new("swap");
    let filters = filters(Some(&scratch.0), None, Settings::default());
    filters.start_blocking().unwrap();
    filters.0.borrow_mut().apply(RoundReport {
        outcomes: Vec::new(),
        engine: EngineOutcome::Built(CompiledEngine::from_bytes(b"damaged".to_vec())),
    });
    assert_eq!(filters.0.borrow().source, Source::Bundled);
    assert!(blocks(&filters, "https://www.googletagmanager.com/gtm.js"));
}
