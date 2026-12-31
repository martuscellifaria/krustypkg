use std::env;
use std::fs;
use std::io;
use std::process::{Command, ExitStatus};

struct Package {
    name: String,
    version: String,
    source: String,
    dependencies: String,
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

fn fetch(url: &str) -> std::io::Result<(u32, ExitStatus)> {
    let func = "curl";
    let func_args = ["-fL", "-#", "-O", url];
    run("", func, &func_args)
}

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
    fs::read_to_string(path)
}

fn pkg_load(name: &str, pkg: &Package) -> std::io::Result<()> {
    Ok(())
}

fn main() -> std::io::Result<()> {
    let pkg = Package {
        source: "https://ftpmirror.gnu.org/gnu/hello/hello-2.12.1.tar.gz".to_string(),
        name: "hello".to_string(),
        version: "2.12.1".to_string(),
        dependencies: "2.12.1".to_string(),
    };
    let status = process_package(&pkg);
    if status.is_err() {
        return Err(io::Error::other(format!("Failed on build.")));
    }
    Ok(())
}
