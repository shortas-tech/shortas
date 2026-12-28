//! Managing API keys, mounted under a workspace. For signed-in users: keys
//! themselves only work at `/public/v1`.

use salvo::prelude::*;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::application::dto::{ApiKeyDto, ApiKeyWithSecretDto, CreateApiKeyDto, RotateApiKeyDto};
use crate::application::services::ApiKeyService;
use crate::domain::entities::{ApiError, ApiKey, Result};
use crate::presentation::middleware::{
    render_created, render_error, render_no_content, render_success, DepotExt, UserExt,
};

use super::cors_preflight;

pub fn api_keys_controller() -> Router {
    Router::with_path("api-keys").get(list_api_keys).post(create_api_key).options(cors_preflight).push(
        Router::with_path("{key_id}")
            .delete(revoke_api_key)
            .options(cors_preflight)
            .push(Router::with_path("rotate").post(rotate_api_key).options(cors_preflight)),
    )
}

struct Context<'a> {
    service: &'a ApiKeyService,
    user_id: String,
    workspace_id: Uuid,
}

fn context<'a>(req: &Request, depot: &'a Depot) -> Result<Context<'a>> {
    Ok(Context {
        service: &depot.app_state().map_err(|e| ApiError::internal(e.to_string()))?.api_key_service,
        user_id: depot.user_id().map_err(|e| ApiError::unauthorized(e.to_string()))?,
        workspace_id: req.param::<Uuid>("workspace_id").ok_or_else(|| ApiError::validation("Invalid workspace ID"))?,
    })
}

fn key_id(req: &Request) -> String {
    req.param("key_id").unwrap_or_default()
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T> {
    req.parse_json().await.map_err(|e| ApiError::validation(e.to_string()))
}

fn with_secret((details, key): (ApiKey, String)) -> ApiKeyWithSecretDto {
    ApiKeyWithSecretDto { key, details: details.into() }
}

/// List a workspace's API keys.
#[endpoint(
    operation_id = "list_api_keys",
    summary = "List API keys",
    description = "All keys of the workspace for its Owner and Admins, their own for Members. Never with the secret.",
    tags("API keys"),
    parameters(("workspace_id" = String, Path, description = "Workspace ID")),
    responses((status_code = 200, description = "Keys, newest first", body = Vec<ApiKeyDto>))
)]
pub async fn list_api_keys(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let c = context(req, depot)?;
        c.service.list(c.workspace_id, &c.user_id).await
    };
    match result.await {
        Ok(keys) => render_success(res, keys.into_iter().map(ApiKeyDto::from).collect::<Vec<_>>()),
        Err(e) => render_error(res, e),
    }
}

/// Create an API key.
#[endpoint(
    operation_id = "create_api_key",
    summary = "Create API key",
    description = "The full key is returned only in this response. Members can only create read-only keys.",
    tags("API keys"),
    parameters(("workspace_id" = String, Path, description = "Workspace ID")),
    request_body(content = CreateApiKeyDto, description = "Name, permission and expiry"),
    responses(
        (status_code = 201, description = "Created", body = ApiKeyWithSecretDto),
        (status_code = 402, description = "The Owner's plan has no API access"),
        (status_code = 409, description = "Too many keys")
    )
)]
pub async fn create_api_key(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let dto: CreateApiKeyDto = body(req).await?;
        let c = context(req, depot)?;
        c.service.create(c.workspace_id, &c.user_id, dto.into()).await
    };
    match result.await {
        Ok(created) => render_created(res, with_secret(created)),
        Err(e) => render_error(res, e),
    }
}

/// Rotate an API key.
#[endpoint(
    operation_id = "rotate_api_key",
    summary = "Rotate API key",
    description = "Issue a new secret, returned only in this response. For the key's creator only.",
    tags("API keys"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("key_id" = String, Path, description = "Key ID")
    ),
    request_body(content = RotateApiKeyDto, description = "Whether the old secret stops now"),
    responses(
        (status_code = 200, description = "Rotated", body = ApiKeyWithSecretDto),
        (status_code = 403, description = "Someone else created the key")
    )
)]
pub async fn rotate_api_key(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let dto: RotateApiKeyDto = body(req).await?;
        let c = context(req, depot)?;
        c.service.rotate(c.workspace_id, &key_id(req), &c.user_id, !dto.stop_old_now).await
    };
    match result.await {
        Ok(rotated) => render_success(res, with_secret(rotated)),
        Err(e) => render_error(res, e),
    }
}

/// Revoke an API key.
#[endpoint(
    operation_id = "revoke_api_key",
    summary = "Revoke API key",
    description = "For the key's creator, and the Owner and Admins of the workspace. It stops at once.",
    tags("API keys"),
    parameters(
        ("workspace_id" = String, Path, description = "Workspace ID"),
        ("key_id" = String, Path, description = "Key ID")
    ),
    responses((status_code = 204, description = "Revoked"))
)]
pub async fn revoke_api_key(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let result = async {
        let c = context(req, depot)?;
        c.service.revoke(c.workspace_id, &key_id(req), &c.user_id).await
    };
    match result.await {
        Ok(()) => render_no_content(res),
        Err(e) => render_error(res, e),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use wiremock::MockServer;

    use crate::domain::entities::Workspace;
    use crate::presentation::mcp::test_world::{as_user, Answered, Api, World, ME};

    /// Requests of the dashboard about one workspace's keys.
    struct Keys<'a> {
        api: &'a Api,
        workspace: &'a Workspace,
    }

    impl Keys<'_> {
        async fn send(&self, method: &str, path: &str, user: &str, body: Option<Value>) -> Answered {
            let path = format!("/api/v1/workspaces/{}/api-keys{path}", self.workspace.id);
            self.api.send(method, &path, &as_user(user), body).await
        }
        async fn create(&self, user: &str, body: Value) -> Answered {
            self.send("POST", "", user, Some(body)).await
        }
        async fn list(&self, user: &str) -> Vec<Value> {
            self.send("GET", "", user, None).await.expect(200).as_array().unwrap().clone()
        }
        async fn rotate(&self, user: &str, id: &str, stop_old_now: bool) -> Answered {
            self.send("POST", &format!("/{id}/rotate"), user, Some(json!({ "stop_old_now": stop_old_now }))).await
        }
        async fn revoke(&self, user: &str, id: &str) -> Answered {
            self.send("DELETE", &format!("/{id}"), user, None).await
        }
        async fn works(&self, key: &str) -> bool {
            self.api.get("/public/v1/routes", key).await.status == 200
        }
    }

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn set_role(world: &World, role: Option<&'static str>) {
        *world.team_role.lock().unwrap() = role;
    }

    #[tokio::test]
    async fn an_admin_creates_a_key_that_works_at_once_and_is_shown_once() {
        let world = World::default();
        set_role(&world, Some("Admin"));
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        let created = keys.create(ME, json!({ "name": "Newsletter", "can_write": true })).await.expect(201);
        let full = text(&created["key"]);
        assert!(keys.works(full).await);
        assert_eq!((&created["can_write"], &created["expires_at"]), (&json!(true), &Value::Null));

        let listed = keys.list(ME).await;
        assert_eq!(listed.len(), 1);
        assert_eq!((&listed[0]["name"], &listed[0]["prefix"]), (&json!("Newsletter"), &created["prefix"]));
        assert!(full.starts_with(text(&listed[0]["prefix"])));
        assert!(listed[0]["last_used_at"].is_string());
        assert!(listed[0].get("key").is_none() && !listed[0].to_string().contains(full.rsplit('_').next().unwrap()));
    }

    #[tokio::test]
    async fn read_only_without_expiry_is_the_default_and_bad_input_is_refused() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.personal };
        let created = keys.create(ME, json!({ "name": "a" })).await.expect(201);
        assert_eq!((&created["can_write"], &created["expires_at"]), (&json!(false), &Value::Null));
        for bad in [json!({ "name": " " }), json!({ "name": "a", "expires_at": "2020-01-01T00:00:00Z" }), json!({})] {
            keys.create(ME, bad).await.refused(400, "VALIDATION_ERROR");
        }
        assert_eq!(keys.list(ME).await.len(), 1);
        for _ in 0..9 {
            keys.create(ME, json!({ "name": "a" })).await.expect(201);
        }
        let body = keys.create(ME, json!({ "name": "a" })).await.refused(409, "CONFLICT");
        assert!(text(&body["message"]).contains("10"));
    }

    #[tokio::test]
    async fn members_create_read_only_keys_and_see_only_their_own() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        keys.create(ME, json!({ "name": "w", "can_write": true })).await.refused(403, "FORBIDDEN");
        assert!(world.keys.0.lock().unwrap().is_empty());
        let mine = keys.create(ME, json!({ "name": "mine" })).await.expect(201);
        let theirs = keys.create("boss", json!({ "name": "theirs", "can_write": true })).await.expect(201);

        let names = |list: Vec<Value>| list.iter().map(|k| text(&k["name"]).to_string()).collect::<Vec<_>>();
        assert_eq!(names(keys.list(ME).await), ["mine"]);
        let all = keys.list("boss").await;
        assert!(all.iter().any(|k| k["name"] == "mine" && k["user_id"] == ME && k["creator_name"] == ME));
        assert_eq!(all.len(), 2);

        // Someone else's key is not found for a Member.
        keys.revoke(ME, text(&theirs["id"])).await.refused(404, "NOT_FOUND");
        keys.rotate(ME, text(&theirs["id"]), true).await.refused(404, "NOT_FOUND");
        assert!(keys.works(text(&theirs["key"])).await);
        keys.revoke(ME, text(&mine["id"])).await.expect(204);
        assert!(!keys.works(text(&mine["key"])).await);
    }

    #[tokio::test]
    async fn outsiders_find_nothing() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        let id = text(&keys.create("boss", json!({ "name": "k" })).await.expect(201)["id"]).to_string();
        keys.create("stranger", json!({ "name": "x" })).await.refused(404, "NOT_FOUND");
        keys.send("GET", "", "stranger", None).await.refused(404, "NOT_FOUND");
        keys.rotate("stranger", &id, true).await.refused(404, "NOT_FOUND");
        keys.revoke("stranger", &id).await.refused(404, "NOT_FOUND");
        // Nor does the ID work through a workspace of their own.
        Keys { api: &api, workspace: &world.other }.revoke("stranger", &id).await.refused(404, "NOT_FOUND");
        assert_eq!(world.keys.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn only_the_creator_rotates_and_chooses_when_the_old_key_stops() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        let created = keys.create(ME, json!({ "name": "k" })).await.expect(201);
        let (id, first) = (text(&created["id"]), text(&created["key"]));
        keys.rotate("boss", id, true).await.refused(403, "FORBIDDEN");
        assert!(keys.works(first).await);

        let rotated = keys.rotate(ME, id, false).await.expect(200);
        let second = text(&rotated["key"]);
        assert!(rotated["previous_works_until"].is_string() && rotated["name"] == "k" && rotated["id"] == id);
        assert!(keys.works(first).await && keys.works(second).await);

        let rotated = keys.rotate(ME, id, true).await.expect(200);
        assert_eq!(rotated["previous_works_until"], Value::Null);
        assert!(!keys.works(first).await && !keys.works(second).await && keys.works(text(&rotated["key"])).await);
        // The choice has to be made.
        keys.send("POST", &format!("/{id}/rotate"), ME, Some(json!({}))).await.refused(400, "VALIDATION_ERROR");
    }

    #[tokio::test]
    async fn owner_and_admins_revoke_anyones_key() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        let mine = keys.create(ME, json!({ "name": "k" })).await.expect(201);
        keys.revoke("boss", text(&mine["id"])).await.expect(204);
        assert!(!keys.works(text(&mine["key"])).await);
        let theirs = keys.create("boss", json!({ "name": "k" })).await.expect(201);
        set_role(&world, Some("Admin"));
        keys.revoke(ME, text(&theirs["id"])).await.expect(204);
        assert!(!keys.works(text(&theirs["key"])).await);
    }

    #[tokio::test]
    async fn creating_and_rotating_need_the_owners_plan_but_cleaning_up_does_not() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let keys = Keys { api: &api, workspace: &world.team };
        // My plan has no API access, the Owner's has.
        world.without_api.lock().unwrap().insert(ME);
        let created = keys.create(ME, json!({ "name": "k" })).await.expect(201);
        assert!(keys.works(text(&created["key"])).await);

        world.without_api.lock().unwrap().insert("boss");
        let body = keys.create(ME, json!({ "name": "x" })).await.refused(402, "UPGRADE_REQUIRED");
        assert_eq!(body["entitlement"]["key"], "api");
        keys.rotate(ME, text(&created["id"]), true).await.refused(402, "UPGRADE_REQUIRED");
        assert_eq!(keys.list(ME).await.len(), 1);
        keys.revoke(ME, text(&created["id"])).await.expect(204);
    }

    #[tokio::test]
    async fn a_key_cannot_manage_keys() {
        let world = World::default();
        let api = world.api(&MockServer::start().await).await;
        let (stored, key) = world.key(ME, &world.personal, true);
        let path = format!("/api/v1/workspaces/{}/api-keys", world.personal.id);
        let one = format!("{path}/{}", stored.id);
        api.send("POST", &path, &key, Some(json!({ "name": "x" }))).await.refused(401, "UNAUTHORIZED");
        api.get(&path, &key).await.refused(401, "UNAUTHORIZED");
        api.send("POST", &format!("{one}/rotate"), &key, Some(json!({ "stop_old_now": true }))).await.refused(401, "UNAUTHORIZED");
        api.send("DELETE", &one, &key, None).await.refused(401, "UNAUTHORIZED");
        assert_eq!(world.keys.0.lock().unwrap().len(), 1);
    }
}
