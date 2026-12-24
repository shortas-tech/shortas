use serde_derive::Deserialize;
#[derive(Default, Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Dynamo {
    pub encryption_table: String,
    pub routes_table: String,
    #[serde(default)]
    pub hostname_mappings_table: String,
    pub user_settings_table: String,
    #[serde(default)]
    pub conversions_table: String,
    #[serde(default)]
    pub challenges_table: String,
}
