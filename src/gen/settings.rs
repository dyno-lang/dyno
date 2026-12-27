//! Settings in the built program: where they are kept, and the C that takes
//! them from the command line or from the program around a library.
use super::*;
use crate::settings::{base, list, outside, why, Wrong};

const PYTHON_SET: &str = r#"    for name, value in values.items():
        if name not in _settings:
            raise ValueError(f"`{name}` is not a setting of this program. It has: {', '.join(_settings)}")
        give, kind = _settings[name]
        if kind is str:
            if not isinstance(value, str) or "\0" in value:
                raise ValueError(f"`{name}` is a text")
            # C keeps the text where it is, so it has to stay
            value = _kept[name] = value.encode()
        elif kind is bool:
            if not isinstance(value, bool):
                raise ValueError(f"`{name}` is True or False")
        elif kind is float:
            if isinstance(value, bool) or not isinstance(value, (int, float)):
                raise ValueError(f"`{name}` is a number")
        elif isinstance(value, bool) or not isinstance(value, int):
            raise ValueError(f"`{name}` is a whole number")
        elif not kind[0] <= value <= kind[1]:
            raise ValueError(f"`{name}` is a whole number from {kind[0]} to {kind[1]}")
        no = give(value)
        if no:
            raise ValueError(no.decode())
"#;

impl Gen<'_> {
    /// Says in C whether `x` is outside the range type of a setting.
    fn setting_outside(&self, k: usize) -> Option<String> {
        let Ty::Range(n) = &self.ck.settings[k].value.ty else { return None };
        let r = &self.ck.ranges[&**n];
        let c = |c: Const| match c {
            Const::I(v) => format!("{v}LL"),
            Const::F(v) => float(v, false),
            Const::B(v) => v.to_string(),
        };
        Some(format!("!(x >= {} && x <= {})", c(r.lo), c(r.hi)))
    }

    /// Where the settings are kept, the defines for the runtime, the code that
    /// takes them, and what a header says about them.
    /// `dyno_set(speed=0.1)` for the Python module of a library.
    pub fn settings_python(&mut self, word: &str) -> String {
        let n = self.ck.settings.len();
        if n == 0 {
            return String::new();
        }
        let (mut rows, mut list) = (String::new(), vec![]);
        for k in 0..n {
            let (name, t) = (self.ck.settings[k].name.clone(), self.ck.settings[k].value.ty.clone());
            let (kind, c) = match base(self.ck, k) {
                Ty::Int(i) => (format!("({}, {})", i.min(), i.max()), format!("_c.c_{}", self.cty(&t).trim_end_matches("_t"))),
                Ty::Bool => ("bool".to_string(), "_c.c_bool".to_string()),
                Ty::Str => ("str".to_string(), "_c.c_char_p".to_string()),
                _ => ("float".to_string(), "_c.c_double".to_string()),
            };
            writeln!(rows, "    \"{name}\": (_c_function(\"{word}_dyno_set_{name}\", _c.c_char_p, {c}), {kind}),").unwrap();
            let unit = self.unit_note(&t);
            list.push(format!("{name}{}", unit.trim_end_matches(" */").replace(" /* ", " in ")));
        }
        format!(
            "\n\n_settings = {{\n{rows}}}\n_kept = {{}}\n\n\ndef dyno_set(**values):\n    \"\"\"What the program is started with: {}.\n\n    `dyno_set({}=...)`, before anything else of the program is called. A name the\n    program doesn't have and a value it doesn't take raise ValueError.\n    \"\"\"\n{PYTHON_SET}",
            list.join(", "),
            self.ck.settings[0].name
        )
    }

    pub fn settings(&mut self, lib: Option<&str>, tests: bool) -> (String, String, String, String) {
        let n = self.ck.settings.len();
        if n == 0 {
            return Default::default();
        }
        let (mut kept, mut code, mut header) = (String::new(), String::new(), String::new());
        let mut reset = String::new();
        for k in 0..n {
            let (t, v) = (self.ck.settings[k].value.ty.clone(), self.ck.settings[k].value.clone());
            let (c, v) = (self.cty(&t), self.val(&v));
            writeln!(kept, "static {c} dy_setting{k} = {v};").unwrap();
            writeln!(reset, "dy_setting{k} = {v};").unwrap();
        }
        writeln!(code, "static void dy_settings_reset(void) {{\n{reset}}}").unwrap();
        let mut defines = String::from("#define DY_SETTINGS\n");
        if let Some(lib) = lib {
            // the program around a library gives each setting as a value of C
            let w = c_word(lib);
            header.push_str("\n// What the program is started with. Each of these gives back NULL, or says\n// why the value can't be taken. Call them before anything else of the program.\n");
            for k in 0..n {
                let (name, t) = (self.ck.settings[k].name.clone(), self.ck.settings[k].value.ty.clone());
                let b = base(self.ck, k);
                let c = if b == Ty::Str { "const char *".to_string() } else { format!("{} ", self.cty(&t)) };
                let mut body = String::new();
                if matches!(b, Ty::F64 | Ty::Qty(_)) {
                    writeln!(body, "if (x != x) return {};", c_text(&format!("`{name}` got a value that is no number"))).unwrap();
                }
                if let (Some(test), Some(says)) = (self.setting_outside(k), outside(self.ck, k)) {
                    writeln!(body, "if ({test}) return {};", c_text(&format!("the value for `{name}` {says}"))).unwrap();
                }
                let keep = if b == Ty::Str { "DY_LIT(x, (int64_t)strlen(x))".to_string() } else { "x".to_string() };
                writeln!(code, "const char *e_set{k}({c}x) DY_SYMBOL({w}_dyno_set_{name});\nconst char *e_set{k}({c}x) {{\n{body}dy_setting{k} = {keep};\nreturn NULL;\n}}").unwrap();
                let note = if b == Ty::Str { " /* it has to stay where it is */".to_string() } else { self.unit_note(&t) };
                let word = if C_WORDS.contains(&name.as_str()) { "_" } else { "" };
                writeln!(header, "const char *{w}_dyno_set_{name}({c}{name}{word}{note});").unwrap();
            }
            return (kept, defines, code, header);
        }
        if tests {
            return (kept, defines, code, header);
        }
        // a program takes them as `name=value`, and reads the value as it would be written in it
        defines.push_str("#define DY_SETTINGS_TEXT\n");
        if (0..n).any(|k| matches!(base(self.ck, k), Ty::Qty(_))) {
            let rows: Vec<String> = self.ck.unit_table.iter().map(|(n, d, k)| format!("    {{{}, {}, {{{}}}}},\n", c_text(n), float(*k, false), d.0.map(|e| e.to_string()).join(", "))).collect();
            writeln!(code, "static const dy_unit_row dy_units[] = {{\n{}}};", rows.concat()).unwrap();
        }
        let units = self.ck.unit_table.len();
        let mut cases = String::new();
        for k in 0..n {
            let t = self.ck.settings[k].value.ty.clone();
            let no = |g: &Gen, w: Wrong| format!("snprintf(why, room, \"%s\", {});\nreturn 1;", c_text(&why(g.ck, g.src, k, &w)));
            let limits = self.setting_outside(k).map_or(String::new(), |test| format!("if ({test}) {{\n{}\n}}\n", no(self, Wrong::Outside)));
            let read = match base(self.ck, k) {
                Ty::Int(kind) => {
                    let (lo, hi) = (kind.min().max(i64::MIN as i128), kind.max().min(i64::MAX as i128));
                    let lo = if lo == i64::MIN as i128 { "(-9223372036854775807LL - 1)".to_string() } else { format!("{lo}LL") };
                    format!("long long x;\nswitch (dy_arg_int(v, {lo}, {hi}LL, &x)) {{\ncase 0: break;\ncase 1: {}\ndefault: {}\n}}\n", no(self, Wrong::NotWhole), no(self, Wrong::TooLarge))
                }
                Ty::F64 => format!("double x;\nconst char *end = dy_arg_number(v, &x);\nif (!end || *end) {{\n{}\n}}\n", no(self, Wrong::NotNumber)),
                Ty::Qty(d) => {
                    let want = d.0.map(|e| e.to_string()).join(", ");
                    let none = c_text(&why(self.ck, self.src, k, &Wrong::NoSuchUnit("%s".into())));
                    format!(
                        "double x;\nchar word[64];\nstatic const signed char want[6] = {{{want}}};\nswitch (dy_arg_qty(v, dy_units, {units}, want, &x, word, sizeof word)) {{\ncase 0: break;\ncase 2: {}\ncase 3: snprintf(why, room, {none}, word);\nreturn 1;\ncase 4: {}\ndefault: {}\n}}\n",
                        no(self, Wrong::NoUnit),
                        no(self, Wrong::OtherMeasure),
                        no(self, Wrong::NotMeasure)
                    )
                }
                Ty::Bool => format!("bool x = strcmp(v, \"true\") == 0;\nif (!x && strcmp(v, \"false\") != 0) {{\n{}\n}}\n", no(self, Wrong::NotBool)),
                _ => "dy_str x = DY_LIT(v, (int64_t)strlen(v));\n".to_string(),
            };
            let c = self.cty(&t);
            let cast = if c == "dy_str" { String::new() } else { format!("({c})") };
            writeln!(cases, "case {k}: {{\n{read}{limits}dy_setting{k} = {cast}x;\nreturn 0;\n}}").unwrap();
        }
        let names: Vec<String> = (0..n).map(|k| c_text(&self.ck.settings[k].name)).collect();
        // `unknown` in settings.rs says the same
        let has = c_text(&list(self.ck, self.src));
        write!(
            code,
            "static const char *const dy_setting_names[] = {{{}}};
// Takes the value of setting `k` as it is written. Gives 0, or says in `why`
// what is wrong with it.
static int dy_setting_take(int k, const char *v, char *why, size_t room) {{
switch (k) {{
{cases}}}
return 1;
}}
static int dy_setting_named(const char *name, size_t len) {{
for (int k = 0; k < {n}; k++) {{
if (strlen(dy_setting_names[k]) == len && memcmp(dy_setting_names[k], name, len) == 0) return k;
}}
return -1;
}}
static void dy_settings(int argc, char **argv) {{
for (int i = 1; i < argc; i++) {{
const char *a = argv[i], *eq = strchr(a, '=');
int k = eq ? dy_setting_named(a, (size_t)(eq - a)) : -1;
char why[256];
if (k < 0) {{
fprintf(stderr, \"`%.*s` is not a setting of this program. It has these, each with what it is when nothing is said:\\n%s\", (int)(eq ? eq - a : (long)strlen(a)), a, {has});
exit(2);
}}
if (strchr(eq, '\\n') || strchr(eq, '\\r')) {{
fprintf(stderr, \"`%s` got a value of more than one line\\n\", dy_setting_names[k]);
exit(2);
}}
if (dy_setting_take(k, eq + 1, why, sizeof why)) {{
fprintf(stderr, \"%s: %s\\n\", a, why);
exit(2);
}}
}}
}}
static void dy_setting_replayed(const char *name, const char *value) {{
int k = dy_setting_named(name, strlen(name));
char why[256] = \"the program has no such setting now\";
// a text is kept where it is, and the line it came in is used again
char *kept = (char *)malloc(strlen(value) + 1);
if (kept) strcpy(kept, value);
if (k < 0 || !kept || dy_setting_take(k, kept, why, sizeof why)) {{
fprintf(stderr, \"the recording was made with `%s=%s`, and the program doesn't take that: %s\\n\", name, value, why);
exit(1);
}}
}}
",
            names.join(", ")
        )
        .unwrap();
        if self.tape == Tape::Record {
            // a recording says what the run was started with
            code.push_str("static void dy_settings_rec(int argc, char **argv) {\nfor (int i = 1; i < argc; i++) {\nchar *eq = strchr(argv[i], '=');\n*eq = 0;\ndy_rec_text(\"setting \");\ndy_rec_text(argv[i]);\ndy_rec_text(\" \");\ndy_rec_text(eq + 1);\ndy_rec_end();\n*eq = '=';\n}\ndy_rec_save();\n}\n");
        }
        (kept, defines, code, header)
    }
}
