pub fn print_help() {
    println!("luabake 0.1.0");
    println!("usage: luabake [-lang rust|zig|c] [-runtime lua|luajit] [-o output] [-kind exe|obj|so|a] main.lua [require.lua ...] [lib.a ...] [-flags ...] [--include <lua>] [--cmod <name>] [--fetch lua|luajit] [--lfetch <library>]");
    println!();
    println!("options:");
    println!("  -lang, --lang <rust|zig|c>       backend to use (default rust)");
    println!("  -runtime, --runtime <lua|luajit> use vendored runtime library");
    println!("  -o, --output <name>              output file name");
    println!("  -kind, --kind <exe|obj|so|a>    output kind (default exe; inferred from -o ext)");
    println!("  --include, -include <lua|glob>  add an extra lua module (glob supported)");
    println!("  -dwu, --dwu                     disable unused-include warnings");
    println!("  --cmod, -cmod <name>            register a C module opener (luaopen_<name>)");
    println!("  --fetch, -f <lua|luajit>         fetch and build a missing runtime");
    println!("  --lfetch, -lfetch <library>      fetch a library package into vendor/libs");
    println!("  -h, --help                       show this help");
    println!("  -v, --version                    show version");
    println!();
    println!("notes:");
    println!("  --lfetch downloads the package into vendor/libs, compiles its C files");
    println!("  with the Lua headers, and archives vendor/libs/lib<name>.a.");
    println!("  It prints system deps and link libs; pass system libs with --library or flags.");
    println!("  Libraries in vendor/libs are linked and registered automatically.");
    println!("  Use --runtime lua with Lua 5.5 headers, or --runtime luajit with LuaJIT.");
}
