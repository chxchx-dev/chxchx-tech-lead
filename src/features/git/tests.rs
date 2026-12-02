//! End-to-end checks against real repositories in temporary folders.
use super::guide::{GuideFacts, Situation, guidance_for};
use super::*;
use crate::integrations::git::{self, Run};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

pub(super) struct Sandbox(PathBuf);

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git_available() -> bool {
    git::run(Path::new("."), &Run::new(["--version"]).read_only()).is_ok()
}

/// A repository with a local identity and `main` as its branch; `None` without git.
pub(super) fn repository(trusted: bool) -> Option<(Sandbox, Repository)> {
    if !git_available() {
        return None;
    }
    let dir = std::env::temp_dir().join(format!(
        "chxchx-git-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let sandbox = Sandbox(dir);
    let repo = Repository::init(&sandbox.0, trusted).unwrap();
    for args in [
        vec!["symbolic-ref", "HEAD", "refs/heads/main"],
        vec!["config", "user.name", "Prueba"],
        vec!["config", "user.email", "prueba@example.com"],
        vec!["config", "commit.gpgsign", "false"],
        vec!["config", "core.autocrlf", "false"],
    ] {
        git::run(&repo.root, &Run::new(args)).unwrap();
    }
    Some((sandbox, repo))
}

pub(super) fn write(repo: &Repository, name: &str, text: &str) {
    let path = repo.root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn a_project_outside_a_repository_is_reported_as_such() {
    if !git_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("chxchx-nogit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    // A temp folder is not inside any repository on a normal machine.
    let found = Repository::open(&dir, true).unwrap();
    let _ = fs::remove_dir_all(&dir);
    if let Some(repo) = found {
        assert!(
            repo.root.exists(),
            "an enclosing repository is acceptable, a broken one is not"
        );
    }
}

#[test]
fn stage_commit_history_and_branches_work_end_to_end() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    let status = repo.status().unwrap();
    assert!(status.initial);
    assert_eq!(status.entries[0].badge(), 'N');

    repo.stage(&["a.txt".to_owned()]).unwrap();
    assert_eq!(repo.status().unwrap().staged_entries().len(), 1);
    assert!(
        repo.commit("   ", false).is_err(),
        "an empty message is refused"
    );
    repo.commit("Primer commit", false).unwrap();
    let status = repo.status().unwrap();
    assert!(!status.initial && status.entries.is_empty());
    assert_eq!(status.head, "main");

    write(&repo, "a.txt", "uno\ndos\n");
    write(&repo, "nuevo/b.txt", "hola\n");
    let status = repo.status().unwrap();
    assert_eq!(status.changed_entries().len(), 2);
    assert!(repo.file_diff("a.txt", false).unwrap().contains("+dos"));
    assert!(
        repo.untracked_diff("nuevo/b.txt")
            .unwrap()
            .contains("+++ b/nuevo/b.txt")
    );
    repo.commit("Segundo", true).unwrap();

    let log = repo.log(50).unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].subject, "Segundo");
    assert!(log[0].refs.iter().any(|name| name.contains("main")));
    let files = repo.commit_files(&log[0].hash).unwrap();
    assert!(
        files
            .iter()
            .any(|file| file.path == "nuevo/b.txt" && file.status == "A")
    );
    assert!(
        repo.commit_diff(&log[0].hash, "a.txt")
            .unwrap()
            .contains("+dos")
    );
    assert_eq!(repo.commit_message(&log[0].hash).unwrap(), "Segundo");

    repo.create_branch("feature/uno", None).unwrap();
    assert_eq!(repo.status().unwrap().head, "feature/uno");
    repo.switch_branch("main", false).unwrap();
    let branches = repo.branches().unwrap();
    assert!(
        branches
            .iter()
            .any(|b| b.name == "feature/uno" && !b.current)
    );
    assert!(
        branches
            .first()
            .is_some_and(|b| b.current && b.name == "main")
    );
    repo.delete_branch("feature/uno", false).unwrap();
    assert!(repo.create_branch("nombre malo", None).is_err());
    assert!(repo.create_branch("-x", None).is_err());
}

#[test]
fn discarding_saves_a_backup_first_and_restores_the_files() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "original\n");
    repo.stage(&["a.txt".to_owned()]).unwrap();
    repo.commit("base", false).unwrap();

    write(&repo, "a.txt", "cambiado\n");
    write(&repo, "suelto.txt", "no rastreado\n");
    let status = repo.status().unwrap();
    let entries: Vec<GitEntry> = status.changed_entries().into_iter().cloned().collect();
    let backup = repo
        .discard(&entries, false)
        .unwrap()
        .expect("a backup folder");

    assert_eq!(
        fs::read_to_string(repo.root.join("a.txt")).unwrap(),
        "original\n"
    );
    assert!(!repo.root.join("suelto.txt").exists());
    assert!(
        fs::read_to_string(backup.join("changes.patch"))
            .unwrap()
            .contains("+cambiado")
    );
    assert_eq!(
        fs::read_to_string(backup.join("untracked/suelto.txt")).unwrap(),
        "no rastreado\n"
    );
    assert!(repo.status().unwrap().entries.is_empty());
}

#[test]
fn stash_round_trip_and_unsafe_paths_are_rejected() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    repo.stage(&["a.txt".to_owned()]).unwrap();
    repo.commit("base", false).unwrap();
    write(&repo, "a.txt", "dos\n");
    repo.stash_push("idea a medias", false).unwrap();
    let stashes = repo.stashes().unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(stashes[0].message.contains("idea a medias"));
    assert_eq!(
        fs::read_to_string(repo.root.join("a.txt")).unwrap(),
        "uno\n"
    );
    repo.stash_pop(0).unwrap();
    assert_eq!(
        fs::read_to_string(repo.root.join("a.txt")).unwrap(),
        "dos\n"
    );
    assert!(repo.stashes().unwrap().is_empty());

    for bad in ["../fuera.txt", "-n", "", "/etc/passwd"] {
        assert!(
            repo.stage(&[bad.to_owned()]).is_err(),
            "{bad:?} must be rejected"
        );
    }
    assert!(repo.commit_diff("no-es-hash", "a.txt").is_err());
    // A path that looks like a glob is taken literally.
    write(&repo, "[x].txt", "corchetes\n");
    repo.stage(&["[x].txt".to_owned()]).unwrap();
    assert!(
        repo.status()
            .unwrap()
            .staged_entries()
            .iter()
            .any(|e| e.path == "[x].txt")
    );
}

#[test]
fn untrusted_projects_never_run_the_repository_hooks() {
    let hook = "#!/bin/sh\nexit 1\n";
    for (trusted, commits) in [(true, false), (false, true)] {
        let Some((_keep, repo)) = repository(trusted) else {
            return;
        };
        let hooks = repo.root.join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        fs::write(hooks.join("pre-commit"), hook).unwrap();
        write(&repo, "a.txt", "x\n");
        repo.stage(&["a.txt".to_owned()]).unwrap();
        let result = repo.commit("con hook", false);
        // The hook only blocks when it is allowed to run (Windows needs Git's bundled sh).
        if commits {
            assert!(
                result.is_ok(),
                "untrusted: hook must be skipped: {result:?}"
            );
        } else if let Err(error) = &result {
            assert!(!error.message.is_empty());
        }
    }
}

#[test]
fn guidance_reads_a_real_repository() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    let facts = GuideFacts {
        merge_in_progress: repo.merge_in_progress(),
        has_remotes: !repo.remotes().unwrap().is_empty(),
        stash_count: 0,
    };
    assert!(!facts.merge_in_progress && !facts.has_remotes);
    write(&repo, "a.txt", "x\n");
    assert_eq!(
        guidance_for(&repo.status().unwrap(), &facts).situation,
        Situation::Changes
    );
    repo.stage(&["a.txt".to_owned()]).unwrap();
    assert_eq!(
        guidance_for(&repo.status().unwrap(), &facts).situation,
        Situation::ReadyToCommit
    );
    repo.commit("base", false).unwrap();
    assert_eq!(
        guidance_for(&repo.status().unwrap(), &facts).situation,
        Situation::Clean
    );
}

#[test]
fn the_history_does_not_show_stashes_as_commits() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    repo.stage(&["a.txt".to_owned()]).unwrap();
    repo.commit("base", false).unwrap();
    write(&repo, "a.txt", "dos\n");
    repo.stash_push("idea a medias", false).unwrap();

    let log = repo.log(50).unwrap();

    assert_eq!(repo.stashes().unwrap().len(), 1);
    assert_eq!(
        log.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(),
        ["base"],
        "a stash adds commits ('On main: …', 'index on main: …') that are not history"
    );
}

#[test]
fn a_failing_commit_hook_says_what_it_printed_even_on_stdout() {
    let Some((_sandbox, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    let hook = repo.root.join(".git/hooks/pre-commit");
    fs::write(
        &hook,
        "#!/bin/sh\necho 'Falta el ticket en el mensaje'\nexit 1\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let failure = repo
        .commit_paths("mensaje", &["a.txt".to_owned()], true)
        .unwrap_err();
    assert!(
        failure.message.contains("Falta el ticket"),
        "message was: {}",
        failure.message
    );
}

#[test]
fn a_new_branch_is_the_current_one_right_after_creating_it() {
    let Some((_sandbox, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    repo.commit_paths("primero", &["a.txt".to_owned()], true)
        .unwrap();
    repo.create_branch("trabajo", None).unwrap();
    assert_eq!(repo.status().unwrap().head, "trabajo");
    let branches = repo.branches().unwrap();
    assert!(
        branches
            .iter()
            .any(|branch| branch.name == "trabajo" && branch.current),
        "{branches:?}"
    );
    assert!(
        !branches
            .iter()
            .any(|branch| branch.name == "main" && branch.current)
    );
    write(&repo, "b.txt", "dos\n");
    repo.commit_paths("segundo", &["b.txt".to_owned()], false)
        .unwrap();
    let on_main = git::run(&repo.root, &Run::new(["rev-parse", "main"]).read_only()).unwrap();
    let on_work = git::run(&repo.root, &Run::new(["rev-parse", "trabajo"]).read_only()).unwrap();
    assert_ne!(
        on_main.text(),
        on_work.text(),
        "the commit went to the new branch"
    );
}

#[test]
fn pushing_a_branch_without_remote_or_upstream_explains_itself() {
    let Some((_sandbox, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    repo.commit_paths("primero", &["a.txt".to_owned()], true)
        .unwrap();
    repo.create_branch("trabajo", None).unwrap();
    let failure = repo.push(None).unwrap_err();
    assert!(!failure.message.trim().is_empty(), "{failure:?}");
}

#[test]
fn committing_files_without_changes_says_so_instead_of_a_bare_exit_code() {
    let Some((_sandbox, repo)) = repository(true) else {
        return;
    };
    write(&repo, "a.txt", "uno\n");
    repo.commit_paths("primero", &["a.txt".to_owned()], true)
        .unwrap();
    let failure = repo
        .commit_paths("otra vez", &["a.txt".to_owned()], false)
        .unwrap_err();
    assert_eq!(failure.problem, Problem::NothingToCommit, "{failure:?}");
    assert!(
        failure.message.contains("ya no tienen cambios"),
        "{failure:?}"
    );
}

#[test]
fn visual_merge_pauses_for_review_and_finishes_after_a_conflict_is_prepared() {
    let Some((_keep, repo)) = repository(true) else {
        return;
    };
    write(&repo, "note.txt", "base\n");
    repo.commit("base", true).unwrap();
    repo.create_branch("feature", None).unwrap();
    write(&repo, "note.txt", "incoming\n");
    repo.commit("feature", true).unwrap();
    repo.switch_branch("main", false).unwrap();

    let initial = repo.status().unwrap().oid;
    repo.merge_branch("feature", false, "main").unwrap();
    assert!(repo.merge_in_progress());
    assert_eq!(repo.status().unwrap().oid, initial);
    repo.abort_merge().unwrap();

    write(&repo, "note.txt", "current\n");
    repo.commit("current", true).unwrap();
    repo.merge_branch("feature", false, "main").unwrap();
    assert!(repo.finish_merge().is_err());
    let snapshot = repo.read_conflict("note.txt").unwrap();
    assert_eq!(snapshot.current.as_deref(), Some("current\n"));
    assert_eq!(snapshot.incoming.as_deref(), Some("incoming\n"));
    assert!(
        repo.resolve_conflict("note.txt", &snapshot, &snapshot.document.text)
            .is_err()
    );

    write(&repo, "note.txt", "current\nincoming\n");
    assert!(
        repo.resolve_conflict("note.txt", &snapshot, "stale\n")
            .is_err()
    );
    assert_eq!(
        fs::read_to_string(repo.root.join("note.txt")).unwrap(),
        "current\nincoming\n"
    );
    let saved = repo.read_conflict("note.txt").unwrap();
    repo.resolve_conflict("note.txt", &saved, &saved.document.text)
        .unwrap();
    repo.finish_merge().unwrap();
    assert!(!repo.merge_in_progress());
    assert!(repo.status().unwrap().entries.is_empty());
}
