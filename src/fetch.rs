use std::fs;
use std::path::Path;
use std::process::Command;

const INDEX_URL: &str = "https://api.tangled.org/xrpc/org.tangled.temp.git.getBlob?repo=did%3Aplc%3Arbx7mdynhqeducgunk6anmvo&ref=main&path=index.json";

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
    run_checked("make", &["-C", "vendor/lua/src", "MYCFLAGS=-fPIC", "liblua.a"]);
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

fn extract_string(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let i = obj.find(&pat)?;
    let rest = &obj[i + pat.len()..];
    let colon = rest.find(':')?;
    let mut j = colon + 1;
    while j < rest.len() && rest.as_bytes()[j] == b' ' {
        j += 1;
    }
    if j < rest.len() && rest.as_bytes()[j] == b'"' {
        let start = j + 1;
        let end = rest[start..].find('"')? + start;
        Some(rest[start..end].to_string())
    } else {
        None
    }
}

fn extract_array(obj: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{}\"", key);
    let i = match obj.find(&pat) {
        Some(v) => v,
        None => return vec![],
    };
    let rest = &obj[i + pat.len()..];
    let colon = match rest.find(':') {
        Some(v) => v,
        None => return vec![],
    };
    let mut j = colon + 1;
    while j < rest.len() && rest.as_bytes()[j] == b' ' {
        j += 1;
    }
    if j >= rest.len() || rest.as_bytes()[j] != b'[' {
        return vec![];
    }
    let start = j + 1;
    let end = match rest[start..].find(']') {
        Some(v) => start + v,
        None => return vec![],
    };
    let arr = &rest[start..end];
    arr.split(',')
        .map(|x| x.trim().trim_matches('"').to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn find_package(index: &str, name: &str) -> Option<String> {
    // find "name": { ... }
    let key = format!("\"{}\"", name);
    let i = index.find(&key)?;
    let rest = &index[i + key.len()..];
    // skip to {
    let brace = rest.find('{')?;
    let start = i + key.len() + brace;
    // find matching closing brace (no nested objects expected)
    let end = index[start..].find('}')? + start + 1;
    Some(index[start..end].to_string())
}

fn lua_include_dir(runtime: Option<&str>) -> &'static str {
    match runtime {
        Some("lua") => {
            if !Path::new("vendor/lua/src/lua.h").exists() {
                fetch_lua();
            }
            "vendor/lua/src"
        }
        Some("luajit") => {
            if !Path::new("vendor/luajit/src/lua.h").exists() {
                fetch_luajit();
            }
            "vendor/luajit/src"
        }
        _ => {
            if Path::new("vendor/lua/src/lua.h").exists() {
                "vendor/lua/src"
            } else if Path::new("vendor/luajit/src/lua.h").exists() {
                "vendor/luajit/src"
            } else {
                fetch_lua();
                "vendor/lua/src"
            }
        }
    }
}

fn url_encode_path(p: &str) -> String {
    p.replace('/', "%2F")
}

pub fn fetch_library(name: &str, runtime: Option<&str>) {
    let lib_path = format!("vendor/libs/lib{}.a", name);
    if Path::new(&lib_path).exists() {
        println!("library {} already present", name);
        return;
    }
    let _ = fs::create_dir_all("vendor/libs");
    let index_file = "/tmp/luabake-index.json";
    run_checked("curl", &["-fL", "-o", index_file, INDEX_URL]);
    let index = fs::read_to_string(index_file).unwrap_or_default();
    let pkg = match find_package(&index, name) {
        Some(p) => p,
        None => {
            eprintln!("unknown library: {}", name);
            std::process::exit(1);
        }
    };
    let module = extract_string(&pkg, "module").unwrap_or_else(|| name.to_string());
    let sources = extract_array(&pkg, "sources");
    let deps = extract_array(&pkg, "deps");
    let libs = extract_array(&pkg, "libs");

    // fetch sources
    let mut objects: Vec<String> = Vec::new();
    for src in &sources {
        let basename = src.rsplit('/').next().unwrap_or(src);
        let dest = format!("vendor/libs/{}", basename);
        let url = format!(
            "https://api.tangled.org/xrpc/org.tangled.temp.git.getBlob?repo=did%3Aplc%3Arbx7mdynhqeducgunk6anmvo&ref=main&path={}",
            url_encode_path(src)
        );
        run_checked("curl", &["-fL", "-o", &dest, &url]);
        if basename.ends_with(".c") {
            objects.push(basename.to_string());
        }
    }

    let include_dir = lua_include_dir(runtime);
    let mut o_files: Vec<String> = Vec::new();
    for obj in &objects {
        let c_path = format!("vendor/libs/{}", obj);
        let o_name = obj.replace(".c", ".o");
        let o_path = format!("vendor/libs/{}", o_name);
        run_checked(
            "cc",
            &[
                "-c",
                &format!("-I{}", include_dir),
                "-Os",
                &c_path,
                "-o",
                &o_path,
            ],
        );
        o_files.push(o_path);
    }

    // archive
    let mut ar_args: Vec<String> = vec!["rcs".to_string(), lib_path.clone()];
    ar_args.extend(o_files.clone());
    let ar_refs: Vec<&str> = ar_args.iter().map(|s| s.as_str()).collect();
    run_checked("ar", &ar_refs);

    println!("fetched library {}", name);
    println!("module: {}", module);
    if !deps.is_empty() {
        println!("system deps (install if missing): {}", deps.join(", "));
    }
    if !libs.is_empty() {
        println!("link libs: {}", libs.join(" "));
    }
    println!("static lib: {}", lib_path);
    println!("use with: --cmod {} and {}", module, lib_path);
}
