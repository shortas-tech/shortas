pub mod aws;
#[cfg(feature = "types")]
pub mod condition;
#[cfg(feature = "types")]
pub mod domain;
#[cfg(feature = "types")]
pub mod error;
#[cfg(feature = "types")]
pub mod route;
#[cfg(feature = "server")]
pub mod server;
pub mod shutdown;

#[cfg(feature = "types")]
pub use condition::*;
#[cfg(feature = "types")]
pub use domain::*;
#[cfg(feature = "types")]
pub use error::*;
#[cfg(feature = "types")]
pub use route::*;

/// Chooses the cryptography behind TLS connections. Several are compiled in,
/// so RabbitMQ and Redis clients panic when connecting over TLS unless one is
/// chosen. Call it first in `main`; further calls change nothing.
pub fn install_crypto_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}
