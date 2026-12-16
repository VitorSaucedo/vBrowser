use std::collections::HashMap;

use vb_shield::{Decision, HeaderError, ResourceKind, Shield};

use super::*;

const OLD: &str = "202612150000";
const NEW: &str = "202612160000";

/// Answers from a table instead of the network, and records what was asked.
#[derive(Default)]
struct FakeServer {
    answers: HashMap<&'static str, Result<Fetched, FetchError>>,
    asked: Vec<(String, Option<Validators>)>,
}

impl FakeServer {
    fn answer(mut self, list: FilterList, answer: Result<Fetched, FetchError>) -> Self {
        self.answers.insert(list.url(), answer);
        self
    }
}

impl Fetch for FakeServer {
    fn fetch(&mut self, url: &str, validators: Option<&Validators>) -> Result<Fetched, FetchError> {
        self.asked.push((url.to_owned(), validators.cloned()));
        self.answers
            .remove(url)
            .unwrap_or(Err(FetchError::Network("no answer".to_owned())))
    }
}

/// A list text with one blocking rule for `host`.
fn text(list: FilterList, version: &str, host: &str) -> String {
    format!(
        "[Adblock Plus 2.0]\n! Title: {}\n! Version: {version}\n||{host}^\n",
        list.title()
    )
}

fn body(list: FilterList, version: &str, host: &str) -> Result<Fetched, FetchError> {
    Ok(Fetched::Body {
        bytes: text(list, version, host).into_bytes(),
        validators: Validators {
            etag: Some(format!("\"{version}\"")),
            last_modified: None,
        },
    })
}

fn host(list: FilterList) -> &'static str {
    match list {
        FilterList::Ads => "ads.example",
        FilterList::Trackers => "tracker.example",
        FilterList::PortugueseAds => "anuncio.example",
    }
}

/// A fresh directory under the system temporary directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("vb-round-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Stores every list at version `OLD`, as an earlier round would have.
    fn with_stored_lists(self) -> Self {
        for list in FilterList::ALL {
            let path = self.0.join(list.file_name());
            fs::write(path, text(list, OLD, host(list))).unwrap();
        }
        self
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn plan(dir: &Path, stored: bool, fetch: bool) -> RoundPlan {
    RoundPlan {
        dir: dir.to_owned(),
        lists: FilterList::ALL
            .into_iter()
            .map(|list| ListPlan {
                list,
                current: ListFacts {
                    version: ListVersion::parse(OLD).unwrap(),
                    rules: 1,
                },
                validators: stored.then(|| Validators {
                    etag: Some("\"old\"".to_owned()),
                    last_modified: None,
                }),
                stored,
                fetch,
            })
            .collect(),
        build: false,
    }
}

fn blocks(engine: &EngineOutcome, url: &str) -> bool {
    let EngineOutcome::Built(engine) = engine else {
        panic!("expected an engine, got {engine:?}");
    };
    let shield = Shield::load(engine).unwrap();
    shield.check(url, "https://news.example/", ResourceKind::Script) == Decision::Block
}

#[test]
fn a_first_round_keeps_every_list_and_builds_the_engine() {
    let scratch = Scratch::new("first");
    let mut server = FakeServer::default();
    for list in FilterList::ALL {
        server = server.answer(list, body(list, NEW, host(list)));
    }
    let report = run(&plan(&scratch.0, false, true), &mut server);
    for (list, outcome) in &report.outcomes {
        let ListOutcome::Kept(kept) = outcome else {
            panic!("{list:?}: {outcome:?}");
        };
        assert!(kept.newer);
        assert_eq!(kept.version.to_string(), NEW);
        assert_eq!(kept.validators.etag.as_deref(), Some("\"202612160000\""));
        let stored = fs::read_to_string(scratch.0.join(list.file_name())).unwrap();
        assert_eq!(stored, text(*list, NEW, host(*list)));
    }
    assert!(blocks(&report.engine, "https://anuncio.example/a.js"));
    assert!(scratch.0.join(ENGINE_FILE).is_file());
    // Without validators: there is nothing to compare with yet.
    assert!(
        server
            .asked
            .iter()
            .all(|(_, validators)| validators.is_none())
    );
}

#[test]
fn one_new_list_is_combined_with_the_stored_ones() {
    let scratch = Scratch::new("combine").with_stored_lists();
    let mut server = FakeServer::default()
        .answer(
            FilterList::Ads,
            body(FilterList::Ads, NEW, "new-ads.example"),
        )
        .answer(FilterList::Trackers, Ok(Fetched::NotModified))
        .answer(FilterList::PortugueseAds, Ok(Fetched::NotModified));
    let report = run(&plan(&scratch.0, true, true), &mut server);
    assert!(matches!(report.outcomes[0].1, ListOutcome::Kept(_)));
    assert_eq!(report.outcomes[1].1, ListOutcome::Unchanged(None));
    assert!(blocks(&report.engine, "https://new-ads.example/a.js"));
    assert!(!blocks(&report.engine, "https://ads.example/a.js"));
    assert!(blocks(&report.engine, "https://tracker.example/p"));
    // Stored copies are asked for with their validators.
    assert!(
        server
            .asked
            .iter()
            .all(|(_, validators)| validators.is_some())
    );
}

#[test]
fn nothing_new_builds_nothing() {
    let scratch = Scratch::new("nothing").with_stored_lists();
    let mut server = FakeServer::default()
        .answer(FilterList::Ads, Ok(Fetched::NotModified))
        // Sent again in full, but the same version.
        .answer(FilterList::Trackers, body(FilterList::Trackers, OLD, "x"))
        .answer(FilterList::PortugueseAds, Ok(Fetched::NotModified));
    let report = run(&plan(&scratch.0, true, true), &mut server);
    let ListOutcome::Unchanged(Some(validators)) = &report.outcomes[1].1 else {
        panic!("{:?}", report.outcomes[1]);
    };
    assert_eq!(validators.etag.as_deref(), Some("\"202612150000\""));
    assert_eq!(report.engine, EngineOutcome::NotNeeded);
    assert!(!scratch.0.join(ENGINE_FILE).exists());
}

#[test]
fn lists_not_due_are_not_asked_for_but_can_be_rebuilt() {
    let scratch = Scratch::new("rebuild").with_stored_lists();
    let mut server = FakeServer::default();
    let mut rebuild = plan(&scratch.0, true, false);
    rebuild.build = true;
    let report = run(&rebuild, &mut server);
    assert!(server.asked.is_empty());
    assert!(
        report
            .outcomes
            .iter()
            .all(|(_, outcome)| *outcome == ListOutcome::NotAsked)
    );
    assert!(blocks(&report.engine, "https://ads.example/a.js"));
}

#[test]
fn a_failed_download_without_a_stored_copy_leaves_the_engine_incomplete() {
    let scratch = Scratch::new("incomplete");
    let mut server = FakeServer::default()
        .answer(FilterList::Ads, body(FilterList::Ads, NEW, "ads.example"))
        .answer(FilterList::Trackers, Err(FetchError::Timeout))
        .answer(FilterList::PortugueseAds, Err(FetchError::Status(503)));
    let report = run(&plan(&scratch.0, false, true), &mut server);
    assert!(matches!(report.outcomes[0].1, ListOutcome::Kept(_)));
    assert_eq!(
        report.outcomes[1].1,
        ListOutcome::Failed(Failure::Fetch(FetchError::Timeout))
    );
    assert_eq!(report.engine, EngineOutcome::Incomplete);
    // The accepted list waits in the profile for the next round.
    assert!(scratch.0.join(FilterList::Ads.file_name()).is_file());
}

#[test]
fn refused_downloads_never_replace_the_stored_copy() {
    let scratch = Scratch::new("refused").with_stored_lists();
    let page = Ok(Fetched::Body {
        bytes: b"<html>captive portal</html>".to_vec(),
        validators: Validators::default(),
    });
    let mut server = FakeServer::default()
        .answer(FilterList::Ads, page)
        .answer(
            FilterList::Trackers,
            body(FilterList::Trackers, "202612140000", "x"),
        )
        .answer(FilterList::PortugueseAds, Ok(Fetched::NotModified));
    let report = run(&plan(&scratch.0, true, true), &mut server);
    assert_eq!(
        report.outcomes[0].1,
        ListOutcome::Failed(Failure::Invalid(ListError::Header(HeaderError::NotAList)))
    );
    assert!(matches!(
        report.outcomes[1].1,
        ListOutcome::Failed(Failure::Invalid(ListError::Older { .. }))
    ));
    assert_eq!(report.engine, EngineOutcome::NotNeeded);
    for list in FilterList::ALL {
        let stored = fs::read_to_string(scratch.0.join(list.file_name())).unwrap();
        assert_eq!(stored, text(list, OLD, host(list)), "{list:?}");
    }
}

#[test]
fn a_lost_stored_file_is_reported() {
    let scratch = Scratch::new("lost").with_stored_lists();
    fs::remove_file(scratch.0.join(FilterList::Trackers.file_name())).unwrap();
    let mut server = FakeServer::default()
        .answer(FilterList::Ads, body(FilterList::Ads, NEW, "ads.example"))
        .answer(FilterList::Trackers, Ok(Fetched::NotModified))
        .answer(FilterList::PortugueseAds, Ok(Fetched::NotModified));
    let report = run(&plan(&scratch.0, true, true), &mut server);
    assert_eq!(report.engine, EngineOutcome::LostFiles);
}

#[test]
fn a_304_without_a_stored_copy_is_a_failure() {
    let scratch = Scratch::new("304");
    let mut server = FakeServer::default().answer(FilterList::Ads, Ok(Fetched::NotModified));
    let report = run(&plan(&scratch.0, false, true), &mut server);
    assert_eq!(
        report.outcomes[0].1,
        ListOutcome::Failed(Failure::Fetch(FetchError::Status(304)))
    );
}

#[test]
fn files_are_replaced_whole() {
    let scratch = Scratch::new("atomic");
    let path = scratch.0.join("list.txt");
    write_atomic(&path, b"first").unwrap();
    write_atomic(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    assert!(!path.with_extension("part").exists());
}
