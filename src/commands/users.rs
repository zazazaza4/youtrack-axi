use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::YtClient;
use crate::error::AppError;
use crate::toon::{toon_empty, Toon};
use crate::utils::format_json;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtUser {
    id: String,
    login: String,
    full_name: String,
    email: Option<String>,
}

pub fn get_current_user(client: &YtClient, json: bool) -> Result<String, AppError> {
    let raw: Value = client.get("/users/me", "id,login,fullName,email", &[])?;
    if json {
        return format_json(&raw);
    }
    let user: YtUser = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse user: {e}"), None))?;

    let mut t = Toon::new();
    t.scalar("login", &user.login)
        .scalar("fullName", &user.full_name)
        .scalar("email", user.email.as_deref().unwrap_or(""));
    Ok(t.build())
}

pub fn get_user(client: &YtClient, id: &str, json: bool) -> Result<String, AppError> {
    let path = format!("/users/{id}");
    let raw: Value = match client.get(&path, "id,login,fullName,email", &[]) {
        Ok(v) => v,
        Err(AppError::NotFound(_)) => {
            return Err(AppError::runtime(format!("user {id} not found"), None))
        }
        Err(e) => return Err(e),
    };
    if json {
        return format_json(&raw);
    }
    let user: YtUser = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse user: {e}"), None))?;

    let mut t = Toon::new();
    t.scalar("login", &user.login)
        .scalar("fullName", &user.full_name)
        .scalar("email", user.email.as_deref().unwrap_or(""));
    Ok(t.build())
}

pub fn get_user_by_login(client: &YtClient, login: &str, json: bool) -> Result<String, AppError> {
    let users: Vec<YtUser> = client.get(
        "/users",
        "id,login,fullName,email",
        &[("query", login), ("$top", "10")],
    )?;
    let matched = users
        .into_iter()
        .find(|u| u.login.eq_ignore_ascii_case(login))
        .ok_or_else(|| {
            AppError::runtime(
                format!("user with login \"{login}\" not found"),
                Some("Run `youtrack-axi user search <query>` to search"),
            )
        })?;
    if json {
        return format_json(&matched);
    }
    let mut t = Toon::new();
    t.scalar("login", &matched.login)
        .scalar("fullName", &matched.full_name)
        .scalar("email", matched.email.as_deref().unwrap_or(""));
    Ok(t.build())
}

pub fn search_users(client: &YtClient, query: &str, json: bool) -> Result<String, AppError> {
    let raw: Value = client.get(
        "/users",
        "id,login,fullName",
        &[("query", query), ("$top", "20")],
    )?;
    if json {
        return format_json(&raw);
    }
    let users: Vec<YtUser> = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse users: {e}"), None))?;

    if users.is_empty() {
        return Ok(toon_empty("users", &format!("0 users matching \"{query}\"")));
    }

    let rows: Vec<HashMap<&str, String>> = users
        .into_iter()
        .map(|u| HashMap::from([("login", u.login), ("fullName", u.full_name)]))
        .collect();

    let mut t = Toon::new();
    t.array("users", &["login", "fullName"], &rows, None);
    Ok(t.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use mockito::{Matcher, Server};

    #[test]
    fn gets_current_user() {
        let mut server = Server::new();
        let _m = server
            .mock("GET", "/api/users/me")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(r#"{"id":"u1","login":"alice","fullName":"Alice Smith","email":"a@b.com"}"#)
            .create();
        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:abc".into(),
            default_project: None,
        });
        let out = get_current_user(&client, false).unwrap();
        assert!(out.contains("login: alice"));
        assert!(out.contains("fullName: Alice Smith"));
    }
}
