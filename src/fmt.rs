//! `dyno fmt`: one layout for every program.
//!
//! It works on the tokens and on how deep the brackets are, not on the syntax
//! tree, so a program with a syntax this file has never heard of still comes
//! out with every token in its place. Line breaks, blank lines, comments and
//! texts stay as they were written. What changes is the space at the start of
//! a line and the space between two tokens on it.
use crate::diag::*;
use crate::lexer::{lex, Tok, Token};
use crate::parser::KEYWORDS;
use std::collections::HashSet;
use std::io::Read;

/// A value follows these, so `if (a)` and `in [1, 2]` keep their space while
/// `turn (a)` loses it.
const BEFORE_VALUE: &[&str] = &["if", "else", "match", "while", "for", "in", "return", "assert"];

/// A block follows these, after a condition or the like.
const BEFORE_BLOCK: &[&str] = &["if", "else", "while", "for", "match", "within", "every"];

/// Words that are names in one place and part of the language in another. In
/// front of a bracket they stay the way they were written. A new word of this
/// kind belongs here.
const WORDS: &[&str] = &["when", "off", "on", "fresh", "given", "after", "late", "changing", "by", "never", "together", "arena", "parallel", "topic", "stamped"];

/// The lines under a `motor fn` or `sensor fn` that start with one of these
/// belong to it, and stand one step in.
const TAIL: &[&str] = &["when", "off", "fresh", "topic"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    /// a name, a number or a text
    Word,
    /// `(` and `[`
    Open,
    /// `)` and `]`
    Close,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Semi,
    /// touches both neighbours: `.`, `..`, and the `/` of `m/s`
    Tight,
    /// a space on both sides
    Binary,
    /// touches what follows: the `-` of `-1`
    Prefix,
    /// touches what it follows: `?`
    Postfix,
    /// the `<` and `>` of `Pair<int>`
    AngleOpen,
    AngleClose,
    /// stays the way it was written
    Asis,
    /// stays the way it was written, unless its neighbour knows better: `&` and `|`
    Soft,
}

struct T<'a> {
    tok: &'a Tok,
    text: &'a str,
    /// touches the token before it, as written
    left: bool,
    right: bool,
}

struct Line<'a> {
    raw: &'a str,
    toks: std::ops::Range<usize>,
    comment: Option<&'a str>,
    /// what stood between the code and its comment
    gap: &'a str,
    /// the column the comment started in
    col: usize,
}

fn op(t: &Tok) -> &str {
    match t {
        Tok::Op(o) => o,
        _ => "",
    }
}

fn number(t: &Tok) -> bool {
    matches!(t, Tok::Int(_) | Tok::Float(_))
}

fn word(t: &Tok) -> &str {
    match t {
        Tok::Ident(n) => n,
        _ => "",
    }
}

/// The first name of the unit that the `/` or `*` at `i` goes on, if a name
/// with or without a power stands in front of it: the `kg` of `kg*m^2/s`,
/// seen from its `/`. `touches(j)` says that token `j` touches the one before.
fn unit_start<'a>(i: usize, at: &impl Fn(usize) -> Option<&'a Tok>, touches: &impl Fn(usize) -> bool) -> Option<usize> {
    let mut k = i;
    loop {
        let mut f = k.checked_sub(1)?;
        if matches!(at(f), Some(Tok::Int(_))) && f >= 2 && matches!(at(f - 1), Some(Tok::Op("^"))) {
            f -= 2;
        }
        if !matches!(at(f), Some(Tok::Ident(_))) {
            return None;
        }
        let goes_on = f >= 1 && matches!(at(f - 1), Some(Tok::Op("/" | "*"))) && touches(f) && touches(f - 1);
        if !goes_on {
            return Some(f);
        }
        k = f - 1;
    }
}

/// True if it matters to the parser whether the `/` or `*` at `i` touches its
/// neighbours. After a number and after `to` it reads a unit as far as the
/// signs touch: `5m/s` is a speed, and `5m / s` divides by a variable `s`.
fn in_unit<'a>(i: usize, at: &impl Fn(usize) -> Option<&'a Tok>, touches: &impl Fn(usize) -> bool) -> bool {
    if !matches!(at(i + 1), Some(Tok::Ident(_))) {
        return false;
    }
    match unit_start(i, at, touches) {
        Some(f) if f > 0 => (at(f - 1).is_some_and(number) && touches(f)) || at(f - 1).is_some_and(|t| word(t) == "to"),
        _ => false,
    }
}

/// True if the lexer still reads two tokens when these touch.
fn glues(a: &str, b: &str) -> bool {
    let both = format!("{a}{b}");
    match lex(&both, 0, 0, both.len() as u32) {
        Ok(t) => t.len() == 3 && t[0].span.hi as usize == a.len() && t[1].span.lo as usize == a.len(),
        Err(_) => false,
    }
}

/// Where the `<` at `i` ends, if it opens something like `Pair<int, [str]>`.
fn angle(line: &[T], i: usize) -> Option<usize> {
    if i == 0 || !line[i].left || word(line[i - 1].tok).is_empty() {
        return None;
    }
    let mut depth = 1;
    for (j, t) in line.iter().enumerate().skip(i + 1) {
        match t.tok {
            Tok::Ident(_) | Tok::Int(_) => {}
            Tok::Op("<") => depth += 1,
            Tok::Op(">") => depth -= 1,
            Tok::Op(">>") => depth -= 2,
            Tok::Op("," | "[" | "]" | "(" | ")" | "?" | "/" | "*" | "^" | "!" | "->" | "." | "_") => {}
            _ => return None,
        }
        if depth <= 0 {
            // `a<b, c>d` compares twice
            let value = line.get(j + 1).is_some_and(|n| n.left && !matches!(n.tok, Tok::Op(_)));
            return (depth == 0 && j > i + 1 && !value).then_some(j);
        }
    }
    None
}

/// What each token of the line does. `all` is the whole program and `from`
/// where the line starts in it, for what stands in front of the line.
fn roles(all: &[T], from: usize, to: usize, units: &HashSet<&str>) -> Vec<Role> {
    use Role::*;
    let line = &all[from..to];
    let at = |j: usize| all.get(j).map(|t| t.tok);
    let touches = |j: usize| all[j].left;
    let mut out: Vec<Role> = Vec::with_capacity(line.len());
    let mut closes: Vec<usize> = vec![];
    for (i, t) in line.iter().enumerate() {
        let before = out.last().copied();
        let after_value = matches!(before, Some(Word | Close | RBrace | Postfix | AngleClose));
        let r = match t.tok {
            Tok::Op(o) => match *o {
                "_" => Word,
                "(" | "[" => Open,
                ")" | "]" => Close,
                "{" => LBrace,
                "}" => RBrace,
                "," => Comma,
                ":" => Colon,
                ";" => Semi,
                "?" => Postfix,
                ".." | "..=" => Tight,
                // next to a number it could become part of it
                "." if (i > 0 && number(line[i - 1].tok)) || line.get(i + 1).is_some_and(|n| number(n.tok)) => Asis,
                "." => Tight,
                // the name of a message: `topic "cmd_vel" geometry_msgs/Twist.linear.x`
                "/" if word(line[0].tok) == "topic" && matches!(line.get(1).map(|t| t.tok), Some(Tok::Str(_))) => Tight,
                "-" | "!" => {
                    let lead = word(line.get(i.wrapping_sub(1)).map_or(&Tok::Eof, |p| p.tok));
                    if i == 0 {
                        // at the start of a line it goes on with the line above, or it is a sign
                        let value = line.get(1).is_some_and(|n| !matches!(n.tok, Tok::Op(o) if !matches!(*o, "(" | "[" | "-" | "!" | "_")));
                        if t.right || !value { Prefix } else { Binary }
                    } else if !after_value || BEFORE_VALUE.contains(&lead) || (*o == "!" && (KEYWORDS.contains(&lead) || WORDS.contains(&lead))) {
                        Prefix
                    } else if (KEYWORDS.contains(&lead) || WORDS.contains(&lead)) && !t.left && t.right {
                        // `off -1rad/s`: after a word that may also be a name, the way it is written says it
                        Prefix
                    } else {
                        Binary
                    }
                }
                "/" | "*" if t.left && t.right && !word(at(from + i + 1).unwrap_or(&Tok::Eof)).is_empty() => {
                    let g = from + i;
                    match unit_start(g, &at, &touches) {
                        // here the parser reads it one way touching and another way apart
                        Some(_) if in_unit(g, &at, &touches) => Tight,
                        // the type `m/s`, and what looks like one
                        Some(f) if f > 0 && matches!(op(all[f - 1].tok), ":" | "->") => Tight,
                        Some(_) if units.contains(all[g + 1].text) && units.contains(all[if word(all[g - 1].tok).is_empty() { g - 3 } else { g - 1 }].text) => Tight,
                        _ => Binary,
                    }
                }
                "^" if t.left && t.right && i > 0 && !word(line[i - 1].tok).is_empty() && matches!(line.get(i + 1).map(|t| t.tok), Some(Tok::Int(_))) => Tight,
                "<" => match angle(line, i) {
                    Some(end) => {
                        closes.push(end);
                        AngleOpen
                    }
                    None => Binary,
                },
                ">" | ">>" if closes.contains(&i) => AngleClose,
                "&" | "|" => Soft,
                _ => Binary,
            },
            _ => Word,
        };
        out.push(r);
    }
    out
}

/// Whether a space stands between two tokens that follow each other on a line.
fn space(p: &T, pr: Role, c: &T, cr: Role) -> bool {
    use Role::*;
    let written = !c.left;
    match (pr, cr) {
        // a number and its unit
        (Word, Word) if number(p.tok) && !word(c.tok).is_empty() => written,
        (Word, Word) => true,
        (Asis, _) | (_, Asis) => written,
        (Open, _) | (_, Close) => false,
        (_, Comma | Semi | Colon | Postfix) => false,
        (Prefix, _) => false,
        (LBrace, RBrace) => false,
        (LBrace, _) | (_, RBrace) => true,
        (Tight, _) | (_, Tight) => false,
        (AngleOpen, _) | (_, AngleOpen | AngleClose) => false,
        (AngleClose, Open) => false,
        (_, LBrace) => true,
        (Binary | Comma | Colon | Semi, _) | (_, Binary) => true,
        (Soft, _) | (_, Soft) => written,
        (Word, Open) => {
            let w = word(p.tok);
            if w == "fn" {
                // a function type or an anonymous function: `fn(int) -> int`, `fn(x) { x }`
                false
            } else if BEFORE_VALUE.contains(&w) {
                true
            } else if w.is_empty() || KEYWORDS.contains(&w) || WORDS.contains(&w) {
                written
            } else {
                false
            }
        }
        (Close | RBrace | Postfix, Open) => written,
        _ => true,
    }
}

/// The program in the standard layout, or what the lexer says about it.
pub fn layout(src: &str) -> Res<String> {
    let toks = lex(src, 0, 0, src.len() as u32)?;
    let toks = &toks[..toks.len() - 1];
    let ts: Vec<T> = toks
        .iter()
        .enumerate()
        .map(|(i, t)| T {
            tok: &t.tok,
            text: &src[t.span.lo as usize..t.span.hi as usize],
            left: i > 0 && toks[i - 1].span.hi == t.span.lo,
            right: toks.get(i + 1).is_some_and(|n| n.span.lo == t.span.hi),
        })
        .collect();

    // the units that come with the language, and those of this file
    let mut units: HashSet<&str> = crate::units::builtin().into_iter().map(|u| u.0).collect();
    for (i, t) in toks.iter().enumerate() {
        if (i == 0 || t.nl) && ts[i].text == "unit" && toks.get(i + 1).is_some_and(|n| !n.nl && matches!(n.tok, Tok::Ident(_))) {
            units.insert(ts[i + 1].text);
        }
    }

    let mut lines: Vec<Line> = vec![];
    let (mut k, mut start) = (0, 0);
    for raw in src.split('\n') {
        let end = start + raw.len();
        let from = k;
        while k < toks.len() && (toks[k].span.lo as usize) < end {
            k += 1;
        }
        let rest = &src[if k > from { toks[k - 1].span.hi as usize } else { start }..end];
        let said = rest.trim_start();
        let comment = said.starts_with("//").then(|| said.trim_end());
        let col = raw[..raw.len() - said.len()].chars().count();
        lines.push(Line { raw, toks: from..k, comment, gap: &rest[..rest.len() - said.len()], col });
        start = end + 1;
    }

    // how far in each line stands
    let closer = |i: usize| matches!(op(ts[i].tok), ")" | "]" | "}");
    let mut indent = vec![0usize; lines.len()];
    // for each open bracket: where the line it belongs to stands, and whether it is a `{`
    let mut stack: Vec<(usize, bool)> = vec![];
    let mut tail: Option<usize> = None; // under a `motor fn` or `sensor fn`: how many brackets were open there
    let mut dangling = false; // the line above stopped in the middle of an expression
    // a statement that started with `if`, `while` or the like: how many brackets were open, and where it stands
    let mut head: Option<(usize, usize)> = None;
    let mut all_roles: Vec<Vec<Role>> = Vec::with_capacity(lines.len());
    for (n, line) in lines.iter().enumerate() {
        let here = &ts[line.toks.clone()];
        let rs = roles(&ts, line.toks.start, line.toks.end, &units);
        let plain = stack.last().map_or(0, |b| b.0 + 1);
        if here.is_empty() {
            indent[n] = plain; // a comment: looked at again below
            all_roles.push(rs);
            continue;
        }
        let leading = line.toks.clone().take_while(|i| closer(*i)).count();
        let depth = stack.len();
        if leading > 0 {
            let mut first = None;
            for _ in 0..leading {
                let was = stack.pop();
                first = first.or(was);
            }
            indent[n] = first.map_or(0, |b| b.0);
            head = here.get(leading).filter(|t| BEFORE_BLOCK.contains(&word(t.tok))).map(|_| (stack.len(), indent[n]));
        } else {
            let first = &here[0];
            // in a block, a line that starts with `-` is a statement of its own
            let block = stack.last().map_or(true, |b| b.1);
            let on = (rs[0] == Role::Binary && !(block && first.text == "-")) || matches!(first.text, "." | "to");
            let goes_on = on || dangling;
            indent[n] = if tail == Some(depth) {
                if TAIL.contains(&word(first.tok)) {
                    plain + 1
                } else if goes_on {
                    plain + 2
                } else {
                    tail = None;
                    plain
                }
            } else {
                plain + goes_on as usize
            };
            if block && !goes_on {
                head = BEFORE_BLOCK.contains(&word(first.tok)).then_some((depth, plain));
            }
        }
        if matches!(word(here[0].tok), "motor" | "sensor") && here.get(1).is_some_and(|t| word(t.tok) == "fn") {
            tail = Some(depth);
        }
        for i in line.toks.clone().skip(leading) {
            match op(ts[i].tok) {
                // the `{` after a condition that took two lines opens the block of the `if`
                "{" if head.is_some_and(|h| h.0 == stack.len()) => stack.push((head.unwrap().1, true)),
                o @ ("(" | "[" | "{") => stack.push((indent[n], o == "{")),
                ")" | "]" | "}" => {
                    stack.pop();
                }
                _ => {}
            }
        }
        if tail.is_some_and(|d| stack.len() < d) {
            tail = None;
        }
        dangling = rs[rs.len() - 1] == Role::Binary || matches!(here[here.len() - 1].text, "." | "to");
        all_roles.push(rs);
    }
    // a comment on a line of its own stands like the code under it
    let mut below: Option<usize> = None;
    for n in (0..lines.len()).rev() {
        let line = &lines[n];
        if !line.toks.is_empty() {
            below = (!closer(line.toks.start)).then_some(indent[n]);
        } else if line.comment.is_some() {
            if let Some(b) = below {
                indent[n] = b;
            }
        }
    }

    let mut out = String::with_capacity(src.len());
    let mut blank = true; // no blank line at the top, and never two in a row
    let mut above: Option<(usize, usize)> = None; // the comment on the line above: its column as written, and now
    for (n, line) in lines.iter().enumerate() {
        if line.toks.is_empty() && line.comment.is_none() {
            if !blank {
                out.push('\n');
            }
            blank = true;
            above = None;
            continue;
        }
        blank = false;
        let start = match above {
            // a comment that goes on under the one after the code above stays under it
            Some((was, now)) if line.toks.is_empty() && line.col == was => " ".repeat(now),
            _ => "    ".repeat(indent[n]),
        };
        let rs = &all_roles[n];
        let mut code = String::new();
        for (j, i) in line.toks.clone().enumerate() {
            if j > 0 {
                let (p, c) = (&ts[i - 1], &ts[i]);
                if space(p, rs[j - 1], c, rs[j]) || !glues(p.text, c.text) {
                    code.push(' ');
                }
            }
            code.push_str(ts[i].text);
        }
        let mut text = start + &code;
        if line.toks.clone().next().is_some_and(|i| ts[i].text == "use") && import(&text) != import(line.raw) {
            // the files a program loads are found by how the `use` line is
            // written, so this one stays the way it starts
            let end = ts[line.toks.start].text.len() + line.raw.len() - line.raw.trim_start().len();
            let gap = line.raw[end..].len() - line.raw[end..].trim_start().len();
            text = format!("{}{}", &line.raw[..end + gap], code["use".len()..].trim_start());
        }
        if let Some(c) = line.comment {
            if !line.toks.is_empty() {
                // a comment after code keeps its distance, so that a column of them stays one
                text.push_str(if line.gap.is_empty() || line.gap.contains('\t') { "  " } else { line.gap });
            }
            let now = text.chars().count();
            above = (!line.toks.is_empty() || above.is_some_and(|a| a.0 == line.col)).then_some((line.col, now));
            text.push_str(c);
        } else {
            above = None;
        }
        out.push_str(&text);
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    Ok(out)
}

/// The file that this line makes the program load, the way `load` in main.rs
/// reads it: the line starts with `use`, one space, and a name.
fn import(line: &str) -> Option<&str> {
    let n = line.strip_prefix("use ")?.split("//").next().unwrap().trim();
    (!n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(n)
}

/// What a program says, without its layout: the tokens, where its lines break,
/// the places where it matters that two tokens touch, and the comments.
fn said(src: &str) -> Option<Vec<(String, bool, bool)>> {
    let toks: Vec<Token> = lex(src, 0, 0, src.len() as u32).ok()?;
    let at = |j: usize| toks.get(j).map(|t| &t.tok);
    let touches = |j: usize| j > 0 && toks[j - 1].span.hi == toks[j].span.lo;
    let mut out = vec![];
    let mut end = 0;
    let comments = |from: usize, to: usize, out: &mut Vec<(String, bool, bool)>| {
        for line in src[from..to].split('\n') {
            let line = line.trim();
            if line.starts_with("//") {
                out.push((line.to_string(), false, false));
            }
        }
    };
    for (i, t) in toks.iter().enumerate() {
        if t.tok == Tok::Eof {
            break;
        }
        comments(end, t.span.lo as usize, &mut out);
        end = t.span.hi as usize;
        // only in these two places does the parser care whether tokens touch
        let tight = match &t.tok {
            Tok::Ident(_) if i > 0 && number(&toks[i - 1].tok) => touches(i),
            Tok::Op("/" | "*") if in_unit(i, &at, &touches) => touches(i) && touches(i + 1),
            _ => false,
        };
        // blank lines at the top go, and no line break can matter before the first token
        out.push((src[t.span.lo as usize..t.span.hi as usize].to_string(), t.nl && i > 0, tight));
    }
    comments(end, src.len(), &mut out);
    Some(out)
}

/// True if the two programs differ in layout only.
pub fn same(a: &str, b: &str) -> bool {
    let loads = |s: &'_ str| -> Vec<String> { s.lines().filter_map(import).map(str::to_string).collect() };
    match (said(a), said(b)) {
        (Some(x), Some(y)) => x == y && loads(a) == loads(b),
        _ => false,
    }
}

const USAGE: &str = "\
dyno fmt file.dy [more.dy]    put each file into the standard layout, and name the ones that changed
dyno fmt --check file.dy      change nothing: name the files that would change, and exit 1 if there are any
dyno fmt -                    read a program on stdin and print it laid out
";

/// `dyno fmt [--check] file.dy ...`, and `-` for a program on stdin.
pub fn main(args: &[String]) -> ! {
    use std::process::exit;
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{USAGE}");
        exit(0)
    }
    let check = args.iter().any(|a| a == "--check");
    let files: Vec<&String> = args.iter().filter(|a| *a != "--check").collect();
    if let Some(a) = files.iter().find(|a| a.starts_with('-') && a.len() > 1) {
        eprintln!("unknown option {a}\n\n{}", USAGE.trim_end());
        exit(2)
    }
    if files.is_empty() {
        eprintln!("which file?\n\n{}", USAGE.trim_end());
        exit(2)
    }
    // 1: a file would change under `--check`. 2: a file could not be laid out
    let mut code = 0;
    for f in files {
        let stdin = f == "-";
        let name = if stdin { "<stdin>" } else { f.as_str() };
        let mut text = String::new();
        let read = if stdin { std::io::stdin().read_to_string(&mut text).map(|_| ()) } else { std::fs::read_to_string(f).map(|t| text = t) };
        if let Err(e) = read {
            eprintln!("can't read {name}: {e}");
            code = 2;
            continue;
        }
        let laid = match layout(&text) {
            Ok(laid) => laid,
            Err(d) => {
                // not a program yet, so it stays as it is
                eprintln!("{}", Sources { files: vec![(name.to_string(), text)] }.render(&d));
                code = 2;
                continue;
            }
        };
        if !same(&text, &laid) {
            eprintln!("{name}: the laid out program would not say what this one says, so nothing was written. This is a bug in dyno");
            code = 2;
        } else if stdin && !check {
            print!("{laid}");
        } else if laid != text {
            if check {
                println!("{name}");
                code = code.max(1);
            } else if let Err(e) = std::fs::write(f, &laid) {
                eprintln!("can't write {name}: {e}");
                code = 2;
            } else {
                println!("{name}");
            }
        }
    }
    exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every program of the examples and of the test cases.
    fn programs() -> Vec<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut all = vec![];
        let mut dirs = vec![root.join("examples"), root.join("tests")];
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() {
                    dirs.push(f);
                } else if f.extension().is_some_and(|e| e == "dy") {
                    all.push((f.display().to_string(), std::fs::read_to_string(&f).unwrap()));
                } else if f.parent().is_some_and(|p| p.ends_with("tests/cases")) {
                    let text = std::fs::read_to_string(&f).unwrap();
                    for part in text.split("=== ").skip(1) {
                        let (name, rest) = part.split_once('\n').unwrap();
                        all.push((name.to_string(), rest.split("--- ").next().unwrap().to_string()));
                    }
                }
            }
        }
        assert!(all.len() > 400, "found only {} programs", all.len());
        all
    }

    fn pick(seed: &mut u64, n: u64) -> u64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) % n
    }

    /// The same program with its layout spoiled, in the ways `layout` says it
    /// puts right: where a line starts, how wide a gap is, the end of a line,
    /// blank lines, and the space next to brackets, commas, colons and the
    /// operators that always have one.
    fn spoil(src: &str, seed: &mut u64) -> String {
        let toks = lex(src, 0, 0, src.len() as u32).unwrap();
        let apart = ["=", "==", "!=", "<=", ">=", "&&", "||", "->", "=>", "+=", "-=", "*=", "/=", "%=", "%", ",", ":", "{", "}"];
        let near = [",", ";", ":", ")", "]", "(", "[", "?", "..", "..="];
        let text = |i: usize| &src[toks[i].span.lo as usize..toks[i].span.hi as usize];
        // a `+` or `-` after one of these on its line is never a sign
        let value = |i: usize| match &toks[i].tok {
            Tok::Ident(w) => !KEYWORDS.contains(&w.as_str()) && !WORDS.contains(&w.as_str()),
            Tok::Op(o) => matches!(*o, ")" | "]"),
            _ => true,
        };
        let sum = |i: usize| matches!(text(i), "+" | "-") && i > 0 && !toks[i].nl && value(i - 1);
        // between two names a `*` or `/` may be a unit, and stays as it is written
        let name = |i: usize| matches!(toks[i].tok, Tok::Ident(_));
        let times = |i: usize| matches!(text(i), "*" | "/") && i > 0 && !toks[i].nl && !toks[i + 1].nl && !name(i + 1);
        let start = |seed: &mut u64| match pick(seed, 4) {
            0 => "\t".to_string(),
            _ => " ".repeat(pick(seed, 10) as usize),
        };
        // a comment that goes on under the comment after a line of code stands
        // by that comment's column, so such a line of code is left alone
        let mut kept: Vec<(usize, usize)> = vec![];
        let mut from = 0;
        let lines: Vec<&str> = src.split('\n').collect();
        for (n, line) in lines.iter().enumerate() {
            let code = toks.iter().any(|t| t.tok != Tok::Eof && (from..from + line.len()).contains(&(t.span.lo as usize)));
            if code && lines.get(n + 1).is_some_and(|l| l.trim_start().starts_with("//")) {
                kept.push((from, from + line.len()));
            }
            from += line.len() + 1;
        }
        let kept = |at: u32| kept.iter().any(|k| (k.0..k.1).contains(&(at as usize)));
        let mut out = String::new();
        let mut at = 0;
        for (i, t) in toks.iter().enumerate() {
            if t.tok == Tok::Eof {
                out.push_str(&src[at..]);
                break;
            }
            let gap = &src[at..t.span.lo as usize];
            at = t.span.hi as usize;
            if kept(t.span.lo) && !gap.contains('\n') {
                out.push_str(gap);
            } else if let Some(end) = gap.rfind('\n') {
                // the end of the line above, comments and blank lines, then a new start
                let after_comment = gap[..gap.find('\n').unwrap()].contains("//");
                for line in gap[..end].split('\n').enumerate().map(|(n, l)| (n > 0, l)) {
                    match line {
                        (true, "") => out.push_str(&"\n".repeat(pick(seed, 3) as usize)),
                        // one under a comment after code may belong to it, and stays
                        (true, l) if !after_comment => out.push_str(&(start(seed) + l.trim_start())),
                        (_, l) => out.push_str(l),
                    }
                    out.push_str(["", " ", "\t ", "\r"][pick(seed, 4) as usize]);
                    out.push('\n');
                }
                out.push_str(&if kept(t.span.lo) { gap[end + 1..].to_string() } else { start(seed) });
            } else if i == 0 || gap.contains("//") {
                out.push_str(gap);
            } else if gap.is_empty() {
                let free = (near.contains(&text(i)) && !matches!(text(i), "(" | "[" | ":")) || matches!(text(i - 1), "(" | "[" | ".." | "..=");
                if free && pick(seed, 3) == 0 {
                    out.push(' ');
                }
            } else if (apart.contains(&text(i)) || apart.contains(&text(i - 1)) || sum(i) || sum(i - 1) || times(i) || times(i - 1))
                && !matches!((text(i - 1), text(i)), ("{", "}"))
                && glues(text(i - 1), text(i))
                && pick(seed, 3) == 0
            {
                // gone
            } else {
                out.push_str(["  ", "\t", " ", "   "][pick(seed, 4) as usize]);
            }
            out.push_str(text(i));
        }
        out
    }

    #[test]
    fn says_the_same() {
        for (name, text) in programs() {
            let Ok(laid) = layout(&text) else { continue };
            assert!(same(&text, &laid), "{name} says something else after it:\n{laid}");
            assert_eq!(layout(&laid).unwrap(), laid, "{name} changes again the second time");
        }
    }

    #[test]
    fn spoiled_comes_back() {
        let mut seed = 7;
        let mut lost = vec![];
        for (name, text) in programs() {
            let Ok(laid) = layout(&text) else { continue };
            for _ in 0..3 {
                let ugly = spoil(&laid, &mut seed);
                assert!(same(&laid, &ugly), "the test spoiled more than the layout of {name}:\n{ugly}");
                let back = layout(&ugly).unwrap();
                if back != laid {
                    let line = laid.lines().zip(back.lines()).find(|(a, b)| a != b).map(|(a, b)| format!("{a}\n     became {b}")).unwrap_or_default();
                    lost.push(format!("{name}: {line}"));
                    break;
                }
            }
        }
        assert!(lost.is_empty(), "{} programs didn't come back:\n{}", lost.len(), lost.join("\n"));
    }
}
