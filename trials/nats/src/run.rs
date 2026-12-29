//! The tests, one after the other.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use anyhow::{bail, ensure, Result};
use async_nats::jetstream::Context;
use clap::Args;
use tokio::{
    process::{Child, Command},
    time::{sleep, timeout},
};

use crate::{
    publish::{publish, Sent},
    read::{self, Stored},
    servers::{self, docker, Watch, NAMES},
};

/// Clicks a sender may hold while the servers choose a new leader.
const HELD: usize = 200_000;
/// Below NATS's own limit of 10,000 messages waiting per stream.
const FULL_SPEED: usize = 5_000;

#[derive(Args)]
pub struct Options {
    /// Clicks per second.
    #[arg(long, default_value_t = 10_000)]
    rate: u64,
    /// How long to send at that rate while servers and the reader are killed.
    #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u64).range(30..))]
    seconds: u64,
    /// The backlog, in seconds of clicks at that rate.
    #[arg(long, default_value_t = 3_600)]
    backlog: u64,
    /// Leaves the servers and their data in place afterwards.
    #[arg(long)]
    keep: bool,
}

#[derive(Default)]
struct Report {
    failed: bool,
}

impl Report {
    fn check(&mut self, passed: bool, what: impl std::fmt::Display) {
        self.failed |= !passed;
        println!("  {} {what}", if passed { "PASS" } else { "FAIL" });
    }

    fn stored(&mut self, stored: &Stored, count: u64) {
        self.check(
            stored.lost == 0,
            format!("{} of {count} confirmed clicks lost", stored.lost),
        );
        println!(
            "       {} stored twice after a restart, {} sent twice",
            stored.read_twice, stored.sent_twice
        );
    }

    fn memory(&mut self, watch: &Watch) {
        let memory = watch.memory.lock().unwrap().clone();
        let peaks: Vec<String> = NAMES
            .iter()
            .map(|n| format!("{n} {} MB", memory.peak_mb.get(*n).unwrap_or(&0)))
            .collect();
        self.check(
            !memory.killed,
            format!("no server killed for its memory; most used: {}", peaks.join(", ")),
        );
    }
}

fn sent(sent: &mut Sent) {
    println!(
        "       {:.0} clicks/s; confirmed after {} ms (half), {} ms (99%), {} ms (all); at most {} waiting",
        sent.delays.len() as f64 / sent.seconds,
        sent.delay(50),
        sent.delay(99),
        sent.delay(100),
        sent.most_waiting,
    );
    for (reason, count) in &sent.failures {
        println!("       {count} attempts failed: {reason}");
    }
}

fn reader(stream: &str, file: &Path, die: bool) -> Result<Child> {
    let child = Command::new(std::env::current_exe()?)
        .args(["read", stream])
        .arg(file)
        .args(die.then_some("--die"))
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    Ok(child)
}

/// Kills the reader ten times: five times whenever it happens to be, and five
/// times between storing a batch and saving its position.
async fn kill_reader(reading: &mut Child, stream: &str, file: &Path, every: Duration) -> Result<()> {
    for i in 0..5 {
        sleep(every + Duration::from_millis(37 * i)).await;
        // SIGKILL: it can't finish anything.
        reading.kill().await?;
        let mut dying = reader(stream, file, true)?;
        let Ok(status) = timeout(Duration::from_secs(60), dying.wait()).await else {
            bail!("a reader found no clicks to die on; send for longer")
        };
        status?;
        *reading = reader(stream, file, false)?;
    }
    Ok(())
}

/// Waits until the reader's position is `target`, or the end of the stream.
async fn wait_read(js: &Context, stream: &str, target: Option<u64>) -> Result<()> {
    let store = servers::positions(js).await?;
    let started = Instant::now();
    let mut last = (0, Instant::now());
    loop {
        let end = match target {
            Some(target) => target,
            None => js.get_stream(stream).await?.cached_info().state.last_sequence,
        };
        let position = servers::position(&store, stream).await?;
        if position >= end {
            return Ok(());
        }
        if position > last.0 {
            last = (position, Instant::now());
        }
        if last.1.elapsed() > Duration::from_secs(90) {
            bail!("the reader stands at {position} of {end} after {:?}", started.elapsed());
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub async fn run(options: Options) -> Result<()> {
    let gigabytes = options.rate * (options.backlog + options.seconds) * 700 * 2 / 1_000_000_000 + 2;
    std::env::set_var("MAX_FILE_STORE", format!("{gigabytes}GB"));
    let compose = [
        "compose",
        "-f",
        concat!(env!("CARGO_MANIFEST_DIR"), "/docker-compose.yml"),
    ];
    let down = [&compose[..], &["down", "-v", "-t", "5"]].concat();
    servers::command("docker", &down).await?;
    servers::command("docker", &[&compose[..], &["up", "-d"]].concat()).await?;
    let results = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/results"));
    let _ = std::fs::remove_dir_all(&results);
    std::fs::create_dir_all(&results)?;

    let mut report = Report::default();
    let result = tests(&options, &results, gigabytes as i64 * 500_000_000, &mut report).await;
    if result.is_err() {
        for name in NAMES {
            let log = Command::new("docker")
                .args(["logs", "--tail", "2000", &format!("nats-trial-{name}")])
                .output()
                .await?;
            std::fs::write(results.join(format!("{name}.log")), [log.stdout, log.stderr].concat())?;
        }
    }
    if !options.keep {
        servers::command("docker", &down).await?;
    }
    result?;
    ensure!(!report.failed, "the trial failed");
    println!("\nEverything passed.");
    Ok(())
}

async fn tests(options: &Options, results: &Path, max_bytes: i64, report: &mut Report) -> Result<()> {
    servers::wait_healthy().await?;
    let js = servers::connect().await?;
    servers::positions(&js).await?;
    kills(options, &js, &results.join("kills"), max_bytes, report).await?;
    backlog(options, &js, &results.join("backlog"), max_bytes, report).await
}

/// Kills the server that leads the stream, then the reader, again and again.
async fn kills(options: &Options, js: &Context, file: &Path, max_bytes: i64, report: &mut Report) -> Result<()> {
    let count = options.rate * options.seconds;
    println!(
        "\n{} clicks/s for {} s; the leading server and the reader are killed",
        options.rate, options.seconds
    );
    let watch = Watch::start();
    let stream = servers::create_stream(js, "kills", max_bytes).await?;
    let mut reading = reader("kills", file, false)?;
    let sending = tokio::spawn({
        let (js, rate) = (js.clone(), options.rate);
        async move { publish(&js, "kills", 0..count, Some(rate), HELD).await }
    });
    let part = Duration::from_secs(options.seconds) / 6;

    sleep(part).await;
    let leader = stream
        .get_info()
        .await?
        .cluster
        .and_then(|cluster| cluster.leader)
        .unwrap_or_default();
    let Some(leader) = NAMES.into_iter().find(|name| *name == leader) else {
        bail!("no leader")
    };
    docker(&["kill", "-s", "KILL"], &[leader]).await?;
    sleep(part).await;
    docker(&["start"], &[leader]).await?;
    println!(
        "       {leader} was killed, and healthy {:.1} s after its start",
        servers::wait_healthy().await?.as_secs_f64()
    );

    sleep(part).await;
    kill_reader(&mut reading, "kills", file, part / 10).await?;

    let mut done = sending.await??;
    wait_read(js, "kills", None).await?;
    let rate = done.delays.len() as f64 / done.seconds;
    report.check(
        rate > 0.97 * options.rate as f64,
        format!("{rate:.0} of {} clicks/s", options.rate),
    );
    sent(&mut done);
    report.stored(&read::check(file, count)?, count);
    report.memory(&watch);
    Ok(())
}

/// Fills the stream while nobody reads, restarts the servers, and catches up
/// while new clicks arrive.
async fn backlog(options: &Options, js: &Context, file: &Path, max_bytes: i64, report: &mut Report) -> Result<()> {
    let count = options.rate * options.backlog;
    println!("\nA backlog of {count} clicks, sent as fast as possible");
    let watch = Watch::start();
    let stream = servers::create_stream(js, "backlog", max_bytes).await?;
    sent(&mut publish(js, "backlog", 0..count, None, FULL_SPEED).await?);
    let state = stream.get_info().await?.state;
    println!("       {:.1} GB in each server", state.bytes as f64 / 1e9);

    for name in NAMES {
        docker(&["restart"], &[name]).await?;
        println!(
            "       {name} restarted, healthy after {:.1} s",
            servers::wait_healthy().await?.as_secs_f64()
        );
    }
    docker(&["kill", "-s", "KILL"], &NAMES).await?;
    docker(&["start"], &NAMES).await?;
    println!(
        "       all killed together, healthy after {:.1} s",
        servers::wait_healthy().await?.as_secs_f64()
    );
    let kept = stream.get_info().await?.state.messages;
    report.check(
        kept == state.messages,
        format!("{kept} of {} messages still there", state.messages),
    );

    let extra = options.rate * options.seconds / 3;
    let started = Instant::now();
    let mut reading = reader("backlog", file, false)?;
    let arriving = tokio::spawn({
        let (js, rate) = (js.clone(), options.rate);
        async move { publish(&js, "backlog", count..count + extra, Some(rate), HELD).await }
    });
    kill_reader(&mut reading, "backlog", file, Duration::from_millis(300)).await?;
    wait_read(js, "backlog", Some(state.messages)).await?;
    let caught_up = started.elapsed().as_secs_f64();
    let read = servers::position(&servers::positions(js).await?, "backlog").await?;
    println!("       the reader was killed ten times and caught up after {caught_up:.1} s, reading {:.0} clicks/s, while new ones arrived:", read as f64 / caught_up);
    let mut live = arriving.await??;
    wait_read(js, "backlog", None).await?;
    sent(&mut live);
    report.stored(&read::check(file, count + extra)?, count + extra);
    report.memory(&watch);
    Ok(())
}
