//! L0 repairs for C2Rust output that does not build.
//!
//! Each repair keeps the meaning of the emitted code. A caller applies them only after the
//! translation fails to build and keeps them only when the build then succeeds.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{BinOp, Expr, Item, Member, Pat, ReturnType, Stmt, Type, UnOp};

use crate::source::position;

/// Packed-field references become unaligned raw-pointer reads and writes.
pub const UNALIGNED_PACKED_FIELD: &str = "L0 repair: unaligned packed field access";
/// `c_ulong` in function pointer casts becomes `size_t` where both are 64-bit.
pub const SIZE_T_FUNCTION_CAST: &str = "L0 repair: size_t function pointer cast";

/// A module that one or more repairs rewrote.
#[derive(Debug)]
pub struct Repaired {
    /// Rewritten module.
    pub path: PathBuf,
    /// Contents before the repairs, for rollback.
    pub original: String,
    /// Repairs that changed the module.
    pub rules: Vec<&'static str>,
}

/// Applies every repair to the `.rs` modules directly under `src` and writes the results.
pub fn repair_modules(src: &Path) -> io::Result<Vec<Repaired>> {
    let mut paths: Vec<_> = fs::read_dir(src)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    paths.sort();
    let mut sources = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path)?;
        sources.push((path, text));
    }
    let packed: BTreeSet<String> = sources
        .iter()
        .filter_map(|(_, text)| packed_fields(text).ok())
        .flatten()
        .collect();
    let mut repaired = Vec::new();
    for (path, original) in sources {
        let mut text = original.clone();
        let mut rules = Vec::new();
        if let Ok(Some(next)) = unaligned_packed_fields(&text, &packed) {
            text = next;
            rules.push(UNALIGNED_PACKED_FIELD);
        }
        if let Ok(Some(next)) = size_t_function_casts(&text) {
            text = next;
            rules.push(SIZE_T_FUNCTION_CAST);
        }
        if !rules.is_empty() {
            fs::write(&path, &text)?;
            repaired.push(Repaired {
                path,
                original,
                rules,
            });
        }
    }
    Ok(repaired)
}

/// Field names of the `#[repr(packed)]` structs declared in `source`.
pub fn packed_fields(source: &str) -> Result<BTreeSet<String>, syn::Error> {
    let file = syn::parse_file(source)?;
    let mut fields = BTreeSet::new();
    for item in &file.items {
        let Item::Struct(record) = item else {
            continue;
        };
        let packed = record.attrs.iter().any(|attribute| {
            attribute.path().is_ident("repr")
                && slice(source, attribute.span()).is_some_and(|text| text.contains("packed"))
        });
        if packed {
            fields.extend(
                record
                    .fields
                    .iter()
                    .filter_map(|field| field.ident.as_ref().map(ToString::to_string)),
            );
        }
    }
    Ok(fields)
}

/// Rewrites `let ref mut x = <packed field>;` and every `*x` after it to unaligned accesses.
///
/// A binding used other than through `*x` is left unchanged.
pub fn unaligned_packed_fields(
    source: &str,
    packed: &BTreeSet<String>,
) -> Result<Option<String>, syn::Error> {
    let file = syn::parse_file(source)?;
    let mut blocks = Blocks {
        source,
        packed,
        edits: Vec::new(),
    };
    blocks.visit_file(&file);
    Ok(apply(source, blocks.edits))
}

struct Blocks<'a> {
    source: &'a str,
    packed: &'a BTreeSet<String>,
    edits: Vec<(usize, usize, String)>,
}

impl<'ast> Visit<'ast> for Blocks<'_> {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        for (index, stmt) in block.stmts.iter().enumerate() {
            if let Some(edits) = self.binding(stmt, &block.stmts[index + 1..]) {
                self.edits.extend(edits);
            }
        }
        syn::visit::visit_block(self, block);
    }
}

impl Blocks<'_> {
    fn binding(&self, stmt: &Stmt, rest: &[Stmt]) -> Option<Vec<(usize, usize, String)>> {
        let Stmt::Local(local) = stmt else {
            return None;
        };
        let Pat::Ident(binding) = &local.pat else {
            return None;
        };
        binding.by_ref.as_ref()?;
        binding.mutability.as_ref()?;
        let init = local.init.as_ref()?;
        if binding.subpat.is_some() || init.diverge.is_some() {
            return None;
        }
        let Expr::Field(field) = init.expr.as_ref() else {
            return None;
        };
        let Member::Named(member) = &field.member else {
            return None;
        };
        if !self.packed.contains(&member.to_string()) {
            return None;
        }
        let name = binding.ident.to_string();
        let mut uses = Uses {
            name: &name,
            reads: Vec::new(),
            writes: Vec::new(),
            other: false,
        };
        for stmt in rest {
            uses.visit_stmt(stmt);
        }
        if uses.other || uses.writes.is_empty() && uses.reads.is_empty() {
            return None;
        }
        let place = slice(self.source, init.expr.span())?;
        let (start, end) = range(self.source, local.span())?;
        let mut edits = vec![(
            start,
            end,
            format!("let {name} = ::core::ptr::addr_of_mut!({place});"),
        )];
        let read = format!("{name}.read_unaligned()");
        let mut writes = Vec::new();
        for write in &uses.writes {
            let whole = range(self.source, write.span)?;
            let (right_start, right_end) = range(self.source, write.right)?;
            let inner: Vec<_> = uses
                .reads
                .iter()
                .filter_map(|span| range(self.source, *span))
                .filter(|(start, end)| *start >= right_start && *end <= right_end)
                .map(|(start, end)| (start - right_start, end - right_start, read.clone()))
                .collect();
            let right = &self.source[right_start..right_end];
            let right = apply(right, inner).unwrap_or_else(|| right.to_owned());
            let value = match &write.op {
                None => right,
                Some(op) => format!("{read} {op} ({right})"),
            };
            writes.push(whole);
            edits.push((whole.0, whole.1, format!("{name}.write_unaligned({value})")));
        }
        for span in &uses.reads {
            let (start, end) = range(self.source, *span)?;
            if !writes
                .iter()
                .any(|(outer_start, outer_end)| start >= *outer_start && end <= *outer_end)
            {
                edits.push((start, end, read.clone()));
            }
        }
        Some(edits)
    }
}

struct Write {
    span: Span,
    right: Span,
    op: Option<&'static str>,
}

struct Uses<'a> {
    name: &'a str,
    reads: Vec<Span>,
    writes: Vec<Write>,
    other: bool,
}

impl Uses<'_> {
    fn deref_of(&self, expr: &Expr) -> bool {
        matches!(expr, Expr::Unary(unary)
            if matches!(unary.op, UnOp::Deref(_))
                && matches!(unary.expr.as_ref(), Expr::Path(path) if path.path.is_ident(self.name)))
    }
}

impl<'ast> Visit<'ast> for Uses<'_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            _ if self.deref_of(expr) => self.reads.push(expr.span()),
            Expr::Assign(assign) if self.deref_of(&assign.left) => {
                self.writes.push(Write {
                    span: assign.span(),
                    right: assign.right.span(),
                    op: None,
                });
                self.visit_expr(&assign.right);
            }
            Expr::Binary(binary)
                if self.deref_of(&binary.left) && compound(&binary.op).is_some() =>
            {
                self.writes.push(Write {
                    span: binary.span(),
                    right: binary.right.span(),
                    op: compound(&binary.op),
                });
                self.visit_expr(&binary.right);
            }
            Expr::Path(path) if path.path.is_ident(self.name) => self.other = true,
            _ => syn::visit::visit_expr(self, expr),
        }
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if mac
            .tokens
            .to_string()
            .split_whitespace()
            .any(|token| token == self.name)
        {
            self.other = true;
        }
    }
}

fn compound(op: &BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::AddAssign(_) => "+",
        BinOp::SubAssign(_) => "-",
        BinOp::MulAssign(_) => "*",
        BinOp::DivAssign(_) => "/",
        BinOp::RemAssign(_) => "%",
        BinOp::BitAndAssign(_) => "&",
        BinOp::BitOrAssign(_) => "|",
        BinOp::BitXorAssign(_) => "^",
        BinOp::ShlAssign(_) => "<<",
        BinOp::ShrAssign(_) => ">>",
        _ => return None,
    })
}

/// Rewrites `c_ulong` parameters and results in function pointer cast targets to `size_t`.
///
/// Applies only where the module declares `size_t` as `usize` and `c_ulong` is 64 bits, so the
/// function pointer ABI is unchanged.
pub fn size_t_function_casts(source: &str) -> Result<Option<String>, syn::Error> {
    if !cfg!(all(target_pointer_width = "64", not(windows))) {
        return Ok(None);
    }
    size_t_casts(source)
}

fn size_t_casts(source: &str) -> Result<Option<String>, syn::Error> {
    struct Casts(Vec<Span>);
    impl<'ast> Visit<'ast> for Casts {
        fn visit_expr_cast(&mut self, cast: &'ast syn::ExprCast) {
            let mut types = FnTypes(Vec::new());
            types.visit_type(&cast.ty);
            self.0.extend(types.0);
            syn::visit::visit_expr_cast(self, cast);
        }
    }
    struct FnTypes(Vec<Span>);
    impl<'ast> Visit<'ast> for FnTypes {
        fn visit_type_fn_ptr(&mut self, function: &'ast syn::TypeFnPtr) {
            let unsigned_long = |ty: &Type| {
                matches!(ty, Type::Path(path)
                    if path.qself.is_none()
                        && path.path.segments.last().is_some_and(|segment| segment.ident == "c_ulong"))
            };
            for input in &function.inputs {
                if unsigned_long(&input.ty) {
                    self.0.push(input.ty.span());
                }
            }
            if let ReturnType::Type(_, ty) = &function.output
                && unsigned_long(ty.as_ref())
            {
                self.0.push(ty.span());
            }
            syn::visit::visit_type_fn_ptr(self, function);
        }
    }
    let file = syn::parse_file(source)?;
    let size_t = file.items.iter().any(|item| {
        matches!(item, Item::Type(alias)
            if alias.ident == "size_t"
                && matches!(alias.ty.as_ref(), Type::Path(path) if path.path.is_ident("usize")))
    });
    if !size_t {
        return Ok(None);
    }
    let mut casts = Casts(Vec::new());
    casts.visit_file(&file);
    let edits = casts
        .0
        .into_iter()
        .filter_map(|span| range(source, span))
        .map(|(start, end)| (start, end, "size_t".to_owned()))
        .collect();
    Ok(apply(source, edits))
}

fn range(source: &str, span: Span) -> Option<(usize, usize)> {
    Some((
        position(source, span.start())?,
        position(source, span.end())?,
    ))
}

fn slice(source: &str, span: Span) -> Option<&str> {
    let (start, end) = range(source, span)?;
    source.get(start..end)
}

/// Applies non-overlapping edits. Overlapping edits mean the repair cannot be stated safely.
fn apply(source: &str, mut edits: Vec<(usize, usize, String)>) -> Option<String> {
    if edits.is_empty() {
        return None;
    }
    edits.sort_unstable_by_key(|(start, _, _)| *start);
    if edits.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return None;
    }
    let mut text = source.to_owned();
    for (start, end, replacement) in edits.into_iter().rev() {
        text.replace_range(start..end, &replacement);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SDS: &str = r#"
#[derive(Copy, Clone)]
#[repr(C, packed)]
pub struct sdshdr8 {
    pub len: uint8_t,
    pub alloc: uint8_t,
}
pub unsafe extern "C" fn sdsIncrLen(mut s: sds, mut incr: ssize_t) {
    let ref mut fresh1 = (*(s.offset(-(2 as isize)) as *mut sdshdr8)).len;
    *fresh1 = (*fresh1 as ssize_t + incr) as uint8_t;
    let ref mut fresh2 = (*(s.offset(-(2 as isize)) as *mut sdshdr8)).alloc;
    *fresh2 += 1;
    let ref mut other = (*s).aligned;
    *other = 0;
}
"#;

    #[test]
    fn packed_field_references_become_unaligned_accesses() {
        let packed = packed_fields(SDS).unwrap();
        assert_eq!(packed, BTreeSet::from(["alloc".into(), "len".into()]));
        let repaired = unaligned_packed_fields(SDS, &packed).unwrap().unwrap();
        assert!(repaired.contains(
            "let fresh1 = ::core::ptr::addr_of_mut!((*(s.offset(-(2 as isize)) as *mut sdshdr8)).len);"
        ));
        assert!(repaired.contains(
            "fresh1.write_unaligned((fresh1.read_unaligned() as ssize_t + incr) as uint8_t);"
        ));
        assert!(repaired.contains("fresh2.write_unaligned(fresh2.read_unaligned() + (1));"));
        assert!(repaired.contains("let ref mut other = (*s).aligned;"));
        syn::parse_file(&repaired).unwrap();
    }

    #[test]
    fn a_binding_used_other_than_by_dereference_is_left_alone() {
        let source = "#[repr(C, packed)] struct h { len: u8 }\nunsafe fn f(p: *mut h) { let ref mut x = (*p).len; g(x); }";
        let packed = packed_fields(source).unwrap();
        assert_eq!(unaligned_packed_fields(source, &packed).unwrap(), None);
    }

    #[test]
    fn function_pointer_casts_use_size_t_when_it_is_usize() {
        let source = r#"pub type size_t = usize;
unsafe fn f() {
    let m = (if a.is_some() {
        a as Option<unsafe extern "C" fn(::core::ffi::c_ulong) -> *mut ::core::ffi::c_void>
    } else {
        Some(malloc as unsafe extern "C" fn(size_t) -> *mut ::core::ffi::c_void)
    }) as Option<unsafe extern "C" fn(size_t) -> *mut ::core::ffi::c_void>;
    let n: ::core::ffi::c_ulong = 0;
}
"#;
        let repaired = size_t_casts(source).unwrap().unwrap();
        assert!(repaired.contains("a as Option<unsafe extern \"C\" fn(size_t) -> *mut"));
        assert!(repaired.contains("let n: ::core::ffi::c_ulong = 0;"));
        let unrelated = source.replace("pub type size_t = usize;", "pub type size_t = u32;");
        assert_eq!(size_t_casts(&unrelated).unwrap(), None);
    }
}
