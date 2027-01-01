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

fn has_glob(s: &str) -> bool {
    s.contains('*') || s.contains('?') || s.contains('[')
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    fn rec(p: &[u8], t: &[u8]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        if p.starts_with(b"**") {
            let mut rest = &p[2..];
            if rest.starts_with(b"/") {
                rest = &rest[1..];
            }
            if rest.is_empty() {
                return true;
            }
            for i in 0..=t.len() {
                if rec(rest, &t[i..]) {
                    return true;
                }
            }
            return false;
        }
        if t.is_empty() {
            return false;
        }
        match p[0] {
            b'*' => {
                if rec(&p[1..], t) {
                    return true;
                }
                if t[0] != b'/' && rec(p, &t[1..]) {
                    return true;
                }
                false
            }
            b'?' => {
                if t[0] == b'/' {
                    false
                } else {
                    rec(&p[1..], &t[1..])
                }
            }
            c => {
                if c == t[0] {
                    rec(&p[1..], &t[1..])
                } else {
                    false
                }
            }
        }
    }
    rec(p, t)
}

fn glob_base(pattern: &str) -> &str {
    let mut wi = pattern.len();
    for (i, c) in pattern.char_indices() {
        if c == '*' || c == '?' || c == '[' {
            wi = i;
            break;
        }
    }
    let prefix = &pattern[..wi];
    match prefix.rfind('/') {
        Some(i) => &prefix[..i],
        None => ".",
    }
}

fn walk_files(base: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let path = std::path::Path::new(base);
    if !path.exists() {
        return out;
    }
    if path.is_file() {
        return vec![base.replace('\\', "/")];
    }
    fn rec(dir: &std::path::Path, out: &mut Vec<String>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if p.is_dir() {
                    if name == "target" || name == ".git" || name == "node_modules" {
                        continue;
                    }
                    rec(&p, out);
                } else if p.is_file() {
                    let s = p.to_string_lossy().replace('\\', "/");
                    let s = s.trim_start_matches("./").to_string();
                    out.push(s);
                }
            }
        }
    }
    rec(path, &mut out);
    out
}

fn expand_glob(pattern: &str) -> Vec<String> {
    if !has_glob(pattern) {
        return vec![pattern.to_string()];
    }
    let base = glob_base(pattern);
    let candidates = walk_files(base);
    let mut out: Vec<String> = candidates.into_iter().filter(|p| glob_match(pattern, p)).collect();
    out.sort();
    out.dedup();
    out
}

fn extract_requires(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"require") {
            let before_ok = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let after_idx = i + 7;
            if before_ok && after_idx < bytes.len() {
                let mut j = after_idx;
                while j < bytes.len()
                    && (bytes[j] == b' ' || bytes[j] == b'\t' || bytes[j] == b'\n' || bytes[j] == b'\r')
                {
                    j += 1;
                }
                let mut paren = false;
                if j < bytes.len() && bytes[j] == b'(' {
                    paren = true;
                    j += 1;
                }
                let _ = paren;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    let start = j + 1;
                    if let Some(end) = bytes[start..].iter().position(|&c| c == quote) {
                        let modname = String::from_utf8_lossy(&bytes[start..start + end]).to_string();
                        let norm = modname.replace('/', ".").replace('\\', ".");
                        if !norm.is_empty() {
                            out.push(norm);
                        }
                    }
                }
            }
            i += 7;
            continue;
        }
        i += 1;
    }
    out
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
    let mut disable_warning_usage = false;
    let mut kind: Option<String> = None;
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
        if a == "-dwu" || a == "--dwu" || a == "--disable-warning-usage" {
            disable_warning_usage = true;
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("--kind=") {
            kind = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-kind=") {
            kind = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--kind" || a == "-kind" {
            if idx + 1 < raw_args.len() {
                kind = Some(raw_args[idx + 1].clone());
                idx += 2;
                continue;
            }
        }
        if let Some(v) = a.strip_prefix("--type=") {
            kind = Some(v.to_string());
            idx += 1;
            continue;
        }
        if let Some(v) = a.strip_prefix("-type=") {
            kind = Some(v.to_string());
            idx += 1;
            continue;
        }
        if a == "--type" || a == "-type" {
            if idx + 1 < raw_args.len() {
                kind = Some(raw_args[idx + 1].clone());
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
        crate::fetch::fetch_library(lib, runtime.as_deref());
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
        let expanded = expand_glob(inc);
        if expanded.is_empty() {
            eprintln!("no files matched: {}", inc);
            std::process::exit(1);
        }
        for f in expanded {
            if !Path::new(&f).exists() {
                eprintln!("file does not exist: {}", f);
                std::process::exit(1);
            }
            if !lua_sources.contains(&f) {
                lua_sources.push(f);
            }
        }
    }

    for lib in &extra_libs {
        if !Path::new(lib).exists() {
            eprintln!("file does not exist: {}", lib);
            std::process::exit(1);
        }
        libs.push(lib.clone());
    }

    // Auto-use fetched libraries in vendor/libs.
    let vendor_libs = Path::new("vendor/libs");
    if vendor_libs.is_dir() {
        if let Ok(entries) = fs::read_dir(vendor_libs) {
            let mut found: Vec<std::fs::DirEntry> = entries.flatten().collect();
            found.sort_by_key(|e| e.file_name());
            for entry in found {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = match path.file_name().and_then(|s| s.to_str()) {
                    Some(n) => n,
                    None => continue,
                };
                if !name.starts_with("lib") || !name.ends_with(".a") {
                    continue;
                }
                let module = &name[3..name.len() - 2];
                let libstr = path.to_string_lossy().to_string();
                if !libs.contains(&libstr) {
                    libs.push(libstr);
                }
                if !cmods.contains(&module.to_string()) {
                    cmods.push(module.to_string());
                }
            }
        }
    }

    // Auto-select a vendored runtime when present and none was requested.
    if runtime.is_none() {
        if Path::new("vendor/lua/src/liblua.a").exists() {
            runtime = Some("lua".to_string());
        } else if Path::new("vendor/luajit/src/libluajit.a").exists() {
            runtime = Some("luajit".to_string());
        }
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

    if !disable_warning_usage {
        use std::collections::HashSet;
        let mut required: HashSet<String> = HashSet::new();
        for (_p, bytes) in &sources {
            let text = String::from_utf8_lossy(bytes);
            for r in extract_requires(&text) {
                required.insert(r);
            }
        }
        for (i, (p, _)) in sources.iter().enumerate() {
            if i == 0 {
                continue;
            }
            let module = dotpath_noext(p);
            let last = module.rsplit('.').next().unwrap_or(&module).to_string();
            let used = required.contains(&module)
                || required.iter().any(|r| r == &module || r == &last || r.ends_with(&format!(".{}", last)));
            if !used {
                eprintln!("warning: included file '{}' is not required anywhere (use -dwu to disable)", p);
            }
        }
    }

    let kind = kind.unwrap_or_else(|| {
        if let Some(o) = &output {
            let low = o.to_lowercase();
            if low.ends_with(".o") {
                return "obj".to_string();
            }
            if low.ends_with(".so") || low.ends_with(".dylib") {
                return "so".to_string();
            }
            if low.ends_with(".a") {
                return "a".to_string();
            }
        }
        "exe".to_string()
    });
    let kind = kind.as_str();
    crate::backends::run_backend(&lang, mainlua, &libs, &other, lua55, &output, &sources, &cmods, kind);
}

