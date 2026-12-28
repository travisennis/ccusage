use std::path::PathBuf;

use ccusage_adapter_common::{
    collect_files_in_roots,
    roots::{self, RootsEnv},
};
use ccusage_core::Diagnostics;

pub(super) const CAKE_DATA_DIR_ENV: &str = "CAKE_DATA_DIR";
const TELEMETRY_DIR_NAME: &str = "session-telemetry";

fn data_roots() -> Vec<PathBuf> {
    roots::resolve(RootsEnv::List(CAKE_DATA_DIR_ENV), || {
        crate::cli::home::home_dir()
            .map(|home| home.join(".cache").join("cake"))
            .into_iter()
            .collect()
    })
}

fn telemetry_roots() -> Vec<PathBuf> {
    data_roots()
        .into_iter()
        .map(|root| {
            if root
                .file_name()
                .is_some_and(|name| name == TELEMETRY_DIR_NAME)
            {
                root
            } else {
                root.join(TELEMETRY_DIR_NAME)
            }
        })
        .collect()
}

pub(super) fn discover_telemetry_files(diagnostics: &Diagnostics) -> Vec<PathBuf> {
    let mut files = collect_files_in_roots(
        &telemetry_roots(),
        &|_, path| {
            path.extension()
                .is_some_and(|extension| extension == "ndjson")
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
    fn discovers_ndjson_files_recursively_from_cache_and_telemetry_roots() {
        let fixture = fs_fixture!({
            "cache/session-telemetry/day-a.ndjson": "",
            "cache/session-telemetry/nested/day-b.ndjson": "",
            "cache/session-telemetry/notes.txt": "",
            "direct/session-telemetry/day-c.ndjson": "",
        });
        let cache = fixture.path("cache");
        let direct = fixture.path("direct/session-telemetry");
        Environment::with_var(
            CAKE_DATA_DIR_ENV,
            format!("{},{}", cache.display(), direct.display()),
        )
        .run(|| {
            assert_eq!(
                discover_telemetry_files(&Diagnostics::new("cake")),
                [
                    fixture.path("cache/session-telemetry/day-a.ndjson"),
                    fixture.path("cache/session-telemetry/nested/day-b.ndjson"),
                    fixture.path("direct/session-telemetry/day-c.ndjson"),
                ]
            );
        })
    }

    #[test]
    fn blank_data_dir_falls_back_to_home_cache() {
        let fixture = fs_fixture!({
            "home/.cache/cake/session-telemetry/day.ndjson": "",
        });
        Environment::with_vars([
            (CAKE_DATA_DIR_ENV, Some(" , ".into())),
            ("HOME", Some(fixture.path("home").into())),
            ("USERPROFILE", None),
            ("HOMEDRIVE", None),
            ("HOMEPATH", None),
        ])
        .run(|| {
            assert_eq!(
                discover_telemetry_files(&Diagnostics::new("cake")),
                [fixture.path("home/.cache/cake/session-telemetry/day.ndjson")]
            );
        })
    }

    #[test]
    fn missing_home_discovers_no_files() {
        let fixture = fs_fixture!({});
        Environment::with_vars([
            (CAKE_DATA_DIR_ENV, None),
            ("HOME", None),
            ("USERPROFILE", None),
            ("HOMEDRIVE", None),
            ("HOMEPATH", None),
        ])
        .run(|| {
            assert!(discover_telemetry_files(&Diagnostics::new("cake")).is_empty());
            assert!(fixture.root().exists());
        })
    }

    #[cfg(unix)]
    #[test]
    fn linked_roots_count_each_telemetry_file_once() {
        let fixture = fs_fixture!({
            "real/session-telemetry/day.ndjson": "",
        });
        let real = fixture.path("real");
        let alias = fixture.path("alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        Environment::with_var(
            CAKE_DATA_DIR_ENV,
            format!("{},{}", alias.display(), real.display()),
        )
        .run(|| {
            assert_eq!(
                discover_telemetry_files(&Diagnostics::new("cake")),
                [alias.join("session-telemetry/day.ndjson")]
            );
        })
    }
}
