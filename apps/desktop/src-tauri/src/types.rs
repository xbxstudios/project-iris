//! Writes the interface's copy of the types it shares with Rust, `apps/desktop/src/types.ts`.
use crate::control::{Command, UiState};
use iris_media::{Look, Place};
use std::{
    any::TypeId,
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use ts_rs::{Config, TypeVisitor, TS};

const HEAD: &str = "// Generated from the Rust types. Don't edit it: change them and run `pnpm types`.\n";

/// Every type that is reached, by its name in TypeScript.
struct Types {
    cfg: Config,
    found: BTreeMap<String, (TypeId, String)>,
}
impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Numbers, lists and the like have no declaration of their own.
        if T::output_path().is_none() {
            return;
        }
        let (name, id) = (T::ident(&self.cfg), TypeId::of::<T>());
        if let Some((other, _)) = self.found.get(&name) {
            assert!(*other == id, "two types are called {name} in TypeScript, give one #[ts(rename = \"…\")]");
            return;
        }
        let text = format!("\n{}export {}\n", T::docs().unwrap_or_default(), T::decl(&self.cfg));
        self.found.insert(name, (id, text));
        T::visit_dependencies(self);
    }
}

fn generate() -> String {
    // JSON has only one kind of number, and none of ours is too large for it.
    let mut t = Types { cfg: Config::new().with_large_int("number"), found: BTreeMap::new() };
    t.visit::<UiState>();
    t.visit::<Command>();
    t.visit::<Look>();
    t.visit::<Place>();
    t.found.into_values().fold(HEAD.into(), |all, (_, text)| all + &text)
}

fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/types.ts")
}
/// Prettier formats the file afterwards. This leaves out everything it may change.
fn plain(text: &str) -> String {
    text.replace(|c: char| c.is_whitespace() || ",;'\"".contains(c), "").replace("=|", "=")
}

#[test]
fn the_interface_has_the_newest_types() {
    let old = std::fs::read_to_string(file()).unwrap_or_default();
    // Not assert_eq, which would print both files.
    assert!(plain(&old) == plain(&generate()), "src/types.ts is out of date, run `pnpm types` in apps/desktop");
}
/// Not a test: `pnpm types` runs it to write the file.
#[test]
#[ignore = "writes a file"]
fn write_types() {
    std::fs::write(file(), generate()).unwrap();
}
