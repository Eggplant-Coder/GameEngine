#![forbid(unsafe_code)]
use std::io::{self, BufRead, Write};
fn json_lines() -> io::Result<()> {
    let mut session = sim_core::Session::default();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        out.write_all(&session.request(line.as_bytes()))?;
        out.write_all(b"\n")?;
        out.flush()?;
    }
    Ok(())
}
fn main() -> io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("json") => json_lines(),
        Some("audit") => {
            let mut args = std::env::args().skip(2);
            let threads = args.next().and_then(|v| v.parse().ok()).unwrap_or(4);
            let files: Vec<_> = args.collect();
            let result = sim_host::audit::files(threads, &files).map_err(io::Error::other)?;
            println!("{result}");
            if result["results"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x.get("error").is_some())
            {
                return Err(io::Error::other("replay verification failed"));
            }
            Ok(())
        }
        Some("pipe") => sim_host::wire::serve(
            std::env::args()
                .nth(2)
                .and_then(|v| v.parse().ok())
                .unwrap_or(12),
        ),
        Some("bench") => {
            let mut args = std::env::args().skip(2);
            let n = args.next().and_then(|v| v.parse().ok()).unwrap_or(20);
            let threads = args.next().and_then(|v| v.parse().ok()).unwrap_or(4);
            let seconds = args.next().and_then(|v| v.parse().ok()).unwrap_or(30);
            let map = if args.next().as_deref() == Some("rift") {
                sim_core::MapKind::Rift
            } else {
                sim_core::MapKind::Fixture
            };
            println!(
                "{}",
                sim_host::bench(n, threads, seconds, map).map_err(io::Error::other)?
            );
            Ok(())
        }
        _ => {
            eprintln!(
                "Usage: sim-host pipe [threads] | json | audit [threads] FILE... | bench [worlds] [threads] [seconds] [rift]"
            );
            Ok(())
        }
    }
}
