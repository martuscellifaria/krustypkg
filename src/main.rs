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
    source: String,
    dependencies: String,
    build_recipe: Vec<String>,
}

const PORTS: &str = "/usr/ports";

// Function to run external processes.
fn run(dir: &str, program: &str, args: &[&str]) -> std::io::Result<(u32, ExitStatus)> {
    if !dir.is_empty() {
        env::set_current_dir(dir)?;
    }
    let mut to_run = Command::new(program).args(args).spawn()?;
    let pid = to_run.id();
    let status = to_run.wait()?;
    Ok((pid, status))
}

// Just a simple curl call as a process
fn fetch(url: &str) -> std::io::Result<(u32, ExitStatus)> {
    let func = "curl";
    let func_args = ["-fL", "-#", "-O", url];
    run("", func, &func_args)
}

// Build recipe, this is the next step to parse.
fn build(pkg: &Package) -> std::io::Result<()> {
    let extr_func = "tar";
    let archive = format!("{}-{}.tar.gz", pkg.name, pkg.version);
    let extr_func_args = ["-xf", archive.as_str()];
    let config_func = "./configure";
    let config_func_args = ["--prefix=/usr"];
    let make_func = "make";

    let (pid, status) = run("", extr_func, &extr_func_args)?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(io::Error::other(format!(
            "Process {} ({}) failed with exit code {}",
            pid, extr_func, code
        )));
    }
    let dir = format!("{}-{}", pkg.name, pkg.version);
    let (pid, status) = run(dir.as_str(), config_func, &config_func_args)?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(io::Error::other(format!(
            "Process {} ({}) failed with exit code {}",
            pid, extr_func, code
        )));
    }
    let (pid, status) = run("", make_func, &[])?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(io::Error::other(format!(
            "Process {} ({}) failed with exit code {}",
            pid, extr_func, code
        )));
    }
    Ok(())
}

fn process_package(pkg: &Package) -> std::io::Result<()> {
    let (pid, status) = fetch(&pkg.source)?;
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
    let file_path = format!("{}/{}/Pkgfile", PORTS, name);
    let contents = read_file(&file_path)?;
    let mut pkg = Package {
        source: "".to_string(),
        name: "".to_string(),
        version: "".to_string(),
        dependencies: "".to_string(),
        build_recipe: vec![],
    };

    for (_, line) in contents.lines().enumerate() {
        if line.contains("=") {
            let parts: Vec<&str> = line.split("=").collect();
            if parts[0] == "name" {
                pkg.name = parts[1].to_string();
            }
            if parts[0] == "version" {
                pkg.version = parts[1].to_string();
            }
            if parts[0] == "source" {
                pkg.source = parts[1].to_string();
            }
            if parts[0] == "dependencies" {
                pkg.dependencies = parts[1].to_string();
            }
        }
    }

    let replaced = pkg
        .source
        .replace("$name", &pkg.name)
        .replace("$version", &pkg.version);

    pkg.source = replaced
        .trim_start_matches('(')
        .trim_end_matches(')')
        .to_string();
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
