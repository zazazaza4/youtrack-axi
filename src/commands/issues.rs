use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::YtClient;
use crate::error::AppError;
use crate::toon::{toon_empty, Toon};
use crate::utils::{
    extract_field_value, extract_field_values, format_date, format_json, get_field_value,
    is_internal_id, issue_id, issue_url, resolve_text_input, CustomField,
};

const DESCRIPTION_TRUNCATE: usize = 800;
const LINKS_PREVIEW_LIMIT: usize = 10;

const ISSUE_BASE_FIELDS: &str = "id,idReadable,summary,description,created,updated,resolved,customFields(name,value(name,text,login,fullName,presentation)),tags(name),links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable,summary))";
const ISSUE_FIELDS: &str = "id,idReadable,summary,description,created,updated,resolved,customFields(name,value(name,text,login,fullName,presentation)),tags(name),links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable,summary)),comments($count)";
const ISSUE_FIELDS_WITH_COMMENTS: &str = "id,idReadable,summary,description,created,updated,resolved,customFields(name,value(name,text,login,fullName,presentation)),tags(name),links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable,summary)),comments(id,text,created,author(login,fullName))";
const LIST_FIELDS: &str = "id,idReadable,summary";
const DETAILED_FIELDS: &str =
    "id,idReadable,summary,customFields(name,value(name,text,login,fullName)),created,updated,resolved";
const FROM_ISSUE_FIELDS: &str = "id,idReadable,project(id,shortName),customFields(name,value(name,text,login,fullName)),tags(id,name),links(direction,linkType(name,sourceToTarget,targetToSource),issues(id,idReadable))";

const STANDARD_DISPLAY_FIELDS: &[&str] =
    &["Type", "State", "Priority", "Assignee", "Sprint", "Swimlane"];
const COPYABLE_FROM_FIELDS: &[&str] = &["Type", "Priority", "Severity", "Source", "Swimlane"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtTag {
    id: Option<String>,
    name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtLinkedIssue {
    id: String,
    id_readable: Option<String>,
    summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtLinkType {
    name: Option<String>,
    source_to_target: Option<String>,
    target_to_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtIssueLink {
    direction: Option<String>,
    link_type: Option<YtLinkType>,
    #[serde(default)]
    issues: Vec<YtLinkedIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtProjectRef {
    id: String,
    short_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtIssue {
    id: String,
    id_readable: Option<String>,
    #[serde(default)]
    summary: String,
    description: Option<String>,
    created: Option<i64>,
    updated: Option<i64>,
    resolved: Option<i64>,
    project: Option<YtProjectRef>,
    #[serde(default)]
    custom_fields: Vec<CustomField>,
    #[serde(default)]
    tags: Vec<YtTag>,
    #[serde(default)]
    links: Vec<YtIssueLink>,
    #[serde(default)]
    comments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtCreatedIssue {
    id: String,
    id_readable: Option<String>,
    summary: String,
}

fn to_issue_ref(id: &str) -> Value {
    if is_internal_id(id) {
        json!({ "id": id })
    } else {
        json!({ "idReadable": id })
    }
}

fn format_link_relation(link: &YtIssueLink) -> String {
    let Some(lt) = &link.link_type else {
        return "relates to".to_owned();
    };
    let pick = match link.direction.as_deref() {
        Some("INWARD") => lt.target_to_source.as_deref().or(lt.name.as_deref()),
        Some("OUTWARD") | _ => lt.source_to_target.as_deref().or(lt.name.as_deref()),
    };
    pick.unwrap_or("relates to").to_owned()
}

fn flatten_links(links: &[YtIssueLink]) -> Vec<HashMap<&'static str, String>> {
    let mut rows = Vec::new();
    for link in links {
        if link.issues.is_empty() {
            continue;
        }
        let relation = format_link_relation(link);
        for linked in &link.issues {
            rows.push(HashMap::from([
                ("relation", relation.clone()),
                ("id", issue_id(&linked.id, linked.id_readable.as_deref()).to_owned()),
                ("summary", linked.summary.clone().unwrap_or_default()),
            ]));
        }
    }
    rows
}

fn find_parent_issue_id(links: &[YtIssueLink]) -> Option<String> {
    for link in links {
        if link.issues.is_empty() {
            continue;
        }
        let is_inward = link.direction.as_deref() == Some("INWARD");
        let is_subtask = link.link_type.as_ref().is_some_and(|lt| {
            lt.target_to_source
                .as_deref()
                .is_some_and(|s| s.to_lowercase().contains("subtask"))
                || lt
                    .name
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case("subtask"))
        });
        if is_inward && is_subtask {
            if let Some(parent) = link.issues.first() {
                return Some(issue_id(&parent.id, parent.id_readable.as_deref()).to_owned());
            }
        }
    }
    None
}

pub fn resolve_project_id(client: &YtClient, project: &str) -> Result<String, AppError> {
    if is_internal_id(project) {
        return Ok(project.to_owned());
    }
    let path = format!("/admin/projects/{project}");
    match client.get::<Value>(&path, "id", &[]) {
        Ok(v) => v
            .get("id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| {
                AppError::runtime(
                    format!("project \"{project}\" not found"),
                    Some("Run `youtrack-axi project list` to see all projects"),
                )
            }),
        Err(AppError::NotFound(_)) => Err(AppError::runtime(
            format!("project \"{project}\" not found"),
            Some("Run `youtrack-axi project list` to see all projects"),
        )),
        Err(e) => Err(e),
    }
}

#[derive(Debug, Default)]
pub struct GetIssueOpts {
    pub full: bool,
    pub comments: bool,
    pub links: bool,
    pub all_fields: bool,
    pub json: bool,
}

pub fn get_issue(client: &YtClient, id: &str, opts: &GetIssueOpts) -> Result<String, AppError> {
    let _ = ISSUE_BASE_FIELDS;
    let fields = if opts.comments {
        ISSUE_FIELDS_WITH_COMMENTS
    } else {
        ISSUE_FIELDS
    };
    let path = format!("/issues/{id}");
    let raw: Value = match client.get(&path, fields, &[]) {
        Ok(v) => v,
        Err(AppError::NotFound(_)) => return Err(AppError::runtime(format!("issue {id} not found"), None)),
        Err(e) => return Err(e),
    };

    if opts.json {
        return format_json(&raw);
    }

    let issue: YtIssue = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse issue: {e}"), None))?;

    let readable_id = issue_id(&issue.id, issue.id_readable.as_deref());
    let desc = issue.description.as_deref().unwrap_or("");
    let desc_chars: usize = desc.chars().count();
    let truncated = !opts.full && desc_chars > DESCRIPTION_TRUNCATE;
    let desc_display = if truncated {
        let prefix: String = desc.chars().take(DESCRIPTION_TRUNCATE).collect();
        format!("{prefix}...")
    } else {
        desc.to_owned()
    };

    let mut t = Toon::new();
    t.scalar("id", readable_id)
        .scalar("url", issue_url(client.config(), readable_id))
        .scalar("summary", &issue.summary);

    let issue_type = get_field_value(&issue.custom_fields, "Type");
    if !issue_type.is_empty() {
        t.scalar("type", &issue_type);
    }

    let assignee = get_field_value(&issue.custom_fields, "Assignee");
    t.scalar("state", get_field_value(&issue.custom_fields, "State"))
        .scalar("priority", get_field_value(&issue.custom_fields, "Priority"))
        .scalar("assignee", if assignee.is_empty() { "<unassigned>" } else { &assignee });

    let sprint = get_field_value(&issue.custom_fields, "Sprint");
    if !sprint.is_empty() {
        t.scalar("sprint", &sprint);
    }

    let swimlane = get_field_value(&issue.custom_fields, "Swimlane");
    if !swimlane.is_empty() {
        t.scalar("swimlane", &swimlane);
    }

    if !issue.tags.is_empty() {
        let tag_str = issue
            .tags
            .iter()
            .map(|tag| tag.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        t.scalar("tags", tag_str);
    }

    if opts.all_fields {
        for cf in &issue.custom_fields {
            if STANDARD_DISPLAY_FIELDS.contains(&cf.name.as_str()) {
                continue;
            }
            let val = extract_field_value(&cf.value);
            if !val.is_empty() {
                t.scalar(&cf.name, val);
            }
        }
    }

    t.scalar("created", format_date(issue.created))
        .scalar("updated", format_date(issue.updated));

    if !desc.is_empty() {
        t.scalar("description", &desc_display);
        if truncated {
            t.scalar("  ...", format!("(truncated, {desc_chars} chars total)"));
        }
    }

    let mut hints = Vec::new();
    if truncated {
        hints.push(format!(
            "Run `youtrack-axi issue get {readable_id} --full` to see complete description"
        ));
    }

    let flat_links = flatten_links(&issue.links);
    if !flat_links.is_empty() {
        let show_all = opts.links || flat_links.len() <= LINKS_PREVIEW_LIMIT;
        let slice = if show_all {
            &flat_links[..]
        } else {
            &flat_links[..LINKS_PREVIEW_LIMIT]
        };
        t.blank()
            .array("links", &["relation", "id", "summary"], slice, Some(flat_links.len()));
        if !show_all {
            hints.push(format!(
                "Run `youtrack-axi issue get {readable_id} --links` to see all {} links",
                flat_links.len()
            ));
        }
    }

    if opts.comments {
        if let Some(arr) = issue.comments.as_array() {
            if arr.is_empty() {
                t.scalar("comments", 0);
            } else {
                let rows: Vec<HashMap<&str, String>> = arr
                    .iter()
                    .map(|c| {
                        let author = c
                            .get("author")
                            .and_then(|a| {
                                a.get("login")
                                    .or_else(|| a.get("fullName"))
                                    .and_then(Value::as_str)
                            })
                            .unwrap_or("")
                            .to_owned();
                        let created = format_date(c.get("created").and_then(Value::as_i64));
                        let text = c
                            .get("text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .replace("\r\n", "\\n")
                            .replace('\n', "\\n");
                        HashMap::from([("author", author), ("created", created), ("text", text)])
                    })
                    .collect();
                t.blank().array("comments", &["author", "created", "text"], &rows, None);
            }
        } else {
            t.scalar("comments", 0);
        }
    } else {
        let count = issue
            .comments
            .as_array()
            .map(Vec::len)
            .or_else(|| {
                issue
                    .comments
                    .get("$count")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize)
            })
            .unwrap_or(0);
        t.scalar("comments", count);
        if count > 0 {
            hints.push(format!(
                "Run `youtrack-axi issue get {readable_id} --comments` to see comments"
            ));
        }
    }

    if !hints.is_empty() {
        t.blank().help(&hints);
    }

    Ok(t.build())
}

pub fn search_issues(
    client: &YtClient,
    query: &str,
    detailed: bool,
    json: bool,
) -> Result<String, AppError> {
    let fields = if detailed { DETAILED_FIELDS } else { LIST_FIELDS };
    let top = if detailed { "30" } else { "100" };

    let raw: Value = client.get("/issues", fields, &[("query", query), ("$top", top)])?;
    if json {
        return format_json(&raw);
    }

    let results: Vec<YtIssue> = serde_json::from_value(raw)
        .map_err(|e| AppError::runtime(format!("failed to parse issues: {e}"), None))?;

    if results.is_empty() {
        return Ok(toon_empty("issues", &format!("0 issues matching \"{query}\"")));
    }

    let mut t = Toon::new();
    if detailed {
        let rows: Vec<HashMap<&str, String>> = results
            .iter()
            .map(|i| {
                let assignee = get_field_value(&i.custom_fields, "Assignee");
                HashMap::from([
                    ("id", issue_id(&i.id, i.id_readable.as_deref()).to_owned()),
                    ("summary", i.summary.clone()),
                    ("state", get_field_value(&i.custom_fields, "State")),
                    (
                        "assignee",
                        if assignee.is_empty() {
                            "<unassigned>".to_owned()
                        } else {
                            assignee
                        },
                    ),
                    ("updated", format_date(i.updated)),
                ])
            })
            .collect();
        t.array("issues", &["id", "summary", "state", "assignee", "updated"], &rows, None);
    } else {
        let rows: Vec<HashMap<&str, String>> = results
            .iter()
            .map(|i| {
                HashMap::from([
                    ("id", issue_id(&i.id, i.id_readable.as_deref()).to_owned()),
                    ("summary", i.summary.clone()),
                ])
            })
            .collect();
        t.array("issues", &["id", "summary"], &rows, None);
    }

    t.help(&["Run `youtrack-axi issue get <id>` for full details".to_owned()]);
    Ok(t.build())
}

#[derive(Debug, Default)]
pub struct CreateIssueOpts {
    pub project: Option<String>,
    pub summary: String,
    pub description: Option<String>,
    pub description_file: Option<String>,
    pub issue_type: Option<String>,
    pub priority: Option<String>,
    pub assignee: Option<String>,
    pub sprint: Option<String>,
    pub swimlane: Option<String>,
    pub tags: Vec<String>,
    pub parent: Option<String>,
    pub command: Option<String>,
    pub from: Option<String>,
    pub json: bool,
}

fn resolve_tag_id(client: &YtClient, tag_name: &str) -> Result<String, AppError> {
    let existing: Vec<YtTag> =
        client.get("/tags", "id,name", &[("query", tag_name), ("$top", "50")])?;
    if let Some(id) = existing
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(tag_name))
        .and_then(|t| t.id)
    {
        return Ok(id);
    }

    let created: YtTag = client.post("/tags", &json!({ "name": tag_name }), Some("id,name"))?;
    created
        .id
        .ok_or_else(|| AppError::runtime(format!("failed to resolve tag \"{tag_name}\""), None))
}

fn build_command_parts(
    issue_type: Option<&str>,
    priority: Option<&str>,
    assignee: Option<&str>,
    sprint: Option<&str>,
    swimlane: Option<&str>,
    extra_fields: &[(String, String)],
    parent: Option<&str>,
    command: Option<&str>,
) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(v) = issue_type {
        parts.push(format!("Type {{{v}}}"));
    }
    if let Some(v) = priority {
        parts.push(format!("Priority {{{v}}}"));
    }
    if let Some(v) = assignee {
        if v.chars().any(char::is_whitespace) {
            parts.push(format!("Assignee {{{v}}}"));
        } else {
            parts.push(format!("Assignee {v}"));
        }
    }
    if let Some(v) = sprint {
        parts.push(format!("Sprint {{{v}}}"));
    }
    if let Some(v) = swimlane {
        parts.push(format!("Swimlane {{{v}}}"));
    }
    for (name, val) in extra_fields {
        parts.push(format!("{name} {{{val}}}"));
    }

    if let Some(p) = parent {
        parts.push(format!("subtask of {p}"));
    }
    if let Some(cmd) = command {
        parts.push(cmd.to_owned());
    }
    parts
}

pub fn create_issue(client: &YtClient, opts: &CreateIssueOpts) -> Result<String, AppError> {
    let ref_issue = if let Some(from_id) = &opts.from {
        let path = format!("/issues/{from_id}");
        match client.get::<YtIssue>(&path, FROM_ISSUE_FIELDS, &[]) {
            Ok(issue) => Some(issue),
            Err(AppError::NotFound(_)) => {
                return Err(AppError::runtime(
                    format!("reference issue {from_id} not found"),
                    None,
                ))
            }
            Err(e) => return Err(e),
        }
    } else {
        None
    };

    let resolved_project_id = if let Some(proj) = &opts.project {
        resolve_project_id(client, proj)?
    } else if let Some(proj_id) = ref_issue.as_ref().and_then(|r| r.project.as_ref()).map(|p| p.id.clone()) {
        proj_id
    } else if let Some(default_proj) = &client.config().default_project {
        resolve_project_id(client, default_proj)?
    } else {
        return Err(AppError::usage(
            "--project is required (or pass --from <id> or set defaultProject via `youtrack-axi setup`)",
            None,
        ));
    };

    // Resolve tags via REST API (handles tags with spaces like "Frontend Guild Team" cleanly)
    let mut seen_tag_names = HashSet::new();
    let mut tag_ids: Vec<String> = Vec::new();
    if let Some(ref_issue) = &ref_issue {
        for tag in &ref_issue.tags {
            let key = tag.name.to_lowercase();
            if tag.name.is_empty() || !seen_tag_names.insert(key) {
                continue;
            }
            let id = match &tag.id {
                Some(id) if !id.is_empty() => id.clone(),
                _ => resolve_tag_id(client, &tag.name)?,
            };
            tag_ids.push(id);
        }
    }
    for tag_name in &opts.tags {
        let key = tag_name.to_lowercase();
        if tag_name.is_empty() || !seen_tag_names.insert(key) {
            continue;
        }
        tag_ids.push(resolve_tag_id(client, tag_name)?);
    }

    let description = resolve_text_input(opts.description.as_deref(), opts.description_file.as_deref())?;

    let mut body = serde_json::Map::new();
    body.insert("project".into(), json!({ "id": resolved_project_id }));
    body.insert("summary".into(), json!(opts.summary));
    if let Some(desc) = description {
        body.insert("description".into(), json!(desc));
    }
    if !tag_ids.is_empty() {
        let tags_json: Vec<Value> = tag_ids.iter().map(|id| json!({ "id": id })).collect();
        body.insert("tags".into(), Value::Array(tags_json));
    }

    let created: YtCreatedIssue =
        client.post("/issues", &Value::Object(body), Some("id,idReadable,summary"))?;

    let mut issue_type = opts.issue_type.clone();
    let mut priority = opts.priority.clone();
    let mut swimlane = opts.swimlane.clone();
    let mut extra_fields: Vec<(String, String)> = Vec::new();
    let mut parent = opts.parent.clone();

    if let Some(ref_issue) = &ref_issue {
        for &field_name in COPYABLE_FROM_FIELDS {
            if let Some(cf) = ref_issue.custom_fields.iter().find(|f| f.name == field_name) {
                let vals = extract_field_values(&cf.value);
                if vals.is_empty() {
                    continue;
                }
                match field_name {
                    "Type" if issue_type.is_none() => issue_type = Some(vals[0].clone()),
                    "Priority" if priority.is_none() => priority = Some(vals[0].clone()),
                    "Swimlane" if swimlane.is_none() => swimlane = Some(vals[0].clone()),
                    "Type" | "Priority" | "Swimlane" => {}
                    _ => {
                        for v in vals {
                            extra_fields.push((field_name.to_owned(), v));
                        }
                    }
                }
            }
        }
        if parent.is_none() {
            parent = find_parent_issue_id(&ref_issue.links);
        }
    }

    let cmd_parts = build_command_parts(
        issue_type.as_deref(),
        priority.as_deref(),
        opts.assignee.as_deref(),
        opts.sprint.as_deref(),
        swimlane.as_deref(),
        &extra_fields,
        parent.as_deref(),
        opts.command.as_deref(),
    );

    let applied_command = cmd_parts.join(" ");
    if !applied_command.is_empty() {
        let _: Value = client.post(
            "/commands",
            &json!({
                "issues": [{ "id": created.id }],
                "query": applied_command,
            }),
            None,
        )?;
    }

    let readable_id = issue_id(&created.id, created.id_readable.as_deref());
    let url = issue_url(client.config(), readable_id);

    if opts.json {
        let mut out = json!({
            "id": created.id,
            "idReadable": readable_id,
            "summary": created.summary,
            "url": url,
        });
        if !applied_command.is_empty() {
            out["appliedCommand"] = json!(applied_command);
        }
        return format_json(&out);
    }

    let mut t = Toon::new();
    t.scalar("created", readable_id)
        .scalar("url", &url)
        .scalar("summary", &created.summary);
    if !applied_command.is_empty() {
        t.scalar("applied", &applied_command);
    }
    t.help(&[format!("Run `youtrack-axi issue get {readable_id}` to view")]);
    Ok(t.build())
}

#[derive(Debug, Default)]
pub struct UpdateIssueOpts {
    pub summary: Option<String>,
    pub description: Option<String>,
    pub description_file: Option<String>,
    pub tags: Vec<String>,
    pub json: bool,
}

pub fn update_issue(client: &YtClient, id: &str, opts: &UpdateIssueOpts) -> Result<String, AppError> {
    let description = resolve_text_input(opts.description.as_deref(), opts.description_file.as_deref())?;
    let mut body = serde_json::Map::new();
    if let Some(summary) = &opts.summary {
        body.insert("summary".into(), json!(summary));
    }
    if let Some(desc) = description {
        body.insert("description".into(), json!(desc));
    }

    if body.is_empty() && opts.tags.is_empty() {
        return Err(AppError::usage(
            "provide at least one of --summary, --description, --description-file, or --tag",
            None,
        ));
    }

    let path = format!("/issues/{id}");
    let updated: YtCreatedIssue = if !body.is_empty() {
        match client.post(&path, &Value::Object(body), Some("id,idReadable,summary")) {
            Ok(v) => v,
            Err(AppError::NotFound(_)) => {
                return Err(AppError::runtime(format!("issue {id} not found"), None))
            }
            Err(e) => return Err(e),
        }
    } else {
        match client.get(&path, "id,idReadable,summary", &[]) {
            Ok(v) => v,
            Err(AppError::NotFound(_)) => {
                return Err(AppError::runtime(format!("issue {id} not found"), None))
            }
            Err(e) => return Err(e),
        }
    };

    if !opts.tags.is_empty() {
        let tags_path = format!("/issues/{}/tags", updated.id);
        let mut seen = HashSet::new();
        for tag_name in &opts.tags {
            let key = tag_name.to_lowercase();
            if tag_name.is_empty() || !seen.insert(key) {
                continue;
            }
            let tag_id = resolve_tag_id(client, tag_name)?;
            let _: Value = client.post(&tags_path, &json!({ "id": tag_id }), Some("id,name"))?;
        }
    }

    let readable_id = issue_id(&updated.id, updated.id_readable.as_deref());
    let url = issue_url(client.config(), readable_id);

    if opts.json {
        return format_json(&json!({
            "id": updated.id,
            "idReadable": readable_id,
            "summary": updated.summary,
            "url": url,
        }));
    }

    let mut t = Toon::new();
    t.scalar("updated", readable_id)
        .scalar("url", &url)
        .scalar("summary", &updated.summary);
    if !opts.tags.is_empty() {
        t.scalar("tags", opts.tags.join(", "));
    }
    t.help(&[format!("Run `youtrack-axi issue get {readable_id}` to view")]);
    Ok(t.build())
}

pub fn add_comment(client: &YtClient, id: &str, text: &str, json: bool) -> Result<String, AppError> {
    let path = format!("/issues/{id}/comments");
    let created: Value = client.post(&path, &json!({ "text": text }), Some("id,text"))?;
    if json {
        return format_json(&created);
    }
    let mut t = Toon::new();
    t.scalar("comment", format!("added to {id}"));
    Ok(t.build())
}

pub fn execute_command(
    client: &YtClient,
    id: &str,
    command: &str,
    json: bool,
) -> Result<String, AppError> {
    let result: Value = client.post(
        "/commands",
        &json!({
            "issues": [to_issue_ref(id)],
            "query": command,
        }),
        None,
    )?;
    if json {
        return format_json(&result);
    }
    let mut t = Toon::new();
    t.scalar("command", format!("applied \"{command}\" to {id}"));
    Ok(t.build())
}

pub fn filter_issues(
    client: &YtClient,
    project: Option<&str>,
    state: Option<&str>,
    assignee: Option<&str>,
    priority: Option<&str>,
    json: bool,
) -> Result<String, AppError> {
    let project_id = project
        .or(client.config().default_project.as_deref())
        .ok_or_else(|| {
            AppError::usage(
                "--project is required (or set defaultProject via `youtrack-axi setup`)",
                None,
            )
        })?;

    let mut parts = vec![format!("project: {project_id}")];
    if let Some(s) = state {
        parts.push(format!("State: {{{s}}}"));
    }
    if let Some(a) = assignee {
        parts.push(format!("Assignee: {a}"));
    }
    if let Some(p) = priority {
        parts.push(format!("Priority: {{{p}}}"));
    }

    search_issues(client, &parts.join(" "), true, json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use mockito::{Matcher, Server};
    use tempfile::NamedTempFile;
    use std::io::Write;

    fn make_client(url: String) -> YtClient {
        YtClient::new(Config {
            url,
            token: "perm:abc".into(),
            default_project: Some("TW".into()),
        })
    }

    #[test]
    fn get_issue_renders_readable_id_url_multivalue_tags_links_and_all_fields() {
        let mut server = Server::new();
        let body = json!({
            "id": "95-357390",
            "idReadable": "TW-101",
            "summary": "Fix auth timeout",
            "description": "Short desc",
            "created": 1700000000000i64,
            "updated": 1700100000000i64,
            "customFields": [
                {"name": "Type", "value": {"name": "Bug"}},
                {"name": "State", "value": {"name": "In Progress"}},
                {"name": "Priority", "value": {"name": "Major"}},
                {"name": "Assignee", "value": [{"login": "alice"}, {"login": "bob"}]},
                {"name": "Sprint", "value": [{"name": "Sprint 2026-10"}]},
                {"name": "Swimlane", "value": {"name": "Platform"}},
                {"name": "Source", "value": {"name": "Customer"}}
            ],
            "tags": [{"name": "backend"}, {"name": "urgent"}],
            "links": [{
                "direction": "INWARD",
                "linkType": {"name": "Subtask", "sourceToTarget": "parent for", "targetToSource": "subtask of"},
                "issues": [{"id": "95-1", "idReadable": "TW-1", "summary": "Auth Epic"}]
            }],
            "comments": {"$count": 2}
        });
        let _m = server
            .mock("GET", "/api/issues/TW-101")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(body.to_string())
            .create();

        let client = make_client(server.url());
        let out = get_issue(
            &client,
            "TW-101",
            &GetIssueOpts {
                all_fields: true,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(out.contains("id: TW-101"));
        assert!(out.contains(&format!("url: {}/issue/TW-101", server.url())));
        assert!(out.contains("assignee: alice, bob"));
        assert!(out.contains("sprint: Sprint 2026-10"));
        assert!(out.contains("swimlane: Platform"));
        assert!(out.contains("tags: backend, urgent"));
        assert!(out.contains("Source: Customer"));
        assert!(out.contains("subtask of,TW-1,Auth Epic"));
        assert!(out.contains("comments: 2"));
    }

    #[test]
    fn execute_command_sends_query_and_id_readable() {
        let mut server = Server::new();
        let m = server
            .mock("POST", "/api/commands")
            .match_body(Matcher::Json(json!({
                "issues": [{"idReadable": "TW-101"}],
                "query": "In Progress"
            })))
            .with_status(200)
            .with_body("{}")
            .create();

        let client = make_client(server.url());
        let out = execute_command(&client, "TW-101", "In Progress", false).unwrap();
        assert!(out.contains("applied \"In Progress\" to TW-101"));
        m.assert();
    }

    #[test]
    fn create_issue_resolves_short_name_tags_and_applies_command() {
        let mut server = Server::new();
        let m_proj = server
            .mock("GET", "/api/admin/projects/TW")
            .match_query(Matcher::UrlEncoded("fields".into(), "id".into()))
            .with_status(200)
            .with_body(r#"{"id":"78-0"}"#)
            .create();
        let m_tags = server
            .mock("GET", "/api/tags")
            .match_query(Matcher::AllOf(vec![
                Matcher::UrlEncoded("fields".into(), "id,name".into()),
                Matcher::UrlEncoded("query".into(), "Frontend Guild Team".into()),
            ]))
            .with_status(200)
            .with_body(r#"[{"id":"6-42","name":"Frontend Guild Team"}]"#)
            .create();
        let m_create = server
            .mock("POST", "/api/issues")
            .match_query(Matcher::Any)
            .match_body(Matcher::Json(json!({
                "project": {"id": "78-0"},
                "summary": "New bug",
                "tags": [{"id": "6-42"}]
            })))
            .with_status(200)
            .with_body(r#"{"id":"95-103","idReadable":"TW-103","summary":"New bug"}"#)
            .create();
        let m_cmd = server
            .mock("POST", "/api/commands")
            .match_body(Matcher::Json(json!({
                "issues": [{"id": "95-103"}],
                "query": "Type {Bug} Priority {Major} Assignee alice Sprint {Sprint 10} subtask of TW-1"
            })))
            .with_status(200)
            .with_body("{}")
            .create();

        let client = make_client(server.url());
        let out = create_issue(
            &client,
            &CreateIssueOpts {
                project: Some("TW".into()),
                summary: "New bug".into(),
                issue_type: Some("Bug".into()),
                priority: Some("Major".into()),
                assignee: Some("alice".into()),
                sprint: Some("Sprint 10".into()),
                tags: vec!["Frontend Guild Team".into()],
                parent: Some("TW-1".into()),
                ..Default::default()
            },
        )
        .unwrap();

        assert!(out.contains("created: TW-103"));
        assert!(out.contains(&format!("url: {}/issue/TW-103", server.url())));
        m_proj.assert();
        m_tags.assert();
        m_create.assert();
        m_cmd.assert();
    }

    #[test]
    fn create_issue_from_copies_fields_tags_with_spaces_and_parent() {
        let mut server = Server::new();
        let ref_body = json!({
            "id": "95-100",
            "idReadable": "TW-100",
            "project": {"id": "78-0", "shortName": "TW"},
            "customFields": [
                {"name": "Type", "value": {"name": "Task"}},
                {"name": "Priority", "value": {"name": "High"}},
                {"name": "Severity", "value": {"name": "Critical"}},
                {"name": "Source", "value": {"name": "Internal"}},
                {"name": "Swimlane", "value": {"name": "Core"}}
            ],
            "tags": [{"id": "6-42", "name": "Frontend Guild Team"}],
            "links": [{
                "direction": "INWARD",
                "linkType": {"name": "Subtask", "targetToSource": "subtask of"},
                "issues": [{"id": "95-1", "idReadable": "TW-1"}]
            }]
        });
        let _m_ref = server
            .mock("GET", "/api/issues/TW-100")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(ref_body.to_string())
            .create();
        let m_create = server
            .mock("POST", "/api/issues")
            .match_query(Matcher::Any)
            .match_body(Matcher::Json(json!({
                "project": {"id": "78-0"},
                "summary": "Follow-up",
                "tags": [{"id": "6-42"}]
            })))
            .with_status(200)
            .with_body(r#"{"id":"95-104","idReadable":"TW-104","summary":"Follow-up"}"#)
            .create();
        let m_cmd = server
            .mock("POST", "/api/commands")
            .match_body(Matcher::Json(json!({
                "issues": [{"id": "95-104"}],
                "query": "Type {Task} Priority {Normal} Sprint {Sprint 11} Swimlane {Core} Severity {Critical} Source {Internal} subtask of TW-1"
            })))
            .with_status(200)
            .with_body("{}")
            .create();

        let client = make_client(server.url());
        let out = create_issue(
            &client,
            &CreateIssueOpts {
                from: Some("TW-100".into()),
                summary: "Follow-up".into(),
                sprint: Some("Sprint 11".into()),
                priority: Some("Normal".into()),
                ..Default::default()
            },
        )
        .unwrap();

        assert!(out.contains("created: TW-104"));
        m_create.assert();
        m_cmd.assert();
    }

    #[test]
    fn update_issue_reads_description_file() {
        let mut server = Server::new();
        let mut tmp = NamedTempFile::new().unwrap();
        write!(tmp, "# Heading\n`code`").unwrap();
        let m = server
            .mock("POST", "/api/issues/TW-101")
            .match_query(Matcher::Any)
            .match_body(Matcher::Json(json!({
                "summary": "Updated",
                "description": "# Heading\n`code`"
            })))
            .with_status(200)
            .with_body(r#"{"id":"95-101","idReadable":"TW-101","summary":"Updated"}"#)
            .create();

        let client = make_client(server.url());
        let out = update_issue(
            &client,
            "TW-101",
            &UpdateIssueOpts {
                summary: Some("Updated".into()),
                description_file: Some(tmp.path().to_string_lossy().into_owned()),
                ..Default::default()
            },
        )
        .unwrap();

        assert!(out.contains("updated: TW-101"));
        m.assert();
    }

    #[test]
    fn update_issue_attaches_tag_with_spaces_via_rest_api() {
        let mut server = Server::new();
        let _m_get = server
            .mock("GET", "/api/issues/TW-101")
            .match_query(Matcher::Any)
            .with_status(200)
            .with_body(r#"{"id":"95-101","idReadable":"TW-101","summary":"Existing"}"#)
            .create();
        let m_tags = server
            .mock("GET", "/api/tags")
            .match_query(Matcher::AllOf(vec![
                Matcher::UrlEncoded("fields".into(), "id,name".into()),
                Matcher::UrlEncoded("query".into(), "Frontend Guild Team".into()),
            ]))
            .with_status(200)
            .with_body(r#"[{"id":"6-42","name":"Frontend Guild Team"}]"#)
            .create();
        let m_attach = server
            .mock("POST", "/api/issues/95-101/tags")
            .match_query(Matcher::Any)
            .match_body(Matcher::Json(json!({"id": "6-42"})))
            .with_status(200)
            .with_body(r#"{"id":"6-42","name":"Frontend Guild Team"}"#)
            .create();

        let client = make_client(server.url());
        let out = update_issue(
            &client,
            "TW-101",
            &UpdateIssueOpts {
                tags: vec!["Frontend Guild Team".into()],
                ..Default::default()
            },
        )
        .unwrap();

        assert!(out.contains("updated: TW-101"));
        assert!(out.contains("tags: Frontend Guild Team"));
        m_tags.assert();
        m_attach.assert();
    }
}
