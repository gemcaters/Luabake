pub fn print_help() {
    println!("luabake 0.1.0");
    println!("usage: luabake [-lang rust|zig|c] [-runtime lua|luajit] [-o output] main.lua [require.lua ...] [lib.a ...] [-flags ...] [--include <lua>] [--cmod <name>] [--fetch lua|luajit] [--lfetch <library>]");
    println!();
    println!("options:");
    println!("  -lang, --lang <rust|zig|c>       backend to use (default rust)");
    println!("  -runtime, --runtime <lua|luajit> use vendored runtime library");
    println!("  -o, --output <name>              output binary name");
    println!("  --include, -include <lua>        add an extra lua module");
    println!("  --cmod, -cmod <name>            register a C module opener (luaopen_<name>)");
    println!("  --fetch, -f <lua|luajit>         fetch and build a missing runtime");
    println!("  --lfetch, -lfetch <library>      fetch a library package into vendor/libs");
    println!("  -h, --help                       show this help");
    println!("  -v, --version                    show version");
}

