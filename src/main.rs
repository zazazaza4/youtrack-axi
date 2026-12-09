mod client;
mod commands;
mod config;
mod error;
mod setup;
mod toon;
mod utils;

use clap::{Args, Parser, Subcommand};

use crate::client::YtClient;
use crate::commands::{issues, projects, sprint, users};
use crate::config::load_config;
use crate::error::AppError;
use crate::utils::resolve_text_input;

#[derive(Debug, Parser)]
#[command(
    name = "youtrack-axi",
    version,
    about = "YouTrack CLI for AI agents — AXI compliant"
)]
struct Cli {
    #[command(flatten)]
    json: JsonFlag,

    #[command(subcommand)]
    command: Option<TopCommand>,
}

#[derive(Debug, Args, Default, Clone, Copy)]
struct JsonFlag {
    /// Output raw API JSON
    #[arg(long)]
    json: bool,

    /// Output raw API JSON (alias for --json)
    #[arg(long)]
    raw: bool,
}

impl JsonFlag {
    fn enabled(self) -> bool {
        self.json || self.raw
    }
}

#[derive(Debug, Subcommand)]
enum TopCommand {
    /// Configure YouTrack credentials interactively
    Setup,
    /// Manage issues
    Issue {
        #[command(subcommand)]
        command: IssueCommand,
    },
    /// Manage projects
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Manage users
    User {
        #[command(subcommand)]
        command: UserCommand,
    },
}

#[derive(Debug, Subcommand)]
enum IssueCommand {
    /// Get issue details
    Get {
        id: String,
        /// Show full description without truncation
        #[arg(long)]
        full: bool,
        /// Include comment texts
        #[arg(long)]
        comments: bool,
        /// Show all issue links without truncation
        #[arg(long)]
        links: bool,
        /// Include all non-empty custom fields
        #[arg(long = "all-fields")]
        all_fields: bool,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Search issues by YouTrack query string
    Search {
        query: String,
        /// Return full fields, limit 30
        #[arg(long)]
        detailed: bool,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Create a new issue
    Create {
        /// Project short name or ID (defaults to --from project or defaultProject)
        #[arg(long)]
        project: Option<String>,
        /// Issue summary
        #[arg(long)]
        summary: String,
        /// Issue description (markdown, or "-" to read from stdin)
        #[arg(long)]
        description: Option<String>,
        /// Read issue description from a file
        #[arg(long = "description-file")]
        description_file: Option<String>,
        /// Issue type (e.g. Bug, Feature, Task)
        #[arg(long = "type")]
        issue_type: Option<String>,
        /// Priority (e.g. Major, Minor, Critical)
        #[arg(long)]
        priority: Option<String>,
        /// Assignee login
        #[arg(long)]
        assignee: Option<String>,
        /// Sprint name
        #[arg(long)]
        sprint: Option<String>,
        /// Swimlane name
        #[arg(long)]
        swimlane: Option<String>,
        /// Add tag (repeatable)
        #[arg(long = "tag")]
        tags: Vec<String>,
        /// Parent epic/issue ID (links as subtask)
        #[arg(long)]
        parent: Option<String>,
        /// Additional YouTrack command to apply after creation
        #[arg(long)]
        command: Option<String>,
        /// Copy project, Type, Priority, Severity, Source, Swimlane, tags, and parent from an existing issue
        #[arg(long)]
        from: Option<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Update issue summary, description, and/or tags
    Update {
        id: String,
        /// New issue summary
        #[arg(long)]
        summary: Option<String>,
        /// New issue description (markdown, or "-" to read from stdin)
        #[arg(long)]
        description: Option<String>,
        /// Read new issue description from a file
        #[arg(long = "description-file")]
        description_file: Option<String>,
        /// Add tag (repeatable; supports spaces via REST API)
        #[arg(long = "tag")]
        tags: Vec<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Add a comment to an issue
    Comment {
        id: String,
        /// Comment text (positional, or use --text / --text-file)
        text_pos: Option<String>,
        /// Comment text (markdown supported, or "-" to read from stdin)
        #[arg(long)]
        text: Option<String>,
        /// Read comment text from a file
        #[arg(long = "text-file")]
        text_file: Option<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Apply a YouTrack command to an issue
    Command {
        id: String,
        /// Command string (e.g. "In Progress", "assign to me")
        #[arg(long)]
        command: String,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Filter issues by structured criteria
    Filter {
        /// Project short name (defaults to config defaultProject)
        #[arg(long)]
        project: Option<String>,
        /// Filter by state (e.g. "In Progress")
        #[arg(long)]
        state: Option<String>,
        /// Filter by assignee login
        #[arg(long)]
        assignee: Option<String>,
        /// Filter by priority (e.g. Major)
        #[arg(long)]
        priority: Option<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
}

#[derive(Debug, Subcommand)]
enum ProjectCommand {
    /// List all accessible projects
    List {
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Get project details by short name or display name
    Get {
        id: Option<String>,
        /// Find by display name instead of short name
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// List open issues in a project
    Issues {
        id: String,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// List custom fields for a project
    Fields {
        id: String,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Get valid values for a custom field (excludes archived by default)
    #[command(name = "field-values")]
    FieldValues {
        id: String,
        field: String,
        /// Include archived values
        #[arg(long = "include-archived")]
        include_archived: bool,
        #[command(flatten)]
        json: JsonFlag,
    },
}

#[derive(Debug, Subcommand)]
enum UserCommand {
    /// Get current authenticated user
    Me {
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Get user by ID or login
    Get {
        id: Option<String>,
        /// Find by login name instead of ID
        #[arg(long)]
        login: Option<String>,
        #[command(flatten)]
        json: JsonFlag,
    },
    /// Search users by name or login
    Search {
        query: String,
        #[command(flatten)]
        json: JsonFlag,
    },
}

fn run(cli: Cli) -> Result<Option<String>, AppError> {
    match cli.command {
        None => {
            let client = YtClient::new(load_config()?);
            sprint::sprint_home(&client, cli.json.enabled()).map(Some)
        }
        Some(TopCommand::Setup) => {
            setup::run_setup()?;
            Ok(None)
        }
        Some(TopCommand::Issue { command }) => {
            let client = YtClient::new(load_config()?);
            let out = match command {
                IssueCommand::Get {
                    id,
                    full,
                    comments,
                    links,
                    all_fields,
                    json,
                } => issues::get_issue(
                    &client,
                    &id,
                    &issues::GetIssueOpts {
                        full,
                        comments,
                        links,
                        all_fields,
                        json: json.enabled(),
                    },
                )?,
                IssueCommand::Search {
                    query,
                    detailed,
                    json,
                } => issues::search_issues(&client, &query, detailed, json.enabled())?,
                IssueCommand::Create {
                    project,
                    summary,
                    description,
                    description_file,
                    issue_type,
                    priority,
                    assignee,
                    sprint,
                    swimlane,
                    tags,
                    parent,
                    command,
                    from,
                    json,
                } => issues::create_issue(
                    &client,
                    &issues::CreateIssueOpts {
                        project,
                        summary,
                        description,
                        description_file,
                        issue_type,
                        priority,
                        assignee,
                        sprint,
                        swimlane,
                        tags,
                        parent,
                        command,
                        from,
                        json: json.enabled(),
                    },
                )?,
                IssueCommand::Update {
                    id,
                    summary,
                    description,
                    description_file,
                    tags,
                    json,
                } => issues::update_issue(
                    &client,
                    &id,
                    &issues::UpdateIssueOpts {
                        summary,
                        description,
                        description_file,
                        tags,
                        json: json.enabled(),
                    },
                )?,
                IssueCommand::Comment {
                    id,
                    text_pos,
                    text,
                    text_file,
                    json,
                } => {
                    let raw_text = text_pos.or(text);
                    let resolved = resolve_text_input(raw_text.as_deref(), text_file.as_deref())?
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| {
                            AppError::usage(
                                "comment text is required: pass positional <text>, --text <text>, or --text-file <path>",
                                None,
                            )
                        })?;
                    issues::add_comment(&client, &id, &resolved, json.enabled())?
                }
                IssueCommand::Command { id, command, json } => {
                    issues::execute_command(&client, &id, &command, json.enabled())?
                }
                IssueCommand::Filter {
                    project,
                    state,
                    assignee,
                    priority,
                    json,
                } => issues::filter_issues(
                    &client,
                    project.as_deref(),
                    state.as_deref(),
                    assignee.as_deref(),
                    priority.as_deref(),
                    json.enabled(),
                )?,
            };
            Ok(Some(out))
        }
        Some(TopCommand::Project { command }) => {
            let client = YtClient::new(load_config()?);
            let out = match command {
                ProjectCommand::List { json } => projects::list_projects(&client, json.enabled())?,
                ProjectCommand::Get { id, name, json } => {
                    if let Some(n) = name {
                        projects::get_project_by_name(&client, &n, json.enabled())?
                    } else if let Some(pid) = id {
                        projects::get_project(&client, &pid, json.enabled())?
                    } else {
                        return Err(AppError::runtime(
                            "provide a project short name or use --name",
                            Some("Run `youtrack-axi project list` to see all projects"),
                        ));
                    }
                }
                ProjectCommand::Issues { id, json } => {
                    projects::get_project_issues(&client, &id, json.enabled())?
                }
                ProjectCommand::Fields { id, json } => {
                    projects::get_project_fields(&client, &id, json.enabled())?
                }
                ProjectCommand::FieldValues {
                    id,
                    field,
                    include_archived,
                    json,
                } => projects::get_field_values(
                    &client,
                    &id,
                    &field,
                    include_archived,
                    json.enabled(),
                )?,
            };
            Ok(Some(out))
        }
        Some(TopCommand::User { command }) => {
            let client = YtClient::new(load_config()?);
            let out = match command {
                UserCommand::Me { json } => users::get_current_user(&client, json.enabled())?,
                UserCommand::Get { id, login, json } => {
                    if let Some(l) = login {
                        users::get_user_by_login(&client, &l, json.enabled())?
                    } else if let Some(uid) = id {
                        users::get_user(&client, &uid, json.enabled())?
                    } else {
                        return Err(AppError::runtime("provide a user ID or use --login", None));
                    }
                }
                UserCommand::Search { query, json } => {
                    users::search_users(&client, &query, json.enabled())?
                }
            };
            Ok(Some(out))
        }
    }
}

fn main() {
    let cli = Cli::parse();
    match run(cli) {
        Ok(Some(output)) => println!("{output}"),
        Ok(None) => {}
        Err(err) => {
            println!("{}", err.format_toon());
            std::process::exit(err.exit_code());
        }
    }
}
