//! Reading and publishing to event streams reliably, and running a service's
//! tasks. Streams are Fluvio topics or, on AWS, Kinesis streams.

mod fluvio;
pub mod kinesis;
pub mod metrics_server;
pub mod reader;
pub mod sequence;
pub mod settings;
pub mod supervisor;

pub use kinesis::producer::KinesisProducer;
pub use reader::{run, Counters, Handler, ReaderConfig, Record};
pub use settings::{EventStream, FluvioStream, KinesisStream, Provider, StreamConfig};
pub use supervisor::Tasks;
