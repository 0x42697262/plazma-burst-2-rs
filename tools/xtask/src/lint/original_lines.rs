//! Integer literals that stand for a line of the original. The Rust code
//! names a place of the original by a stable `Site` whose line lives in
//! `mapping/<build>/sites.json`; a number equal to a mapped line is refused
//! where it is given as a line: an argument of an error that names where
//! the original stopped (`Thrown`, `Untranslated`, …), an argument at a
//! parameter named for a line or site, and the value of a `const`, `let`,
//! field or function named so. A number elsewhere, such as a case label, a
//! stop address or a frame number, is the game's own and stays.
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    Expr, FnArg, Lit, Pat, ReturnType, Type,
    visit::{self, Visit},
};

/// Errors and calls whose arguments name a place where the original stops.
const PLACE_ARGUMENTS: [&str; 7] = [
    "Thrown",
    "Untranslated",
    "Unrepresentable",
    "Trigger",
    "Stopped",
    "ActionError",
    "throw",
];

/// The words of a name that holds a line of the original.
const LINE_WORDS: [&str; 4] = ["line", "lines", "site", "sites"];

/// The lines of the original the mapping cites, and the parameters of the
/// workspace's functions that take a line or a site, by function name.
#[derive(Debug, Default, Clone)]
pub(crate) struct OriginalLines {
    /// Every line a citation or a site of the mapping names.
    pub(crate) lines: BTreeSet<u32>,
    /// The positions of the line parameters of each function or method
    /// name, `self` not counted.
    pub(crate) parameters: BTreeMap<String, BTreeSet<usize>>,
}

/// Whether `name`, snake or upper case, has a word that names a line.
fn names_a_line(name: &str) -> bool {
    name.to_lowercase()
        .split('_')
        .any(|word| LINE_WORDS.contains(&word))
}

/// Whether `kind` holds only `u32` numbers: `u32`, a tuple or an array of
/// them.
fn holds_line_numbers(kind: &Type) -> bool {
    match kind {
        Type::Path(path) => path.path.is_ident("u32"),
        Type::Tuple(tuple) => !tuple.elems.is_empty() && tuple.elems.iter().all(holds_line_numbers),
        Type::Array(array) => holds_line_numbers(&array.elem),
        Type::Paren(inner) => holds_line_numbers(&inner.elem),
        _ => false,
    }
}

/// The identifiers a pattern binds.
fn bound_names(pattern: &Pat, names: &mut Vec<String>) {
    match pattern {
        Pat::Ident(binding) => names.push(binding.ident.to_string()),
        Pat::Tuple(tuple) => {
            for element in &tuple.elems {
                bound_names(element, names);
            }
        }
        Pat::Type(typed) => bound_names(&typed.pat, names),
        Pat::Reference(reference) => bound_names(&reference.pat, names),
        _ => {}
    }
}

/// Collect the line parameters of every function and method of `file`.
pub(crate) fn collect_parameters(file: &syn::File, into: &mut BTreeMap<String, BTreeSet<usize>>) {
    struct Collector<'map>(&'map mut BTreeMap<String, BTreeSet<usize>>);
    impl Visit<'_> for Collector<'_> {
        fn visit_signature(&mut self, signature: &syn::Signature) {
            let mut position = 0;
            for input in &signature.inputs {
                if let FnArg::Typed(typed) = input {
                    let mut names = Vec::new();
                    bound_names(&typed.pat, &mut names);
                    if names.iter().any(|name| names_a_line(name)) {
                        self.0
                            .entry(signature.ident.to_string())
                            .or_default()
                            .insert(position);
                    }
                    position += 1;
                }
            }
            visit::visit_signature(self, signature);
        }
    }
    Collector(into).visit_file(file);
}

/// The line numbers in `source` given as lines of the original, one error
/// per literal.
pub(crate) fn refused(file: &syn::File, original: &OriginalLines) -> Vec<String> {
    let mut audit = Audit {
        original,
        errors: Vec::new(),
    };
    audit.visit_file(file);
    audit.errors
}

struct Audit<'lines> {
    original: &'lines OriginalLines,
    errors: Vec<String>,
}

impl Audit<'_> {
    /// Refuse `expression` where it is an integer literal equal to a mapped
    /// line.
    fn literal(&mut self, expression: &Expr) {
        let Expr::Lit(literal) = expression else {
            return;
        };
        let Lit::Int(number) = &literal.lit else {
            return;
        };
        if !matches!(number.suffix(), "" | "u32") {
            return;
        }
        let Ok(value) = number.base10_parse::<u32>() else {
            return;
        };
        if self.original.lines.contains(&value) {
            self.errors.push(format!(
                "{}: line {value} of the original (name it by a Site in mapping/<build>/sites.json)",
                number.span().start().line
            ));
        }
    }

    /// Refuse the literals `expression` yields as its value: itself, the
    /// elements of a tuple or an array, the tails of a block, an `if` or a
    /// `match`.
    fn value(&mut self, expression: &Expr) {
        match expression {
            Expr::Tuple(tuple) => tuple.elems.iter().for_each(|element| self.value(element)),
            Expr::Array(array) => array.elems.iter().for_each(|element| self.value(element)),
            Expr::Paren(inner) => self.value(&inner.expr),
            Expr::Block(block) => self.tail(&block.block),
            Expr::If(branch) => {
                self.tail(&branch.then_branch);
                if let Some((_, other)) = &branch.else_branch {
                    self.value(other);
                }
            }
            Expr::Match(choice) => choice.arms.iter().for_each(|arm| self.value(&arm.body)),
            _ => self.literal(expression),
        }
    }

    fn tail(&mut self, block: &syn::Block) {
        if let Some(syn::Stmt::Expr(expression, None)) = block.stmts.last() {
            self.value(expression);
        }
    }

    /// Refuse the literals at `callee`'s line parameters among `arguments`.
    fn arguments<'call>(&mut self, callee: &str, arguments: impl Iterator<Item = &'call Expr>) {
        let is_place = PLACE_ARGUMENTS.contains(&callee);
        let parameters = self.original.parameters.get(callee).cloned();
        for (position, argument) in arguments.enumerate() {
            let is_line = parameters
                .as_ref()
                .is_some_and(|positions| positions.contains(&position));
            if is_place || is_line {
                self.value(argument);
            }
        }
    }
}

impl<'tree> Visit<'tree> for Audit<'_> {
    fn visit_expr_call(&mut self, call: &'tree syn::ExprCall) {
        if let Expr::Path(path) = call.func.as_ref()
            && let Some(last) = path.path.segments.last()
        {
            self.arguments(&last.ident.to_string(), call.args.iter());
        }
        visit::visit_expr_call(self, call);
    }
    fn visit_expr_method_call(&mut self, call: &'tree syn::ExprMethodCall) {
        self.arguments(&call.method.to_string(), call.args.iter());
        visit::visit_expr_method_call(self, call);
    }
    fn visit_item_const(&mut self, item: &'tree syn::ItemConst) {
        if names_a_line(&item.ident.to_string()) && holds_line_numbers(&item.ty) {
            self.value(&item.expr);
        }
        visit::visit_item_const(self, item);
    }
    fn visit_item_static(&mut self, item: &'tree syn::ItemStatic) {
        if names_a_line(&item.ident.to_string()) && holds_line_numbers(&item.ty) {
            self.value(&item.expr);
        }
        visit::visit_item_static(self, item);
    }
    fn visit_local(&mut self, local: &'tree syn::Local) {
        let mut names = Vec::new();
        bound_names(&local.pat, &mut names);
        if let Some(init) = &local.init
            && names.iter().any(|name| names_a_line(name))
        {
            self.value(&init.expr);
        }
        visit::visit_local(self, local);
    }
    fn visit_field_value(&mut self, field: &'tree syn::FieldValue) {
        if let syn::Member::Named(name) = &field.member
            && names_a_line(&name.to_string())
        {
            self.value(&field.expr);
        }
        visit::visit_field_value(self, field);
    }
    fn visit_item_fn(&mut self, item: &'tree syn::ItemFn) {
        let returns_lines =
            matches!(&item.sig.output, ReturnType::Type(_, kind) if holds_line_numbers(kind));
        if names_a_line(&item.sig.ident.to_string()) && returns_lines {
            self.tail(&item.block);
        }
        visit::visit_item_fn(self, item);
    }
}
