use std::path::PathBuf;

use ccusage_adapter_common::{
    collect_files_in_roots,
    roots::{self, RootsEnv},
};
use ccusage_core::Diagnostics;

pub(super) const ACAI_DATA_DIR_ENV: &str = "ACAI_DATA_DIR";
const SESSIONS_DIR_NAME: &str = "sessions";

fn data_roots() -> Vec<PathBuf> {
    roots::resolve(RootsEnv::List(ACAI_DATA_DIR_ENV), || {
        crate::cli::home::home_dir()
            .map(|home| home.join(".acai"))
            .into_iter()
            .collect()
    })
}

fn session_roots() -> Vec<PathBuf> {
    data_roots()
        .into_iter()
        .map(|root| {
            if root
                .file_name()
                .is_some_and(|name| name == SESSIONS_DIR_NAME)
            {
                root
            } else {
                root.join(SESSIONS_DIR_NAME)
            }
        })
        .collect()
}

pub(super) fn discover_session_files(diagnostics: &Diagnostics) -> Vec<PathBuf> {
    let mut files = collect_files_in_roots(
        &session_roots(),
        &|root, path| {
            path.parent() == Some(root)
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("session-") && name.ends_with(".json"))
        },
        diagnostics,
    );
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use ccusage_test_support::{Environment, fs_fixture};

    #[test]
    fn discovers_only_direct_session_json_files() {
        let fixture = fs_fixture!({
            "data/sessions/session-a.json": "{}",
            "data/sessions/session-b.json": "{}",
            "data/sessions/other.json": "{}",
            "data/sessions/nested/session-nested.json": "{}",
            "data/sessions/notes.txt": "",
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.path("data")).run(|| {
            assert_eq!(
                discover_session_files(&Diagnostics::new("acai")),
                [
                    fixture.path("data/sessions/session-a.json"),
                    fixture.path("data/sessions/session-b.json"),
                ]
            );
        });
    }

    #[test]
    fn accepts_a_sessions_root_directly() {
        let fixture = fs_fixture!({
            "sessions/session-a.json": "{}",
        });
        Environment::with_var(ACAI_DATA_DIR_ENV, fixture.path("sessions")).run(|| {
            assert_eq!(
                discover_session_files(&Diagnostics::new("acai")),
                [fixture.path("sessions/session-a.json")]
            );
        });
    }

    #[test]
    fn blank_data_dir_falls_back_to_home_acai() {
        let fixture = fs_fixture!({
            "home/.acai/sessions/session-a.json": "{}",
        });
        Environment::with_vars([
            (ACAI_DATA_DIR_ENV, Some(" , ".into())),
            ("HOME", Some(fixture.path("home").into())),
            ("USERPROFILE", None),
            ("HOMEDRIVE", None),
            ("HOMEPATH", None),
        ])
        .run(|| {
            assert_eq!(
                discover_session_files(&Diagnostics::new("acai")),
                [fixture.path("home/.acai/sessions/session-a.json")]
            );
        });
    }

    #[test]
    fn missing_home_discovers_no_files() {
        let fixture = fs_fixture!({});
        Environment::with_vars([
            (ACAI_DATA_DIR_ENV, None),
            ("HOME", None),
            ("USERPROFILE", None),
            ("HOMEDRIVE", None),
            ("HOMEPATH", None),
        ])
        .run(|| {
            assert!(discover_session_files(&Diagnostics::new("acai")).is_empty());
            assert!(fixture.root().exists());
        });
    }

    #[cfg(unix)]
    #[test]
    fn linked_roots_count_each_session_file_once() {
        let fixture = fs_fixture!({
            "real/sessions/session-a.json": "{}",
        });
        let real = fixture.path("real");
        let alias = fixture.path("alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        Environment::with_var(
            ACAI_DATA_DIR_ENV,
            format!("{},{}", alias.display(), real.display()),
        )
        .run(|| {
            assert_eq!(
                discover_session_files(&Diagnostics::new("acai")),
                [alias.join("sessions/session-a.json")]
            );
        });
    }
}
