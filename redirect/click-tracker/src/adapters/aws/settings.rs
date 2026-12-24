use serde_derive::Deserialize;

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Dynamo {
    pub user_settings_table: String,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct AWS {
    #[serde(default)]
    pub local: bool,
    pub localstack_endpoint: Option<String>,
    pub dynamo: Dynamo,
}
