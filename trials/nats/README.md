# NATS trial

Decides whether NATS JetStream replaces Fluvio, as described in the change [`replicated-click-stream`](../../openspec/changes/replicated-click-stream/proposal.md). Nothing here is part of the product.

It starts three NATS servers on one computer, each with 2 GB of memory, sends numbered 600-byte clicks, and compares what the reader stored with what NATS confirmed.

1. **Kills:** clicks at a fixed rate. The server that leads the stream is killed and started again, then the reader is killed ten times. Five of those happen between storing a batch and saving its position, the worst moment.
2. **Backlog:** the stream is filled as fast as possible with nobody reading. Each server is restarted, then all are killed together. The reader catches up while new clicks arrive and is killed ten times again.

`--seconds` must be at least 30, so that clicks are left for every reader that is killed. It fails if a confirmed click is lost, the rate isn't reached, or a server is killed for its memory.

## Run it

Needs Docker, Rust, `curl` and Linux.

```bash
cd trials/nats
cargo run --release -- run                                         # on the AX42
cargo run --release -- run --rate 10000 --seconds 36 --backlog 150 # short, about 90 seconds
```

The full run needs about 70 GB of disk and takes roughly half an hour. The servers and their data are removed afterwards, unless you add `--keep`. The servers can only be reached from the same computer, on ports 14221 to 14223, 16221 to 16223 and 18221 to 18223.

## Results

Short version on a development computer (20 threads, NVMe disk), 2026-12-29, NATS 2.15.4. **This doesn't decide anything:** only the full run on an AX42 does.

| | |
|---|---|
| Clicks lost | 0 of 1,980,000 in each run |
| Stored twice | 10,000 in each run: one batch of 1,000 for each reader stopped at the worst moment |
| Confirmed at 10,000 clicks/s | Half within 1 ms |
| No confirmations after the leading server was killed | 5 to 9 seconds, in six runs |
| Clicks held by the sender meanwhile | 45,000 to 83,000 at 10,000 clicks/s |
| Highest rate | 116,000 to 183,000 clicks/s |
| Reading a backlog | about 230,000 clicks/s |
| All servers killed together with 1 GB each | Healthy after 6 to 8 seconds, nothing lost |
| Most memory used by a server | 282 MB |

## What it means for the design

- **Click Router must hold clicks for at least 10 seconds,** 100,000 clicks or about 60 MB at this rate, while the servers choose a new leader. Clicks it holds are lost if it is killed in that time.
- **A click is sent again with growing pauses.** At a fixed short pause, the waiting clicks made hundreds of thousands of failed attempts.
- **Readers save their own position after storing a batch,** in a key-value bucket with three copies, and read on from there. NATS can also remember it, but confirming a whole batch at once would confirm clicks that a killed reader never stored.
- **The stream doesn't know what was read,** so it drops the oldest clicks when it is full. An alert must come before that.

## Not tested

- **Power loss.** Clicks are written to disk every second, so killing NATS loses nothing that the computer still has in memory. Three servers without power at the same moment can lose about a second of clicks. This needs three real servers.
- **A second reader taking over** from the first. The design has to add it.
- **How much the databases slow down.** On the AX42, run it once with them under load.
