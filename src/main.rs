use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    let raw_args: Vec<String> = env::args().collect();
    // Parse -lang flag.
    let mut lang = "rust".to_string();
    let mut args: Vec<String> = Vec::new();
    let mut includes: Vec<String> = Vec::new();
    let mut runtime: Option<String> = None;
    let mut output: Option<String> = None;
    let mut fetch: Option<String> = None;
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
        if a == "-h" || a == "--help" {
            print_help();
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
            "lua" => fetch_lua(),
            "luajit" => fetch_luajit(),
            other => {
                eprintln!("unknown fetch target: {} (use lua or luajit)", other);
                std::process::exit(1);
            }
        }
        std::process::exit(0);
    }

    if args.is_empty() {
        eprintln!("luabake 0.1.0");
        eprintln!("usage: luabake [-lang rust|zig|c] [-runtime lua|luajit] [-o output] main.lua [require.lua ...] [lib.a ...] [-flags ...] [--include <lua>] [--fetch lua|luajit]");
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
            "lua" => "vendor/lua-5.5.1/src/liblua.a",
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

    let mut sources: Vec<(String, Vec<u8>)> = Vec::new();
    for p in &lua_sources {
        let raw = fs::read(p).unwrap_or_else(|e| {
            eprintln!("cannot read {}: {}", p, e);
            std::process::exit(1);
        });
        sources.push((p.clone(), clean_bytes(&raw)));
    }

    // Zig backend
    if lang == "zig" {
        let main_basename = Path::new(mainlua)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main")
            .to_string();
        let binname = output.clone().unwrap_or_else(|| main_basename.clone());

        // Build generated Zig source
        let mut out = String::new();
        out.push_str("// Generated by luabake (zig). Do not edit.\n");
        out.push_str("const std = @import(\"std\");\n\n");
        // extern decls
        out.push_str("extern \"C\" fn luaL_newstate() ?*anyopaque;\n");
        if lua55 {
            out.push_str("extern \"C\" fn luaL_openselectedlibs(L: ?*anyopaque, load: c_int, preload: c_int) void;\n");
            out.push_str("extern \"C\" fn luaL_loadbufferx(L: ?*anyopaque, buff: [*]const u8, sz: usize, name: [*:0]const u8, mode: ?[*:0]const u8) c_int;\n");
            out.push_str("extern \"C\" fn lua_pcallk(L: ?*anyopaque, nargs: c_int, nresults: c_int, errfunc: c_int, ctx: usize, k: ?*anyopaque) c_int;\n");
            out.push_str("extern \"C\" fn lua_setglobal(L: ?*anyopaque, k: [*:0]const u8) void;\n");
        } else {
            out.push_str("extern \"C\" fn luaL_openlibs(L: ?*anyopaque) void;\n");
            out.push_str("extern \"C\" fn luaL_loadbuffer(L: ?*anyopaque, buff: [*]const u8, sz: usize, name: [*:0]const u8) c_int;\n");
            out.push_str("extern \"C\" fn lua_pcall(L: ?*anyopaque, nargs: c_int, nresults: c_int, errfunc: c_int) c_int;\n");
        }
        out.push_str("extern \"C\" fn lua_tolstring(L: ?*anyopaque, idx: c_int, len: ?*usize) ?[*:0]const u8;\n");
        out.push_str("extern \"C\" fn lua_close(L: ?*anyopaque) void;\n");
        out.push_str("extern \"C\" fn lua_createtable(L: ?*anyopaque, narr: c_int, nrec: c_int) void;\n");
        out.push_str("extern \"C\" fn lua_pushstring(L: ?*anyopaque, s: [*:0]const u8) void;\n");
        out.push_str("extern \"C\" fn lua_pushlstring(L: ?*anyopaque, s: [*]const u8, l: usize) void;\n");
        out.push_str("extern \"C\" fn lua_rawseti(L: ?*anyopaque, idx: c_int, n: c_int) void;\n");
        out.push_str("extern \"C\" fn lua_setfield(L: ?*anyopaque, idx: c_int, k: [*:0]const u8) void;\n");
        out.push_str("extern \"C\" fn printf(fmt: [*:0]const u8, ...) c_int;\n\n");

        // bootstrap bytes
        let bootstrap_lua = format!(
            "local args = {{...}}\nlocal lua_bundle = args[1]\n\n\
local function load_string(str, name)\n\
    if _VERSION == \"Lua 5.1\" then\n\
        return loadstring(str, name)\n\
    else\n\
        return load(str, name)\n\
    end\n\
end\n\n\
local function lua_loader(name)\n\
    local separator = package.config:sub(1, 1)\n\
    name = name:gsub(separator, \".\")\n\
    local mod = lua_bundle[name] or lua_bundle[name .. \".init\"]\n\
    if mod then\n\
        if type(mod) == \"string\" then\n\
            local chunk, errstr = load_string(mod, name)\n\
            if chunk then\n\
                return chunk\n\
            else\n\
                error(\n\
                    (\"error loading module '%s' from luabake bundle:\\n\\t%s\"):format(name, errstr),\n\
                    0\n\
                )\n\
            end\n\
        elseif type(mod) == \"function\" then\n\
            return mod\n\
        end\n\
    else\n\
        return (\"\\n\\tno module '%s' in luabake bundle\"):format(name)\n\
    end\n\
end\n\
table.insert(package.loaders or package.searchers, 2, lua_loader)\n\n\
local unpack = unpack or table.unpack\n\n\
local func = lua_loader(\"{main}\")\n\
if type(func) == \"function\" then\n\
    func(unpack(arg))\n\
else\n\
    error(func, 0)\n\
end\n",
            main = dotpath_noext(mainlua)
        );
        let boot_bytes = bootstrap_lua.as_bytes();
        out.push_str(&format!(
            "const BOOTSTRAP = [_]u8{};\n\n",
            bytes_to_hex_arr(boot_bytes).replace("[", "{").replace("]", "}")
        ));

        for (i, (_p, bytes)) in sources.iter().enumerate() {
            out.push_str(&format!(
                "const SRC_{} = [_]u8{};\n",
                i,
                bytes_to_hex_arr(bytes).replace("[", "{").replace("]", "}")
            ));
        }
        out.push_str("\n");

        // keys
        for (i, (p, _)) in sources.iter().enumerate() {
            let modname = dotpath_noext(p);
            let mut key = modname.into_bytes();
            key.push(0);
            out.push_str(&format!(
                "const KEY_{} = [_]u8{};\n",
                i,
                bytes_to_hex_arr(&key).replace("[", "{").replace("]", "}")
            ));
        }
        out.push_str("\n");

        out.push_str("pub fn main(init: std.process.Init) !void {\n");
        out.push_str("    const L = luaL_newstate() orelse return;\n");
        if lua55 {
            out.push_str("    luaL_openselectedlibs(L, -1, 0);\n");
        } else {
            out.push_str("    luaL_openlibs(L);\n");
        }
        out.push_str("    const args = init.minimal.args.toSlice(init.gpa) catch &.{};\n");
        out.push_str("    lua_createtable(L, @intCast(args.len), 1);\n");
        out.push_str("    for (args, 0..) |a, i| {\n");
        out.push_str("        lua_pushlstring(L, a.ptr, a.len);\n");
        out.push_str("        lua_rawseti(L, -2, @intCast(i));\n");
        out.push_str("    }\n");
        if lua55 {
            out.push_str("    lua_setglobal(L, \"arg\");\n");
        } else {
            out.push_str("    lua_setfield(L, -10002, \"arg\");\n");
        }
        out.push_str("    const BOOTNAME: [*:0]const u8 = \"luabake\";\n");
        if lua55 {
            out.push_str("    if (luaL_loadbufferx(L, &BOOTSTRAP, BOOTSTRAP.len, BOOTNAME, null) != 0) {\n");
        } else {
            out.push_str("    if (luaL_loadbuffer(L, &BOOTSTRAP, BOOTSTRAP.len, BOOTNAME) != 0) {\n");
        }
        out.push_str("        if (lua_tolstring(L, -1, null)) |msg| { _ = printf(\"error: %s\\n\", msg); }\n");
        out.push_str("        lua_close(L);\n");
        out.push_str("        return;\n");
        out.push_str("    }\n");
        out.push_str("    lua_createtable(L, 0, 0);\n");
        for i in 0..sources.len() {
            out.push_str(&format!(
                "    lua_pushlstring(L, &SRC_{}, SRC_{}.len);\n",
                i, i
            ));
            out.push_str(&format!(
                "    lua_setfield(L, -2, @ptrCast(&KEY_{}));\n",
                i
            ));
        }
        if lua55 {
            out.push_str("    if (lua_pcallk(L, 1, -1, 0, 0, null) != 0) {\n");
        } else {
            out.push_str("    if (lua_pcall(L, 1, -1, 0) != 0) {\n");
        }
        out.push_str("        if (lua_tolstring(L, -1, null)) |msg| { _ = printf(\"error: %s\\n\", msg); }\n");
        out.push_str("    }\n");
        out.push_str("    lua_close(L);\n");
        out.push_str("}\n");

        let outfilename = format!("{}.zig", mainlua); // main.lua.zig
        fs::write(&outfilename, &out).unwrap_or_else(|e| {
            eprintln!("cannot write {}: {}", outfilename, e);
            std::process::exit(1);
        });
        println!("{}", outfilename);

        let zig = env::var("ZIG").unwrap_or_else(|_| "zig".to_string());
        if zig.is_empty() {
            std::process::exit(0);
        }
        let check = Command::new(&zig).arg("version").output();
        if check.is_err() || !check.unwrap().status.success() {
            eprintln!("Zig compiler not found.");
            std::process::exit(1);
        }
        let mut cmd = Command::new(&zig);
        cmd.arg("build-exe").arg(&outfilename);
        for lib in &libs {
            cmd.arg(lib);
        }
        for o in &other {
            cmd.arg(o);
        }
        cmd.arg("-O").arg("ReleaseSmall");
        cmd.arg("-lc").arg("-lm").arg("-ldl");
        cmd.arg("-fstrip");
        cmd.arg("--gc-sections");
        cmd.arg("-ffunction-sections");
        cmd.arg(format!("-femit-bin={}", binname));
        println!("{:?}", cmd);
        let status = cmd.status().unwrap_or_else(|e| {
            eprintln!("failed to run zig: {}", e);
            std::process::exit(1);
        });
        if status.success() {
            std::process::exit(0);
        } else {
            std::process::exit(1);
        }
    }

    // C backend
    if lang == "c" {
        let main_basename = Path::new(mainlua)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main")
            .to_string();
        let binname = output.clone().unwrap_or_else(|| main_basename.clone());

        let mut out = String::new();
        out.push_str("// Generated by luabake (c). Do not edit.\n");
        out.push_str("#include <stdio.h>\n#include <stdlib.h>\n#include <stddef.h>\n\n");
        out.push_str("typedef void lua_State;\n");
        out.push_str("extern lua_State *luaL_newstate(void);\n");
        if lua55 {
            out.push_str("extern void luaL_openselectedlibs(lua_State *L, int load, int preload);\n");
            out.push_str("extern int luaL_loadbufferx(lua_State *L, const unsigned char *buff, size_t sz, const char *name, const char *mode);\n");
            out.push_str("extern int lua_pcallk(lua_State *L, int nargs, int nresults, int errfunc, int ctx, void *k);\n");
            out.push_str("extern void lua_setglobal(lua_State *L, const char *name);\n");
        } else {
            out.push_str("extern void luaL_openlibs(lua_State *L);\n");
            out.push_str("extern int luaL_loadbuffer(lua_State *L, const unsigned char *buff, size_t sz, const char *name);\n");
            out.push_str("extern int lua_pcall(lua_State *L, int nargs, int nresults, int errfunc);\n");
        }
        out.push_str("extern const char *lua_tolstring(lua_State *L, int idx, size_t *len);\n");
        out.push_str("extern void lua_close(lua_State *L);\n");
        out.push_str("extern void lua_createtable(lua_State *L, int narr, int nrec);\n");
        out.push_str("extern void lua_pushstring(lua_State *L, const char *s);\n");
        out.push_str("extern void lua_pushlstring(lua_State *L, const char *s, size_t l);\n");
        out.push_str("extern void lua_rawseti(lua_State *L, int idx, int n);\n");
        out.push_str("extern void lua_setfield(lua_State *L, int idx, const char *k);\n\n");

        let bootstrap_lua = format!(
            "local args = {{...}}\nlocal lua_bundle = args[1]\n\n\
local function load_string(str, name)\n\
    if _VERSION == \"Lua 5.1\" then\n\
        return loadstring(str, name)\n\
    else\n\
        return load(str, name)\n\
    end\n\
end\n\n\
local function lua_loader(name)\n\
    local separator = package.config:sub(1, 1)\n\
    name = name:gsub(separator, \".\")\n\
    local mod = lua_bundle[name] or lua_bundle[name .. \".init\"]\n\
    if mod then\n\
        if type(mod) == \"string\" then\n\
            local chunk, errstr = load_string(mod, name)\n\
            if chunk then\n\
                return chunk\n\
            else\n\
                error(\n\
                    (\"error loading module '%s' from luabake bundle:\\n\\t%s\"):format(name, errstr),\n\
                    0\n\
                )\n\
            end\n\
        elseif type(mod) == \"function\" then\n\
            return mod\n\
        end\n\
    else\n\
        return (\"\\n\\tno module '%s' in luabake bundle\"):format(name)\n\
    end\n\
end\n\
table.insert(package.loaders or package.searchers, 2, lua_loader)\n\n\
local unpack = unpack or table.unpack\n\n\
local func = lua_loader(\"{main}\")\n\
if type(func) == \"function\" then\n\
    func(unpack(arg))\n\
else\n\
    error(func, 0)\n\
end\n",
            main = dotpath_noext(mainlua)
        );
        let boot_bytes = bootstrap_lua.as_bytes();
        out.push_str(&format!(
            "static const unsigned char BOOTSTRAP[] = {};\n\n",
            bytes_to_hex_arr(boot_bytes).replace("[", "{").replace("]", "}")
        ));

        for (i, (_p, bytes)) in sources.iter().enumerate() {
            out.push_str(&format!(
                "static const unsigned char SRC_{}[] = {};\n",
                i,
                bytes_to_hex_arr(bytes).replace("[", "{").replace("]", "}")
            ));
        }
        out.push_str("\n");

        for (i, (p, _)) in sources.iter().enumerate() {
            let modname = dotpath_noext(p);
            let mut key = modname.into_bytes();
            key.push(0);
            out.push_str(&format!(
                "static const unsigned char KEY_{}[] = {};\n",
                i,
                bytes_to_hex_arr(&key).replace("[", "{").replace("]", "}")
            ));
        }
        out.push_str("\n");

        out.push_str("int main(int argc, char **argv) {\n");
        out.push_str("    lua_State *L = luaL_newstate();\n");
        out.push_str("    if (!L) return 1;\n");
        if lua55 {
            out.push_str("    luaL_openselectedlibs(L, ~0, 0);\n");
        } else {
            out.push_str("    luaL_openlibs(L);\n");
        }
        out.push_str("    lua_createtable(L, argc, 1);\n");
        out.push_str("    for (int i = 0; i < argc; i++) {\n");
        out.push_str("        lua_pushstring(L, argv[i]);\n");
        out.push_str("        lua_rawseti(L, -2, i);\n");
        out.push_str("    }\n");
        if lua55 {
            out.push_str("    lua_setglobal(L, \"arg\");\n");
        } else {
            out.push_str("    lua_setfield(L, -10002, \"arg\");\n");
        }
        if lua55 {
            out.push_str("    if (luaL_loadbufferx(L, BOOTSTRAP, sizeof(BOOTSTRAP), \"luabake\", NULL) != 0) {\n");
        } else {
            out.push_str("    if (luaL_loadbuffer(L, BOOTSTRAP, sizeof(BOOTSTRAP), \"luabake\") != 0) {\n");
        }
        out.push_str("        const char *msg = lua_tolstring(L, -1, NULL);\n");
        out.push_str("        if (msg) printf(\"error: %s\\n\", msg);\n");
        out.push_str("        lua_close(L);\n");
        out.push_str("        return 1;\n");
        out.push_str("    }\n");
        out.push_str("    lua_createtable(L, 0, 0);\n");
        for i in 0..sources.len() {
            out.push_str(&format!(
                "    lua_pushlstring(L, (const char *)SRC_{}, sizeof(SRC_{}));\n",
                i, i
            ));
            out.push_str(&format!(
                "    lua_setfield(L, -2, (const char *)KEY_{});\n",
                i
            ));
        }
        if lua55 {
            out.push_str("    if (lua_pcallk(L, 1, -1, 0, 0, NULL) != 0) {\n");
        } else {
            out.push_str("    if (lua_pcall(L, 1, -1, 0) != 0) {\n");
        }
        out.push_str("        const char *msg = lua_tolstring(L, -1, NULL);\n");
        out.push_str("        if (msg) printf(\"error: %s\\n\", msg);\n");
        out.push_str("    }\n");
        out.push_str("    lua_close(L);\n");
        out.push_str("    return 0;\n");
        out.push_str("}\n");

        let outfilename = format!("{}.c", mainlua);
        fs::write(&outfilename, &out).unwrap_or_else(|e| {
            eprintln!("cannot write {}: {}", outfilename, e);
            std::process::exit(1);
        });
        println!("{}", outfilename);

        let cc = env::var("CC").unwrap_or_else(|_| "cc".to_string());
        if cc.is_empty() {
            std::process::exit(0);
        }
        let check = Command::new(&cc).arg("--version").output();
        if check.is_err() || !check.unwrap().status.success() {
            // cc may not support --version (e.g. tcc); try -v? just proceed
        }
        let mut cmd = Command::new(&cc);
        cmd.arg(&outfilename);
        for lib in &libs {
            cmd.arg(lib);
        }
        for o in &other {
            cmd.arg(o);
        }
        cmd.arg("-o").arg(&binname);
        cmd.arg("-lc").arg("-lm").arg("-ldl");
        println!("{:?}", cmd);
        let status = cmd.status().unwrap_or_else(|e| {
            eprintln!("failed to run cc: {}", e);
            std::process::exit(1);
        });
        if status.success() {
            std::process::exit(0);
        } else {
            std::process::exit(1);
        }
    }

    let main_mod = dotpath_noext(mainlua);
    let bootstrap_lua = format!(
        "local args = {{...}}\nlocal lua_bundle = args[1]\n\n\
local function load_string(str, name)\n\
    if _VERSION == \"Lua 5.1\" then\n\
        return loadstring(str, name)\n\
    else\n\
        return load(str, name)\n\
    end\n\
end\n\n\
local function lua_loader(name)\n\
    local separator = package.config:sub(1, 1)\n\
    name = name:gsub(separator, \".\")\n\
    local mod = lua_bundle[name] or lua_bundle[name .. \".init\"]\n\
    if mod then\n\
        if type(mod) == \"string\" then\n\
            local chunk, errstr = load_string(mod, name)\n\
            if chunk then\n\
                return chunk\n\
            else\n\
                error(\n\
                    (\"error loading module '%s' from rustatic bundle:\\n\\t%s\"):format(name, errstr),\n\
                    0\n\
                )\n\
            end\n\
        elseif type(mod) == \"function\" then\n\
            return mod\n\
        end\n\
    else\n\
        return (\"\\n\\tno module '%s' in rustatic bundle\"):format(name)\n\
    end\n\
end\n\
table.insert(package.loaders or package.searchers, 2, lua_loader)\n\n\
local unpack = unpack or table.unpack\n\n\
local func = lua_loader(\"{main}\")\n\
if type(func) == \"function\" then\n\
    func(unpack(arg))\n\
else\n\
    error(func, 0)\n\
end\n",
        main = main_mod
    );

    let main_basename = Path::new(mainlua)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();
    let binname = output.clone().unwrap_or_else(|| main_basename.clone());

    let mut out = String::new();
    out.push_str("// Generated by rustatic. Do not edit.\n");
    out.push_str("#![no_std]\n");
    out.push_str("#![no_main]\n");
    out.push_str("#![allow(dead_code, non_camel_case_types, non_snake_case)]\n\n");
    out.push_str("use core::ffi::{c_char, c_int, c_void};\n");
    out.push_str("use core::panic::PanicInfo;\n\n");
    out.push_str("#[panic_handler]\n");
    out.push_str("fn panic(_info: &PanicInfo) -> ! { loop {} }\n\n");
    out.push_str("#[no_mangle]\n");
    out.push_str("pub extern \"C\" fn rust_eh_personality() {}\n\n");
    out.push_str("type lua_State = c_void;\n\n");
    out.push_str("extern \"C\" {\n");
    out.push_str("    fn luaL_newstate() -> *mut lua_State;\n");
    if lua55 {
        out.push_str("    fn luaL_openselectedlibs(L: *mut lua_State, load: c_int, preload: c_int);\n");
        out.push_str("    fn luaL_loadbufferx(L: *mut lua_State, buff: *const u8, sz: usize, name: *const c_char, mode: *const c_char) -> c_int;\n");
        out.push_str("    fn lua_pcallk(L: *mut lua_State, nargs: c_int, nresults: c_int, errfunc: c_int, ctx: c_int, k: *const c_void) -> c_int;\n");
        out.push_str("    fn lua_setglobal(L: *mut lua_State, name: *const c_char);\n");
    } else {
        out.push_str("    fn luaL_openlibs(L: *mut lua_State);\n");
        out.push_str("    fn luaL_loadbuffer(L: *mut lua_State, buff: *const u8, sz: usize, name: *const c_char) -> c_int;\n");
        out.push_str("    fn lua_pcall(L: *mut lua_State, nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int;\n");
    }
    out.push_str("    fn lua_tolstring(L: *mut lua_State, idx: c_int, len: *mut usize) -> *const c_char;\n");
    out.push_str("    fn lua_close(L: *mut lua_State);\n");
    out.push_str("    fn lua_createtable(L: *mut lua_State, narr: c_int, nrec: c_int);\n");
    out.push_str("    fn lua_pushstring(L: *mut lua_State, s: *const c_char);\n");
    out.push_str("    fn lua_pushlstring(L: *mut lua_State, s: *const u8, l: usize);\n");
    out.push_str("    fn lua_rawseti(L: *mut lua_State, idx: c_int, n: c_int);\n");
    out.push_str("    fn lua_setfield(L: *mut lua_State, idx: c_int, k: *const c_char);\n");
    out.push_str("    fn printf(fmt: *const c_char, ...) -> c_int;\n");
    out.push_str("}\n\n");
    out.push_str("const LUA_MULTRET: c_int = -1;\n");
    out.push_str("const LUA_GLOBALSINDEX: c_int = -10002;\n\n");

    let boot_bytes = bootstrap_lua.as_bytes();
    out.push_str(&format!(
        "static BOOTSTRAP: [u8; {}] = {};\n\n",
        boot_bytes.len(),
        bytes_to_hex_arr(boot_bytes)
    ));

    for (i, (_p, bytes)) in sources.iter().enumerate() {
        out.push_str(&format!(
            "static SRC_{}: [u8; {}] = {};\n",
            i,
            bytes.len(),
            bytes_to_hex_arr(bytes)
        ));
    }
    out.push('\n');

    // static key names for module table fields
    for (i, (p, _)) in sources.iter().enumerate() {
        let modname = dotpath_noext(p);
        let mut key = modname.into_bytes();
        key.push(0);
        out.push_str(&format!(
            "static KEY_{}: [u8; {}] = {};\n",
            i,
            key.len(),
            bytes_to_hex_arr(&key)
        ));
    }
    out.push_str("\n");

    out.push_str("#[no_mangle]\n");
    out.push_str("pub extern \"C\" fn main(argc: c_int, argv: *mut *mut c_char) -> c_int {\n");
    out.push_str("    unsafe {\n");
    out.push_str("        let L = luaL_newstate();\n");
    out.push_str("        if L.is_null() { return 1; }\n");
    if lua55 {
        out.push_str("        luaL_openselectedlibs(L, -1, 0);\n");
    } else {
        out.push_str("        luaL_openlibs(L);\n");
    }
    out.push_str("        lua_createtable(L, argc, 1);\n");
    out.push_str("        let mut i = 0;\n");
    out.push_str("        while i < argc {\n");
    out.push_str("            lua_pushstring(L, *argv.add(i as usize));\n");
    out.push_str("            lua_rawseti(L, -2, i);\n");
    out.push_str("            i += 1;\n");
    out.push_str("        }\n");
    out.push_str("        static ARGKEY: [u8; 4] = *b\"arg\\0\";\n");
    if lua55 {
        out.push_str("        lua_setglobal(L, ARGKEY.as_ptr() as *const c_char);\n");
    } else {
        out.push_str("        lua_setfield(L, LUA_GLOBALSINDEX, ARGKEY.as_ptr() as *const c_char);\n");
    }
    out.push_str("        static BOOTNAME: [u8; 9] = *b\"rustatic\\0\";\n");
    if lua55 {
        out.push_str("        if luaL_loadbufferx(L, BOOTSTRAP.as_ptr(), BOOTSTRAP.len(), BOOTNAME.as_ptr() as *const c_char, core::ptr::null()) != 0 {\n");
    } else {
        out.push_str("        if luaL_loadbuffer(L, BOOTSTRAP.as_ptr(), BOOTSTRAP.len(), BOOTNAME.as_ptr() as *const c_char) != 0 {\n");
    }
    out.push_str("            let msg = lua_tolstring(L, -1, core::ptr::null_mut());\n");
    out.push_str("            if !msg.is_null() { printf(b\"error: %s\\n\\0\".as_ptr() as *const c_char, msg); }\n");
    out.push_str("            lua_close(L);\n");
    out.push_str("            return 1;\n");
    out.push_str("        }\n");
    out.push_str("        lua_createtable(L, 0, 0);\n");
    for i in 0..sources.len() {
        out.push_str(&format!(
            "        lua_pushlstring(L, SRC_{}.as_ptr(), SRC_{}.len());\n",
            i, i
        ));
        out.push_str(&format!(
            "        lua_setfield(L, -2, KEY_{}.as_ptr() as *const c_char);\n",
            i
        ));
    }
    if lua55 {
        out.push_str("        if lua_pcallk(L, 1, LUA_MULTRET, 0, 0, core::ptr::null()) != 0 {\n");
    } else {
        out.push_str("        if lua_pcall(L, 1, LUA_MULTRET, 0) != 0 {\n");
    }
    out.push_str("            let msg = lua_tolstring(L, -1, core::ptr::null_mut());\n");
    out.push_str("            if !msg.is_null() { printf(b\"error: %s\\n\\0\".as_ptr() as *const c_char, msg); }\n");
    out.push_str("        }\n");
    out.push_str("        lua_close(L);\n");
    out.push_str("    }\n");
    out.push_str("    0\n");
    out.push_str("}\n");

    let outfilename = format!("{}.rs", mainlua); // main.lua.rs
    fs::write(&outfilename, &out).unwrap_or_else(|e| {
        eprintln!("cannot write {}: {}", outfilename, e);
        std::process::exit(1);
    });
    println!("{}", outfilename);

    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    if rustc.is_empty() {
        std::process::exit(0);
    }
    let check = Command::new(&rustc).arg("--version").output();
    if check.is_err() || !check.unwrap().status.success() {
        eprintln!("Rust compiler not found.");
        std::process::exit(1);
    }

    let mut cmd = Command::new(&rustc);
    cmd.arg(&outfilename);
    cmd.arg("--crate-name").arg(&main_basename);
    cmd.arg("-C").arg("linker=cc");
    cmd.arg("-C").arg("opt-level=z");
    cmd.arg("-C").arg("lto=fat");
    cmd.arg("-C").arg("codegen-units=1");
    cmd.arg("-C").arg("panic=abort");
    cmd.arg("-C").arg("strip=symbols");
    for lib in &libs {
        cmd.arg("-C").arg(format!("link-arg={}", lib));
    }
    for o in &other {
        cmd.arg("-C").arg(format!("link-arg={}", o));
    }
    cmd.arg("-C").arg("link-arg=-lc");
    cmd.arg("-C").arg("link-arg=-lm");
    cmd.arg("-C").arg("link-arg=-ldl");
    let binary = format!("{}{}", binname, std::env::consts::EXE_SUFFIX);
    cmd.arg("-o").arg(&binary);
    println!("{:?}", cmd);
    let status = cmd.status().unwrap_or_else(|e| {
        eprintln!("failed to run rustc: {}", e);
        std::process::exit(1);
    });
    if status.success() {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}

fn run_checked(prog: &str, args: &[&str]) {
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

fn fetch_lua() {
    let lib = Path::new("vendor/lua-5.5.1/src/liblua.a");
    if lib.exists() {
        println!("lua runtime already present");
        return;
    }
    let _ = fs::create_dir_all("vendor");
    let tarball = "/tmp/lua-5.5.1.tar.gz";
    run_checked("curl", &["-fL", "-o", tarball, "https://www.lua.org/ftp/lua-5.5.1.tar.gz"]);
    let _ = fs::create_dir_all("vendor/lua-5.5.1");
    run_checked("tar", &["-xzf", tarball, "-C", "vendor/lua-5.5.1", "--strip-components=1"]);
    run_checked("make", &["-C", "vendor/lua-5.5.1/src", "liblua.a"]);
    println!("fetched lua");
}

fn fetch_luajit() {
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

fn print_help() {
    println!("luabake 0.1.0");
    println!("usage: luabake [-lang rust|zig|c] [-runtime lua|luajit] [-o output] main.lua [require.lua ...] [lib.a ...] [-flags ...] [--include <lua>] [--fetch lua|luajit]");
    println!();
    println!("options:");
    println!("  -lang, --lang <rust|zig|c>       backend to use (default rust)");
    println!("  -runtime, --runtime <lua|luajit> use vendored runtime library");
    println!("  -o, --output <name>              output binary name");
    println!("  --include, -include <lua>        add an extra lua module");
    println!("  --fetch, -f <lua|luajit>         fetch and build a missing runtime");
    println!("  -h, --help                       show this help");
    println!("  -v, --version                    show version");
}
