//! Lexical and syntax checks for Rust source files.
use proc_macro2::Span;
use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
use std::collections::HashSet;
use syn::{
    Block, Expr, Stmt,
    visit::{self, Visit},
};

#[derive(Default)]
struct Audit {
    tuning: bool,
    errors: Vec<String>,
    allowed: HashSet<(usize, usize)>,
}

fn cited(attribute: &syn::Attribute) -> bool {
    if !attribute.path().is_ident("doc") {
        return false;
    }
    let syn::Meta::NameValue(pair) = &attribute.meta else {
        return false;
    };
    let Expr::Lit(value) = &pair.value else {
        return false;
    };
    let syn::Lit::Str(text) = &value.lit else {
        return false;
    };
    text.value().split("game/scripts/").skip(1).any(|part| {
        let Some((path, line)) = part.split_once(':') else {
            return false;
        };
        std::path::Path::new(path)
            .extension()
            .is_some_and(|ext| ext == "js")
            && !path.contains(char::is_whitespace)
            && matches!(line.chars().next(), Some('1'..='9'))
    })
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
        if self.tuning && !item.attrs.iter().any(cited) {
            self.report(item.ident.span(), "missing tuning source citation");
        }
        visit::visit_item_const(self, item);
    }
    fn visit_trait_item_const(&mut self, item: &'tree syn::TraitItemConst) {
        if self.tuning && !item.attrs.iter().any(cited) {
            self.report(item.ident.span(), "missing tuning source citation");
        }
        visit::visit_trait_item_const(self, item);
    }
    fn visit_impl_item_const(&mut self, item: &'tree syn::ImplItemConst) {
        if self.tuning && !item.attrs.iter().any(cited) {
            self.report(item.ident.span(), "missing tuning source citation");
        }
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

pub(crate) fn check(source: &str, tuning: bool) -> Result<Vec<String>, syn::Error> {
    let mut audit = Audit {
        tuning,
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
    audit.visit_file(&syn::parse_file(source)?);
    Ok(audit.errors)
}

#[cfg(test)]
fn verify(good: &str, bad: &str, tuning: bool) -> syn::Result<()> {
    assert!(check(good, tuning)?.is_empty(), "{good}");
    assert!(!check(bad, tuning)?.is_empty(), "{bad}");
    Ok(())
}
#[cfg(test)]
mod comments;
#[cfg(test)]
mod conditions;
#[cfg(test)]
mod parameters;
#[cfg(test)]
mod paths;
#[cfg(test)]
mod tuning;
