//! Lexical and syntax checks for Rust source files.
use crate::lint::original_lines::OriginalLines;
use proc_macro2::Span;
use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
use std::collections::{BTreeSet, HashSet};
use syn::{
    Block, Expr, Stmt,
    visit::{self, Visit},
};

#[derive(Default)]
struct Audit {
    tuning: Option<BTreeSet<String>>,
    errors: Vec<String>,
    allowed: HashSet<(usize, usize)>,
}

fn yields(block: &Block) -> bool {
    if let Some(Stmt::Expr(expression, None)) = block.stmts.last() {
        return !matches!(
            expression,
            Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) | Expr::Assign(_)
        );
    }
    false
}

impl Audit {
    fn report(&mut self, span: Span, reason: &str) {
        self.errors.push(format!("{}: {reason}", span.start().line));
    }
    fn cited(&mut self, ident: &syn::Ident) {
        let missing = self
            .tuning
            .as_ref()
            .is_some_and(|cited| !cited.contains(&ident.to_string()));
        if missing {
            self.report(ident.span(), "missing tuning source in mapping/");
        }
    }
    fn permit_statement(&mut self, expr: &Expr) {
        self.permit(expr);
        if let Expr::If(branch) = expr {
            self.tail(&branch.then_branch);
            if let Some((_, other)) = &branch.else_branch {
                self.permit_statement(other);
                if let Expr::Block(value) = other.as_ref() {
                    self.tail(&value.block);
                }
            }
        }
    }
    fn permit(&mut self, expr: &Expr) {
        if let Expr::If(branch) = expr {
            let start = branch.if_token.span.start();
            self.allowed.insert((start.line, start.column));
        }
    }
    fn tail(&mut self, block: &Block) {
        if let Some(Stmt::Expr(expr, None)) = block.stmts.last() {
            self.permit(expr);
        }
    }
    fn parameter(&mut self, ident: &syn::Ident) {
        if ident.to_string().trim_start_matches("r#").chars().count() == 1 && ident != "_" {
            self.report(ident.span(), "single-character generic or lifetime");
        }
    }
    fn import_root(&mut self, tree: &syn::UseTree) {
        match tree {
            syn::UseTree::Path(path) => self.path_start(&path.ident),
            syn::UseTree::Group(group) => {
                for item in &group.items {
                    self.import_root(item);
                }
            }
            _ => {}
        }
    }
    fn path_start(&mut self, ident: &syn::Ident) {
        if ident == "super" || ident == "self" {
            self.report(ident.span(), "relative path");
        }
    }
}

impl<'tree> Visit<'tree> for Audit {
    fn visit_block(&mut self, block: &'tree Block) {
        for (index, statement) in block.stmts.iter().enumerate() {
            if let Stmt::Expr(expr, semicolon) = statement
                && (semicolon.is_some() || index + 1 < block.stmts.len())
            {
                self.permit_statement(expr);
            }
        }
        visit::visit_block(self, block);
    }
    fn visit_path(&mut self, path: &'tree syn::Path) {
        if path.segments.len() > 1
            && let Some(first) = path.segments.first()
        {
            self.path_start(&first.ident);
        }
        visit::visit_path(self, path);
    }
    fn visit_item_use(&mut self, item: &'tree syn::ItemUse) {
        self.import_root(&item.tree);
        visit::visit_item_use(self, item);
    }
    fn visit_use_glob(&mut self, glob: &'tree syn::UseGlob) {
        self.report(glob.star_token.span, "glob import");
    }
    fn visit_attribute(&mut self, attribute: &'tree syn::Attribute) {
        if attribute.path().is_ident("path") {
            self.report(attribute.pound_token.span, "path attribute");
        }
        visit::visit_attribute(self, attribute);
    }
    fn visit_generic_param(&mut self, param: &'tree syn::GenericParam) {
        match param {
            syn::GenericParam::Type(value) => self.parameter(&value.ident),
            syn::GenericParam::Const(value) => self.parameter(&value.ident),
            syn::GenericParam::Lifetime(_) => {}
        }
        visit::visit_generic_param(self, param);
    }
    fn visit_lifetime(&mut self, lifetime: &'tree syn::Lifetime) {
        self.parameter(&lifetime.ident);
    }
    fn visit_item_const(&mut self, item: &'tree syn::ItemConst) {
        self.cited(&item.ident);
        visit::visit_item_const(self, item);
    }
    fn visit_trait_item_const(&mut self, item: &'tree syn::TraitItemConst) {
        self.cited(&item.ident);
        visit::visit_trait_item_const(self, item);
    }
    fn visit_impl_item_const(&mut self, item: &'tree syn::ImplItemConst) {
        self.cited(&item.ident);
        visit::visit_impl_item_const(self, item);
    }
    fn visit_item_fn(&mut self, item: &'tree syn::ItemFn) {
        self.tail(&item.block);
        visit::visit_item_fn(self, item);
    }
    fn visit_impl_item_fn(&mut self, item: &'tree syn::ImplItemFn) {
        self.tail(&item.block);
        visit::visit_impl_item_fn(self, item);
    }
    fn visit_trait_item_fn(&mut self, item: &'tree syn::TraitItemFn) {
        if let Some(block) = &item.default {
            self.tail(block);
        }
        visit::visit_trait_item_fn(self, item);
    }
    fn visit_local(&mut self, local: &'tree syn::Local) {
        if let Some(init) = &local.init {
            self.permit(&init.expr);
        }
        visit::visit_local(self, local);
    }
    fn visit_expr_if(&mut self, branch: &'tree syn::ExprIf) {
        let start = branch.if_token.span.start();
        if branch.else_branch.is_some()
            && yields(&branch.then_branch)
            && !self.allowed.contains(&(start.line, start.column))
        {
            self.report(branch.if_token.span, "embedded value if");
        }
        visit::visit_expr_if(self, branch);
    }
}

/// Lints one file; `tuning` holds, for a `tuning.rs`, the constants the
/// mapping cites from the game, each of which must be one of its constants;
/// `original` the lines of the original no literal may give as a line.
pub(crate) fn check(
    source: &str,
    tuning: Option<&BTreeSet<String>>,
    original: &OriginalLines,
) -> Result<Vec<String>, syn::Error> {
    let mut audit = Audit {
        tuning: tuning.cloned(),
        ..Audit::default()
    };
    let mut remaining = source;
    let mut line = 1;
    for token in tokenize(source, FrontmatterAllowed::No) {
        if matches!(
            token.kind,
            TokenKind::LineComment { doc_style: None }
                | TokenKind::BlockComment {
                    doc_style: None,
                    ..
                }
        ) {
            audit
                .errors
                .push(format!("{line}: non-documentation comment"));
        }
        let Some((text, rest)) =
            remaining.split_at_checked(usize::try_from(token.len).unwrap_or_default())
        else {
            break;
        };
        line += text.matches('\n').count();
        remaining = rest;
    }
    audit.errors.extend(references(source));
    let file = syn::parse_file(source)?;
    audit.visit_file(&file);
    audit
        .errors
        .extend(original_lines::refused(&file, original));
    Ok(audit.errors)
}

/// The letters the obfuscated build's identifiers are made of when they
/// hold no Cyrillic letter.
const OBFUSCATED_LATIN: &str = "01AHIMOTcelop";

/// Shortest Latin-only identifier taken for an obfuscated one.
const OBFUSCATED_LATIN_LENGTH: usize = 3;

/// Paths that point into the original game or its Flash decompile.
const ORIGINAL_PATHS: [&str; 2] = [
    concat!("game/", "scripts"),
    concat!("flash/", "pb2_re34_fla"),
];

/// File extensions of the original's scripts and of the Flash decompile.
const ORIGINAL_EXTENSIONS: [&str; 2] = [".js", ".as"];

/// Doc citations that `mapping/` holds instead of the Rust sources.
const CITATIONS: [&str; 2] = ["Original:", "Flash:"];

fn is_identifier_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// Whether `text` names a script or Flash file: a word ending in `.js` or
/// `.as`, or a path into the game's scripts or the Flash decompile.
fn names_original_file(text: &str) -> bool {
    if ORIGINAL_PATHS.iter().any(|path| text.contains(path)) {
        return true;
    }
    ORIGINAL_EXTENSIONS.iter().any(|extension| {
        text.match_indices(extension).any(|(start, _)| {
            let before = text.get(..start).and_then(|head| head.chars().next_back());
            let after = text
                .get(start + extension.len()..)
                .and_then(|tail| tail.chars().next());
            before.is_some_and(is_identifier_character)
                && !after.is_some_and(is_identifier_character)
        })
    })
}

/// The obfuscated identifiers in `text`: a `$` and a word that holds a
/// Cyrillic letter, or that is made of [`OBFUSCATED_LATIN`] alone.
fn obfuscated_identifiers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (start, _) in text.match_indices('$') {
        let word: String = text
            .get(start + 1..)
            .unwrap_or_default()
            .chars()
            .take_while(|character| is_identifier_character(*character))
            .collect();
        let is_cyrillic = word
            .chars()
            .any(|character| ('\u{400}'..='\u{4ff}').contains(&character));
        let is_latin_obfuscated = word.chars().count() >= OBFUSCATED_LATIN_LENGTH
            && word
                .chars()
                .all(|character| OBFUSCATED_LATIN.contains(character));
        if is_cyrillic || is_latin_obfuscated {
            found.push(format!("${word}"));
        }
    }
    found
}

/// Lines that refer to the original game: a doc citation (`Original:` of a
/// game file, any `Flash:`), a script or Flash file, or an obfuscated
/// identifier. Where each item comes from lives in `mapping/`.
fn references(source: &str) -> Vec<String> {
    let mut errors = Vec::new();
    for (index, text) in source.lines().enumerate() {
        let line = index + 1;
        let doc = text
            .trim_start()
            .strip_prefix("///")
            .or_else(|| text.trim_start().strip_prefix("//!"))
            .map(str::trim_start);
        let is_citation = doc.is_some_and(|doc| {
            CITATIONS.iter().any(|citation| doc.starts_with(citation))
                && (doc.starts_with("Flash:") || names_original_file(doc) || doc.contains("game/"))
        });
        if is_citation {
            errors.push(format!(
                "{line}: citation of the original (move it to mapping/)"
            ));
        } else if names_original_file(text) {
            errors.push(format!(
                "{line}: names a file of the original (see mapping/)"
            ));
        }
        for identifier in obfuscated_identifiers(text) {
            errors.push(format!(
                "{line}: obfuscated identifier {identifier} (use its name from mapping/)"
            ));
        }
    }
    errors
}

#[cfg(test)]
fn verify(good: &str, bad: &str, tuning: bool) -> syn::Result<()> {
    let cited = BTreeSet::from([String::from("SIZE")]);
    let mapped = tuning.then_some(&cited);
    let original = OriginalLines::default();
    assert!(check(good, mapped, &original)?.is_empty(), "{good}");
    assert!(!check(bad, mapped, &original)?.is_empty(), "{bad}");
    Ok(())
}
#[cfg(test)]
mod comments;
#[cfg(test)]
mod conditions;
#[cfg(test)]
mod line_literals;
#[cfg(test)]
mod original;
pub(crate) mod original_lines;
#[cfg(test)]
mod parameters;
#[cfg(test)]
mod paths;
#[cfg(test)]
mod tuning;
