use std::env;
use std::fs;
use std::path::Path;

mod backends;
mod fetch;
mod help;

fn dotpath(p: &str) -> String {
    let mut s = p.to_string();
    if s.starts_with("./") {
        s = s[2..].to_string();
    }
    s = s.replace('\\', ".");
    s = s.replace('/', ".");
    s
}
fn dotpath_noext(p: &str) -> String {
    let d = dotpath(p);
    if let Some(i) = d.rfind('.') {
        d[..i].to_string()
    } else {
        d
    }
}

fn clean_bytes(raw: &[u8]) -> Vec<u8> {
    let mut data = raw.to_vec();
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data = data[3..].to_vec();
    }
    if data.starts_with(b"#") {
        if let Some(pos) = data.iter().position(|&b| b == b'\n') {
            data = data[pos + 1..].to_vec();
            let mut v = vec![b'\n'];
            v.extend_from_slice(&data);
            data = v;
        }
    }
    data
}

fn bytes_to_hex_arr(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "[]".to_string();
    }
    let parts: Vec<String> = bytes.iter().map(|b| format!("0x{:02x}", b)).collect();
    format!("[{}]", parts.join(", "))
}

fn main() {
    let raw_args: Vec<String> = env::args().collect();
    // Parse -lang flag.
    let mut lang = "rust".to_string();
    let mut args: Vec<String> = Vec::new();
    let mut includes: Vec<String> = Vec::new();
    let mut extra_libs: Vec<String> = Vec::new();
    let mut cmods: Vec<String> = Vec::new();
    let mut runtime: Option<String> = None;
    let mut output: Option<String> = None;
    let mut fetch: Option<String> = None;
    let mut lfetch: Option<String> = None;
    let mut idx = 1;
    while idx < raw_args.len() {
        let a = &raw_args[idx];
        if let Some(v) = a.strip_prefix("-lang=") {
            lang = v.to_string();
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("--lang=") {
            lang = v.to_string();
            idx += 1;
            continue;
        }
        if a == "-lang" || a == "--lang" {
            if idx + 1 < raw_args.len() {
                lang = raw_args[idx + 1].clone();
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--include=") {
            includes.push(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-include=") {
            includes.push(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--include" || a == "-include" {
            if idx + 1 < raw_args.len() {
                includes.push(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--output=") {
            output = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-o=") {
            output = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--output" || a == "-o" {
            if idx + 1 < raw_args.len() {
                output = Some(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--runtime=") {
            runtime = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-runtime=") {
            runtime = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--runtime" || a == "-runtime" {
            if idx + 1 < raw_args.len() {
                runtime = Some(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--fetch=") {
            fetch = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-f=") {
            fetch = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--fetch" || a == "-f" {
            if idx + 1 < raw_args.len() {
                fetch = Some(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--lfetch=") {
            lfetch = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-lfetch=") {
            lfetch = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--lfetch" || a == "-lfetch" {
            if idx + 1 < raw_args.len() {
                lfetch = Some(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--library=") {
            extra_libs.push(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-library=") {
            extra_libs.push(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--library" || a == "-library" {
            if idx + 1 < raw_args.len() {
                extra_libs.push(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--cmod=") {
            cmods.push(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-cmod=") {
            cmods.push(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--cmod" || a == "-cmod" {
            if idx + 1 < raw_args.len() {
                cmods.push(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if a == "-h" || a == "--help" {
            crate::help::print_help();
            std::process::exit(0);
        }
        if a == "-v" || a == "--version" {
            println!("luabake 0.1.0");
            std::process::exit(0);
        }
        args.push(a.clone());
        idx += 1;
    }
    if let Some(rt) = &fetch {
        match rt.as_str() {
            "lua" => crate::fetch::fetch_lua(),
            "luajit" => crate::fetch::fetch_luajit(),
            other => {
                eprintln!("unknown fetch target: {} (use lua or luajit)", other);
                std::process::exit(1);
            }
        }
        std::process::exit(0);
    }

    if let Some(lib) = &lfetch {
        crate::fetch::fetch_library(lib);
        std::process::exit(0);
    }

    if args.is_empty() {
        eprintln!("luabake 0.1.0");
        eprintln!("usage: luabake [-lang rust|zig|c] [-runtime lua|luajit] [-o output] main.lua [require.lua ...] [lib.a ...] [-flags ...] [--include <lua>] [--cmod <name>] [--fetch lua|luajit] [--lfetch <library>]");
        std::process::exit(1);
    }

    let mut lua_sources: Vec<String> = Vec::new();
    let mut libs: Vec<String> = Vec::new();
    let mut other: Vec<String> = Vec::new();

    for (i, name) in args.iter().enumerate() {
        if i == 0 {
            if !Path::new(name).exists() {
                eprintln!("file does not exist: {}", name);
                std::process::exit(1);
            }
            lua_sources.push(name.clone());
            continue;
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        let is_lib = matches!(ext.as_str(), "o" | "a" | "so" | "dylib");
        let is_src = matches!(ext.as_str(), "lua" | "luac");
        if is_src {
            if !Path::new(name).exists() {
                eprintln!("file does not exist: {}", name);
                std::process::exit(1);
            }
            lua_sources.push(name.clone());
        } else if is_lib {
            if !Path::new(name).exists() {
                eprintln!("file does not exist: {}", name);
                std::process::exit(1);
            }
            libs.push(name.clone());
        } else {
            other.push(name.clone());
        }
    }

    for inc in &includes {
        if !Path::new(inc).exists() {
            eprintln!("file does not exist: {}", inc);
            std::process::exit(1);
        }
        lua_sources.push(inc.clone());
    }

    for lib in &extra_libs {
        if !Path::new(lib).exists() {
            eprintln!("file does not exist: {}", lib);
            std::process::exit(1);
        }
        libs.push(lib.clone());
    }

    let lua55 = match runtime.as_deref() {
        Some("lua") => true,
        Some("luajit") => false,
        Some(other) => {
            eprintln!("unknown runtime: {} (use lua or luajit)", other);
            std::process::exit(1);
        }
        None => false,
    };
    if let Some(rt) = &runtime {
        let libpath = match rt.as_str() {
            "lua" => "vendor/lua/src/liblua.a",
            "luajit" => "vendor/luajit/src/libluajit.a",
            _ => "",
        };
        if !Path::new(libpath).exists() {
            eprintln!("runtime library not found: {}", libpath);
            std::process::exit(1);
        }
        libs.push(libpath.to_string());
    }

    if lua_sources.is_empty() {
        eprintln!("no lua source files");
        std::process::exit(1);
    }

    let mainlua = &lua_sources[0];


    let mut sources: Vec<(String, Vec<u8>)> = Vec::new();
    for p in &lua_sources {
        let raw = fs::read(p).unwrap_or_else(|e| {
            eprintln!("cannot read {}: {}", p, e);
            std::process::exit(1);
        });
        sources.push((p.clone(), clean_bytes(&raw)));
    }

    crate::backends::run_backend(&lang, mainlua, &libs, &other, lua55, &output, &sources, &cmods);
}

