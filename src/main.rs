use clap::Parser;
use std::env;
use std::fs;
use std::io;
use std::process::{Command, ExitStatus};

#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    package: String,
}

struct Package {
    name: String,
    version: String,
    release: String,
    source: String,
    // dependencies: String,
    build_recipe: Vec<String>,
}

const PORTS: &str = "/usr/ports";
const WORK: &str = "/tmp/krustypkg";

// Function to run external processes.
fn run(program: &str, args: &[&str]) -> std::io::Result<(u32, ExitStatus)> {
    let mut to_run = Command::new(program).args(args).spawn()?;
    let pid = to_run.id();
    let status = to_run.wait()?;
    Ok((pid, status))
}

// Just a simple curl call as a process
fn fetch(url: &str, dir: &str) -> std::io::Result<(u32, ExitStatus)> {
    if !dir.is_empty() {
        env::set_current_dir(dir)?;
    }
    let func = "curl";
    let func_args = ["-fL", "-#", "-O", url];
    run(func, &func_args)
}

// Build recipe, this is the next step to parse.
fn build(pkg: &Package) -> std::io::Result<()> {
    let extr_func = "tar";
    let archive = format!("{}-{}.tar.gz", pkg.name, pkg.version);
    let extr_func_args = ["-xf", archive.as_str()];

    let (pid, status) = run(extr_func, &extr_func_args)?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(io::Error::other(format!(
            "Process {} ({}) failed with exit code {}",
            pid, extr_func, code
        )));
    }
    for instruction_line in &pkg.build_recipe {
        let mut parts = instruction_line.split_whitespace();
        if let Some(command) = parts.next() {
            let args: Vec<&str> = parts.collect();
            if command == "cd" {
                let dir = args.first().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "cd: missing directory argument",
                    )
                })?;
                env::set_current_dir(dir)?;
                continue;
            }
            let (pid, status) = run(&command, &args)?;
            if !status.success() {
                let code = status.code().unwrap_or(-1);
                return Err(io::Error::other(format!(
                    "Process {} ({}) failed with exit code {}",
                    pid, command, code
                )));
            }
        }
    }

    Ok(())
}

fn process_package(pkg: &Package) -> std::io::Result<()> {
    let (pid, status) = fetch(&pkg.source, format!("{}/{}/src", WORK, &pkg.name).as_str())?;
    if !status.success() {
        eprintln!("{pid} failed to fetch with status {status}");
        return Err(io::Error::other(format!("Failed on fetch.")));
    }
    build(&pkg)
}

fn read_file(path: &str) -> std::io::Result<String> {
    let contents = fs::read_to_string(path)?;
    Ok(contents)
}

fn pkg_load(name: &str) -> std::io::Result<Package> {
    let dirs = [
        format!("{}/{}", WORK, &name),
        format!("{}/{}/src", WORK, &name),
        format!("{}/{}/pkg", WORK, &name),
    ];

    let (pid, status) = run("rm", &["-rf", &dirs[0]])?;
    if !status.success() {
        eprintln!("{pid} failed to clean with status {status}");
        return Err(io::Error::other(format!("Failed on clean.")));
    }
    for dir in &dirs {
        let (pid, status) = run("mkdir", &["-p", &dir])?;
        if !status.success() {
            eprintln!("{pid} failed to create {dir} directory with status {status}");
            return Err(io::Error::other(format!("Failed on create {dir}.")));
        }
    }
    let file_path = format!("{}/{}/Pkgfile", PORTS, name);
    let contents = read_file(&file_path)?;
    let mut pkg = Package {
        release: "".to_string(),
        source: "".to_string(),
        name: "".to_string(),
        version: "".to_string(),
        // dependencies: "".to_string(),
        build_recipe: vec![],
    };

    let mut file_lines = contents.lines().enumerate();
    if let Some((line_num, line)) = file_lines.next() {
        if !line.contains("=") {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}."
            )));
        }
        let parts: Vec<&str> = line.split("=").collect();
        if parts[0] != "name" {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}. This should be the package name."
            )));
        }
        pkg.name = parts[1].to_string();
    }
    if let Some((line_num, line)) = file_lines.next() {
        if !line.contains("=") {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}."
            )));
        }
        let parts: Vec<&str> = line.split("=").collect();
        if parts[0] != "version" {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}. This should be the package version."
            )));
        }
        pkg.version = parts[1].to_string();
    }
    if let Some((line_num, line)) = file_lines.next() {
        if !line.contains("=") {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}."
            )));
        }
        let parts: Vec<&str> = line.split("=").collect();
        if parts[0] != "release" {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}. This should be the package release."
            )));
        }
        pkg.release = parts[1].to_string();
    }
    if let Some((line_num, line)) = file_lines.next() {
        if !line.contains("=") {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}."
            )));
        }
        let parts: Vec<&str> = line.split("=").collect();
        if parts[0] != "source" {
            return Err(io::Error::other(format!(
                "Wrong file format at {line_num}. This should be the package source."
            )));
        }
        pkg.source = parts[1].to_string();
    }

    let replaced = pkg
        .source
        .replace("$name", &pkg.name)
        .replace("$version", &pkg.version);

    pkg.source = replaced
        .trim_start_matches('(')
        .trim_end_matches(')')
        .to_string();

    let replaced_contents = contents
        .replace("$name", &pkg.name)
        .replace("$version", &pkg.version)
        .replace("$PKG", &dirs[2].as_str());
    let mut in_build = false;
    for line in replaced_contents.lines() {
        let trimmed = line.trim();
        if !in_build {
            if trimmed == "build() {" {
                in_build = true;
            }
            continue;
        }
        if trimmed == "}" {
            break;
        }
        pkg.build_recipe.push(trimmed.to_string());
    }
    Ok(pkg)
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let pkg = pkg_load(args.package.as_str())?;
    let status = process_package(&pkg);
    if status.is_err() {
        return Err(io::Error::other(format!("Failed on build.")));
    }
    Ok(())
}
