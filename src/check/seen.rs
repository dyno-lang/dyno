//! What the checker found where, for an editor: the type of each expression,
//! and where the names it met are declared. Nothing is kept unless `seen` is
//! turned on.
use super::*;

#[derive(Default)]
pub struct Seen {
    /// an expression and its type
    pub types: Vec<(Span, String)>,
    /// a variable: where it is declared, its name and its type. For a `let` or
    /// a `for` the place is the whole statement, with the name somewhere in it.
    pub vars: Vec<(Span, String, String)>,
    /// a variable where it is used, and its number in `vars`
    pub uses: Vec<(Span, usize)>,
    /// a call, and the name of the function it reaches
    pub calls: Vec<(Span, String)>,
    /// the variables of the function that is being checked, as numbers in `vars`
    of: Vec<Option<usize>>,
    /// where the next variable is declared
    next: Option<Span>,
}

impl Checker {
    pub(super) fn saw(&mut self, e: &Expr, r: &Res<TE>) {
        if let (Some(s), Ok(t)) = (&mut self.seen, r) {
            s.types.push((e.span, t.ty.to_string()));
        }
    }

    /// A function's body starts, and its parameters are its first variables.
    pub(super) fn saw_body(&mut self, f: &Func) {
        let Some(s) = &mut self.seen else { return };
        s.of.clear();
        s.next = None;
        for (p, v) in f.params.iter().zip(&self.cx.vars) {
            s.of.push(Some(s.vars.len()));
            s.vars.push((p.span, p.name.clone(), v.ty.to_string()));
        }
    }

    pub(super) fn saw_next(&mut self, at: Span) {
        if let Some(s) = &mut self.seen {
            s.next = Some(at);
        }
    }

    pub(super) fn saw_var(&mut self, v: usize) {
        let Some(s) = &mut self.seen else { return };
        let at = s.next.take();
        s.of.resize(v + 1, None);
        s.of[v] = at.map(|at| {
            let var = &self.cx.vars[v];
            s.vars.push((at, var.name.clone(), var.ty.to_string()));
            s.vars.len() - 1
        });
    }

    pub(super) fn saw_use(&mut self, v: usize, at: Span) {
        let Some(s) = &mut self.seen else { return };
        if let Some(Some(n)) = s.of.get(v) {
            s.uses.push((at, *n));
        }
    }

    pub(super) fn saw_call(&mut self, f: &Func, at: Span) {
        if let Some(s) = &mut self.seen {
            s.calls.push((at, f.name.clone()));
        }
    }
}
