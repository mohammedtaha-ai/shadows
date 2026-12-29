//! The structures that come with Shadows, one file a version. A file that shipped never
//! changes and never leaves this list: a project may still use it.

use crate::{BaseStandards, Standards, StructureRef, file};
use std::sync::OnceLock;

/// The structure a project has until the person chooses another.
pub(crate) const DEFAULT: &str = "full";
/// The person's own versions are numbered from here, above every shipped one.
pub(crate) const FIRST_OWN_VERSION: i64 = 1000;

struct Source {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    /// Added to the file's own number, so no two shipped versions share one.
    /// Full's is 0: its numbers are already recorded in older databases.
    from: i64,
    file: &'static str,
}

const SOURCES: &[Source] = &[
    Source {
        id: DEFAULT,
        name: "Full",
        about: "Separate backend, database, api and interface, with business rules that know no \
                framework. For a product that will grow for years.",
        from: 0,
        file: include_str!("shipped/full.yaml"),
    },
    Source {
        id: "small",
        name: "Small",
        about: "A few folders: where requests come in, what each feature does, and the data. For \
                an app of a few features.",
        from: 100,
        file: include_str!("shipped/small.yaml"),
    },
    Source {
        id: "laravel",
        name: "Laravel",
        about: "Laravel's own folders: thin controllers, form requests, actions and Eloquent \
                models, with React pages or Blade views.",
        from: 200,
        file: include_str!("shipped/laravel.yaml"),
    },
    Source {
        id: "react",
        name: "React",
        about: "A React app over a server that already exists: routes, features, one place that \
                calls the server, and shared components.",
        from: 300,
        file: include_str!("shipped/react.yaml"),
    },
];

pub(crate) struct Shipped {
    pub about: &'static str,
    pub base: BaseStandards,
}

/// Every shipped version, oldest first within a structure.
pub(crate) fn all() -> &'static [Shipped] {
    static ALL: OnceLock<Vec<Shipped>> = OnceLock::new();
    ALL.get_or_init(|| {
        SOURCES
            .iter()
            .map(|source| {
                let (number, content) =
                    file::shipped(source.file).expect("a valid shipped structure");
                Shipped {
                    about: source.about,
                    base: BaseStandards {
                        version: source.from + number,
                        structure: StructureRef {
                            id: source.id.into(),
                            name: source.name.into(),
                            number,
                        },
                        parts: content.parts,
                        rules: content.rules,
                    },
                }
            })
            .collect()
    })
}

impl Standards {
    /// The newest Full: what a project uses until it chooses.
    pub fn base() -> &'static BaseStandards {
        all()
            .iter()
            .rev()
            .map(|shipped| &shipped.base)
            .find(|base| base.structure.id == DEFAULT)
            .expect("Full ships")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_shipped_structure_passes_the_check_a_persons_own_one_does() {
        for shipped in super::all() {
            let content = crate::StructureContent {
                parts: shipped.base.parts.clone(),
                rules: shipped.base.rules.clone(),
            };
            if let Err(message) = content.check() {
                panic!("{}: {message}", shipped.base.structure.name);
            }
            assert!(shipped.base.version < super::FIRST_OWN_VERSION);
        }
    }
}
