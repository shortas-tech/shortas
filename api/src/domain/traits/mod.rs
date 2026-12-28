//! Domain traits (ports) for dependency inversion.

pub mod admin_repository;
pub mod api_key_repository;
pub mod billing_provider;
pub mod certificate_repository;
pub mod click_counter;
pub mod conversion_repository;
pub mod domain_repository;
pub mod invitation_repository;
pub mod notification_repository;
pub mod outbox_repository;
pub mod plan_repository;
pub mod route_repository;
pub mod route_safety_repository;
pub mod subscription_repository;
pub mod terms_repository;
pub mod user_repository;
pub mod workspace_repository;

pub use admin_repository::*;
pub use api_key_repository::*;
pub use billing_provider::*;
pub use certificate_repository::*;
pub use click_counter::*;
pub use conversion_repository::*;
pub use domain_repository::*;
pub use invitation_repository::*;
pub use notification_repository::*;
pub use outbox_repository::*;
pub use plan_repository::*;
pub use route_repository::*;
pub use route_safety_repository::*;
pub use subscription_repository::*;
pub use terms_repository::*;
pub use user_repository::*;
pub use workspace_repository::*;
