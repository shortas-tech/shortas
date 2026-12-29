//! The three servers: starting, killing and watching them.

use std::{
    collections::HashMap,
    fs,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{bail, ensure, Context as _, Result};
use async_nats::jetstream::{
    self, kv,
    stream::{Config, DiscardPolicy, StorageType, Stream},
    Context,
};
use tokio::{process::Command, time::sleep};

pub const NAMES: [&str; 3] = ["n1", "n2", "n3"];
const URLS: [&str; 3] = [
    "nats://127.0.0.1:14221",
    "nats://127.0.0.1:14222",
    "nats://127.0.0.1:14223",
];
const POSITIONS: &str = "positions";

pub async fn command(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .await
        .with_context(|| format!("cannot run {program}"))?;
    ensure!(
        output.status.success(),
        "{program} {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub async fn docker(action: &[&str], names: &[&str]) -> Result<()> {
    let containers: Vec<String> = names.iter().map(|name| format!("nats-trial-{name}")).collect();
    let args: Vec<&str> = action
        .iter()
        .copied()
        .chain(containers.iter().map(String::as_str))
        .collect();
    command("docker", &args).await.map(drop)
}

/// Waits until every server says that its streams have caught up.
pub async fn wait_healthy() -> Result<Duration> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(600) {
        let mut healthy = 0;
        for port in ["18221", "18222", "18223"] {
            let url = format!("http://127.0.0.1:{port}/healthz");
            healthy += command("curl", &["-sf", "-m", "2", &url]).await.is_ok() as usize;
        }
        if healthy == NAMES.len() {
            return Ok(started.elapsed());
        }
        for name in NAMES {
            let state = ["inspect", "-f", "{{.State.Status}}", &format!("nats-trial-{name}")];
            ensure!(
                command("docker", &state).await?.trim() == "running",
                "{name} stopped by itself"
            );
        }
        sleep(Duration::from_millis(250)).await;
    }
    bail!("the servers were not healthy within 10 minutes")
}

pub async fn connect() -> Result<Context> {
    let servers = URLS
        .iter()
        .map(|url| url.parse())
        .collect::<Result<Vec<async_nats::ServerAddr>, _>>()?;
    let client = async_nats::ConnectOptions::new()
        .max_reconnects(None)
        .reconnect_delay_callback(|_| Duration::from_millis(200))
        .retry_on_initial_connect()
        .connect(servers)
        .await?;
    Ok(jetstream::new(client))
}

pub async fn create_stream(js: &Context, name: &str, max_bytes: i64) -> Result<Stream> {
    let stream = js
        .create_stream(Config {
            name: name.into(),
            subjects: vec![name.into()],
            num_replicas: 3,
            storage: StorageType::File,
            max_bytes,
            // Readers keep their own position, so the stream doesn't know what
            // was read, and the oldest go first when it is full.
            discard: DiscardPolicy::Old,
            // The shortest there is. No IDs are sent, so none are remembered.
            duplicate_window: Duration::from_millis(100),
            ..Default::default()
        })
        .await?;
    Ok(stream)
}

/// Where readers keep their positions, with three copies like the streams.
pub async fn positions(js: &Context) -> Result<kv::Store> {
    if let Ok(store) = js.get_key_value(POSITIONS).await {
        return Ok(store);
    }
    let config = kv::Config {
        bucket: POSITIONS.into(),
        history: 1,
        num_replicas: 3,
        ..Default::default()
    };
    Ok(js.create_key_value(config).await?)
}

pub async fn position(store: &kv::Store, stream: &str) -> Result<u64> {
    Ok(match store.get(stream).await? {
        Some(value) => std::str::from_utf8(&value)?.parse()?,
        None => 0,
    })
}

/// The most memory each server used, page cache not counted, and whether
/// one was killed for using too much.
#[derive(Default, Clone)]
pub struct Memory {
    pub peak_mb: HashMap<String, u64>,
    pub killed: bool,
}

/// Looks at the servers' memory five times a second until dropped.
pub struct Watch {
    pub memory: Arc<Mutex<Memory>>,
    task: tokio::task::JoinHandle<()>,
}

impl Watch {
    pub fn start() -> Self {
        let memory = Arc::new(Mutex::new(Memory::default()));
        let seen = memory.clone();
        let task = tokio::spawn(async move {
            loop {
                for name in NAMES {
                    let container = format!("nats-trial-{name}");
                    let Ok(state) = command(
                        "docker",
                        &["inspect", "-f", "{{.State.Pid}} {{.State.OOMKilled}}", &container],
                    )
                    .await
                    else {
                        continue;
                    };
                    let (pid, killed) = state.trim().split_once(' ').unwrap_or_default();
                    let used = anonymous_memory(pid).unwrap_or(0) >> 20;
                    let mut memory = seen.lock().unwrap();
                    memory.killed |= killed == "true";
                    let peak = memory.peak_mb.entry(name.into()).or_default();
                    *peak = used.max(*peak);
                }
                sleep(Duration::from_millis(200)).await;
            }
        });
        Self { memory, task }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn anonymous_memory(pid: &str) -> Option<u64> {
    let group = fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let path = group.lines().find_map(|line| line.strip_prefix("0::"))?;
    let stat = fs::read_to_string(format!("/sys/fs/cgroup{path}/memory.stat")).ok()?;
    stat.lines()
        .find_map(|line| line.strip_prefix("anon "))?
        .trim()
        .parse()
        .ok()
}
