use super::{App, DiffPane, Viewports};
use crate::event::{Event, ViewId};
use crate::model::{RowKind, Side, WorkStatus};
use crate::note::{Info, Note, Operation, Problem};
use crate::test_ports::{TestPorts, modified};

fn viewports() -> Viewports {
    Viewports {
        branches_graph: 5,
        branches_files: 5,
        branches_diff: 5,
        log: 5,
        diff_unstaged: 2,
        diff_staged: 2,
        diff_file: 2,
    }
}

/// Unlike the app helpers of other test files, this one keeps the calls recorded while loading.
fn diff_app(ports: &TestPorts) -> App {
    let mut app: App = App::new();
    app.set_viewports(viewports());
    app.handle(Event::SwitchView(ViewId::Diff), ports);
    app
}

fn run(app: &mut App, ports: &TestPorts, events: &[Event]) {
    for event in events {
        app.handle(*event, ports);
    }
}

fn selected_path(app: &App) -> Option<String> {
    app.diff().selected_file().map(|f| f.path.clone())
}

#[test]
fn reload_loads_status_and_first_diff() {
    let ports: TestPorts = TestPorts::with_files(&["a", "b"], &["s"]);
    let mut app: App = diff_app(&ports);
    ports.clear();
    run(&mut app, &ports, &[Event::Reload]);
    assert_eq!(
        ports.calls(),
        vec![
            "Info: reload",
            "refs",
            "commits 0 2000",
            "status",
            "diff Unstaged a"
        ]
    );
    assert!(app.diff().status().has_changes());
    assert_eq!(app.diff().side(), Side::Unstaged);
    assert_eq!(app.diff().pane(), DiffPane::Files);
    assert_eq!(app.diff().files(Side::Staged).len(), 1);
    assert_eq!(app.diff().rows()[1].text, "a");
    assert_eq!(app.diff().rows()[0].kind, RowKind::HunkHeader);
}

#[test]
fn moving_in_the_list_loads_diffs() {
    let ports: TestPorts = TestPorts::with_files(&["a", "b", "c"], &[]);
    let mut app: App = diff_app(&ports);
    ports.clear();
    run(
        &mut app,
        &ports,
        &[Event::MoveDown, Event::Bottom, Event::MoveDown],
    );
    assert_eq!(ports.calls(), vec!["diff Unstaged b", "diff Unstaged c"]);
    assert_eq!(app.diff().cursor(Side::Unstaged).offset(), 1);
    run(&mut app, &ports, &[Event::Top, Event::MoveUp]);
    assert_eq!(selected_path(&app), Some("a".to_string()));
}

#[test]
fn switching_lists_and_panes() {
    let ports: TestPorts = TestPorts::with_files(&["a"], &["s|t|u"]);
    let mut app: App = diff_app(&ports);
    ports.clear();
    run(&mut app, &ports, &[Event::SwitchList]);
    assert_eq!(app.diff().side(), Side::Staged);
    assert_eq!(ports.calls(), vec!["diff Staged s|t|u"]);
    run(&mut app, &ports, &[Event::NextPane]);
    assert_eq!(app.diff().pane(), DiffPane::FileDiff);
    run(&mut app, &ports, &[Event::Bottom, Event::SwitchList]);
    assert_eq!(app.diff().diff_cursor().selected(), 3);
    assert_eq!(app.diff().diff_cursor().offset(), 2);
    assert_eq!(app.diff().side(), Side::Staged);
    run(&mut app, &ports, &[Event::NextPane, Event::SwitchList]);
    assert_eq!(app.diff().pane(), DiffPane::Files);
    assert_eq!(app.diff().side(), Side::Unstaged);
}

#[test]
fn empty_list_has_no_diff() {
    let ports: TestPorts = TestPorts::with_files(&["a"], &[]);
    let mut app: App = diff_app(&ports);
    run(&mut app, &ports, &[Event::SwitchList]);
    assert_eq!(app.diff().rows(), &[]);
    assert_eq!(selected_path(&app), None);
}

#[test]
fn reload_keeps_selected_file_or_moves_to_next() {
    let ports: TestPorts = TestPorts::with_files(&["a", "b", "c"], &[]);
    let mut app: App = diff_app(&ports);
    run(&mut app, &ports, &[Event::MoveDown]);
    *ports.status.borrow_mut() = Some(WorkStatus {
        unstaged: vec![modified("0"), modified("a"), modified("b"), modified("c")],
        staged: vec![],
    });
    run(&mut app, &ports, &[Event::Reload]);
    assert_eq!(selected_path(&app), Some("b".to_string()));
    *ports.status.borrow_mut() = Some(WorkStatus {
        unstaged: vec![modified("0"), modified("a"), modified("c")],
        staged: vec![],
    });
    run(&mut app, &ports, &[Event::Reload]);
    assert_eq!(selected_path(&app), Some("c".to_string()));
}

#[test]
fn failures_are_shown_in_the_status_line() {
    let ports: TestPorts = TestPorts::with_files(&["a"], &[]);
    let mut app: App = diff_app(&ports);
    *ports.status.borrow_mut() = None;
    run(&mut app, &ports, &[Event::Reload]);
    assert_eq!(
        app.note(),
        &Note::Problem(Problem::Failed(Operation::ReloadingChanges))
    );
    assert_eq!(selected_path(&app), Some("a".to_string()));
    let failing: TestPorts = TestPorts {
        diff_fails: true,
        ..TestPorts::with_files(&["a"], &[])
    };
    run(&mut app, &failing, &[Event::Reload]);
    assert_eq!(
        app.note(),
        &Note::Problem(Problem::Failed(Operation::LoadingDiff))
    );
    assert_eq!(app.diff().rows(), &[]);
}

#[test]
fn search_selects_matching_file() {
    let ports: TestPorts = TestPorts::with_files(&["src/a.rs", "doc/b.md", "src/c.rs"], &[]);
    let mut app: App = diff_app(&ports);
    run(&mut app, &ports, &[Event::StartSearch]);
    for c in "MD".chars() {
        app.handle(Event::Input(c), &ports);
    }
    run(&mut app, &ports, &[Event::InputSubmit]);
    assert_eq!(selected_path(&app), Some("doc/b.md".to_string()));
    assert_eq!(app.diff().pane(), DiffPane::Files);
    run(
        &mut app,
        &ports,
        &[Event::StartSearch, Event::Input('z'), Event::InputSubmit],
    );
    assert_eq!(
        app.note(),
        &Note::Info(Info::PatternNotFound {
            term: "z".to_string()
        })
    );
}

fn search(app: &mut App, ports: &TestPorts, term: &str) {
    app.handle(Event::StartSearch, ports);
    for c in term.chars() {
        app.handle(Event::Input(c), ports);
    }
    app.handle(Event::InputSubmit, ports);
}

#[test]
fn search_in_the_file_diff_moves_the_diff_cursor() {
    // The rows: the hunk header, then x, foo, y and Foo.
    let ports: TestPorts = TestPorts::with_files(&["x|foo|y|Foo", "foo"], &[]);
    let mut app: App = diff_app(&ports);
    run(&mut app, &ports, &[Event::NextPane]);
    ports.clear();
    search(&mut app, &ports, "foo");
    assert_eq!(app.diff().diff_cursor().selected(), 2);
    assert_eq!(app.note(), &Note::None);
    run(&mut app, &ports, &[Event::SearchNext]);
    assert_eq!(app.diff().diff_cursor().selected(), 4);
    assert_eq!(app.diff().diff_cursor().offset(), 3);
    run(&mut app, &ports, &[Event::SearchNext]);
    assert_eq!(app.diff().diff_cursor().selected(), 2);
    assert_eq!(app.note(), &Note::Info(Info::SearchWrapped));
    run(&mut app, &ports, &[Event::SearchPrevious]);
    assert_eq!(app.diff().diff_cursor().selected(), 4);
    assert_eq!(app.note(), &Note::Info(Info::SearchWrapped));
    search(&mut app, &ports, "@@");
    assert_eq!(app.diff().diff_cursor().selected(), 0);
    search(&mut app, &ports, "z");
    assert_eq!(
        app.note(),
        &Note::Info(Info::PatternNotFound {
            term: "z".to_string()
        })
    );
    assert_eq!(app.diff().diff_cursor().selected(), 0);
    assert_eq!(app.diff().pane(), DiffPane::FileDiff);
    assert_eq!(selected_path(&app), Some("x|foo|y|Foo".to_string()));
    assert_eq!(ports.calls(), Vec::<String>::new());
}

#[test]
fn search_in_the_file_diff_extends_a_line_selection() {
    let ports: TestPorts = TestPorts::with_files(&["x|foo|y"], &[]);
    let mut app: App = diff_app(&ports);
    run(
        &mut app,
        &ports,
        &[Event::NextPane, Event::MoveDown, Event::StartSelection],
    );
    search(&mut app, &ports, "y");
    assert_eq!(app.diff().selection(), Some((1, 3)));
}

#[test]
fn search_term_is_shared_by_the_panes() {
    let ports: TestPorts = TestPorts::with_files(&["a", "b|a"], &[]);
    let mut app: App = diff_app(&ports);
    search(&mut app, &ports, "b");
    assert_eq!(selected_path(&app), Some("b|a".to_string()));
    ports.clear();
    run(&mut app, &ports, &[Event::NextPane, Event::SearchNext]);
    assert_eq!(app.diff().diff_cursor().selected(), 1);
    assert_eq!(selected_path(&app), Some("b|a".to_string()));
    run(&mut app, &ports, &[Event::NextPane, Event::SearchNext]);
    assert_eq!(selected_path(&app), Some("b|a".to_string()));
    assert_eq!(app.note(), &Note::Info(Info::SearchWrapped));
    // Finding the selected file again keeps its diff and the diff cursor.
    assert_eq!(ports.calls(), Vec::<String>::new());
    assert_eq!(app.diff().diff_cursor().selected(), 1);
}

#[test]
fn resize_clamps_selections() {
    let ports: TestPorts = TestPorts::with_files(&["a", "b", "c"], &["s"]);
    let mut app: App = diff_app(&ports);
    run(
        &mut app,
        &ports,
        &[Event::Bottom, Event::NextPane, Event::Bottom],
    );
    app.set_viewports(Viewports {
        diff_unstaged: 1,
        diff_file: 1,
        ..viewports()
    });
    assert_eq!(app.diff().cursor(Side::Unstaged).offset(), 2);
    assert_eq!(app.diff().diff_cursor().offset(), 1);
}
