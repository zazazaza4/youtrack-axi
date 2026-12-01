use reqwest::blocking::{Client, Response};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::config::Config;
use crate::error::AppError;

pub struct YtClient {
    http: Client,
    config: Config,
}

impl YtClient {
    pub fn new(config: Config) -> Self {
        Self {
            http: Client::new(),
            config,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        fields: &str,
        params: &[(&str, &str)],
    ) -> Result<T, AppError> {
        let mut url = Url::parse(&format!("{}/api{path}", self.config.url))
            .map_err(|e| AppError::runtime(format!("invalid URL: {e}"), None))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("fields", fields);
            for (k, v) in params {
                pairs.append_pair(k, v);
            }
        }

        let res = self
            .http
            .get(url)
            .bearer_auth(&self.config.token)
            .header("Accept", "application/json")
            .send()
            .map_err(|e| AppError::runtime(format!("request failed: {e}"), None))?;

        handle_response(res, path)
    }

    pub fn post<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &B,
        fields: Option<&str>,
    ) -> Result<T, AppError> {
        let mut url = Url::parse(&format!("{}/api{path}", self.config.url))
            .map_err(|e| AppError::runtime(format!("invalid URL: {e}"), None))?;
        if let Some(f) = fields {
            url.query_pairs_mut().append_pair("fields", f);
        }

        let res = self
            .http
            .post(url)
            .bearer_auth(&self.config.token)
            .header("Accept", "application/json")
            .json(body)
            .send()
            .map_err(|e| AppError::runtime(format!("request failed: {e}"), None))?;

        handle_response(res, path)
    }
}

fn handle_response<T: DeserializeOwned>(res: Response, path: &str) -> Result<T, AppError> {
    let status = res.status();
    if status.is_success() {
        return res
            .json::<T>()
            .map_err(|e| AppError::runtime(format!("failed to parse API response: {e}"), None));
    }

    let code = status.as_u16();
    if code == 401 || code == 403 {
        return Err(AppError::runtime(
            "authentication failed — check your token",
            Some("Run `youtrack-axi setup` to reconfigure"),
        ));
    }

    if code == 404 {
        return Err(AppError::NotFound(path.to_owned()));
    }

    let message = res
        .json::<Value>()
        .ok()
        .and_then(|v| {
            v.get("error_description")
                .or_else(|| v.get("error"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| format!("HTTP {code}"));

    Err(AppError::runtime(message, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mockito::Server;
    use serde_json::json;

    #[test]
    fn get_sends_auth_and_params() {
        let mut server = Server::new();
        let mock = server
            .mock("GET", "/api/issues/TW-1")
            .match_header("authorization", "Bearer perm:abc")
            .match_query(mockito::Matcher::UrlEncoded("fields".into(), "id,summary".into()))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"id":"TW-1"}"#)
            .create();

        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:abc".into(),
            default_project: None,
        });
        let val: Value = client.get("/issues/TW-1", "id,summary", &[]).unwrap();
        assert_eq!(val["id"], "TW-1");
        mock.assert();
    }

    #[test]
    fn returns_not_found_on_404() {
        let mut server = Server::new();
        let _mock = server
            .mock("GET", "/api/issues/NOPE-1")
            .match_query(mockito::Matcher::Any)
            .with_status(404)
            .with_body(r#"{"error":"Not Found"}"#)
            .create();

        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:abc".into(),
            default_project: None,
        });
        let err = client.get::<Value>("/issues/NOPE-1", "id", &[]).unwrap_err();
        assert_eq!(err, AppError::NotFound("/issues/NOPE-1".into()));
    }

    #[test]
    fn returns_auth_error_on_401() {
        let mut server = Server::new();
        let _mock = server
            .mock("GET", "/api/issues")
            .match_query(mockito::Matcher::Any)
            .with_status(401)
            .with_body(r#"{"error_description":"Invalid token"}"#)
            .create();

        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:bad".into(),
            default_project: None,
        });
        let err = client.get::<Value>("/issues", "id", &[]).unwrap_err();
        assert!(err.format_toon().contains("authentication failed"));
    }

    #[test]
    fn post_sends_json_body_and_fields() {
        let mut server = Server::new();
        let mock = server
            .mock("POST", "/api/issues")
            .match_header("authorization", "Bearer perm:abc")
            .match_query(mockito::Matcher::UrlEncoded("fields".into(), "id,summary".into()))
            .match_body(mockito::Matcher::Json(json!({"summary": "Test"})))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"id":"TW-1","summary":"Test"}"#)
            .create();

        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:abc".into(),
            default_project: None,
        });
        let val: Value = client
            .post("/issues", &json!({"summary": "Test"}), Some("id,summary"))
            .unwrap();
        assert_eq!(val["id"], "TW-1");
        mock.assert();
    }
}
