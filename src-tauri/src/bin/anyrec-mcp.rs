//! Console MCP server: `anyrec-mcp.exe` speaks the Model Context Protocol on stdin/stdout and exposes AnyRec's tool registry.
fn main() {
    anyrec_lib::run_mcp()
}
