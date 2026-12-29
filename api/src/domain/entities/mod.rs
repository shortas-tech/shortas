//! Domain entities for the management API.
//!
//! These are management API's own domain entities.
//! Use shortas-common types only when communicating with underlying APIs.

pub mod api_key;
pub mod audit;
pub mod condition;
pub mod conversion;
pub mod domain;
pub mod error;
pub mod invitation;
pub mod notification;
pub mod notification_event;
pub mod outbox;
pub mod plan;
pub mod route;
pub mod safety;
pub mod subscription;
pub mod user;

// Re-export condition types
pub use condition::{Condition, DateCondition, DefaultOperator, NumericCondition, StringCondition};

// Re-export conversion types
pub use conversion::*;

// Re-export domain types
pub use domain::{CertificateReport, CertificateState,
    Certificate, DnsConfig, DomainVerificationStatus, RouteDomain, UserWorkspace, Workspace,
};

// Re-export error types
pub use error::{ApiError, EntitlementDenial, ErrorCode, OptionExt, Result, ResultExt};

// Re-export route types
pub use route::{
    BlockedReason, ChallengeRouting, ConditionalRouting, DestinationFormat, FileRouting,
    QrSettings, Route, RouteProperties, RouteStatus, RoutingPolicy, RoutingTerminal,
};

// Re-export outbox, plan and user types
pub use api_key::*;
pub use audit::{actions, Actor, AuditEntry, AuditTarget};
pub use outbox::*;
pub use plan::*;
pub use safety::*;
pub use subscription::*;
pub use user::*;

// Re-export invitation and notification types
pub use invitation::{InvitationStatus, WorkspaceInvitation};
pub use notification::{Notification, NotificationStatus};
pub use notification_event::{NotificationEvent, NotificationRecipient};
