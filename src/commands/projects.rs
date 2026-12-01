use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::YtClient;
use crate::error::AppError;
use crate::toon::{toon_empty, Toon};
use crate::utils::{format_json, get_field_value, issue_id, CustomField};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtLeader {
    login: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtProject {
    id: String,
    name: String,
    short_name: String,
    description: Option<String>,
    leader: Option<YtLeader>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtProjectIssue {
    id: String,
    id_readable: Option<String>,
    summary: String,
    #[serde(default)]
    custom_fields: Vec<CustomField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtFieldType {
    value_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtFieldInfo {
    name: String,
    field_type: Option<YtFieldType>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtCustomField {
    id: String,
    field: YtFieldInfo,
    #[serde(default)]
    is_public: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YtBundleValue {
    name: String,
    #[serde(default)]
    archived: bool,
}

pub fn list_projects(client: &YtClient, json: bool) -> Result<String, AppError> {
    let raw: Value = client.get("/admin/projects", "id,name,shortName", &[("$top", "100")])?;
    if json {
        return format_json(&raw);
    }

    let projects: Vec<YtProject> = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse projects: {e}"), None))?;

    if projects.is_empty() {
        return Ok(toon_empty("projects", "0 projects accessible"));
    }

    let rows: Vec<HashMap<&str, String>> = projects
        .iter()
        .map(|p| HashMap::from([("shortName", p.short_name.clone()), ("name", p.name.clone())]))
        .collect();

    let mut t = Toon::new();
    t.array("projects", &["shortName", "name"], &rows, None).help(&[
        "Run `youtrack-axi project get <shortName>` for project details".to_owned(),
        "Run `youtrack-axi project issues <shortName>` to list issues".to_owned(),
    ]);
    Ok(t.build())
}

pub fn get_project(client: &YtClient, id: &str, json: bool) -> Result<String, AppError> {
    let path = format!("/admin/projects/{id}");
    let raw: Value = match client.get(&path, "id,name,shortName,description,leader(login)", &[]) {
        Ok(v) => v,
        Err(AppError::NotFound(_)) => {
            return Err(AppError::runtime(format!("project {id} not found"), None))
        }
        Err(e) => return Err(e),
    };

    if json {
        return format_json(&raw);
    }

    let project: YtProject = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse project: {e}"), None))?;

    let mut t = Toon::new();
    t.scalar("id", &project.short_name)
        .scalar("name", &project.name)
        .scalar(
            "leader",
            project.leader.as_ref().map(|l| l.login.as_str()).unwrap_or(""),
        );
    if let Some(desc) = &project.description {
        if !desc.is_empty() {
            t.scalar("description", desc);
        }
    }
    t.blank().help(&[
        format!(
            "Run `youtrack-axi project issues {}` to list issues",
            project.short_name
        ),
        format!(
            "Run `youtrack-axi project fields {}` to see custom fields",
            project.short_name
        ),
    ]);
    Ok(t.build())
}

pub fn get_project_by_name(client: &YtClient, name: &str, json: bool) -> Result<String, AppError> {
    let projects: Vec<YtProject> =
        client.get("/admin/projects", "id,name,shortName", &[("$top", "100")])?;
    let lower = name.to_lowercase();
    let matched = projects
        .into_iter()
        .find(|p| p.name.to_lowercase() == lower || p.short_name.to_lowercase() == lower)
        .ok_or_else(|| {
            AppError::runtime(
                format!("project \"{name}\" not found"),
                Some("Run `youtrack-axi project list` to see all projects"),
            )
        })?;
    get_project(client, &matched.id, json)
}

pub fn get_project_issues(client: &YtClient, id: &str, json: bool) -> Result<String, AppError> {
    let query = format!("project: {id} #Unresolved");
    let raw: Value = client.get(
        "/issues",
        "id,idReadable,summary,customFields(name,value(name))",
        &[("query", &query), ("$top", "50")],
    )?;

    if json {
        return format_json(&raw);
    }

    let issues: Vec<YtProjectIssue> = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse issues: {e}"), None))?;

    if issues.is_empty() {
        return Ok(toon_empty("issues", &format!("0 open issues in project {id}")));
    }

    let rows: Vec<HashMap<&str, String>> = issues
        .iter()
        .map(|i| {
            HashMap::from([
                ("id", issue_id(&i.id, i.id_readable.as_deref()).to_owned()),
                ("summary", i.summary.clone()),
                ("state", get_field_value(&i.custom_fields, "State")),
            ])
        })
        .collect();

    let mut t = Toon::new();
    t.array("issues", &["id", "summary", "state"], &rows, None)
        .help(&["Run `youtrack-axi issue get <id>` for full details".to_owned()]);
    Ok(t.build())
}

pub fn get_project_fields(client: &YtClient, id: &str, json: bool) -> Result<String, AppError> {
    let path = format!("/admin/projects/{id}/customFields");
    let raw: Value = client.get(
        &path,
        "id,field(name,fieldType(valueType)),isPublic",
        &[("$top", "-1")],
    )?;

    if json {
        return format_json(&raw);
    }

    let fields: Vec<YtCustomField> = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse custom fields: {e}"), None))?;

    if fields.is_empty() {
        return Ok(toon_empty("fields", &format!("0 custom fields in project {id}")));
    }

    let rows: Vec<HashMap<&str, String>> = fields
        .iter()
        .map(|f| {
            HashMap::from([
                ("name", f.field.name.clone()),
                (
                    "type",
                    f.field
                        .field_type
                        .as_ref()
                        .map(|ft| ft.value_type.clone())
                        .unwrap_or_default(),
                ),
                ("public", f.is_public.to_string()),
            ])
        })
        .collect();

    let mut t = Toon::new();
    t.array("fields", &["name", "type", "public"], &rows, None)
        .help(&[format!(
            "Run `youtrack-axi project field-values {id} <field>` to see valid values"
        )]);
    Ok(t.build())
}

pub fn get_field_values(
    client: &YtClient,
    project_id: &str,
    field_name: &str,
    include_archived: bool,
    json: bool,
) -> Result<String, AppError> {
    let fields_path = format!("/admin/projects/{project_id}/customFields");
    let fields: Vec<YtCustomField> = client.get(&fields_path, "id,field(name)", &[("$top", "-1")])?;
    let matched = fields
        .into_iter()
        .find(|f| f.field.name.eq_ignore_ascii_case(field_name))
        .ok_or_else(|| {
            AppError::runtime(
                format!("field \"{field_name}\" not found in project {project_id}"),
                Some(&format!(
                    "Run `youtrack-axi project fields {project_id}` to see available fields"
                )),
            )
        })?;

    let values_path = format!(
        "/admin/projects/{project_id}/customFields/{}/bundle/values",
        matched.id
    );
    let all_values: Vec<YtBundleValue> =
        client.get(&values_path, "name,archived", &[("$top", "-1")])?;

    let values: Vec<YtBundleValue> = if include_archived {
        all_values
    } else {
        all_values.into_iter().filter(|v| !v.archived).collect()
    };

    if json {
        return format_json(&values);
    }

    if values.is_empty() {
        return Ok(toon_empty(
            "values",
            &format!("0 values for field \"{field_name}\""),
        ));
    }

    let rows: Vec<HashMap<&str, String>> = values
        .into_iter()
        .map(|v| HashMap::from([("name", v.name)]))
        .collect();

    let mut t = Toon::new();
    t.array("values", &["name"], &rows, None);
    Ok(t.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use mockito::{Matcher, Server};

    #[test]
    fn field_values_excludes_archived_by_default() {
        let mut server = Server::new();
        let _m_fields = server
            .mock("GET", "/api/admin/projects/TW/customFields")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(r#"[{"id":"cf-1","field":{"name":"Sprint"}}]"#)
            .create();
        let _m_vals = server
            .mock("GET", "/api/admin/projects/TW/customFields/cf-1/bundle/values")
            .match_query(Matcher::AllOf(vec![
                Matcher::UrlEncoded("fields".into(), "name,archived".into()),
                Matcher::UrlEncoded("$top".into(), "-1".into()),
            ]))
            .with_status(200)
            .with_body(r#"[{"name":"Sprint 2022","archived":true},{"name":"Sprint 2026","archived":false}]"#)
            .create();

        let client = YtClient::new(Config {
            url: server.url(),
            token: "perm:abc".into(),
            default_project: None,
        });

        let active = get_field_values(&client, "TW", "Sprint", false, false).unwrap();
        assert!(active.contains("Sprint 2026"));
        assert!(!active.contains("Sprint 2022"));

        let all = get_field_values(&client, "TW", "Sprint", true, false).unwrap();
        assert!(all.contains("Sprint 2022"));
        assert!(all.contains("Sprint 2026"));
    }
}
