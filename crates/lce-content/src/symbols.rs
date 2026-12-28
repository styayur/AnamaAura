//! Exact identifiers over the same verified and bounded documents as text search.
//! Reference candidates denote spelling, never binding or call graph edges.
use crate::catalog::Catalog;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::Arc,
};
use tree_sitter::{InputEdit, Language, Node, ParseOptions, Parser, Point, Tree};

const MAX_BYTES: usize = 6 * 1024 * 1024;
const MAX_ENTRIES: usize = 150_000;
const MAX_HITS: usize = 4096;

fn grammar(path: &Path) -> Option<(&'static str, Language)> {
    Some(
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "rs" => ("rust", tree_sitter_rust::LANGUAGE.into()),
            "ts" => (
                "typescript",
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            ),
            "tsx" => ("tsx", tree_sitter_typescript::LANGUAGE_TSX.into()),
            "js" | "jsx" | "mjs" => ("javascript", tree_sitter_javascript::LANGUAGE.into()),
            "py" => ("python", tree_sitter_python::LANGUAGE.into()),
            "c" | "h" => ("c", tree_sitter_c::LANGUAGE.into()),
            "cc" | "cpp" | "hpp" => ("cpp", tree_sitter_cpp::LANGUAGE.into()),
            _ => return None,
        },
    )
}

#[derive(Debug, Default, Serialize)]
pub struct ParseReport {
    pub parsed: usize,
    pub incremental: usize,
    pub reused: usize,
    pub syntax_errors: usize,
    pub unsupported: usize,
    pub truncated: bool,
    pub indexed_bytes: usize,
    pub identifiers: usize,
}

#[derive(Debug, Serialize)]
pub struct Hit<'a> {
    pub path: &'a Path,
    pub line: usize,
    pub column_utf8: usize,
    pub kind: &'static str,
    pub language: &'static str,
    pub source: &'static str,
    pub snippet: String,
}
#[derive(Debug)]
struct Occurrence {
    start: usize,
    end: usize,
    point: Point,
    kind: &'static str,
}
#[derive(Debug)]
struct Unit {
    body: Arc<str>,
    tree: Tree,
    items: Vec<Occurrence>,
    language: &'static str,
}
#[derive(Debug, Default)]
pub struct SymbolIndex {
    units: BTreeMap<PathBuf, Unit>,
}

fn position(bytes: &[u8]) -> Point {
    Point::new(
        bytes.iter().filter(|&&b| b == b'\n').count(),
        bytes
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(bytes.len(), |n| bytes.len() - n - 1),
    )
}

// A common prefix and suffix give one valid edit even for several simultaneous
// replacements. Tree-sitter columns and edit coordinates count UTF-8 bytes.
fn edit(old: &str, new: &str) -> InputEdit {
    let mut start = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(start) || !new.is_char_boundary(start) {
        start -= 1
    }
    let mut tail = old[start..]
        .bytes()
        .rev()
        .zip(new[start..].bytes().rev())
        .take_while(|(a, b)| a == b)
        .count();
    while !old.is_char_boundary(old.len() - tail) || !new.is_char_boundary(new.len() - tail) {
        tail -= 1
    }
    let old_end = old.len() - tail;
    let new_end = new.len() - tail;
    InputEdit {
        start_byte: start,
        old_end_byte: old_end,
        new_end_byte: new_end,
        start_position: position(&old.as_bytes()[..start]),
        old_end_position: position(&old.as_bytes()[..old_end]),
        new_end_position: position(&new.as_bytes()[..new_end]),
    }
}

fn definition(node: Node<'_>) -> Option<(Node<'_>, &'static str)> {
    if node.has_error() {
        return None;
    }
    let kind = match node.kind() {
        "function_item"
        | "function_definition"
        | "function_declaration"
        | "method_definition"
        | "generator_function_declaration" => "function",
        "function_signature_item" | "function_signature" | "method_signature" => "declaration",
        "struct_item"
        | "enum_item"
        | "trait_item"
        | "union_item"
        | "type_item"
        | "type_alias_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "struct_specifier"
        | "enum_specifier"
        | "type_definition" => "type",
        "class_definition"
        | "class_declaration"
        | "class_specifier"
        | "abstract_class_declaration" => "class",
        "mod_item" | "internal_module" | "namespace_definition" => "module",
        "const_item"
        | "static_item"
        | "macro_definition"
        | "variable_declarator"
        | "declaration" => "declaration",
        _ => return None,
    };
    let name = if let Some(name) = node.child_by_field_name("name") {
        name
    } else {
        let mut name = node.child_by_field_name("declarator")?;
        while let Some(inner) = name.child_by_field_name("declarator") {
            name = inner
        }
        name
    };
    (!name.is_missing() && !name.is_error() && name.end_byte() > name.start_byte())
        .then_some((name, kind))
}

fn parse(
    path: &Path,
    body: Arc<str>,
    old: Option<Unit>,
    limit: usize,
    stop: &dyn Fn() -> bool,
) -> Option<Unit> {
    let (language, lang) = grammar(path)?;
    let mut parser = Parser::new();
    parser.set_language(&lang).ok()?;
    let prior = old.map(|mut unit| {
        unit.tree.edit(&edit(&unit.body, &body));
        unit.tree
    });
    let mut progress = |_: &tree_sitter::ParseState| {
        if stop() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let tree = parser.parse_with_options(
        &mut |n, _| body.as_bytes().get(n..).unwrap_or_default(),
        prior.as_ref(),
        Some(ParseOptions::new().progress_callback(&mut progress)),
    )?;
    let mut items = Vec::new();
    let mut names = BTreeMap::new();
    let mut c = tree.walk();
    let mut visited = 0;
    'walk: loop {
        visited += 1;
        if visited % 256 == 0 && stop() {
            return None;
        }
        let node = c.node();
        if let Some((name, kind)) = definition(node) {
            names.insert(name.start_byte(), (name.end_byte(), kind));
        }
        if matches!(
            node.kind(),
            "identifier"
                | "type_identifier"
                | "field_identifier"
                | "property_identifier"
                | "namespace_identifier"
        ) && !node.is_missing()
            && !node.has_error()
            && !node.parent().is_some_and(|p| p.is_error())
        {
            let start = node.start_byte();
            let end = node.end_byte();
            let kind = names
                .get(&start)
                .filter(|(n, _)| *n == end)
                .map_or("reference_candidate", |(_, k)| *k);
            if items.len() >= limit {
                return None;
            }
            items.push(Occurrence {
                start,
                end,
                point: node.start_position(),
                kind,
            });
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                break 'walk;
            }
        }
    }
    drop(c);
    Some(Unit {
        body,
        tree,
        items,
        language,
    })
}

fn snippet(body: &str, start: usize) -> String {
    let before = body[..start].rsplit('\n').next().unwrap_or("");
    let offset = before.char_indices().rev().nth(59).map_or(0, |(n, _)| n);
    body[start - before.len() + offset..]
        .split(['\r', '\n'])
        .next()
        .unwrap_or("")
        .chars()
        .take(220)
        .collect()
}

impl SymbolIndex {
    pub fn refresh(&mut self, catalog: &Catalog, stop: &dyn Fn() -> bool) -> ParseReport {
        let mut report = ParseReport::default();
        let mut old = std::mem::take(&mut self.units);
        for (path, body) in catalog.sources() {
            if stop() {
                report.truncated = true;
                break;
            }
            if grammar(path).is_none() {
                report.unsupported += 1;
                continue;
            }
            if report.indexed_bytes + body.len() > MAX_BYTES || report.identifiers >= MAX_ENTRIES {
                report.truncated = true;
                continue;
            }
            let prev = old.remove(path);
            let unit = if prev
                .as_ref()
                .is_some_and(|u| u.body.as_ref() == body.as_ref())
            {
                report.reused += 1;
                prev.expect("checked reusable tree")
            } else {
                report.parsed += 1;
                report.incremental += usize::from(prev.is_some());
                let Some(unit) = parse(
                    path,
                    body.clone(),
                    prev,
                    MAX_ENTRIES - report.identifiers,
                    stop,
                ) else {
                    report.truncated = true;
                    continue;
                };
                unit
            };
            if unit.items.len() + report.identifiers > MAX_ENTRIES {
                report.truncated = true;
                continue;
            }
            report.syntax_errors += usize::from(unit.tree.root_node().has_error());
            report.indexed_bytes += body.len();
            report.identifiers += unit.items.len();
            self.units.insert(path.to_owned(), unit);
        }
        report
    }
    pub fn search<'a>(
        &'a self,
        catalog: &'a Catalog,
        query: &str,
        mode: &str,
        report: &mut ParseReport,
        stop: &dyn Fn() -> bool,
    ) -> Vec<Hit<'a>> {
        let mut hits = vec![];
        for role in ["definition", "references", "fallback"] {
            if mode != "all" && role != mode {
                continue;
            }
            for (path, body) in catalog.sources() {
                if stop() {
                    report.truncated = true;
                    return hits;
                }
                let unit = self.units.get(path);
                if role == "fallback" {
                    if unit.is_some_and(|u| !u.tree.root_node().has_error()) {
                        continue;
                    }
                    if let Some(start) = body.find(query) {
                        if hits.len() == MAX_HITS {
                            report.truncated = true;
                            return hits;
                        }
                        let pos = position(&body.as_bytes()[..start]);
                        hits.push(Hit {
                            path,
                            line: pos.row + 1,
                            column_utf8: pos.column + 1,
                            kind: "text_fallback",
                            language: grammar(path).map_or("unsupported", |(l, _)| l),
                            source: "literal substring",
                            snippet: snippet(body, start),
                        });
                    }
                } else if let Some(unit) = unit {
                    for item in &unit.items {
                        if (item.kind == "reference_candidate") != (role == "references")
                            || body.get(item.start..item.end) != Some(query)
                        {
                            continue;
                        }
                        if hits.len() == MAX_HITS {
                            report.truncated = true;
                            return hits;
                        }
                        hits.push(Hit {
                            path,
                            line: item.point.row + 1,
                            column_utf8: item.point.column + 1,
                            kind: item.kind,
                            language: unit.language,
                            source: "Tree-sitter",
                            snippet: snippet(body, item.start),
                        });
                    }
                }
            }
        }
        hits
    }
}

pub(crate) fn supported(path: &Path) -> bool {
    grammar(path).is_some()
}

/// Ephemeral, exact-query-only positions. No strings from the source, ASTs,
/// comments, references or snippets are retained in the supplemental index.
#[derive(Debug)]
pub struct Locations<'a> {
    query: &'a str,
    pub hits: Vec<Location>,
    pub files: usize,
    pub truncated: bool,
    bytes: usize,
}

#[derive(Debug, Serialize)]
pub struct Location {
    pub path: PathBuf,
    pub line: usize,
    pub column_utf8: usize,
    pub kind: &'static str,
    pub source: &'static str,
    pub language: &'static str,
}

impl<'a> Locations<'a> {
    pub fn new(query: &'a str) -> Self {
        Self {
            query,
            hits: vec![],
            files: 0,
            truncated: false,
            bytes: 0,
        }
    }
    pub(crate) fn extract(&mut self, path: &Path, body: String, stop: &dyn Fn() -> bool) {
        use crate::catalog::sensitive;
        if !supported(path) || sensitive(self.query) || self.query.is_empty() {
            return;
        }
        self.files += 1;
        self.bytes += body.len();
        if self.bytes > MAX_BYTES || stop() {
            self.truncated = true;
            return;
        }
        if !body.contains(self.query) {
            return;
        }
        let Some(unit) = parse(path, body.into(), None, MAX_ENTRIES, stop) else {
            self.truncated = true;
            return;
        };
        if unit.tree.root_node().has_error() {
            return;
        }
        for o in unit.items {
            if o.kind == "reference_candidate" || unit.body.get(o.start..o.end) != Some(self.query)
            {
                continue;
            }
            let line = unit.body[o.start - o.point.column..]
                .split('\n')
                .next()
                .unwrap_or("");
            if sensitive(line) {
                continue;
            }
            if self.hits.len() >= MAX_HITS {
                self.truncated = true;
                break;
            }
            self.hits.push(Location {
                path: path.to_owned(),
                line: o.point.row + 1,
                column_utf8: o.point.column + 1,
                kind: o.kind,
                source: "Tree-sitter declaration location only",
                language: unit.language,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_grammars_edit_utf8_and_cancel() {
        for (ext, body, kind) in [
            ("rs", "mod item {}", "module"),
            ("rs", "pub type item = usize;", "type"),
            ("rs", "pub fn item() {}", "function"),
            ("rs", "const item: i32=0;", "declaration"),
            ("py", "class item:\n    pass", "class"),
            ("js", "function item() {}", "function"),
            ("ts", "interface item {}", "type"),
            ("tsx", "function item(){return <div/>}", "function"),
            ("c", "void item(void) {}", "function"),
            ("cpp", "class item {};", "class"),
        ] {
            let path = PathBuf::from(format!("sample.{ext}"));
            let old = parse(&path, body.into(), None, 100, &|| false).unwrap();
            assert!(
                old.items
                    .iter()
                    .any(|o| o.kind == kind && &body[o.start..o.end] == "item"),
                "{ext}"
            );
            let new = format!("\n{}", body.replace("item", "next"));
            let unit = parse(&path, new.as_str().into(), Some(old), 100, &|| false).unwrap();
            assert!(unit
                .items
                .iter()
                .any(|o| o.kind == kind && o.point.row == 1 && &new[o.start..o.end] == "next"));
            assert!(parse(&path, body.into(), None, 0, &|| false).is_none());
        }
        let edit = edit("fn 地方(){}", "fn 地区(){}");
        assert_eq!(edit.start_byte, 6);
        assert_eq!(edit.new_end_position.column, 9);
        let large = "fn item() {}\n".repeat(10000);
        assert!(parse(Path::new("a.rs"), large.into(), None, MAX_ENTRIES, &|| true).is_none());
    }

    #[test]
    fn scoped_positions_cannot_enter_text_cache() {
        let dir = std::env::temp_dir().join(format!("aa-symbol-scope-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let roots = std::slice::from_ref(&dir);
        for (name, body) in [
            ("token.rs", "pub fn sample(){}"),
            ("private.rs", "pub fn sample(){}"),
            ("excluded.rs", "// password in fixture\nfn sample(){}"),
            ("inline.rs", "fn sample(){} // secret"),
            ("unstable.rs", "fn sample( {"),
            ("notes.txt", "sample"),
        ] {
            std::fs::write(dir.join(name), body).unwrap();
        }
        let mut cat = Catalog::default();
        let mut idx = SymbolIndex::default();
        cat.refresh(roots, &|| false);
        let mut stats = idx.refresh(&cat, &|| false);
        assert!(idx
            .search(&cat, "sample", "definition", &mut stats, &|| false)
            .is_empty());
        let hits = idx.search(&cat, "sample", "all", &mut stats, &|| false);
        assert!(hits.iter().any(|h| h.kind == "text_fallback"));
        assert_eq!(stats.syntax_errors, 1);
        let mut positions = Locations::new("sample");
        cat.refresh_source(roots, None, &|| false, Some(&mut positions));
        assert_eq!(positions.hits.len(), 2);
        assert!(positions
            .hits
            .iter()
            .all(|h| h.path.ends_with("token.rs") || h.path.ends_with("excluded.rs")));
        assert_eq!(cat.documents(), 2);
        assert!(cat.search_literal("password", None, &|| false).is_empty());
        assert!(!serde_json::to_string(&positions.hits)
            .unwrap()
            .contains("snippet"));
        cat.refresh(&[], &|| false);
        assert_eq!(idx.refresh(&cat, &|| false).identifiers, 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
