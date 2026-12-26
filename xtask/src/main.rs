//! `cargo web <example>`: builds an example for the browser and serves it.

use std::{
    env, fs,
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, exit},
};

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (Some("web"), Some(example)) = (args.first().map(String::as_str), args.get(1)) else {
        eprintln!("usage: cargo web <example> [--build-only]");
        exit(2);
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits in the workspace");
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let built = Command::new(cargo).current_dir(root).args(["build", "--release", "--target", "wasm32-unknown-unknown", "-p", example]).status()?;
    if !built.success() {
        exit(1);
    }
    let out = root.join("target/web").join(example);
    fs::create_dir_all(&out)?;
    fs::copy(root.join("target/wasm32-unknown-unknown/release").join(format!("{example}.wasm")), out.join("app.wasm"))?;
    for file in ["index.html", "kui.js"] {
        fs::copy(root.join("crates/kui_web/js").join(file), out.join(file))?;
    }
    println!("built {}", out.display());
    if args.iter().any(|a| a == "--build-only") {
        return Ok(());
    }
    let listener = TcpListener::bind(("127.0.0.1", 8933))?;
    println!("open http://localhost:8933/");
    for stream in listener.incoming().flatten() {
        let _ = serve(stream, &out);
    }
    Ok(())
}

fn serve(mut stream: TcpStream, dir: &Path) -> io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    while lines.next().transpose()?.is_some_and(|l| !l.is_empty()) {}
    let path = request.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/");
    let found: Option<(&str, PathBuf)> = match path {
        "/" | "/index.html" => Some(("text/html; charset=utf-8", dir.join("index.html"))),
        "/kui.js" => Some(("text/javascript", dir.join("kui.js"))),
        "/app.wasm" => Some(("application/wasm", dir.join("app.wasm"))),
        _ => None,
    };
    let Some((kind, file)) = found else {
        return stream.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    };
    let body = fs::read(file)?;
    write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\ncache-control: no-cache\r\nconnection: close\r\n\r\n", body.len())?;
    stream.write_all(&body)
}
