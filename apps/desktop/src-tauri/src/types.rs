//! Writes TypeScript's copies of the Rust types: `apps/desktop/src/types.ts` for the interface and
//! `apps/phone/src/protocol.ts` for the phone page.
use crate::control::{Command, UiState};
use iris_core::protocol::{ClientMsg, ServerMsg, VERSION};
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

fn generate(head: &str, visit: impl FnOnce(&mut Types)) -> String {
    // JSON has only one kind of number, and none of ours is too large for it.
    let mut t = Types { cfg: Config::new().with_large_int("number"), found: BTreeMap::new() };
    visit(&mut t);
    t.found.into_values().fold(head.into(), |all, (_, text)| all + &text)
}

/// Each file, from `apps`, with what belongs in it.
fn files() -> [(&'static str, String); 2] {
    let interface = generate(HEAD, |t| {
        t.visit::<UiState>();
        t.visit::<Command>();
        t.visit::<Look>();
        t.visit::<Place>();
    });
    let phone = generate(&format!("{HEAD}\nexport const PROTOCOL = {VERSION}\n"), |t| {
        t.visit::<ClientMsg>();
        t.visit::<ServerMsg>();
    });
    [("desktop/src/types.ts", interface), ("phone/src/protocol.ts", phone)]
}
fn path(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file)
}
/// `pnpm format` formats the files afterwards. This leaves out everything it may change.
fn plain(text: &str) -> String {
    text.replace(|c: char| c.is_whitespace() || ",;'\"()".contains(c), "").replace("=|", "=")
}

#[test]
fn typescript_has_the_newest_types() {
    for (file, new) in files() {
        let old = std::fs::read_to_string(path(file)).unwrap_or_default();
        // Not assert_eq, which would print both files.
        assert!(plain(&old) == plain(&new), "apps/{file} is out of date, run `pnpm types` in apps/desktop");
    }
}
/// Not a test: `pnpm types` runs it to write the files.
#[test]
#[ignore = "writes files"]
fn write_types() {
    for (file, new) in files() {
        std::fs::write(path(file), new).unwrap();
    }
}
