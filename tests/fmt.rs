//! `dyno fmt`: ugly programs and what they come out as, and the ways to call
//! it. That every program of the examples and of tests/cases says the same
//! afterwards, and comes back from a spoiled layout, is tried in src/fmt.rs.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

/// What `dyno fmt` prints for a program on stdin, what it complains about,
/// and how it ends.
fn fmt(text: &str, args: &[&str]) -> (String, String, i32) {
    let mut c = dyno().arg("fmt").args(args).arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-fmt-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// In the programs below `<TAB>` is a tab, `<SP>` a space at the end of a line
/// and `<CR>` the `\r` of a Windows line end, so that they can be seen.
fn written(text: &str) -> String {
    text.strip_prefix('\n').unwrap_or(text).replace("<TAB>", "\t").replace("<SP>", " ").replace("<CR>", "\r")
}

const CASES: &[(&str, &str, &str)] = &[
    (
        "spaces",
        r#"
struct Arm{reach:m,name :str}
fn  area( wide:m,high : m )->m^2{wide*high}
fn main( ){
    var xs:[int]=[ 1,2 ,3 ]
    let a=Arm{reach:1m,name:"left"}
    xs [0]+=area (2m , 3m)>5m^2&&a.reach==1m
    for i in 0 .. 3{print( xs[ i ] )}
    match xs.len( ){0=>print("none"),_=>{ }}
    if(xs[0]%2==0){return}
}
"#,
        r#"
struct Arm { reach: m, name: str }
fn area(wide: m, high: m) -> m^2 { wide * high }
fn main() {
    var xs: [int] = [1, 2, 3]
    let a = Arm { reach: 1m, name: "left" }
    xs[0] += area(2m, 3m) > 5m^2 && a.reach == 1m
    for i in 0..3 { print(xs[i]) }
    match xs.len() { 0 => print("none"), _ => {} }
    if (xs[0] % 2 == 0) { return }
}
"#,
    ),
    (
        "the start of a line",
        r#"
  fn main() {
<TAB><TAB>let parts = [
  Part { name: "wheel" },
<TAB>Part {
name: "plate",
            },
]
if parts.len() > 1 {
for p in parts {
print(p.name)
}
        } else {
<TAB>print("one")
}
      }
"#,
        r#"
fn main() {
    let parts = [
        Part { name: "wheel" },
        Part {
            name: "plate",
        },
    ]
    if parts.len() > 1 {
        for p in parts {
            print(p.name)
        }
    } else {
        print("one")
    }
}
"#,
    ),
    (
        "a line that goes on",
        r#"
fn main() {
let far = left > 1m
&& right > 1m ||
blind
let n = xs
.len()
if a &&
b {
go(1m,
2m)
}
}
"#,
        r#"
fn main() {
    let far = left > 1m
        && right > 1m ||
        blind
    let n = xs
        .len()
    if a &&
        b {
        go(1m,
            2m)
    }
}
"#,
    ),
    (
        "motors and sensors",
        r#"
sensor fn level( )->cm ?<TAB>fresh 500ms
sensor fn lid() -> bool
fresh 1s
motor fn set_pump(power:Power)
when level()>2cm
|| forced
          // never down to nothing
off 0
fn main() {}
"#,
        r#"
sensor fn level() -> cm? fresh 500ms
sensor fn lid() -> bool
    fresh 1s
motor fn set_pump(power: Power)
    when level() > 2cm
        || forced
    // never down to nothing
    off 0
fn main() {}
"#,
    ),
    (
        // `5m/s` is a speed and `5m / s` divides by a variable `s`: both stay
        "units",
        r#"
unit knot=0.514m/s
fn slow(v:m/s,by : m/s^2)->s{v/by}
fn main() {
    let v=5m/s
    let w = 5m / s
    let turn=90deg/s*2+rate*1rad/s
    let work = 3kg*m^2/s^2
    let k=v to km/h
    let mean=sum/float(n)
    let gone = 3 m
}
"#,
        r#"
unit knot = 0.514m/s
fn slow(v: m/s, by: m/s^2) -> s { v / by }
fn main() {
    let v = 5m/s
    let w = 5m / s
    let turn = 90deg/s * 2 + rate * 1rad/s
    let work = 3kg*m^2/s^2
    let k = v to km/h
    let mean = sum / float(n)
    let gone = 3 m
}
"#,
    ),
    (
        "signs",
        r#"
type Angle=- 90deg..=90deg
fn main() {
    let a=-1+ -2-3
    let b = a-1
    let c = [ -1,- 2 ]
    let d = !ok&&! done
    if !d{return -a}
    turn( -5deg )
}
"#,
        r#"
type Angle = -90deg..=90deg
fn main() {
    let a = -1 + -2 - 3
    let b = a - 1
    let c = [-1, -2]
    let d = !ok && !done
    if !d { return -a }
    turn(-5deg)
}
"#,
    ),
    (
        "angle brackets",
        r#"
struct Pair< A,B >{a:A,b:B}
fn twice<U>( v:U in Base )->Pair<U ,U>{Pair<U,U>{a:v,b:v}}
fn main() {
    let p:Pair<int,[str]> =make<int>( 1 )
    let less = a<b
    let both = a<b&&c>d
}
"#,
        r#"
struct Pair<A, B> { a: A, b: B }
fn twice<U>(v: U in Base) -> Pair<U, U> { Pair<U, U> { a: v, b: v } }
fn main() {
    let p: Pair<int, [str]> = make<int>(1)
    let less = a < b
    let both = a < b && c > d
}
"#,
    ),
    (
        "comments",
        r#"
//no space, and it stays
        // A pump.<SP><SP>
fn main() {
// what comes next
let a=1// right after
    let b = 2      // far out
                   // and on under it
let c = 3<TAB>// after a tab
            // the last word
}
// the end
"#,
        r#"
//no space, and it stays
// A pump.
fn main() {
    // what comes next
    let a = 1  // right after
    let b = 2      // far out
                   // and on under it
    let c = 3  // after a tab
    // the last word
}
// the end
"#,
    ),
    (
        "texts",
        r#"
fn main() {
    print( "a  b,c{  x+1 }d // not a comment"  )
    print("{a}{ b }" ,"\t\"{c}\"")
}
"#,
        r#"
fn main() {
    print("a  b,c{  x+1 }d // not a comment")
    print("{a}{ b }", "\t\"{c}\"")
}
"#,
    ),
    (
        "function values",
        r#"
struct Task{name:str,done:fn (int)->bool,each:[fn(m,s)->m/s],maybe:(fn(int)->int)?}
fn pick(up:bool)->fn(int)->int{
    if up{fn(x){x+1}}else{fn (x){x-1}}
}
fn run(f:fn(int)->int!Bad,g:fn())->int!Bad{f(1)?}
fn main(){
    let f:fn(int)->int=fn(x){x*3}
    let g=fn(x:int,y : float)->float{float(x)+y}
    let far=xs.filter(fn(p){p.at>1m}).map(fn(p){p.name.copy()})
    ys.sort_by(fn(a,b){a<b})
  let fs = [
      fn(x: int) -> int { x },   // the same
    fn(x: int) -> int {
            x + n
    },
  ]
    print(twice(fn(x){
      let y=x+4
            y*2
    },1))
    print(pick(true)(2))
}
"#,
        r#"
struct Task { name: str, done: fn(int) -> bool, each: [fn(m, s) -> m/s], maybe: (fn(int) -> int)? }
fn pick(up: bool) -> fn(int) -> int {
    if up { fn(x) { x + 1 } } else { fn(x) { x - 1 } }
}
fn run(f: fn(int) -> int ! Bad, g: fn()) -> int ! Bad { f(1)? }
fn main() {
    let f: fn(int) -> int = fn(x) { x * 3 }
    let g = fn(x: int, y: float) -> float { float(x) + y }
    let far = xs.filter(fn(p) { p.at > 1m }).map(fn(p) { p.name.copy() })
    ys.sort_by(fn(a, b) { a < b })
    let fs = [
        fn(x: int) -> int { x },   // the same
        fn(x: int) -> int {
            x + n
        },
    ]
    print(twice(fn(x) {
        let y = x + 4
        y * 2
    }, 1))
    print(pick(true)(2))
}
"#,
    ),
    (
        "the ends of lines",
        "\n\n<CR>\nfn a() {}<SP><SP>\n\n\n<TAB>\nfn b() {<CR>\n\n\n    a()<TAB><CR>\n\n}\n\n\n",
        "fn a() {}\n\nfn b() {\n\n    a()\n\n}\n",
    ),
    ("no line end", "fn main() {}", "fn main() {}\n"),
    ("nothing", "\n\n  \n", ""),
    (
        "maps",
        r#"
struct Arm{joints:[ str:deg ],seen : [int :[str]]}
fn count(m:[str :int])->int{m.len}
fn main(){
    var m:[str:int]=[ : ]
    m=["left" :1,"right":2 ]
    let far=[ 1:[ "a" :true ],2 : [:] ]
    m [ "up" ]=3
    for k ,v in m{print("{k} {v}")}
    for _,v in far{print(v.len)}
    let big=[
        "shoulder":10deg ,
        "elbow" : 90deg,
    ]
    let x=m.get( "up" )else 0
}
"#,
        r#"
struct Arm { joints: [str: deg], seen: [int: [str]] }
fn count(m: [str: int]) -> int { m.len }
fn main() {
    var m: [str: int] = [:]
    m = ["left": 1, "right": 2]
    let far = [1: ["a": true], 2: [:]]
    m["up"] = 3
    for k, v in m { print("{k} {v}") }
    for _, v in far { print(v.len) }
    let big = [
        "shoulder": 10deg,
        "elbow": 90deg,
    ]
    let x = m.get("up") else 0
}
"#,
    ),
    (
        // which files a program loads is read from how a `use` line starts,
        // so one that would start to load a file, or stop, is left as it is
        "use",
        r#"
use  arm   // the arm
use hand
  use foot
use<TAB>head
fn main() {}
"#,
        r#"
use arm   // the arm
use hand
  use foot
use<TAB>head
fn main() {}
"#,
    ),
];

#[test]
fn layout() {
    for (name, ugly, want) in CASES {
        let (ugly, want) = (written(ugly), written(want));
        let (out, err, code) = fmt(&ugly, &[]);
        assert!(code == 0 && err.is_empty(), "{name}: exit {code}\n{err}");
        assert!(out == want, "{name}: wanted\n{want}\ngot\n{out}");
        let (again, _, _) = fmt(&out, &[]);
        assert!(again == out, "{name}: the second time it changed to\n{again}");
    }
}

/// Maps, closures and words that the formatter has never heard of.
const NEW: &str = r#"
shape Gear{teeth:int}
fn main(){
let ages={"ada":36,"bob":[1,2]}
let twice=|x|x*2
let add=fn(a,b)=>a+b
  let far=xs.filter(|p|p.at>1m).map(fn(p)=>p.name)
retry 3 times{ages["ada"]+=1}
let n=ages.len()if ready
    spawn worker(1) with{stack:4kB}
}
"#;

#[test]
fn new_syntax() {
    let (out, err, code) = fmt(NEW, &[]);
    assert!(code == 0 && err.is_empty(), "exit {code}\n{err}");
    let bare = |s: &str| s.split_whitespace().collect::<String>();
    assert!(bare(&out) == bare(NEW), "something other than layout changed:\n{out}");
    assert_eq!(out.lines().count(), NEW.trim().lines().count(), "a line was joined or split:\n{out}");
    let want = r#"shape Gear { teeth: int }
fn main() {
    let ages = { "ada": 36, "bob": [1, 2] }
    let twice = |x|x * 2
    let add = fn(a, b) => a + b
    let far = xs.filter(|p|p.at > 1m).map(fn(p) => p.name)
    retry 3 times { ages["ada"] += 1 }
    let n = ages.len() if ready
    spawn worker(1) with { stack: 4kB }
}
"#;
    assert!(out == want, "wanted\n{want}\ngot\n{out}");
    assert_eq!(fmt(&out, &[]).0, out);
}

#[test]
fn check() {
    let dir = folder("check");
    let (ugly, fine) = (dir.join("ugly.dy"), dir.join("fine.dy"));
    std::fs::write(&ugly, "fn main(){print( 1 )}\n").unwrap();
    std::fs::write(&fine, "fn main() { print(1) }\n").unwrap();
    let run = |args: &[&str]| {
        let o = dyno().current_dir(&dir).arg("fmt").args(args).output().unwrap();
        (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap(), o.status.code().unwrap())
    };

    // `--check` names the file that would change, and leaves it
    assert_eq!(run(&["--check", "ugly.dy", "fine.dy"]), ("ugly.dy\n".to_string(), String::new(), 1));
    assert_eq!(std::fs::read_to_string(&ugly).unwrap(), "fn main(){print( 1 )}\n");
    assert_eq!(fmt("fn main(){}\n", &["--check"]), ("<stdin>\n".to_string(), String::new(), 1));
    assert_eq!(fmt("fn main() {}\n", &["--check"]), (String::new(), String::new(), 0));

    // without it the file is rewritten, and named
    assert_eq!(run(&["ugly.dy", "fine.dy"]), ("ugly.dy\n".to_string(), String::new(), 0));
    assert_eq!(std::fs::read_to_string(&ugly).unwrap(), "fn main() { print(1) }\n");
    assert_eq!(run(&["--check", "ugly.dy", "fine.dy"]), (String::new(), String::new(), 0));
    assert_eq!(run(&["ugly.dy", "fine.dy"]), (String::new(), String::new(), 0));

    let (out, err, code) = run(&[]);
    assert!(code == 2 && out.is_empty() && err.contains("dyno fmt --check"), "{code}\n{err}");
    let (_, err, code) = run(&["--chek", "ugly.dy"]);
    assert!(code == 2 && err.contains("unknown option --chek"), "{code}\n{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `dyno --version` is the first line of what `dyno` says by itself.
#[test]
fn version() {
    let said = |args: &[&str]| String::from_utf8(dyno().args(args).output().unwrap().stdout).unwrap();
    let v = said(&["--version"]);
    assert_eq!(v, format!("dyno {}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(said(&["-V"]), v);
    assert!(said(&["--help"]).starts_with(&v));
}

/// A file that the lexer can't read is not a program yet. It stays as it is,
/// and the files next to it are still laid out.
#[test]
fn not_a_program() {
    let dir = folder("broken");
    let broken = "fn main(){ let s = \"never closed }\n";
    std::fs::write(dir.join("broken.dy"), broken).unwrap();
    std::fs::write(dir.join("ugly.dy"), "fn main(){}\n").unwrap();
    let o = dyno().current_dir(&dir).args(["fmt", "broken.dy", "gone.dy", "ugly.dy"]).output().unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("error[D002]") && err.contains("broken.dy:1") && err.contains("can't read gone.dy"), "{err}");
    assert_eq!(String::from_utf8(o.stdout).unwrap(), "ugly.dy\n");
    assert_eq!(std::fs::read_to_string(dir.join("broken.dy")).unwrap(), broken);
    assert_eq!(std::fs::read_to_string(dir.join("ugly.dy")).unwrap(), "fn main() {}\n");

    let (out, err, code) = fmt(broken, &[]);
    assert!(code == 2 && out.is_empty() && err.contains("<stdin>:1"), "{code}\n{out}\n{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The examples are what the layout was taken from, and stay in it.
#[test]
fn examples() {
    let mut files = vec![];
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")];
    while let Some(d) = dirs.pop() {
        for f in std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().path()) {
            if f.is_dir() {
                dirs.push(f);
            } else if f.extension().is_some_and(|e| e == "dy") {
                files.push(f);
            }
        }
    }
    assert!(files.len() >= 10, "found only {} examples", files.len());
    let o = dyno().args(["fmt", "--check"]).args(&files).output().unwrap();
    assert!(o.status.success(), "run `dyno fmt` on these:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}
