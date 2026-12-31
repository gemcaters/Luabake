use std::fs;
use std::path::Path;
use std::process::Command;

pub fn run_checked(prog: &str, args: &[&str]) {
    let status = Command::new(prog)
        .args(args)
        .status()
        .unwrap_or_else(|e| {
            eprintln!("failed to run {}: {}", prog, e);
            std::process::exit(1);
        });
    if !status.success() {
        eprintln!("{} failed", prog);
        std::process::exit(1);
    }
}

pub fn fetch_lua() {
    let lib = Path::new("vendor/lua/src/liblua.a");
    if lib.exists() {
        println!("lua runtime already present");
        return;
    }
    let _ = fs::create_dir_all("vendor");
    let tarball = "/tmp/lua-5.5.1.tar.gz";
    run_checked("curl", &["-fL", "-o", tarball, "https://www.lua.org/ftp/lua-5.5.1.tar.gz"]);
    let _ = fs::create_dir_all("vendor/lua");
    run_checked("tar", &["-xzf", tarball, "-C", "vendor/lua", "--strip-components=1"]);
    run_checked("make", &["-C", "vendor/lua/src", "liblua.a"]);
    println!("fetched lua");
}

pub fn fetch_luajit() {
    let lib = Path::new("vendor/luajit/src/libluajit.a");
    if lib.exists() {
        println!("luajit runtime already present");
        return;
    }
    let _ = fs::create_dir_all("vendor");
    if Path::new("vendor/luajit").exists() {
        let _ = fs::remove_dir_all("vendor/luajit");
    }
    run_checked("git", &["clone", "--depth", "1", "https://github.com/LuaJIT/LuaJIT", "vendor/luajit"]);
    run_checked("make", &["-C", "vendor/luajit/src", "libluajit.a"]);
    println!("fetched luajit");
}


