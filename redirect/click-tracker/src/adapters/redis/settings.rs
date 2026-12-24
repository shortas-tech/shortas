use serde_derive::Deserialize;

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Redis {
    pub host: String,
    /// Unused: the address contains it.
    #[serde(default)]
    pub password: String,
}
