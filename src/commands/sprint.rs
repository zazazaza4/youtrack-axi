use std::collections::HashMap;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::YtClient;
use crate::error::AppError;
use crate::toon::{toon_empty, Toon};
use crate::utils::{format_json, get_field_value, issue_id, CustomField};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtAgileProject {
    id: String,
    short_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtSprintIssue {
    id: String,
    id_readable: Option<String>,
    summary: String,
    #[serde(default)]
    custom_fields: Vec<CustomField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtSprint {
    id: String,
    name: String,
    finish: i64,
    #[serde(default)]
    unresolved_issues_count: usize,
    #[serde(default)]
    issues: Vec<YtSprintIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtAgile {
    id: String,
    name: String,
    #[serde(default)]
    projects: Vec<YtAgileProject>,
    current_sprint: Option<YtSprint>,
}

fn days_left(finish_ms: i64) -> i64 {
    let now_ms = Utc::now().timestamp_millis();
    let diff = finish_ms - now_ms;
    ((diff as f64) / (1000.0 * 60.0 * 60.0 * 24.0)).ceil() as i64
}

fn current_bin_display() -> String {
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "youtrack-axi".to_owned());
    if let Some(home) = dirs::home_dir() {
        let home_str = home.to_string_lossy();
        if let Some(rest) = exe.strip_prefix(home_str.as_ref()) {
            return format!("~{rest}");
        }
    }
    exe
}

pub fn sprint_home(client: &YtClient, json: bool) -> Result<String, AppError> {
    let fields = "id,name,projects(id,shortName),currentSprint(id,name,finish,unresolvedIssuesCount,issues($top:50,id,idReadable,summary,customFields(name,value(name,text,login,fullName))))";
    let agiles: Vec<YtAgile> = client.get("/agiles", fields, &[("$top", "20")])?;

    let agile = if let Some(default_proj) = &client.config().default_project {
        agiles
            .into_iter()
            .find(|a| a.projects.iter().any(|p| p.short_name == *default_proj))
    } else {
        agiles.into_iter().next()
    };

    if json {
        return match agile {
            Some(a) => format_json(&a),
            None => format_json(&Value::Null),
        };
    }

    let bin = current_bin_display();

    let Some(sprint) = agile.and_then(|a| a.current_sprint) else {
        let suffix = client
            .config()
            .default_project
            .as_deref()
            .map(|p| format!(" for project {p}"))
            .unwrap_or_default();
        let mut t = Toon::new();
        t.scalar("bin", &bin)
            .scalar("description", "YouTrack issue manager for the current workspace")
            .blank();
        let mut out = t.build();
        out.push('\n');
        out.push_str(&toon_empty("sprint", &format!("no active sprint found{suffix}")));
        let mut help = Toon::new();
        help.blank().help(&[
            "Run `youtrack-axi issue search \"<query>\"` to search issues".to_owned(),
            "Run `youtrack-axi project list` to view projects".to_owned(),
        ]);
        out.push('\n');
        out.push_str(&help.build());
        return Ok(out);
    };

    let days = days_left(sprint.finish);
    let days_str = if days > 0 {
        format!("{days} days left")
    } else {
        format!("{} days overdue", days.abs())
    };

    let rows: Vec<HashMap<&str, String>> = sprint
        .issues
        .iter()
        .map(|issue| {
            let assignee = get_field_value(&issue.custom_fields, "Assignee");
            HashMap::from([
                ("id", issue_id(&issue.id, issue.id_readable.as_deref()).to_owned()),
                ("summary", issue.summary.clone()),
                ("state", get_field_value(&issue.custom_fields, "State")),
                (
                    "assignee",
                    if assignee.is_empty() {
                        "<unassigned>".to_owned()
                    } else {
                        assignee
                    },
                ),
            ])
        })
        .collect();

    let mut t = Toon::new();
    t.scalar("bin", &bin)
        .scalar("description", "YouTrack issue manager for the current workspace")
        .blank()
        .scalar("sprint", format!("{} ({days_str})", sprint.name))
        .array(
            "issues",
            &["id", "summary", "state", "assignee"],
            &rows,
            Some(sprint.unresolved_issues_count),
        )
        .blank()
        .help(&[
            "Run `youtrack-axi issue get <id>` for full details".to_owned(),
            "Run `youtrack-axi issue search \"<query>\"` to search".to_owned(),
            "Run `youtrack-axi issue command <id> --command \"...\"` to update state".to_owned(),
        ]);
    Ok(t.build())
}
