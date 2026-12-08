//! The telorama MCP server binary: JSON-RPC 2.0 over stdio, one
//! message per line, delegating every message to the library.

use std::io::{BufRead, Write};

fn write_line(stdout: &mut impl Write, line: &str) -> bool {
    writeln!(stdout, "{line}").is_ok() && stdout.flush().is_ok()
}

fn main() {
    if let Some(arg) = std::env::args().nth(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "telorama-mcp {} — OpenTelemetry visualization MCP stdio server",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            "-V" | "--version" => {
                println!("telorama-mcp {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            _ => {}
        }
    }
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    let mut buf: Vec<u8> = Vec::new();
    const MAX_BUF_CAPACITY: usize = 64 * 1024;
    loop {
        buf.clear();
        if buf.capacity() > MAX_BUF_CAPACITY {
            buf.shrink_to(MAX_BUF_CAPACITY);
        }
        match stdin.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        // A line that is not valid UTF-8 cannot be a JSON-RPC
        // message. It earns a parse error and the server keeps
        // serving, rather than exiting in silence (INV-88).
        let line = match std::str::from_utf8(&buf) {
            Ok(s) => s,
            Err(_) => {
                let response = "{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32700,\"message\":\"parse error: the line is not valid UTF-8\"}}";
                if !write_line(&mut stdout, response) {
                    break;
                }
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = telorama_mcp::handle_message(line)
            && !write_line(&mut stdout, &response)
        {
            break;
        }
    }
}
