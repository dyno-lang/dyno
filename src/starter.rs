//! `dyno hw arm.dy`: the C file of a robot to start from, with a function for
//! every motor, sensor and `extern fn` of the program. A motor says what it
//! gets. A sensor that can miss a reading has none, so a rule that asks it keeps
//! its motor off. What has to answer ends the program until somebody writes it.

use crate::ast::{Func, Role, TyEx};

/// `int64_t power /* % */` without the comment, as its type and its name.
fn parameter(p: &str) -> (&str, &str) {
    let p = p.trim();
    p.rsplit_once([' ', '*']).map_or((p, ""), |(t, _)| (p[..t.len() + 1].trim(), &p[t.len() + 1..]))
}

fn without_comments(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((before, more)) = rest.split_once("/*") {
        out.push_str(before.trim_end());
        rest = more.split_once("*/").map_or("", |m| m.1);
    }
    out + rest
}

/// How `printf` shows a value of this C type, and the value for it.
fn shown(ty: &str, name: &str) -> (&'static str, String) {
    match ty {
        "double" | "float" => ("%g", name.to_string()),
        "bool" => ("%s", format!("{name} ? \"on\" : \"off\"")),
        "uint64_t" => ("%llu", format!("(unsigned long long){name}")),
        "int" => ("%d", name.to_string()),
        _ => ("%lld", format!("(long long){name}")),
    }
}

/// `header` is what a library of this program would ask of C: a line for each
/// function. `None` when the program needs none.
pub fn file(program: &str, own: &str, header: &str, funcs: &[Func], math: &[&str]) -> Option<String> {
    let mut code = String::new();
    let mut todo = false;
    let theirs = header.split("// The library calls these.").nth(1)?;
    for line in theirs.lines().filter(|l| l.ends_with(");")) {
        let plain = without_comments(line);
        let (head, rest) = plain.split_once('(')?;
        let (ret, name) = parameter(head);
        if math.contains(&name) {
            continue; // the C library has it
        }
        let params: Vec<(&str, &str)> = rest.trim_end_matches(");").split(", ").filter(|p| *p != "void").map(parameter).collect();
        // one of a group has the name of its case behind that of the group
        let found = funcs.iter().filter(|f| f.ext).find(|f| f.name.split('\'').next() == Some(name)).or_else(|| funcs.iter().find(|f| f.ext && f.name.starts_with(&format!("{name}_"))));
        let Some(f) = found else { continue }; // what a library has for its settings
        let sign = line.trim_end_matches(';');
        let motor = matches!(f.role, Role::Motor(..) | Role::Stop | Role::Sent | Role::Past | Role::Missed | Role::Rest | Role::Log);
        code.push('\n');
        if motor {
            let (what, with): (Vec<&str>, Vec<String>) = params.iter().map(|(t, n)| shown(t, n)).unzip();
            code += &format!("// TODO: send it to the motor.\n{sign} {{\n    printf(\"{name} {}\\n\", {});\n}}\n", what.join(" "), with.join(", "));
        } else if matches!(f.ret, TyEx::Opt(_)) {
            let unused: String = params.iter().map(|(_, n)| format!("    (void){};\n", n.trim_end_matches(']').split('[').next().unwrap_or(n))).collect();
            code += &format!("// TODO: write a reading to `out` and give `true`, once for each new reading.\n// `false` is no new reading.\n{sign} {{\n{unused}    return false;\n}}\n");
        } else {
            todo = true;
            let unused: String = params.iter().map(|(_, n)| format!("    (void){};\n", n.trim_end_matches(']').split('[').next().unwrap_or(n))).collect();
            let back = if ret == "void" { "" } else { "    return 0;\n" };
            code += &format!("{sign} {{\n{unused}    not_written(\"{name}\");\n{back}}}\n");
        }
    }
    if code.is_empty() {
        return None;
    }
    let stops = if todo {
        format!("\n// A function that always has to answer can't make an answer up. Take this call\n// out of it when it has code of its own. The motors get their `off` values.\nstatic void not_written(const char *name) {{\n    fprintf(stderr, \"`%s` has no code yet. Write it in {own}\\n\", name);\n    exit(1);\n}}\n")
    } else {
        String::new()
    };
    Some(format!(
        "// The C side of {program}, to start from. This file is yours: fill in each TODO.\n//\n//   dyno run {program} {own}\n//\n// Measurements come and go in metres, kilograms, seconds, amperes, kelvin and\n// radians. Every function has to come back quickly.\n#include <stdbool.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\n{stops}{code}"
    ))
}
