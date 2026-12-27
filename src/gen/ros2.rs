//! A ROS 2 node around a program. Its sensors, its motors and the functions it
//! exports become topics.
use super::*;
use crate::ast::Seg;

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

/// A field of a message as C++ writes it after the message: `.linear.x`, `.position[2]`.
fn field(path: &[Seg]) -> String {
    path.iter()
        .map(|s| match s {
            Seg::Field(f) => format!(".{f}"),
            Seg::At(k) => format!("[{k}]"),
            Seg::By(n) => format!("[{n}]"),
        })
        .collect()
}

/// A joint of a `sensor_msgs/JointState`, which has a list of names beside its
/// lists of numbers: the list, the place, and the name of the joint.
fn joint(x: &crate::ast::Wire) -> Option<(&str, usize, &str)> {
    match (&x.path[..], &x.named) {
        ([Seg::Field(list), Seg::At(k)], Some(name)) if x.package == "sensor_msgs" && x.message == "JointState" => Some((list, *k, name)),
        _ => None,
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
        let (mut close, mut senders) = (String::new(), String::new());
        let mut messages: Vec<String> = vec![];
        let only = "only numbers, `bool`, points, vectors and the way from one frame to another go over a topic yet";
        // the ones with a `topic` line: several can be in one message
        let wires = self.ck.wires.clone();
        let one = "only a number or a `bool` can be one field of a message";
        // a topic that sensors read: its message, a line for each sensor, and whether the stamp is used
        let mut heard_from: Vec<(String, String, Vec<String>, bool)> = vec![];
        // a topic that motors write: its message, and the motors
        let mut sent_to: Vec<(String, String, Vec<crate::ast::Wire>)> = vec![];
        // the sensors that `main` waits for
        let mut waits: Vec<String> = vec![];
        for f in insts.iter().filter(|f| f.ext && matches!(f.role, Role::Motor(..) | Role::Sensor(_))) {
            let name = f.name.split('\'').next().unwrap();
            if f.name != name && !f.name.ends_with("'run") {
                continue;
            }
            let symbol = self.driver_symbol(name, f.role);
            if let Role::Sensor(fresh) = f.role {
                if !f.params.is_empty() {
                    wrong.push(format!("`{name}` is asked with a value, and a topic can't be asked. Only a `sensor fn` without values can come from a topic"));
                    continue;
                }
                let Some(t) = f.ret.as_option() else {
                    wrong.push(format!("`{name}` always has a reading, and a topic can be quiet. Write `-> {}?`", f.ret));
                    continue;
                };
                if let Some(x) = wires.iter().find(|x| x.of == name) {
                    let Some(wire) = self.wire(t).filter(|_| !three(t) && !seven(t)) else {
                        wrong.push(format!("`{name}` reads a `{t}`: {one}"));
                        continue;
                    };
                    let kept = wire.kept;
                    let message = format!("{}/{}", x.package, x.message);
                    writeln!(state, "Heard<{kept}> in_{name};").unwrap();
                    if fresh {
                        writeln!(theirs, "bool {symbol}({kept} *out) {{\n    if (!in_{name}.next(*out)) return false;\n    {w}_dyno_taken(in_{name}.waited);\n    return true;\n}}").unwrap();
                    } else {
                        writeln!(theirs, "bool {symbol}({kept} *out) {{ return in_{name}.newest(*out); }}").unwrap();
                    }
                    let age = if x.stamped { format!(", n, \"{name}\", stamp, age") } else { String::new() };
                    let line = match joint(x) {
                        Some((list, k, joint)) => format!("if (size_t i = place(m.name, \"{joint}\", {k}); i < m.{list}.size()) in_{name}.put(static_cast<{kept}>(m.{list}[i]){age});"),
                        None => {
                            let room: Vec<String> = x.path.iter().enumerate().filter_map(|(i, s)| if let Seg::At(k) = s { Some(format!("m{}.size() > {k}", field(&x.path[..i]))) } else { None }).collect();
                            let put = format!("in_{name}.put(static_cast<{kept}>(m{}){age});", field(&x.path));
                            if room.is_empty() { put } else { format!("if ({}) {put}", room.join(" && ")) }
                        }
                    };
                    match heard_from.iter_mut().find(|h| h.0 == x.topic) {
                        Some(h) => {
                            h.2.push(line);
                            h.3 |= x.stamped;
                        }
                        None => heard_from.push((x.topic.clone(), message.replace('/', "::msg::"), vec![line], x.stamped)),
                    }
                    topics.push(["in".into(), x.topic.clone(), message.clone(), format!("`{}` is the sensor `{name}`, `{}`", &field(&x.path)[1..], f.ret)]);
                    messages.push(message);
                    waits.push(name.to_string());
                    continue;
                }
                waits.push(name.to_string());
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
                    writeln!(theirs, "bool {symbol}(double out[7]) {{\n    {kept} v;\n    if (!in_{name}.{take}(v)) return false;{aged}\n    for (int i = 0; i < 7; i++) out[i] = v[i];\n    return true;\n}}").unwrap();
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put({{m.translation.x, m.translation.y, m.translation.z, m.rotation.x, m.rotation.y, m.rotation.z, m.rotation.w}}); }});").unwrap();
                } else if three(t) {
                    writeln!(theirs, "bool {symbol}(double out[3]) {{\n    {kept} v;\n    if (!in_{name}.{take}(v)) return false;{aged}\n    out[0] = v[0], out[1] = v[1], out[2] = v[2];\n    return true;\n}}").unwrap();
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put({{m.x, m.y, m.z}}); }});").unwrap();
                } else {
                    if fresh {
                        writeln!(theirs, "bool {symbol}({kept} *out) {{\n    if (!in_{name}.next(*out)) return false;{aged}\n    return true;\n}}").unwrap();
                    } else {
                        writeln!(theirs, "bool {symbol}({kept} *out) {{ return in_{name}.{take}(*out); }}").unwrap();
                    }
                    writeln!(open, "    auto sub_{name} = node->create_subscription<{cpp}>(\"{name}\", rclcpp::SensorDataQoS(), [](const {cpp} &m) {{ in_{name}.put(m.data); }});").unwrap();
                }
                topics.push(["in".into(), name.into(), wire.message.clone(), format!("the sensor, `{}`", f.ret)]);
                messages.push(wire.message);
            } else {
                let t = f.vars[f.params[0].0].ty.clone();
                if let Some(x) = wires.iter().find(|x| x.of == name) {
                    let Some(wire) = self.wire(&t).filter(|_| !three(&t) && !seven(&t)) else {
                        wrong.push(format!("the motor `{name}` takes a `{t}`: {one}"));
                        continue;
                    };
                    let kept = wire.kept;
                    let message = format!("{}/{}", x.package, x.message);
                    let id = sent_to.iter().position(|s| s.0 == x.topic).unwrap_or(sent_to.len());
                    writeln!(state, "std::atomic<{kept}> out_{name}{{}};").unwrap();
                    writeln!(theirs, "void {symbol}({kept} v) {{\n    out_{name} = v;\n    share_{id}.changes++;\n}}").unwrap();
                    match sent_to.get_mut(id) {
                        Some(s) => s.2.push(x.clone()),
                        None => sent_to.push((x.topic.clone(), message.replace('/', "::msg::"), vec![x.clone()])),
                    }
                    topics.push(["out".into(), x.topic.clone(), message.clone(), format!("`{}` is what the motor `{name}` gets, `{t}`", &field(&x.path)[1..])]);
                    messages.push(message);
                    continue;
                }
                let Some(wire) = self.wire(&t).filter(|_| !three(&t) && !seven(&t)) else {
                    wrong.push(format!("the motor `{name}` takes a `{t}`: {only}"));
                    continue;
                };
                let (kept, cpp) = (wire.kept, wire.cpp());
                writeln!(state, "Sent<{cpp}, {kept}> out_{name};").unwrap();
                writeln!(theirs, "void {symbol}({kept} v) {{ out_{name}.set(v); }}").unwrap();
                writeln!(open, "    out_{name}.topic = node->create_publisher<{cpp}>(\"{name}\", 10);").unwrap();
                writeln!(sends, "    out_{name}.send();").unwrap();
                writeln!(close, "    out_{name}.topic.reset();").unwrap();
                topics.push(["out".into(), name.into(), wire.message.clone(), format!("what the motor gets, `{t}`")]);
                messages.push(wire.message);
            }
        }
        // one subscription for each message that sensors are in
        for (id, (topic, cpp, lines, stamped)) in heard_from.iter().enumerate() {
            let (hold, age) = if *stamped { ("n = node.get()", "        const auto &t = m.header.stamp;
        const builtin_interfaces::msg::Time now = n->now();
        int64_t stamp = t.sec < 0 || t.nanosec >= 1000000000 ? 0 : int64_t(t.sec) * 1000000000 + t.nanosec;
        int64_t age = int64_t(now.sec) * 1000000000 + now.nanosec - stamp;
") } else { ("", "") };
            let lines: String = lines.iter().map(|l| format!("        {l}\n")).collect();
            writeln!(open, "    auto heard_{id} = node->create_subscription<{cpp}>(\"{topic}\", rclcpp::SensorDataQoS(), [{hold}](const {cpp} &m) {{\n{age}{lines}    }});").unwrap();
        }
        // and one message for the motors that share a topic
        let mut stamps = false;
        for (id, (topic, cpp, motors)) in sent_to.iter().enumerate() {
            // a list is made as long as the furthest place that a motor has in it
            let mut room: Vec<(String, usize)> = vec![];
            let mut names: Vec<(usize, &str)> = vec![];
            for x in motors {
                for (i, s) in x.path.iter().enumerate() {
                    let Seg::At(k) = s else { continue };
                    let list = field(&x.path[..i]);
                    match room.iter_mut().find(|r| r.0 == list) {
                        Some(r) => r.1 = r.1.max(k + 1),
                        None => room.push((list, k + 1)),
                    }
                }
                if let Some((_, k, name)) = joint(x) {
                    names.push((k, name));
                }
            }
            room.sort_by_key(|r| r.0.matches(['.', '[']).count());
            let mut fill = String::new();
            for (list, n) in &room {
                writeln!(fill, "    m{list}.resize({n});").unwrap();
            }
            if !names.is_empty() {
                // the joints by their names, as whoever reads the message looks for them
                writeln!(fill, "    m.name.resize({});", names.iter().map(|n| n.0 + 1).max().unwrap()).unwrap();
                for (k, name) in &names {
                    writeln!(fill, "    m.name[{k}] = \"{name}\";").unwrap();
                }
            }
            for x in motors {
                writeln!(fill, "    m{} = out_{};", field(&x.path), x.of).unwrap();
            }
            if motors.iter().any(|x| x.stamped) {
                stamps = true;
                fill.push_str("    if (the_node) m.header.stamp = the_node->now();\n");
            }
            writeln!(state, "Shared<{cpp}> share_{id};").unwrap();
            writeln!(senders, "void send_{id}() {{\n    if (!share_{id}.due()) return;\n    {cpp} m;\n{fill}    share_{id}.topic->publish(m);\n}}\n").unwrap();
            writeln!(open, "    share_{id}.topic = node->create_publisher<{cpp}>(\"{topic}\", 10);").unwrap();
            writeln!(sends, "    send_{id}();").unwrap();
            writeln!(close, "    share_{id}.topic.reset();").unwrap();
        }
        if stamps {
            state.push_str("rclcpp::Node *the_node = nullptr; // for the time of a stamp\n");
            open.push_str("    the_node = node.get();\n");
            close.push_str("    the_node = nullptr;\n");
        }
        // a topic with a `topic` line and one that is the name of a motor, a sensor or a function
        for topic in heard_from.iter().map(|h| &h.0).chain(sent_to.iter().map(|s| &s.0)) {
            let plain = insts.iter().any(|f| f.name == *topic && !wires.iter().any(|x| x.of == *topic) && (f.role == Role::Export || f.ext && matches!(f.role, Role::Sensor(_))))
                || insts.iter().any(|f| f.name.strip_suffix("'run") == Some(topic.as_str()) && !wires.iter().any(|x| x.of == *topic));
            if plain {
                wrong.push(format!("`{topic}` is the topic of `{topic}` already, with a message of its own. Give one of the two another name"));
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
        let quiet = waits;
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
    std::atomic<bool> done{{false}};
    std::thread program([&] {{
        while (rclcpp::ok()) {{
            bool asked = false;
{calls}            if (!asked) {w}_dyno_look();
            std::this_thread::sleep_for(10ms);
        }}
        {w}_dyno_stop();
        done = true;
    }});
    rclcpp::spin(node);
    // Shutdown has sent the off values. The watchdog is done too,
    // so it cannot wake a call stuck in a driver.
    for (int i = 0; i < 100 && !done; i++) std::this_thread::sleep_for(1ms);
    if (!done) std::_Exit(0);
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
#include <cstdint>
#include <cstdlib>
#include <ctime>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <unistd.h>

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

    double initial_age = 0;
    int64_t last_stamp = 0;
    bool warned = false;

    // Stamp and age are in nanoseconds. Unstamped topics use the time of receipt.
    void put(const T &v, rclcpp::Node *node = nullptr, const char *name = nullptr, int64_t stamp = 0, int64_t age = 0) {{
        if (node) {{
            if (!stamp) return;
            if (age < -100000000) {{
                if (!warned) RCLCPP_WARN(node->get_logger(), \"`%s` has a stamp more than 100 ms in the future\", name);
                warned = true;
                return;
            }}
            // Even after the reading runs out, an earlier stamp can be a late message.
            if (stamp <= last_stamp) return;
            last_stamp = stamp;
        }}
        std::lock_guard<std::mutex> hold(lock);
        last = v;
        initial_age = age > 0 ? age * 1e-9 : 0;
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
        waited = initial_age + std::chrono::duration<double>(std::chrono::steady_clock::now() - came).count();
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

// Several motors that are in one message. It goes out when one of them has
// changed, with what each of them has now.
template <class M>
struct Shared {{
    std::atomic<unsigned> changes{{0}}, sent{{0}};
    std::atomic<size_t> listeners{{0}};
    typename rclcpp::Publisher<M>::SharedPtr topic;

    bool due() {{
        if (!topic) return false;
        size_t now = topic->get_subscription_count();
        bool joined = now > listeners.exchange(now);
        unsigned n = changes, s = sent;
        if (n == 0 || (n == s && !joined)) return false;
        return n == s || sent.compare_exchange_strong(s, n);
    }}
}};

// Where a joint is in a message: by its name, or at its own place when the
// message names nothing. Past the end if the message doesn't have it.
[[maybe_unused]] size_t place(const std::vector<std::string> &names, const char *name, size_t own) {{
    if (names.empty()) return own;
    for (size_t i = 0; i < names.size(); i++) {{
        if (names[i] == name) return i;
    }}
    return SIZE_MAX;
}}

{state}
{senders}std::atomic<bool> spinning{{false}}, last_words{{false}}, said{{false}}, ended_well{{false}};

// Shutdown may run on another thread while the timer is publishing.
// Finish that message before sending the off values.
std::mutex publishing;
void send_motors() {{
    std::lock_guard<std::mutex> hold(publishing);
    // Only a pass begun after the request can acknowledge every motor.
    bool final_pass = last_words;
{sends}    if (final_pass) said = true;
}}

// The program failed, and has given every motor its `off` value. The thread
// that spins is asked to send them, and gets a moment for it.
void say_last_words() {{
    if (!spinning) return;
    last_words = true;
    // Allow for a slow send already in progress and the final send.
    // A broken executor must not keep the process alive indefinitely.
    for (int i = 0; i < 1000 && !said; i++) {{
        timespec t = {{0, 2000000}};
        nanosleep(&t, nullptr);
    }}
    timespec t = {{0, 20000000}};
    nanosleep(&t, nullptr);
}}

// A terminal that closed, a pipe that broke and their kind would end the
// process at once, with the last value of every motor still on its topic. The
// node ends as `kill` ends it instead: the motors off, and that said.
void ended(int) {{
    // to the whole process: the thread this runs on may keep SIGTERM away
    kill(getpid(), SIGTERM);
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
void {w}_dyno_flush(void) {{ say_last_words(); }}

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
