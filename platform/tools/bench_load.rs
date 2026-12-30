//! Load for a running server, from the standard library alone. Every viewer sends the lines of a
//! script in order, a given number of times, and a number of kept connections share the viewers
//! out. The work is the same on every run and for every server, so what two servers spent on it can
//! be compared. `platform/tools/bench_server.py` starts the server, runs this and adds what it spent.
//!
//! Arguments: address, connections, first round, rounds, tokens file, script file, step. A step
//! other than 0 is one line of a script sent by itself: it rolls its own numbers and holds what the
//! whole round holds. A line of the
//! script is `name method path [body]`. `{n}` is a number of its own, `{pick:a|b|c}` one of the
//! words, and `{hold:a|b|c}` one of the words that stays the same for the whole round, as the film
//! a viewer is watching does. One line of JSON comes out per name, and one for all.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Result, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

struct Ask {
    name: String,
    method: String,
    path: String,
    body: Option<String>,
}

#[derive(Default)]
struct Seen {
    micros: Vec<u32>,
    bytes: u64,
    failed: BTreeMap<u16, u64>,
}

/// Small, fast and the same on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % below.max(1)
    }
}

fn read_asks(text: &str) -> Vec<Ask> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.splitn(4, ' ');
            Some(Ask {
                name: words.next()?.to_owned(),
                method: words.next()?.to_owned(),
                path: words.next()?.to_owned(),
                body: words.next().map(str::to_owned),
            })
        })
        .collect()
}

/// Fill the marks of a template in. `held` rolls the same in every line of one round.
fn fill(text: &str, dice: &mut Dice, held: u64) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(start) = ["{n}", "{pick:", "{hold:"]
        .iter()
        .filter_map(|mark| rest.find(mark))
        .min()
    {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('}').unwrap_or(rest.len() - 1);
        match rest[..end].split_once(':') {
            Some((mark, words)) => {
                let choices: Vec<&str> = words.split('|').collect();
                let many = choices.len() as u64;
                let at = if mark == "{hold" {
                    Dice(held).roll(many)
                } else {
                    dice.roll(many)
                };
                out.push_str(choices[usize::try_from(at).unwrap_or(0)]);
            }
            None => out.push_str(&dice.roll(u64::MAX).to_string()),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// One answer: its status and the bytes of its body.
fn answer(from: &mut BufReader<TcpStream>, scrap: &mut Vec<u8>) -> Result<(u16, u64)> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        return Err(Error::from(ErrorKind::UnexpectedEof));
    }
    let status = line
        .split(' ')
        .nth(1)
        .and_then(|word| word.parse().ok())
        .ok_or_else(|| Error::from(ErrorKind::InvalidData))?;
    let (mut length, mut chunked) = (0usize, false);
    loop {
        line.clear();
        from.read_line(&mut line)?;
        let field = line.trim_end().to_ascii_lowercase();
        if field.is_empty() {
            break;
        }
        if let Some(value) = field.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        chunked |= field.starts_with("transfer-encoding:") && field.contains("chunked");
    }
    let mut total = 0;
    loop {
        if chunked {
            line.clear();
            from.read_line(&mut line)?;
            length = usize::from_str_radix(line.trim(), 16)
                .map_err(|_| Error::from(ErrorKind::InvalidData))?;
        }
        let tail = if chunked { 2 } else { 0 };
        scrap.resize(length + tail, 0);
        from.read_exact(scrap)?;
        total += length as u64;
        if !chunked || length == 0 {
            return Ok((status, total));
        }
    }
}

struct Work<'a> {
    address: &'a str,
    first: u64,
    rounds: u64,
    step: u64,
    tokens: &'a [String],
    script: &'a [Ask],
    /// The next evening to hand out: one viewer going through the script once.
    next: AtomicU64,
}

fn worker(work: &Work<'_>) -> Result<BTreeMap<String, Seen>> {
    let stream = TcpStream::connect(work.address)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut line = BufReader::with_capacity(64 * 1024, stream);
    let mut scrap = Vec::new();
    let mut seen: BTreeMap<String, Seen> = BTreeMap::new();
    let viewers = work.tokens.len() as u64;
    loop {
        let evening = work.next.fetch_add(1, Ordering::Relaxed);
        if evening >= viewers * work.rounds {
            return Ok(seen);
        }
        // One evening of a viewer is never handed out before the one ahead of it: a round holds
        // every viewer once, and there are far more viewers than connections.
        let viewer = evening % viewers;
        let number = (work.first + evening / viewers) * viewers + viewer + 1;
        let mut dice = Dice(number.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let held = dice.roll(u64::MAX) | 1;
        if work.step > 0 {
            dice = Dice((number ^ (work.step << 40)).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        }
        let token = &work.tokens[usize::try_from(viewer).unwrap_or(0)];
        for ask in work.script {
            let path = fill(&ask.path, &mut dice, held);
            let body = ask.body.as_deref().map(|body| fill(body, &mut dice, held));
            let kind = if body.is_some() {
                "application/json"
            } else {
                "application/x-protobuf"
            };
            let mut request = format!(
                "{} {path} HTTP/1.1\r\nhost: bench\r\napi-version: 2026-11-05\r\n\
                 client-class: web\r\naccept: {kind}\r\naccept-encoding: br, gzip\r\n\
                 x-bench-address: 10.{}.{}.{}\r\nauthorization: Bearer {token}\r\n",
                ask.method,
                dice.roll(255),
                dice.roll(255),
                dice.roll(255),
            );
            if let Some(body) = &body {
                request.push_str(&format!(
                    "content-type: application/json\r\ncontent-length: {}\r\n",
                    body.len()
                ));
            }
            request.push_str("\r\n");
            request.push_str(body.as_deref().unwrap_or_default());
            let started = Instant::now();
            line.get_mut().write_all(request.as_bytes())?;
            let (status, bytes) = answer(&mut line, &mut scrap)?;
            let took = started.elapsed();
            let entry = seen.entry(ask.name.clone()).or_default();
            entry
                .micros
                .push(u32::try_from(took.as_micros()).unwrap_or(u32::MAX));
            entry.bytes += bytes;
            if status != 200 {
                *entry.failed.entry(status).or_default() += 1;
            }
        }
    }
}

fn line_of(name: &str, seen: &mut Seen, seconds: f64) -> String {
    seen.micros.sort_unstable();
    let count = seen.micros.len().max(1);
    let at = |share: f64| {
        let place = ((count as f64 * share) as usize).min(count - 1);
        seen.micros.get(place).copied().unwrap_or(0)
    };
    let failed: Vec<String> = seen
        .failed
        .iter()
        .map(|(status, times)| format!("\"{status}\":{times}"))
        .collect();
    format!(
        "{{\"name\":\"{name}\",\"count\":{},\"per_second\":{:.1},\"p50_us\":{},\"p95_us\":{},\
         \"p99_us\":{},\"bytes\":{},\"failed\":{{{}}}}}",
        seen.micros.len(),
        seen.micros.len() as f64 / seconds,
        at(0.50),
        at(0.95),
        at(0.99),
        seen.bytes / count as u64,
        failed.join(",")
    )
}

fn main() -> Result<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [address, connections, first, rounds, tokens, script, step] = words.as_slice() else {
        return Err(Error::other(
            "use: load address connections first-round rounds tokens-file script-file step",
        ));
    };
    let connections: u64 = connections.parse().map_err(Error::other)?;
    let tokens: Vec<String> = std::fs::read_to_string(tokens)?
        .lines()
        .map(str::to_owned)
        .collect();
    let script = read_asks(&std::fs::read_to_string(script)?);
    let work = Work {
        address,
        first: first.parse().map_err(Error::other)?,
        rounds: rounds.parse().map_err(Error::other)?,
        step: step.parse().map_err(Error::other)?,
        tokens: &tokens,
        script: &script,
        next: AtomicU64::new(0),
    };
    let started = Instant::now();
    let mut all: BTreeMap<String, Seen> = BTreeMap::new();
    std::thread::scope(|scope| -> Result<()> {
        let work = &work;
        let workers: Vec<_> = (0..connections)
            .map(|_| scope.spawn(move || worker(work)))
            .collect();
        for one in workers {
            let found = one
                .join()
                .map_err(|_| Error::other("a connection stopped"))??;
            for (name, part) in found {
                let whole = all.entry(name).or_default();
                whole.micros.extend(part.micros);
                whole.bytes += part.bytes;
                for (status, times) in part.failed {
                    *whole.failed.entry(status).or_default() += times;
                }
            }
        }
        Ok(())
    })?;
    let took = started.elapsed().as_secs_f64();
    let mut out = std::io::stdout().lock();
    let mut every = Seen::default();
    for (name, seen) in &mut all {
        writeln!(out, "{}", line_of(name, seen, took))?;
        every.micros.extend(&seen.micros);
        every.bytes += seen.bytes;
        for (status, times) in &seen.failed {
            *every.failed.entry(*status).or_default() += times;
        }
    }
    writeln!(out, "{}", line_of("all", &mut every, took))
}
