mod ast;
mod codegen;
mod lexer;
mod parser;
mod pkg;

use std::env;
use std::fs;
use std::path::Path;
use std::process::{self, Command};

use codegen::Transpiler;
use lexer::CpError;

const VERSION: &str = "0.2.0";

fn compile_cpp(cpp_code: &str, out_exe: &str, link_libs: &[String]) -> Result<(), CpError> {
    let tmp_dir = env::temp_dir();
    let pid = process::id();
    let cpp_path = tmp_dir.join(format!("cpct_build_{}.cpp", pid));
    fs::write(&cpp_path, cpp_code)
        .map_err(|e| CpError::new(format!("cannot write temp cpp: {}", e), None))?;
    let mut cmd = Command::new("g++");
    cmd.arg("-std=c++17")
        .arg("-O2")
        .arg(&cpp_path)
        .arg("-o")
        .arg(out_exe);
    for lib in link_libs {
        cmd.arg(lib);
    }
    let res = cmd.output();
    let _ = fs::remove_file(&cpp_path);
    let out = res.map_err(|e| CpError::new(format!("failed to invoke g++: {}", e), None))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(CpError::new(format!("native C++ compilation failed:\n{}", stderr), None));
    }
    Ok(())
}

fn report(e: &CpError, default_file: &str) {
    let f = e.file.as_deref().unwrap_or(default_file);
    let base = Path::new(f)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "?".to_string());
    if let Some(line) = e.line {
        eprintln!("{}:{}: error: {}", base, line, e.msg);
    } else {
        eprintln!("{}: error: {}", base, e.msg);
    }
}

fn main() {
    let argv: Vec<String> = env::args().collect();
    if argv.len() < 2 || matches!(argv[1].as_str(), "-h" | "--help" | "help") {
        println!(
            "cpct {} - C% native compiler & package manager\n\n  cpct run <file.cp> [args...]\n  cpct build <file.cp> [-o out.exe]\n  cpct check <file.cp>\n  cpct init [name]\n  cpct install <owner/repo|url>\n  cpct list\n  cpct version",
            VERSION
        );
        return;
    }
    let cmd = argv[1].as_str();
    if cmd == "version" || cmd == "--version" {
        println!("cpct {}", VERSION);
        return;
    }
    if cmd == "init" {
        let name = argv.get(2).map(|s| s.as_str());
        if let Err(e) = pkg::init_pkg(name) {
            report(&e, "cp.pkg.json");
            process::exit(1);
        }
        return;
    }
    if cmd == "install" {
        if argv.len() < 3 {
            eprintln!("usage: cpct install <owner/repo|git-url>");
            process::exit(2);
        }
        if let Err(e) = pkg::install_pkg(&argv[2]) {
            report(&e, &argv[2]);
            process::exit(1);
        }
        return;
    }
    if cmd == "list" {
        if let Err(e) = pkg::list_pkgs() {
            report(&e, "cp_libs");
            process::exit(1);
        }
        return;
    }
    if !matches!(cmd, "run" | "check" | "build") || argv.len() < 3 {
        eprintln!("usage: cpct run <file.cp> [args...] | cpct build <file.cp> [-o out.exe] | cpct check <file.cp>");
        process::exit(2);
    }
    let path = &argv[2];
    let mut tr = Transpiler::new(path);
    match tr.emit() {
        Ok(cpp) => {
            if cmd == "check" {
                let base = Path::new(path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string());
                println!("{}: no syntax errors", base);
                return;
            }
            if cmd == "build" {
                let default_out = Path::new(path).with_extension(if cfg!(windows) { "exe" } else { "" });
                let mut out_exe = default_out.to_string_lossy().to_string();
                if let Some(pos) = argv[3..].iter().position(|a| a == "-o") {
                    if pos + 4 < argv.len() {
                        out_exe = argv[pos + 4].clone();
                    }
                }
                if let Err(e) = compile_cpp(&cpp, &out_exe, &tr.link_libs) {
                    report(&e, path);
                    process::exit(1);
                }
                println!("built: {}", out_exe);
                return;
            }
            let tmp_exe = env::temp_dir().join(format!("cpct_run_{}.exe", process::id()));
            let tmp_str = tmp_exe.to_string_lossy().to_string();
            if let Err(e) = compile_cpp(&cpp, &tmp_str, &tr.link_libs) {
                report(&e, path);
                process::exit(1);
            }
            let status = Command::new(&tmp_str).args(&argv[3..]).status();
            let _ = fs::remove_file(&tmp_exe);
            match status {
                Ok(s) => process::exit(s.code().unwrap_or(0)),
                Err(e) => {
                    eprintln!("execution failed: {}", e);
                    process::exit(1);
                }
            }
        }
        Err(e) => {
            report(&e, path);
            process::exit(1);
        }
    }
}
