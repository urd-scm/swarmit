//! Factories to start from. Each is copied into the project, which then owns it: nothing
//! of a template stays in the engine.

/// A factory to start from.
pub struct Template {
    /// Its name.
    pub name: &'static str,
    /// Who it suits.
    pub about: &'static str,
    /// Its files, as paths from the project's folder and their texts.
    pub files: &'static [(&'static str, &'static str)],
}

macro_rules! files {
    ($name:literal: $($path:literal),+ $(,)?) => {
        &[$(($path, include_str!(concat!("../templates/", $name, "/", $path)))),+]
    };
}

/// Every template, the simplest first.
pub const TEMPLATES: &[Template] = &[
    Template {
        name: "quick",
        about: "one process: build, check, approve",
        files: files!("quick": "factory.toml", "roles/build.md", "packages/first-change.md"),
    },
    Template {
        name: "software",
        about: "features, tests first, and questions to answer",
        files: files!("software":
            "factory.toml", "roles/build.md", "roles/tests.md", "roles/review.md",
            "roles/research.md", "roles/split.md", "packages/first-change.md"),
    },
    Template {
        name: "product",
        about: "software, then releases, incidents and announcements",
        files: files!("product":
            "factory.toml", "roles/build.md", "roles/tests.md", "roles/review.md",
            "roles/research.md", "roles/find-cause.md", "roles/draft.md",
            "roles/split.md",
            "packages/first-change.md"),
    },
];
