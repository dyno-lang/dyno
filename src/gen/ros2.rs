//! A ROS 2 node around a program. Its sensors, its motors and the functions it
//! exports become topics.
use super::*;

pub struct Node {
    pub cpp: String,
    /// `in` or `out`, the topic, its message, and what it is in the program
    pub topics: Vec<[String; 4]>,
    /// the parameters: the name, its type in ROS, and what it is in the program
    pub params: Vec<[String; 3]>,
}

/// `UInt8` is in `u_int8.hpp`.
fn file_of(message: &str) -> String {
    let mut s = String::new();
    for (i, c) in message.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

/// The value of a whole number as C++ writes it.
fn v_int(v: &TE) -> String {
    match v.kind {
        E::Int(n) => format!("{n}LL"),
        _ => "0".into(),
    }
}

struct Wire {
    /// such as `std_msgs/Float64`
    message: String,
    /// what the node keeps of it
    kept: &'static str,
}

impl Wire {
    fn cpp(&self) -> String {
        self.message.replace('/', "::msg::")
    }
}

impl Gen<'_> {
    /// The message that a value of this type travels in.
    fn wire(&mut self, t: &Ty) -> Option<Wire> {
        if let Ty::Named(n, _) = t {
            let (message, kept) = match &**n {
                "point" => ("geometry_msgs/Point", "std::array<double, 3>"),
                "vector" => ("geometry_msgs/Vector3", "std::array<double, 3>"),
                "pose" => ("geometry_msgs/Transform", "std::array<double, 7>"),
                _ => return None,
            };
            return Some(Wire { message: message.into(), kept });
        }
        if !matches!(t, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Range(_)) {
            return None;
        }
        let (message, kept) = match self.cty(t).as_str() {
            "double" => ("Float64", "double"),
            "float" => ("Float32", "float"),
            "bool" => ("Bool", "bool"),
            "int8_t" => ("Int8", "int8_t"),
            "int16_t" => ("Int16", "int16_t"),
            "int32_t" => ("Int32", "int32_t"),
            "int64_t" => ("Int64", "int64_t"),
            "uint8_t" => ("UInt8", "uint8_t"),
            "uint16_t" => ("UInt16", "uint16_t"),
            "uint32_t" => ("UInt32", "uint32_t"),
            "uint64_t" => ("UInt64", "uint64_t"),
            _ => return None,
        };
        Some(Wire { message: format!("std_msgs/{message}"), kept })
    }

    /// The node, or what in the program can't be a topic.
    pub fn ros2(&mut self, lib: &str) -> Result<Node, Vec<String>> {
        let insts = std::mem::take(&mut self.ck.insts);
        let w = c_word(lib);
        let from = std::path::Path::new(&self.src.files[0].0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let main = insts.iter().any(|f| f.name == "main" && !f.test);
        let (mut wrong, mut topics) = (vec![], vec![]);
        // what the node keeps, the C functions of the program, the topics, what goes out, and the calls
        let (mut state, mut theirs, mut open, mut sends, mut calls) = (String::new(), String::new(), String::new(), String::new(), String::new());
        let mut close = String::new();
        let mut messages: Vec<String> = vec![];
        let only = "only numbers, `bool`, points, vectors and the way from one frame to another go over a topic yet";
        for f in insts.iter().filter(|f| f.ext && matches!(f.role, Role::Motor(..) | Role::Sensor(_))) {
            let name = f.name.split('\'').next().unwrap();
            if f.name != name && !f.name.ends_with("'run") {
                continue;
            }
            if let Role::Sensor(fresh) = f.role {
                if !f.params.is_empty() {
                    wrong.push(format!("`{name}` is asked with a value, and a topic can't be asked. Only a `sensor fn` without values can come from a topic"));
                    continue;
                }
                let Some(t) = f.ret.as_option() else {
                    wrong.push(format!("`{name}` always has a reading, and a topic can be quiet. Write `-> {}?`", f.ret));
                    continue;
                };
                let Some(wire) = self.wire(t) else {
                    wrong.push(format!("`{name}` reads a `{t}`: {only}"));
                    continue;
                };
                let (kept, cpp) = (wire.kept, wire.cpp());
                // without `fresh` the program asks every time, and the newest message is the reading
                let take = if fresh { "next" } else { "newest" };
                // one with `fresh` is as old as its message has waited for the program
                let aged = if fresh { format!("\n    {w}_dyno_taken(in_{name}.waited);") } else { String::new() };
                writeln!(state, "Heard<{kept}> in_{name};").unwrap();
                if seven(t) {
                    // where the frame is, and its turn as x, y, z, w
                    writeln!(theirs, "bool {name}(double out[7]) {{\n    {kept} v;\n    if (!in_{name}.{take}(v)) return false;{aged}\n    for (int i = 0; i < 7; i++) out[i] = v[i];\n    return true;\n}}").unwrap();
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put({{m.translation.x, m.translation.y, m.translation.z, m.rotation.x, m.rotation.y, m.rotation.z, m.rotation.w}}); }});").unwrap();
                } else if three(t) {
                    writeln!(theirs, "bool {name}(double out[3]) {{\n    {kept} v;\n    if (!in_{name}.{take}(v)) return false;{aged}\n    out[0] = v[0], out[1] = v[1], out[2] = v[2];\n    return true;\n}}").unwrap();
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put({{m.x, m.y, m.z}}); }});").unwrap();
                } else {
                    if fresh {
                        writeln!(theirs, "bool {name}({kept} *out) {{\n    if (!in_{name}.next(*out)) return false;{aged}\n    return true;\n}}").unwrap();
                    } else {
                        writeln!(theirs, "bool {name}({kept} *out) {{ return in_{name}.{take}(*out); }}").unwrap();
                    }
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put(m.data); }});").unwrap();
                }
                topics.push(["in".into(), name.into(), wire.message.clone(), format!("the sensor, `{}`", f.ret)]);
                messages.push(wire.message);
            } else {
                let t = f.vars[f.params[0].0].ty.clone();
                let Some(wire) = self.wire(&t).filter(|_| !three(&t) && !seven(&t)) else {
                    wrong.push(format!("the motor `{name}` takes a `{t}`: {only}"));
                    continue;
                };
                let (kept, cpp) = (wire.kept, wire.cpp());
                writeln!(state, "Sent<{cpp}, {kept}> out_{name};").unwrap();
                writeln!(theirs, "void {name}({kept} v) {{ out_{name}.set(v); }}").unwrap();
                writeln!(open, "    out_{name}.topic = node->create_publisher<{cpp}>(\"{name}\", 10);").unwrap();
                writeln!(sends, "    out_{name}.send();").unwrap();
                writeln!(close, "    out_{name}.topic.reset();").unwrap();
                topics.push(["out".into(), name.into(), wire.message.clone(), format!("what the motor gets, `{t}`")]);
                messages.push(wire.message);
            }
        }
        for f in insts.iter().filter(|f| f.role == Role::Export) {
            let name = &f.name;
            if main {
                wrong.push(format!("{from} has a `main`, and the node runs that. Nobody is left to call `export fn {name}`: leave `main` out, or let `main` ask a sensor"));
                continue;
            }
            if topics.iter().any(|t| t[1] == *name) {
                wrong.push(format!("`export fn {name}` would get the topic that `{name}` already has"));
                continue;
            }
            if f.params.len() > 1 {
                wrong.push(format!("`export fn {name}` takes {} values, and a message brings one", f.params.len()));
                continue;
            }
            if !matches!(f.ret, Ty::Unit | Ty::Bool) {
                wrong.push(format!("`export fn {name}` gives back a `{}`, and a topic has nowhere to put it yet. Give back nothing or a `bool`", f.ret));
                continue;
            }
            let wire = match f.params.first() {
                None => Wire { message: "std_msgs/Empty".into(), kept: "bool" },
                Some((v, _)) => {
                    let t = &f.vars[*v].ty;
                    let Some(wire) = self.wire(t).filter(|_| !three(t) && !seven(t)) else {
                        wrong.push(format!("`export fn {name}` takes a `{t}`: only numbers and `bool` come to it over a topic yet"));
                        continue;
                    };
                    wire
                }
            };
            let (kept, cpp) = (wire.kept, wire.cpp());
            writeln!(state, "Heard<{kept}> ask_{name};").unwrap();
            let (put, arg) = if f.params.is_empty() { ("true", "") } else { ("m.data", "v") };
            writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", 10, [](const {cpp} &{}) {{ ask_{name}.put({put}); }});", if f.params.is_empty() { "" } else { "m" }).unwrap();
            let call = if f.ret == Ty::Bool {
                format!("if (!{w}_{name}({arg})) RCLCPP_WARN(node->get_logger(), \"`{name}` said no\");")
            } else {
                format!("{w}_{name}({arg});")
            };
            writeln!(calls, "            if ({kept} v; ask_{name}.next(v)) {{\n                asked = true;\n                {call}\n            }}").unwrap();
            topics.push(["in".into(), name.clone(), wire.message.clone(), format!("calls `{}`", self.told(name).1)]);
            messages.push(wire.message);
        }
        self.ck.insts = insts;
        if !wrong.is_empty() {
            return Err(wrong);
        }
        // the settings of the program are the parameters of the node
        let (mut params, mut takes) = (vec![], String::new());
        for k in 0..self.ck.settings.len() {
            let (name, t, v) = (self.ck.settings[k].name.clone(), self.ck.settings[k].value.ty.clone(), self.ck.settings[k].value.clone());
            let start = self.val(&v);
            let (kind, start, give) = match crate::settings::base(self.ck, k) {
                Ty::Int(i) => {
                    let (lo, hi) = (i.min().max(i64::MIN as i128), i.max().min(i64::MAX as i128));
                    let fits = if i.bits == 64 && i.signed { String::new() } else { format!("v < {lo}LL || v > {hi}LL ? \"`{name}` is a whole number from {lo} to {hi}\" : ") };
                    ("int64_t", v_int(&v), format!("{fits}{w}_dyno_set_{name}(({})v)", self.cty(&t)))
                }
                Ty::Bool => ("bool", start, format!("{w}_dyno_set_{name}(v)")),
                Ty::Str => ("std::string", if let E::Str(t) = &v.kind { c_text(t) } else { start }, format!("{w}_dyno_set_{name}(v.c_str())")),
                _ => ("double", start, format!("{w}_dyno_set_{name}(v)")),
            };
            // a parameter of another kind, as `1` for `1.0`, is refused by ROS itself
            writeln!(takes, "    try {{\n        static {kind} v;\n        v = node->declare_parameter<{kind}>(\"{name}\", {start});\n        if (const char *no = {give}) {{\n            RCLCPP_FATAL(node->get_logger(), \"%s\", no);\n            rclcpp::shutdown();\n            return 2;\n        }}\n    }} catch (const std::exception &e) {{\n        RCLCPP_FATAL(node->get_logger(), \"`{name}`: %s\", e.what());\n        rclcpp::shutdown();\n        return 2;\n    }}").unwrap();
            let unit = self.unit_note(&t);
            params.push([name, kind.to_string(), format!("the setting, `{t}`{}", unit.trim_end_matches(" */").replace(" /* ", ", in "))]);
        }
        // `main` should not start blind: the node waits for a first message on
        // every topic that a sensor reads, for a while
        let quiet: Vec<String> = topics.iter().filter(|t| t[0] == "in").map(|t| t[1].clone()).collect();
        let mut wait = String::new();
        if main && !quiet.is_empty() && !params.iter().any(|p| p[0] == "wait_for_topics") {
            writeln!(takes, "    double wait_for = 5.0;\n    try {{\n        wait_for = node->declare_parameter<double>(\"wait_for_topics\", 5.0);\n    }} catch (const std::exception &e) {{\n        RCLCPP_FATAL(node->get_logger(), \"`wait_for_topics`: %s\", e.what());\n        rclcpp::shutdown();\n        return 2;\n    }}").unwrap();
            params.push(["wait_for_topics".to_string(), "double".to_string(), "how many seconds `main` waits for a first message on every topic that a sensor reads".to_string()]);
            let all: Vec<String> = quiet.iter().map(|n| format!("in_{n}.heard()")).collect();
            write!(wait, "        // `main` should not start blind: a first message on every topic that a\n        // sensor reads, or `wait_for_topics` seconds\n        auto until = std::chrono::steady_clock::now() + std::chrono::duration<double>(wait_for);\n        while (rclcpp::ok() && std::chrono::steady_clock::now() < until && !({})) std::this_thread::sleep_for(5ms);\n        if (!rclcpp::ok()) return;\n", all.join(" && ")).unwrap();
            for n in &quiet {
                writeln!(wait, "        if (!in_{n}.heard()) RCLCPP_WARN(node->get_logger(), \"nothing came on `{n}` in %g s, and the program starts without it\", wait_for);").unwrap();
            }
        }
        let named = params.iter().map(|p| p[0].len()).max().unwrap_or(0);
        let mut param_table: String = params.iter().map(|p| format!("//   {:<named$}  {:<11}  {}\n", p[0], p[1], p[2])).collect();
        if !params.is_empty() {
            param_table = format!("//\n// And these are its parameters:\n//\n{param_table}");
        }
        messages.sort();
        messages.dedup();
        let includes: String = messages.iter().map(|m| m.split_once('/').unwrap()).map(|(p, m)| format!("#include <{p}/msg/{}.hpp>\n", file_of(m))).collect();
        let wide = topics.iter().map(|t| t[1].len()).max().unwrap_or(0);
        let long = topics.iter().map(|t| t[2].len()).max().unwrap_or(0);
        let table: String = topics.iter().map(|t| format!("//   {:<3}  {:<wide$}  {:<long$}  {}\n", t[0], t[1], t[2], t[3])).collect();
        let run = if main {
            format!(
                "    std::atomic<bool> done{{false}};
    std::thread program([&] {{
{wait}        {w}_main();
        // `main` came back, and every motor has its `off` value
        done = true;
        rclcpp::shutdown();
    }});
    rclcpp::spin(node);
    if (!done) {{
        // Ctrl+C: the motors are off, and `main` doesn't know that it is over
        std::this_thread::sleep_for(100ms);
        std::_Exit(0);
    }}
    program.join();
"
            )
        } else {
            format!(
                "    // Every call into the program is made on this thread. While a motor is
    // on, the program wants one at least every 50 ms.
    std::thread program([&] {{
        while (rclcpp::ok()) {{
            bool asked = false;
{calls}            if (!asked) {w}_dyno_look();
            std::this_thread::sleep_for(10ms);
        }}
        {w}_dyno_stop();
    }});
    rclcpp::spin(node);
    program.join();
"
            )
        };
        let cpp = format!(
            "// Written by `dyno ros2 {from}`. Change {from} and run it again.
//
// A ROS 2 node around the program. These are its topics:
//
{table}{param_table}//
// The program runs on a thread of its own, and everything that goes through
// ROS on the thread that spins. A call into ROS can take longer than the
// program may stay away from its motors.
#include <array>
#include <atomic>
#include <chrono>
#include <csignal>
#include <cstdlib>
#include <ctime>
#include <memory>
#include <mutex>
#include <thread>

#include <rclcpp/rclcpp.hpp>
{includes}
#include \"{lib}.h\"

using namespace std::chrono_literals;

namespace {{

// What came in on a topic. The thread that spins puts it here, and the thread
// of the program takes it.
template <class T>
struct Heard {{
    std::mutex lock;
    T last{{}};
    unsigned count = 0; // how many messages have come
    unsigned taken = 0;
    std::chrono::steady_clock::time_point came;
    double waited = 0; // seconds between the message that `next` gave and the call that took it

    void put(const T &v) {{
        std::lock_guard<std::mutex> hold(lock);
        last = v;
        came = std::chrono::steady_clock::now();
        count++;
    }}
    // Every message once. The program keeps a reading for as long as `fresh`
    // says. If it got the last message again each time it asks, a topic that
    // has gone quiet would never look quiet.
    bool next(T &v) {{
        std::lock_guard<std::mutex> hold(lock);
        if (count == taken) return false;
        taken = count;
        v = last;
        waited = std::chrono::duration<double>(std::chrono::steady_clock::now() - came).count();
        return true;
    }}
    bool heard() {{
        std::lock_guard<std::mutex> hold(lock);
        return count > 0;
    }}
    // The newest message, as often as it is asked for.
    bool newest(T &v) {{
        std::lock_guard<std::mutex> hold(lock);
        if (count == 0) return false;
        v = last;
        return true;
    }}
}};

// What a motor gets. The program also calls a motor from a signal handler when
// the process is told to end, where nothing may be published. So `set` only
// keeps the value, and the thread that spins sends it.
template <class M, class T>
struct Sent {{
    std::atomic<T> value{{T()}};
    std::atomic<unsigned> changes{{0}}, sent{{0}};
    std::atomic<size_t> listeners{{0}};
    typename rclcpp::Publisher<M>::SharedPtr topic;

    void set(T v) {{
        value = v;
        changes++;
    }}
    void send() {{
        if (!topic) return;
        // somebody who starts to listen later is told what the motor has now
        size_t now = topic->get_subscription_count();
        bool joined = now > listeners.exchange(now);
        unsigned n = changes, s = sent;
        if (n == 0 || (n == s && !joined)) return;
        if (n != s && !sent.compare_exchange_strong(s, n)) return; // another thread has it
        M m;
        m.data = value;
        topic->publish(m);
    }}
}};

{state}
std::atomic<bool> spinning{{false}}, last_words{{false}}, said{{false}}, ended_well{{false}};

void send_motors() {{
{sends}    if (last_words) said = true;
}}

// The program failed, and has given every motor its `off` value. The thread
// that spins is asked to send them, and gets a moment for it.
void say_last_words() {{
    if (!spinning) return;
    last_words = true;
    for (int i = 0; i < 100 && !said; i++) {{
        timespec t = {{0, 2000000}};
        nanosleep(&t, nullptr);
    }}
    timespec t = {{0, 20000000}};
    nanosleep(&t, nullptr);
}}

// The program was stuck or crashed. It comes here after its own handler.
void failed(int s) {{
    say_last_words();
    if (s == SIGXCPU) _Exit(101);
    signal(s, SIG_DFL);
    raise(s);
}}

// A terminal that closed, a pipe that broke and their kind would end the
// process at once, with the last value of every motor still on its topic. The
// node ends as `kill` ends it instead: the motors off, and that said.
void ended(int) {{
    raise(SIGTERM);
}}

// The program ended the process, with a `panic` or a check that failed.
void at_exit() {{
    if (ended_well) return;
    say_last_words();
    _Exit(101);
}}

}} // namespace

// The program calls these for its sensors and its motors.
extern \"C\" {{
{theirs}}}

int main(int argc, char **argv) {{
    rclcpp::init(argc, argv);
    auto node = std::make_shared<rclcpp::Node>(\"{lib}\");
{takes}{open}    auto timer = node->create_wall_timer(5ms, send_motors);
    // At Ctrl+C the program gives its motors their `off` values, and then ROS
    // shuts down. This is the last moment at which they can still go out.
    node->get_node_base_interface()->get_context()->add_pre_shutdown_callback(send_motors);

    // The program takes these signals at its first call, and passes them on
    // when it has turned its motors off.
    struct sigaction a = {{}};
    a.sa_handler = failed;
    for (int s : {{SIGXCPU, SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT}}) sigaction(s, &a, nullptr);
    a.sa_handler = ended;
    for (int s : {{SIGHUP, SIGQUIT, SIGPIPE, SIGALRM, SIGUSR1, SIGUSR2, SIGVTALRM, SIGPROF, SIGXFSZ}}) {{
        // only where nothing else was done with it, such as `nohup`
        struct sigaction was;
        if (sigaction(s, nullptr, &was) == 0 && was.sa_handler == SIG_DFL) sigaction(s, &a, nullptr);
    }}
    std::atexit(at_exit);
    spinning = true;

{run}    spinning = false;
    ended_well = true;
    rclcpp::shutdown();
{close}    return 0;
}}
"
        );
        Ok(Node { cpp, topics, params })
    }
}
