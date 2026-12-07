use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::ast::*;
use crate::lexer::{lex, unescape, CpError};
use crate::parser::Parser;

const CPP_RUNTIME: &str = r#"
#include <iostream>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>
#include <cmath>
#include <cstdlib>
#include <ctime>
#include <random>
#include <chrono>
#include <thread>
#include <memory>
#include <functional>
#include <stdexcept>
#include <algorithm>
#include <cctype>

template <typename T>
struct CpList {
    std::vector<T> data;
    long long max_len = -1;

    CpList() = default;
    CpList(std::initializer_list<T> init) : data(init) {}
    CpList(const std::vector<T>& v, long long ml = -1) : data(v), max_len(ml) {
        if (max_len >= 0 && (long long)data.size() > max_len) {
            throw std::runtime_error("array limit exceeded");
        }
    }

    long long length() const { return (long long)data.size(); }

    void add(const T& val) {
        if (max_len >= 0 && (long long)data.size() >= max_len) {
            throw std::runtime_error("array limit exceeded");
        }
        data.push_back(val);
    }

    T& operator[](long long i) {
        if (i < 0 || i >= (long long)data.size()) {
            throw std::runtime_error("array index out of range");
        }
        return data[(size_t)i];
    }

    const T& operator[](long long i) const {
        if (i < 0 || i >= (long long)data.size()) {
            throw std::runtime_error("array index out of range");
        }
        return data[(size_t)i];
    }

    auto begin() { return data.begin(); }
    auto end() { return data.end(); }
    auto begin() const { return data.begin(); }
    auto end() const { return data.end(); }
};

inline std::string cp_fmt(const std::string& v) { return v; }
inline std::string cp_fmt(const char* v) { return v ? std::string(v) : ""; }
inline std::string cp_fmt(bool v) { return v ? "true" : "false"; }
inline std::string cp_fmt(int v) { return std::to_string(v); }
inline std::string cp_fmt(long v) { return std::to_string(v); }
inline std::string cp_fmt(long long v) { return std::to_string(v); }
inline std::string cp_fmt(unsigned long v) { return std::to_string(v); }
inline std::string cp_fmt(unsigned long long v) { return std::to_string(v); }
inline std::string cp_fmt(double v) {
    std::ostringstream oss;
    oss << v;
    return oss.str();
}
template <typename T>
inline std::string cp_fmt(const CpList<T>& lst) {
    std::string out = "[";
    for (size_t i = 0; i < lst.data.size(); ++i) {
        if (i > 0) out += ", ";
        out += cp_fmt(lst.data[i]);
    }
    out += "]";
    return out;
}

inline long long cp_check_int(long long v, long long max_chars, bool has_max, long long max_v, bool has_min, long long min_v, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)std::to_string(v).size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    if (has_max && v > max_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max value limit");
    }
    if (has_min && v < min_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " is below min value limit");
    }
    return v;
}

inline double cp_check_float(double v, long long max_chars, bool has_max, double max_v, bool has_min, double min_v, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)cp_fmt(v).size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    if (has_max && v > max_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max value limit");
    }
    if (has_min && v < min_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " is below min value limit");
    }
    return v;
}

inline std::string cp_check_text(const std::string& v, long long max_chars, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)v.size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    return v;
}

template <typename R>
struct CpArrow {
    std::function<R()> get_fn;
    std::function<void()> exec_fn;
    bool has_get = false;
    bool has_exec = false;

    void enter(const std::string& kind, std::function<R()> fn) {
        if (kind == "get") { get_fn = fn; has_get = true; }
    }
    void enter(const std::string& kind, std::function<void()> fn) {
        if (kind == "execute") { exec_fn = fn; has_exec = true; }
    }
    R get() {
        if (!has_get) throw std::runtime_error("no get handler registered");
        return get_fn();
    }
    void execute() {
        if (has_exec) exec_fn();
    }
};

template <>
struct CpArrow<void> {
    std::function<void()> exec_fn;
    bool has_exec = false;
    void enter(const std::string& kind, std::function<void()> fn) {
        if (kind == "execute") { exec_fn = fn; has_exec = true; }
    }
    void get() {
        throw std::runtime_error("cannot call get() on void function");
    }
    void execute() {
        if (has_exec) exec_fn();
    }
};

namespace cp_std {
    inline std::mt19937_64& rng() {
        static std::mt19937_64 g((unsigned long long)std::chrono::high_resolution_clock::now().time_since_epoch().count());
        return g;
    }

    inline void println(const std::vector<std::string>& items) {
        for (size_t i = 0; i < items.size(); ++i) {
            if (i > 0) std::cout << " ";
            std::cout << items[i];
        }
        std::cout << "\n";
    }

    inline void print(const std::vector<std::string>& items) {
        for (size_t i = 0; i < items.size(); ++i) {
            if (i > 0) std::cout << " ";
            std::cout << items[i];
        }
        std::cout.flush();
    }

    inline std::string readLine(const std::string& prompt = "") {
        if (!prompt.empty()) {
            std::cout << prompt;
            std::cout.flush();
        }
        std::string line;
        std::getline(std::cin, line);
        return line;
    }

    namespace random {
        inline void setSeed(long long s) { rng().seed((unsigned long long)s); }
        inline long long integer(long long a, long long b) {
            if (a > b) throw std::runtime_error("random.integer min > max");
            std::uniform_int_distribution<long long> d(a, b);
            return d(rng());
        }
        inline double decimal(double a, double b) {
            if (a > b) throw std::runtime_error("random.decimal min > max");
            std::uniform_real_distribution<double> d(a, b);
            return d(rng());
        }
    }

    namespace math {
        constexpr double PI = 3.14159265358979323846;
        constexpr double E = 2.71828182845904523536;
        inline double sqrt(double x) { return std::sqrt(x); }
        inline double abs(double x) { return std::abs(x); }
        inline double pow(double a, double b) { return std::pow(a, b); }
        inline long long floor(double x) { return (long long)std::floor(x); }
        inline long long ceil(double x) { return (long long)std::ceil(x); }
        inline long long round(double x) { return (long long)std::llround(x); }
        inline double sin(double x) { return std::sin(x); }
        inline double cos(double x) { return std::cos(x); }
        inline double tan(double x) { return std::tan(x); }
        inline double min(double a, double b) { return a < b ? a : b; }
        inline double max(double a, double b) { return a > b ? a : b; }
        inline double clamp(double v, double lo, double hi) { return v < lo ? lo : (v > hi ? hi : v); }
    }

    inline std::string toText(const std::string& s) { return s; }
    template <typename T>
    inline std::string toText(const T& v) { return cp_fmt(v); }
    inline long long toInt(const std::string& s) { return std::stoll(s); }
    inline long long toInt(double d) { return (long long)d; }
    inline long long toInt(long long i) { return i; }
    inline double toFloat(const std::string& s) { return std::stod(s); }
    inline double toFloat(long long i) { return (double)i; }
    inline double toFloat(double d) { return d; }

    inline void sleep(long long ms) {
        std::this_thread::sleep_for(std::chrono::milliseconds(ms));
    }
    inline void exit(long long code) { std::exit((int)code); }
    inline long long timeMs() {
        return std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::steady_clock::now().time_since_epoch()
        ).count();
    }

    namespace text {
        inline long long length(const std::string& s) { return (long long)s.size(); }
        inline std::string charAt(const std::string& s, long long i) {
            if (i < 0 || i >= (long long)s.size()) return "";
            return std::string(1, s[(size_t)i]);
        }
        inline std::string upper(std::string s) {
            for (auto& c : s) c = (char)std::toupper((unsigned char)c);
            return s;
        }
        inline std::string lower(std::string s) {
            for (auto& c : s) c = (char)std::tolower((unsigned char)c);
            return s;
        }
        inline std::string trim(const std::string& s) {
            size_t a = s.find_first_not_of(" \t\r\n");
            if (a == std::string::npos) return "";
            size_t b = s.find_last_not_of(" \t\r\n");
            return s.substr(a, b - a + 1);
        }
        inline bool contains(const std::string& s, const std::string& sub) {
            return s.find(sub) != std::string::npos;
        }
        inline long long indexOf(const std::string& s, const std::string& sub) {
            size_t p = s.find(sub);
            return p == std::string::npos ? -1 : (long long)p;
        }
        inline bool startsWith(const std::string& s, const std::string& p) {
            return s.size() >= p.size() && s.compare(0, p.size(), p) == 0;
        }
        inline bool endsWith(const std::string& s, const std::string& p) {
            return s.size() >= p.size() && s.compare(s.size() - p.size(), p.size(), p) == 0;
        }
        inline std::string substring(const std::string& s, long long start, long long len = -1) {
            if (start < 0) start = 0;
            if ((size_t)start >= s.size()) return "";
            if (len < 0) return s.substr((size_t)start);
            return s.substr((size_t)start, (size_t)len);
        }
        inline std::string replace(std::string s, const std::string& from, const std::string& to) {
            if (from.empty()) return s;
            size_t pos = 0;
            while ((pos = s.find(from, pos)) != std::string::npos) {
                s.replace(pos, from.size(), to);
                pos += to.size();
            }
            return s;
        }
        inline CpList<std::string> split(const std::string& s, const std::string& delim) {
            CpList<std::string> out;
            if (delim.empty()) {
                for (char c : s) out.add(std::string(1, c));
                return out;
            }
            size_t start = 0, end;
            while ((end = s.find(delim, start)) != std::string::npos) {
                out.add(s.substr(start, end - start));
                start = end + delim.size();
            }
            out.add(s.substr(start));
            return out;
        }
    }

    namespace file {
        inline std::string read(const std::string& path) {
            std::ifstream f(path, std::ios::binary);
            if (!f) throw std::runtime_error("cannot read file: " + path);
            std::ostringstream ss;
            ss << f.rdbuf();
            return ss.str();
        }
        inline void write(const std::string& path, const std::string& content) {
            std::ofstream f(path, std::ios::binary);
            if (!f) throw std::runtime_error("cannot write file: " + path);
            f << content;
        }
        inline void append(const std::string& path, const std::string& content) {
            std::ofstream f(path, std::ios::binary | std::ios::app);
            if (!f) throw std::runtime_error("cannot append file: " + path);
            f << content;
        }
        inline bool exists(const std::string& path) {
            std::ifstream f(path);
            return f.good();
        }
        inline bool remove(const std::string& path) {
            return std::remove(path.c_str()) == 0;
        }
    }

    namespace system {
        inline long long exec(const std::string& cmd) {
            return (long long)std::system(cmd.c_str());
        }
        inline std::string env(const std::string& name) {
            const char* v = std::getenv(name.c_str());
            return v ? std::string(v) : "";
        }
    }
}

inline const char* cp_carg(const std::string& s) { return s.c_str(); }
template <typename T>
inline T&& cp_carg(T&& v) { return std::forward<T>(v); }
"#;

pub struct Transpiler {
    entry_file: String,
    loaded: HashSet<String>,
    c_includes: Vec<String>,
    pub link_libs: Vec<String>,
    c_namespaces: HashSet<String>,
    classes: HashSet<String>,
    enums: HashSet<String>,
    namespaces: HashSet<String>,
    value_vars: std::cell::RefCell<HashSet<String>>,
    decls: Vec<(Vec<String>, TopItem)>,
    has_main_args: bool,
    main_ns: Option<Vec<String>>,
}

impl Transpiler {
    pub fn new(entry_file: &str) -> Self {
        let abs = fs::canonicalize(entry_file)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| entry_file.to_string());
        Self {
            entry_file: abs,
            loaded: HashSet::new(),
            c_includes: Vec::new(),
            link_libs: Vec::new(),
            c_namespaces: HashSet::new(),
            classes: HashSet::new(),
            enums: HashSet::new(),
            namespaces: HashSet::new(),
            value_vars: std::cell::RefCell::new(HashSet::new()),
            decls: Vec::new(),
            has_main_args: false,
            main_ns: None,
        }
    }

    pub fn load(&mut self, path: &str) -> Result<(), CpError> {
        let abs = fs::canonicalize(path)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string());
        if self.loaded.contains(&abs) {
            return Ok(());
        }
        self.loaded.insert(abs.clone());
        let src = fs::read_to_string(&abs)
            .map_err(|e| CpError::new(format!("cannot read '{}': {}", abs, e), None))?;
        let toks = lex(&src).map_err(|mut e| {
            if e.file.is_none() { e.file = Some(abs.clone()); }
            e
        })?;
        let items = Parser::new(toks).program().map_err(|mut e| {
            if e.file.is_none() { e.file = Some(abs.clone()); }
            e
        })?;
        let base = Path::new(&abs).parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        self.collect(items, &base, &[])
    }

    fn collect(&mut self, items: Vec<TopItem>, base: &Path, ns: &[String]) -> Result<(), CpError> {
        for it in items {
            match it {
                TopItem::Inc { name, line } => self.handle_include(&name, base, line)?,
                TopItem::Ns { parts, items: sub, .. } => {
                    let mut next_ns = ns.to_vec();
                    for p in parts {
                        next_ns.push(p);
                        self.namespaces.insert(next_ns.join("."));
                    }
                    self.collect(sub, base, &next_ns)?;
                }
                TopItem::Class(ref c) => {
                    self.classes.insert(c.name.clone());
                    self.decls.push((ns.to_vec(), it));
                }
                TopItem::Numerate(ref en) => {
                    self.enums.insert(en.name.clone());
                    self.decls.push((ns.to_vec(), it));
                }
                TopItem::Func(ref f) => {
                    if f.name == "main" {
                        self.main_ns = Some(ns.to_vec());
                        if !f.arrow.is_empty() {
                            self.has_main_args = true;
                        }
                    }
                    self.decls.push((ns.to_vec(), it));
                }
                TopItem::RawC { .. } => {
                    self.decls.push((ns.to_vec(), it));
                }
                TopItem::VarDecl(_) => {
                    self.decls.push((ns.to_vec(), it));
                }
            }
        }
        Ok(())
    }

    fn handle_include(&mut self, name: &str, base: &Path, line: usize) -> Result<(), CpError> {
        if name == "std" {
            return Ok(());
        }
        if name.ends_with(".h") || name.ends_with(".hpp") || name == "windows" || name == "xinput" {
            let hdr = if name.ends_with(".h") || name.ends_with(".hpp") {
                name.to_string()
            } else {
                format!("{}.h", name)
            };
            if !self.c_includes.contains(&hdr) {
                self.c_includes.push(hdr.clone());
            }
            let ns_name = hdr.split('.').next().unwrap_or(&hdr).split('/').last().unwrap_or(&hdr).to_string();
            self.c_namespaces.insert(ns_name.clone());
            if ns_name == "xinput" && !self.link_libs.contains(&"-lxinput".to_string()) {
                self.link_libs.push("-lxinput".to_string());
            }
            if ns_name == "windows" {
                for lib in ["-luser32", "-lgdi32", "-lwinmm"] {
                    if !self.link_libs.contains(&lib.to_string()) {
                        self.link_libs.push(lib.to_string());
                    }
                }
            }
            return Ok(());
        }
        for cand in [name.to_string(), format!("{}.cp", name)] {
            let p = base.join(&cand);
            if p.is_file() {
                return self.load(&p.to_string_lossy());
            }
        }
        let lib_cands = [
            format!("cp_libs/{}", name),
            format!("cp_libs/{}.cp", name),
            format!("cp_libs/{}/{}.cp", name, name),
            format!("cp_libs/{}/src/{}.cp", name, name),
        ];
        for cand in lib_cands {
            let p = Path::new(&cand);
            if p.is_file() {
                return self.load(&p.to_string_lossy());
            }
            let p2 = base.join(&cand);
            if p2.is_file() {
                return self.load(&p2.to_string_lossy());
            }
        }
        Err(CpError::new(format!("#include<{}>: library not found", name), Some(line)))
    }

    pub fn emit(&mut self) -> Result<String, CpError> {
        let entry = self.entry_file.clone();
        self.load(&entry)?;
        let mut out = Vec::new();
        for h in &self.c_includes {
            out.push(format!("#include <{}>", h));
        }
        out.push(CPP_RUNTIME.to_string());
        for (ns, it) in self.decls.clone() {
            let code = self.emit_top_decl(&it)?;
            if !ns.is_empty() {
                let open: Vec<String> = ns.iter().map(|p| format!("namespace {} {{", p)).collect();
                let close: Vec<&str> = ns.iter().map(|_| "}").collect();
                out.push(format!("{}\n{}\n{}", open.join(" "), code, close.join(" ")));
            } else {
                out.push(code);
            }
        }
        let main_call = match &self.main_ns {
            Some(ns) if !ns.is_empty() => format!("{}::main", ns.join("::")),
            _ => "main".to_string(),
        };
        if self.has_main_args {
            out.push(format!(
                "int main(int argc, char** argv) {{\n    try {{\n        CpList<std::string> args;\n        for (int i = 1; i < argc; ++i) args.add(std::string(argv[i]));\n        return (int){}(args);\n    }} catch (const std::exception& e) {{\n        std::cerr << e.what() << \"\\n\";\n        return 1;\n    }}\n}}",
                main_call
            ));
        } else {
            out.push(format!(
                "int main(int argc, char** argv) {{\n    try {{\n        return (int){}();\n    }} catch (const std::exception& e) {{\n        std::cerr << e.what() << \"\\n\";\n        return 1;\n    }}\n}}",
                main_call
            ));
        }
        Ok(out.join("\n"))
    }

    fn is_class_type(&self, base: &str) -> bool {
        let short = base.rsplit('.').next().unwrap_or(base);
        self.classes.contains(base) || self.classes.contains(short)
    }

    fn ns_chain(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Id(id) => Some(id.clone()),
            ExprKind::Attr { obj, name } => {
                let p = self.ns_chain(obj)?;
                Some(format!("{}.{}", p, name))
            }
            _ => None,
        }
    }

    fn resolve_c_name(&self, name: &str) -> String {
        let parts: Vec<&str> = name.split('.').collect();
        if parts.len() > 1 && self.c_namespaces.contains(parts[0]) {
            parts.last().unwrap().to_string()
        } else {
            name.replace('.', "::")
        }
    }

    fn cpp_type(&self, ty: &TypeSpec, for_class_ptr: bool) -> String {
        let t = match ty.base.as_str() {
            "int" => "long long".to_string(),
            "float" | "double" => "double".to_string(),
            "text" => "std::string".to_string(),
            "bool" => "bool".to_string(),
            "void" => "void".to_string(),
            "var" => "auto".to_string(),
            _ => {
                let mut raw = self.resolve_c_name(&ty.base);
                if !ty.gargs.is_empty() {
                    let ga: Vec<String> = ty.gargs.iter().map(|g| self.cpp_type(g, true)).collect();
                    raw = format!("{}<{}>", raw, ga.join(", "));
                }
                if for_class_ptr && self.is_class_type(&ty.base) {
                    format!("std::shared_ptr<{}>", raw)
                } else {
                    raw
                }
            }
        };
        if ty.arr.is_some() {
            format!("CpList<{}>", t)
        } else {
            t
        }
    }

    fn default_val(&self, ty: &TypeSpec) -> String {
        if ty.arr.is_some() {
            return "{}".to_string();
        }
        match ty.base.as_str() {
            "int" => "0".to_string(),
            "float" | "double" => "0.0".to_string(),
            "text" => "\"\"".to_string(),
            "bool" => "false".to_string(),
            _ if self.classes.contains(&ty.base) => "nullptr".to_string(),
            _ => "{}".to_string(),
        }
    }

    fn wrap_limit(&self, ty: &TypeSpec, expr_cpp: String, name: &str) -> Result<String, CpError> {
        let limits = match &ty.limits {
            Some(l) => l,
            None => return Ok(expr_cpp),
        };
        let max_c = match limits.get(0) {
            Some(Some(e)) => self.emit_expr(e)?,
            _ => "-1".to_string(),
        };
        let (has_max, max_v) = match limits.get(1) {
            Some(Some(e)) => ("true", self.emit_expr(e)?),
            _ => ("false", "0".to_string()),
        };
        let (has_min, min_v) = match limits.get(2) {
            Some(Some(e)) => ("true", self.emit_expr(e)?),
            _ => ("false", "0".to_string()),
        };
        let fn_base = Path::new(&self.entry_file)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "?".to_string())
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        match ty.base.as_str() {
            "int" => Ok(format!(
                "cp_check_int({}, {}, {}, {}, {}, {}, \"{}\", \"{}\", {})",
                expr_cpp, max_c, has_max, max_v, has_min, min_v, name, fn_base, ty.line
            )),
            "float" | "double" => Ok(format!(
                "cp_check_float({}, {}, {}, {}, {}, {}, \"{}\", \"{}\", {})",
                expr_cpp, max_c, has_max, max_v, has_min, min_v, name, fn_base, ty.line
            )),
            "text" => Ok(format!(
                "cp_check_text({}, {}, \"{}\", \"{}\", {})",
                expr_cpp, max_c, name, fn_base, ty.line
            )),
            _ => Ok(expr_cpp),
        }
    }

    fn emit_top_decl(&self, it: &TopItem) -> Result<String, CpError> {
        match it {
            TopItem::RawC { code, .. } => Ok(code.clone()),
            TopItem::Numerate(en) => {
                let mut entries = Vec::new();
                for (ename, ev) in &en.entries {
                    if let Some(e) = ev {
                        entries.push(format!("{} = {}", ename, self.emit_expr(e)?));
                    } else {
                        entries.push(ename.clone());
                    }
                }
                Ok(format!("enum {} {{ {} }};", en.name, entries.join(", ")))
            }
            TopItem::Class(c) => self.emit_class(c),
            TopItem::Func(f) => self.emit_func(f, false),
            TopItem::VarDecl(v) => {
                let ct = self.cpp_type(&v.ty, true);
                if let Some(init) = &v.init {
                    let val = self.wrap_limit(&v.ty, self.emit_expr(init)?, &v.name)?;
                    Ok(format!("{} {} = {};", ct, v.name, val))
                } else {
                    Ok(format!("{} {} = {};", ct, v.name, self.default_val(&v.ty)))
                }
            }
            _ => Ok(String::new()),
        }
    }

    fn emit_class(&self, c: &ClassDecl) -> Result<String, CpError> {
        let mut lines = Vec::new();
        if !c.gparams.is_empty() {
            let gp: Vec<String> = c.gparams.iter().map(|g| format!("typename {}", g)).collect();
            lines.push(format!("template <{}>", gp.join(", ")));
        }
        let g_suffix = if c.gparams.is_empty() {
            String::new()
        } else {
            format!("<{}>", c.gparams.join(", "))
        };
        lines.push(format!(
            "struct {} : public std::enable_shared_from_this<{}{}> {{",
            c.name, c.name, g_suffix
        ));
        let mut all_params = Vec::new();
        all_params.extend(c.bparams.iter().cloned());
        all_params.extend(c.pparams.iter().cloned());
        for p in &all_params {
            lines.push(format!("    {} {};", self.cpp_type(&p.ty, true), p.name));
        }
        for m in &c.members {
            if let TopItem::VarDecl(v) = m {
                let ct = self.cpp_type(&v.ty, true);
                if let Some(init) = &v.init {
                    let iv = self.wrap_limit(&v.ty, self.emit_expr(init)?, &v.name)?;
                    lines.push(format!("    {} {} = {};", ct, v.name, iv));
                } else {
                    lines.push(format!("    {} {} = {};", ct, v.name, self.default_val(&v.ty)));
                }
            }
        }
        if !all_params.is_empty() {
            let ctor_args: Vec<String> = all_params
                .iter()
                .map(|p| format!("{} _{}", self.cpp_type(&p.ty, true), p.name))
                .collect();
            let ctor_inits: Vec<String> = all_params
                .iter()
                .map(|p| format!("{}(_{})", p.name, p.name))
                .collect();
            lines.push(format!("    {}({}) : {} {{}}", c.name, ctor_args.join(", "), ctor_inits.join(", ")));
        } else {
            lines.push(format!("    {}() = default;", c.name));
        }
        for m in &c.members {
            match m {
                TopItem::Func(f) => lines.push(self.emit_func(f, true)?),
                TopItem::RawC { code, .. } => lines.push(format!("    {}", code)),
                _ => {}
            }
        }
        lines.push("};".to_string());
        Ok(lines.join("\n"))
    }

    fn emit_func(&self, f: &FuncDecl, in_class: bool) -> Result<String, CpError> {
        if f.name == "main" && !in_class {
            let params = if let Some(ap) = f.arrow.first() {
                format!("CpList<std::string> {}", ap.name)
            } else {
                String::new()
            };
            let body = self.emit_block(&f.body, None)?;
            return Ok(format!("long long main({}) {}", params, body));
        }
        let ret_t = self.cpp_type(&f.ret, true);
        let mut p_list: Vec<String> = f.params
            .iter()
            .map(|p| format!("{} {}", self.cpp_type(&p.ty, true), p.name))
            .collect();
        if !f.arrow.is_empty() {
            for p in &f.arrow {
                p_list.push(format!("{} {}", self.cpp_type(&p.ty, true), p.name));
            }
            let arrow_ret = if ret_t == "void" { "long long" } else { ret_t.as_str() };
            let mut lines = vec![format!("CpArrow<{}> {}({}) {{", arrow_ret, f.name, p_list.join(", "))];
            lines.push(format!("    CpArrow<{}> _arrow;", arrow_ret));
            let body_code = self.emit_block(&f.body, Some(&f.arrow[0].name))?;
            if body_code.contains(".enter(") {
                lines.push(format!("    {}", body_code));
            } else {
                lines.push(format!("    _arrow.enter(\"execute\", [=]() {});", body_code));
            }
            lines.push("    return _arrow;".to_string());
            lines.push("}".to_string());
            return Ok(lines.join("\n"));
        }
        let static_kw = if in_class && f.mods.iter().any(|m| m == "static") { "static " } else { "" };
        let body = self.emit_block(&f.body, None)?;
        Ok(format!("{}{} {}({}) {}", static_kw, ret_t, f.name, p_list.join(", "), body))
    }

    fn emit_block(&self, b: &Block, arrow_param: Option<&str>) -> Result<String, CpError> {
        let mut out = vec!["{".to_string()];
        for s in &b.stmts {
            out.push(self.emit_stmt(s, arrow_param)?);
        }
        out.push("}".to_string());
        Ok(out.join("\n"))
    }

    fn emit_stmt(&self, s: &Stmt, arrow_param: Option<&str>) -> Result<String, CpError> {
        match s {
            Stmt::RawC { code, .. } => Ok(code.clone()),
            Stmt::Block(b) => self.emit_block(b, arrow_param),
            Stmt::VarDecl(v) => {
                if !self.is_class_type(&v.ty.base) {
                    self.value_vars.borrow_mut().insert(v.name.clone());
                }
                let ct = self.cpp_type(&v.ty, true);
                if let Some(init) = &v.init {
                    let val = self.wrap_limit(&v.ty, self.emit_expr(init)?, &v.name)?;
                    if let Some(ArrSize::Bounded(mx_e)) = &v.ty.arr {
                        let mx = self.emit_expr(mx_e)?;
                        return Ok(format!("{} {} = {}(({}).data, {});", ct, v.name, ct, val, mx));
                    }
                    return Ok(format!("{} {} = {};", ct, v.name, val));
                }
                if let Some(ArrSize::Bounded(mx_e)) = &v.ty.arr {
                    let mx = self.emit_expr(mx_e)?;
                    return Ok(format!("{} {}; {}.max_len = {};", ct, v.name, v.name, mx));
                }
                Ok(format!("{} {} = {};", ct, v.name, self.default_val(&v.ty)))
            }
            Stmt::Expr(e, _) => {
                if arrow_param.is_some() {
                    if let ExprKind::Call { fn_expr, args } = &e.kind {
                        if let ExprKind::Attr { name, .. } = &fn_expr.kind {
                            if name == "enter" && args.len() >= 2 {
                                let k = self.emit_expr(&args[0])?;
                                let l = self.emit_expr(&args[1])?;
                                return Ok(format!("_arrow.enter({}, {});", k, l));
                            }
                        }
                    }
                }
                Ok(format!("{};", self.emit_expr(e)?))
            }
            Stmt::If { cond, then_b, else_b, .. } => {
                let t = self.emit_stmt(then_b, arrow_param)?;
                let els = if let Some(eb) = else_b {
                    format!(" else {}", self.emit_stmt(eb, arrow_param)?)
                } else {
                    String::new()
                };
                Ok(format!("if ({}) {}{}", self.emit_expr(cond)?, t, els))
            }
            Stmt::While { cond, body, .. } => {
                Ok(format!("while ({}) {}", self.emit_expr(cond)?, self.emit_stmt(body, arrow_param)?))
            }
            Stmt::For { init, cond, step, body, .. } => {
                let i_str = if let Some(ini) = init {
                    self.emit_stmt(ini, arrow_param)?.trim_end_matches(';').to_string()
                } else {
                    String::new()
                };
                let c_str = if let Some(c) = cond { self.emit_expr(c)? } else { String::new() };
                let s_str = if let Some(st) = step { self.emit_expr(st)? } else { String::new() };
                Ok(format!("for ({}; {}; {}) {}", i_str, c_str, s_str, self.emit_stmt(body, arrow_param)?))
            }
            Stmt::ForEach { ty, name, it, body, .. } => {
                Ok(format!(
                    "for ({} {} : {}) {}",
                    self.cpp_type(ty, true),
                    name,
                    self.emit_expr(it)?,
                    self.emit_stmt(body, arrow_param)?
                ))
            }
            Stmt::Return { val, .. } => {
                if let Some(v) = val {
                    Ok(format!("return {};", self.emit_expr(v)?))
                } else {
                    Ok("return;".to_string())
                }
            }
            Stmt::Break(_) => Ok("break;".to_string()),
            Stmt::Continue(_) => Ok("continue;".to_string()),
        }
    }

    fn escape_cpp_str(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        }
        out
    }

    fn emit_expr(&self, e: &Expr) -> Result<String, CpError> {
        match &e.kind {
            ExprKind::NumInt(v) => Ok(v.to_string()),
            ExprKind::NumFloat(v) => {
                let s = v.to_string();
                if s.contains('.') { Ok(s) } else { Ok(format!("{}.0", s)) }
            }
            ExprKind::Bool(b) => Ok(if *b { "true" } else { "false" }.to_string()),
            ExprKind::Null => Ok("nullptr".to_string()),
            ExprKind::This => Ok("this".to_string()),
            ExprKind::CExpr(code) => Ok(code.clone()),
            ExprKind::Str(s) => Ok(format!("std::string(\"{}\")", Self::escape_cpp_str(s))),
            ExprKind::IStr(raw) => {
                let mut parts = Vec::new();
                let mut i = 0usize;
                let n = raw.len();
                let b = raw.as_bytes();
                while i < n {
                    if let Some(rel) = raw[i..].find("${") {
                        let j = i + rel;
                        if j > i {
                            let lit = unescape(&raw[i..j]);
                            parts.push(format!("std::string(\"{}\")", Self::escape_cpp_str(&lit)));
                        }
                        let mut k = j + 2;
                        let mut depth = 1usize;
                        while k < n && depth > 0 {
                            if b[k] == b'{' {
                                depth += 1;
                            } else if b[k] == b'}' {
                                depth -= 1;
                            }
                            k += 1;
                        }
                        let sub_src = &raw[j + 2..k - 1];
                        let sub_toks = lex(sub_src)?;
                        let sub_expr = Parser::new(sub_toks).expr()?;
                        parts.push(format!("cp_fmt({})", self.emit_expr(&sub_expr)?));
                        i = k;
                    } else {
                        let lit = unescape(&raw[i..]);
                        parts.push(format!("std::string(\"{}\")", Self::escape_cpp_str(&lit)));
                        break;
                    }
                }
                if parts.is_empty() {
                    Ok("std::string(\"\")".to_string())
                } else {
                    Ok(format!("({})", parts.join(" + ")))
                }
            }
            ExprKind::Id(name) => {
                if name == "std" || name == "console" {
                    Ok("cp_std".to_string())
                } else {
                    Ok(name.clone())
                }
            }
            ExprKind::List(items) => {
                let mut xs = Vec::new();
                for x in items {
                    xs.push(self.emit_expr(x)?);
                }
                Ok(format!("{{{}}}", xs.join(", ")))
            }
            ExprKind::Lambda(body) => Ok(format!("[=]() {}", self.emit_block(body, None)?)),
            ExprKind::New { name, bargs, pargs, gargs } => {
                let raw_name = self.resolve_c_name(name);
                let ga = if gargs.is_empty() {
                    String::new()
                } else {
                    let gs: Vec<String> = gargs.iter().map(|g| self.cpp_type(g, true)).collect();
                    format!("<{}>", gs.join(", "))
                };
                let mut args = Vec::new();
                for a in bargs.iter().chain(pargs.iter()) {
                    args.push(self.emit_expr(a)?);
                }
                Ok(format!("std::make_shared<{}{}>({})", raw_name, ga, args.join(", ")))
            }
            ExprKind::Attr { obj, name } => {
                let obj_code = self.emit_expr(obj)?;
                if let ExprKind::Id(id) = &obj.kind {
                    if self.c_namespaces.contains(id) {
                        return Ok(name.clone());
                    }
                    if id == "std" || id == "console" {
                        if name == "write" {
                            return Ok("cp_std::print".to_string());
                        }
                        return Ok(format!("cp_std::{}", name));
                    }
                    if self.enums.contains(id) || self.classes.contains(id) {
                        return Ok(format!("{}::{}", id, name));
                    }
                }
                if let ExprKind::Attr { obj: inner, .. } = &obj.kind {
                    if let ExprKind::Id(id) = &inner.kind {
                        if id == "std" {
                            return Ok(format!("{}::{}", obj_code, name));
                        }
                    }
                }
                if let Some(chain) = self.ns_chain(obj) {
                    let short = chain.rsplit('.').next().unwrap_or(&chain);
                    if self.namespaces.contains(&chain) || self.enums.contains(short) || self.classes.contains(short) {
                        return Ok(format!("{}::{}", obj_code, name));
                    }
                }
                if name == "length" {
                    return Ok(format!("{}.length()", obj_code));
                }
                if name == "add" {
                    return Ok(format!("{}.add", obj_code));
                }
                if matches!(obj.kind, ExprKind::This) {
                    return Ok(format!("this->{}", name));
                }
                if self.is_value_obj(obj) {
                    Ok(format!("{}.{}", obj_code, name))
                } else {
                    Ok(format!("{}->{}", obj_code, name))
                }
            }
            ExprKind::Call { fn_expr, args } => {
                if let ExprKind::Attr { obj, name } = &fn_expr.kind {
                    if name == "length" && args.is_empty() {
                        let obj_code = self.emit_expr(obj)?;
                        return if self.is_value_obj(obj) {
                            Ok(format!("{}.length()", obj_code))
                        } else {
                            Ok(format!("{}->length()", obj_code))
                        };
                    }
                }
                let is_c_call = matches!(&fn_expr.kind, ExprKind::Attr { obj, .. } if matches!(&obj.kind, ExprKind::Id(id) if self.c_namespaces.contains(id)));
                let fn_code = self.emit_expr(fn_expr)?;
                let mut xs = Vec::new();
                for a in args {
                    if is_c_call {
                        match &a.kind {
                            ExprKind::NumInt(_) | ExprKind::NumFloat(_) | ExprKind::Bool(_) | ExprKind::Null => {
                                xs.push(self.emit_expr(a)?);
                            }
                            ExprKind::Str(s) => {
                                xs.push(format!("\"{}\"", Self::escape_cpp_str(s)));
                            }
                            _ => {
                                xs.push(format!("cp_carg({})", self.emit_expr(a)?));
                            }
                        }
                    } else {
                        xs.push(self.emit_expr(a)?);
                    }
                }
                Ok(format!("{}({})", fn_code, xs.join(", ")))
            }
            ExprKind::Index { obj, idx } => {
                Ok(format!("{}[{}]", self.emit_expr(obj)?, self.emit_expr(idx)?))
            }
            ExprKind::Arrow { target, data, trig } => {
                let t_code = self.emit_expr(target)?;
                let tr = trig.as_deref().unwrap_or("execute");
                if t_code == "cp_std::println" || t_code == "cp_std::print" {
                    let mut items = Vec::new();
                    for d in data {
                        items.push(format!("cp_fmt({})", self.emit_expr(d)?));
                    }
                    return Ok(format!("{}({{{}}})", t_code, items.join(", ")));
                }
                if t_code == "cp_std::readLine" {
                    let arg = if let Some(d0) = data.first() {
                        format!("cp_fmt({})", self.emit_expr(d0)?)
                    } else {
                        "\"\"".to_string()
                    };
                    return Ok(format!("cp_std::readLine({})", arg));
                }
                if t_code == "cp_std::random::integer" || t_code == "cp_std::random::decimal" {
                    let a0 = self.emit_expr(&data[0])?;
                    let a1 = self.emit_expr(&data[1])?;
                    return Ok(format!("{}({}, {})", t_code, a0, a1));
                }
                let is_c_target = matches!(&target.kind, ExprKind::Attr { obj, .. } if matches!(&obj.kind, ExprKind::Id(id) if self.c_namespaces.contains(id)))
                    || matches!(&target.kind, ExprKind::Call { fn_expr, .. } if matches!(&fn_expr.kind, ExprKind::Attr { obj, .. } if matches!(&obj.kind, ExprKind::Id(id) if self.c_namespaces.contains(id))));
                if is_c_target {
                    if matches!(&target.kind, ExprKind::Call { .. }) && data.is_empty() {
                        return Ok(t_code);
                    }
                    let mut args = Vec::new();
                    for d in data {
                        match &d.kind {
                            ExprKind::NumInt(_) | ExprKind::NumFloat(_) | ExprKind::Bool(_) | ExprKind::Null => {
                                args.push(self.emit_expr(d)?);
                            }
                            ExprKind::Str(s) => {
                                args.push(format!("\"{}\"", Self::escape_cpp_str(s)));
                            }
                            _ => {
                                args.push(format!("cp_carg({})", self.emit_expr(d)?));
                            }
                        }
                    }
                    return Ok(format!("{}({})", t_code, args.join(", ")));
                }
                let mut args = Vec::new();
                for d in data {
                    args.push(self.emit_expr(d)?);
                }
                Ok(format!("{}({}).{}()", t_code, args.join(", "), tr))
            }
            ExprKind::Unary { op, e } => Ok(format!("({}{})", op, self.emit_expr(e)?)),
            ExprKind::Post { op, e } => Ok(format!("({}{})", self.emit_expr(e)?, op)),
            ExprKind::Binary { op, l, r } => Ok(format!("({} {} {})", self.emit_expr(l)?, op, self.emit_expr(r)?)),
            ExprKind::Assign { op, left, right } => Ok(format!("({} {} {})", self.emit_expr(left)?, op, self.emit_expr(right)?)),
            ExprKind::Ternary { c, t, f } => Ok(format!("({} ? {} : {})", self.emit_expr(c)?, self.emit_expr(t)?, self.emit_expr(f)?)),
        }
    }

    fn is_value_obj(&self, obj: &Expr) -> bool {
        match &obj.kind {
            ExprKind::Attr { obj: inner, name } => {
                if name == "Gamepad" || name == "bLeftTrigger" || name == "bRightTrigger" {
                    return true;
                }
                if let ExprKind::Id(id) = &inner.kind {
                    return !self.classes.contains(id);
                }
                false
            }
            ExprKind::Id(id) => self.c_namespaces.contains(id) || self.value_vars.borrow().contains(id),
            _ => false,
        }
    }
}
