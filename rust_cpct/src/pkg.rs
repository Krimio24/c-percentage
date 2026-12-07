use std::fs;
use std::path::Path;
use std::process::Command;

use crate::lexer::CpError;

fn normalize_repo(spec: &str) -> (String, String) {
    if spec.contains("://") || spec.ends_with(".git") || spec.contains('@') {
        let name = spec
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("pkg")
            .trim_end_matches(".git")
            .to_string();
        (spec.to_string(), name)
    } else {
        let trimmed = spec.trim_matches('/');
        let name = trimmed.rsplit('/').next().unwrap_or(trimmed).to_string();
        let url = format!("https://github.com/{}.git", trimmed);
        (url, name)
    }
}

pub fn init_pkg(name: Option<&str>) -> Result<(), CpError> {
    let dir_name = std::env::current_dir()
        .ok()
        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
        .unwrap_or_else(|| "cp_app".to_string());
    let pkg_name = name.unwrap_or(&dir_name);
    if !Path::new("cp_libs").exists() {
        fs::create_dir_all("cp_libs")
            .map_err(|e| CpError::new(format!("cannot create cp_libs: {}", e), None))?;
    }
    if !Path::new("cp.pkg.json").exists() {
        let content = format!(
            "{{\n  \"name\": \"{}\",\n  \"version\": \"0.1.0\",\n  \"entry\": \"main.cp\",\n  \"dependencies\": {{}}\n}}\n",
            pkg_name
        );
        fs::write("cp.pkg.json", content)
            .map_err(|e| CpError::new(format!("cannot write cp.pkg.json: {}", e), None))?;
    }
    println!("initialized C% package '{}' with cp_libs/", pkg_name);
    Ok(())
}

pub fn install_pkg(spec: &str) -> Result<(), CpError> {
    let (url, name) = normalize_repo(spec);
    if !Path::new("cp_libs").exists() {
        fs::create_dir_all("cp_libs")
            .map_err(|e| CpError::new(format!("cannot create cp_libs: {}", e), None))?;
    }
    let dest = Path::new("cp_libs").join(&name);
    if dest.exists() {
        let out = Command::new("git")
            .arg("-C")
            .arg(&dest)
            .arg("pull")
            .output()
            .map_err(|e| CpError::new(format!("failed to run git: {}", e), None))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(CpError::new(format!("git pull failed:\n{}", err), None));
        }
        println!("updated '{}' in cp_libs/{}", spec, name);
        return Ok(());
    }
    let out = Command::new("git")
        .arg("clone")
        .arg("--depth")
        .arg("1")
        .arg(&url)
        .arg(&dest)
        .output()
        .map_err(|e| CpError::new(format!("failed to run git: {}", e), None))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(CpError::new(format!("git clone failed:\n{}", err), None));
    }
    println!("installed '{}' into cp_libs/{}", url, name);
    Ok(())
}

pub fn list_pkgs() -> Result<(), CpError> {
    let libs_dir = Path::new("cp_libs");
    if !libs_dir.is_dir() {
        println!("no cp_libs/ directory found");
        return Ok(());
    }
    let mut found = false;
    for entry in fs::read_dir(libs_dir)
        .map_err(|e| CpError::new(format!("cannot read cp_libs: {}", e), None))?
    {
        if let Ok(ent) = entry {
            if ent.path().is_dir() {
                println!("  {}", ent.file_name().to_string_lossy());
                found = true;
            }
        }
    }
    if !found {
        println!("no packages installed in cp_libs/");
    }
    Ok(())
}
