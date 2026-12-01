use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Toon {
    lines: Vec<String>,
}

impl Toon {
    pub fn new() -> Self {
        Self { lines: Vec::new() }
    }

    pub fn scalar(&mut self, key: &str, value: impl ToString) -> &mut Self {
        self.lines.push(format!("{key}: {}", value.to_string()));
        self
    }

    pub fn blank(&mut self) -> &mut Self {
        self.lines.push(String::new());
        self
    }

    pub fn array(
        &mut self,
        label: &str,
        fields: &[&str],
        rows: &[HashMap<&str, String>],
        total: Option<usize>,
    ) -> &mut Self {
        self.lines
            .push(format!("{label}[{}]{{{}}}:", rows.len(), fields.join(",")));
        for row in rows {
            let vals: Vec<String> = fields
                .iter()
                .map(|f| {
                    let s = row.get(f).map(String::as_str).unwrap_or("");
                    if s.contains(',') {
                        format!("\"{}\"", s.replace('"', "\"\""))
                    } else {
                        s.to_owned()
                    }
                })
                .collect();
            self.lines.push(format!("  {}", vals.join(",")));
        }
        if let Some(t) = total {
            if t != rows.len() {
                self.lines.push(format!("count: {} of {t} total", rows.len()));
            }
        }
        self
    }

    pub fn help(&mut self, hints: &[String]) -> &mut Self {
        self.lines.push(format!("help[{}]:", hints.len()));
        for h in hints {
            self.lines.push(format!("  {h}"));
        }
        self
    }

    pub fn build(&self) -> String {
        self.lines.join("\n")
    }
}

pub fn toon_empty(label: &str, message: &str) -> String {
    format!("{label}: {message}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_scalars_and_blank() {
        let mut t = Toon::new();
        t.scalar("id", "TW-101").blank().scalar("state", "Open");
        assert_eq!(t.build(), "id: TW-101\n\nstate: Open");
    }

    #[test]
    fn renders_array_with_commas_and_total() {
        let mut t = Toon::new();
        let row = HashMap::from([("id", "TW-1".to_string()), ("summary", "Fix bug, urgent".to_string())]);
        t.array("issues", &["id", "summary"], &[row], Some(100));
        assert_eq!(
            t.build(),
            "issues[1]{id,summary}:\n  TW-1,\"Fix bug, urgent\"\ncount: 1 of 100 total"
        );
    }

    #[test]
    fn hides_count_when_total_matches_len() {
        let mut t = Toon::new();
        let row = HashMap::from([("id", "TW-1".to_string())]);
        t.array("issues", &["id"], &[row], Some(1));
        assert!(!t.build().contains("count:"));
    }

    #[test]
    fn renders_help_hints() {
        let mut t = Toon::new();
        t.help(&["Run `foo`".to_string(), "Run `bar`".to_string()]);
        assert_eq!(t.build(), "help[2]:\n  Run `foo`\n  Run `bar`");
    }

    #[test]
    fn renders_empty() {
        assert_eq!(toon_empty("issues", "0 found"), "issues: 0 found");
    }
}
