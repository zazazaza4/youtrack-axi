use std::io::{self, Write};

use dialoguer::{Input, Password, Select};
use serde::Deserialize;

use crate::client::YtClient;
use crate::config::{save_config, Config};
use crate::error::AppError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtUser {
    login: String,
    full_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtProject {
    name: String,
    short_name: String,
}

pub fn run_setup() -> Result<(), AppError> {
    println!("YouTrack AXI Setup\n");

    let url: String = Input::new()
        .with_prompt("YouTrack URL")
        .validate_with(|v: &String| {
            if v.starts_with("http://") || v.starts_with("https://") {
                Ok(())
            } else {
                Err("Must start with http:// or https://")
            }
        })
        .interact_text()
        .map_err(|e| AppError::runtime(format!("prompt failed: {e}"), None))?;

    let token: String = Password::new()
        .with_prompt("API token (Settings → Account Security → Tokens)")
        .validate_with(|v: &String| {
            if !v.is_empty() {
                Ok(())
            } else {
                Err("Token required")
            }
        })
        .interact()
        .map_err(|e| AppError::runtime(format!("prompt failed: {e}"), None))?;

    let normalized_url = url.trim_end_matches('/').to_owned();
    let temp_config = Config {
        url: normalized_url.clone(),
        token: token.clone(),
        default_project: None,
    };
    let client = YtClient::new(temp_config);

    print!("Connecting...");
    let _ = io::stdout().flush();

    let _user: YtUser = match client.get::<YtUser>("/users/me", "id,login,fullName", &[]) {
        Ok(u) => {
            println!(" ✓ Authenticated as {} ({})", u.login, u.full_name);
            u
        }
        Err(_) => {
            println!(" ✗ Failed");
            return Err(AppError::runtime(
                "authentication failed — check URL and token",
                None,
            ));
        }
    };

    let projects: Vec<YtProject> =
        client.get("/admin/projects", "id,name,shortName", &[("$top", "100")])?;

    let default_project = if !projects.is_empty() {
        let mut labels = vec!["(none)".to_owned()];
        labels.extend(
            projects
                .iter()
                .map(|p| format!("{} ({})", p.name, p.short_name)),
        );
        let idx = Select::new()
            .with_prompt("Default project")
            .items(&labels)
            .default(0)
            .interact()
            .map_err(|e| AppError::runtime(format!("prompt failed: {e}"), None))?;
        if idx == 0 {
            None
        } else {
            Some(projects[idx - 1].short_name.clone())
        }
    } else {
        None
    };

    save_config(&Config {
        url: normalized_url,
        token,
        default_project,
    })?;
    println!("Config saved to ~/.config/youtrack-axi/config.json");
    Ok(())
}
