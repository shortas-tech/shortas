//! Reading and publishing to event streams reliably, and running a service's
//! tasks. Streams are on NATS, Fluvio or, on AWS, Kinesis.

mod fluvio;
mod kinesis;
pub mod metrics_server;
mod nats;
pub mod producer;
pub mod reader;
pub mod sequence;
pub mod settings;
pub mod supervisor;

pub use producer::Producer;
pub use reader::{run, Counters, Handler, ReaderConfig, Record};
pub use settings::{EventStream, Events, FluvioStream, KinesisStream, NatsStream, Provider, StreamConfig};
pub use supervisor::Tasks;
