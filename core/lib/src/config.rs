//! `.claude/factory.md`: the settings that code can read. The prose in it is for the agents.

use crate::text::{clean, section, without_comments};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

pub const AGENTS: [&str; 7] = ["intake", "planner", "builder", "review-ui-ux", "review-security", "review-code", "approver"];
/// The sections with one line for each agent.
pub const PER_AGENT: [&str; 2] = ["Models", "Effort"];
/// No low path is an exception to these.
const ALWAYS_HIGH: [&str; 2] = [".claude/**", ".github/**"];

pub struct Setting {
    pub section: &'static str,
    pub key: &'static str,
    pub value: String,
    /// What the file says, if that isn't a valid value.
    pub ignored: Option<String>,
}

pub struct Config {
    pub settings: Vec<Setting>,
    /// Entries under `## Models` and `## Effort` that are no agent: the section, the key and the value.
    pub no_agents: Vec<(&'static str, String, String)>,
    pub protected: Vec<String>,
    /// The paths under `## Risk levels`. All that isn't clearly low is high.
    pub high: Vec<String>,
    pub low: Vec<String>,
    /// If the user listed protected paths. Without the section, only the built-in ones count.
    pub text: String,
}

fn valid(section: &str, key: &str, value: &str) -> bool {
    if section == "Models" {
        return ["default", "opus", "sonnet", "haiku", "fable"].contains(&value);
    }
    if section == "Effort" {
        return ["default", "low", "medium", "high", "xhigh", "max"].contains(&value);
    }
    match key {
        "merge" | "next" | "watch" => ["ask", "auto"].contains(&value),
        "base" => valid_branch(value),
        "parallel" => ["1", "2", "3"].contains(&value),
        "source" | "project" | "label" => !value.is_empty(),
        "assignee" => ["anyone", "me"].contains(&value),
        "update" => ["yes", "no"].contains(&value),
        "intake" => value == "off" || interval(value).is_some(),
        _ => false,
    }
}

/// A branch name that is safe in every command: letters, digits, `.`, `_`, `/` and `-`.
pub fn valid_branch(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['-', '/', '.']) && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._/-".contains(&b))
}

/// Minutes in `15m`, `1h` or `1d`.
pub fn interval(value: &str) -> Option<u32> {
    let (number, unit) = value.split_at_checked(value.len().checked_sub(1)?)?;
    if number.starts_with('0') || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: u32 = number.parse().ok()?;
    number.checked_mul(match unit {
        "m" => 1,
        "h" => 60,
        "d" => 1440,
        _ => return None,
    })
}

impl Config {
    pub fn parse(text: &str) -> Config {
        let plain = without_comments(text);
        let mut at = "";
        let mut got: Vec<(&str, String, String)> = Vec::new();
        for line in plain.lines() {
            if let Some(name) = line.strip_prefix("# ").or(line.strip_prefix("## ")) {
                at = name.trim();
            } else if let Some((key, value)) = line.trim().strip_prefix("- ").and_then(|l| l.split_once(':')) {
                got.push((at, clean(key).trim().to_string(), clean(value).trim().to_string()));
            }
        }
        let mut keys =
            vec![("Settings", "merge", "ask"), ("Settings", "base", "main"), ("Settings", "parallel", "3"), ("Settings", "next", "ask"), ("Settings", "watch", "ask")];
        keys.extend(PER_AGENT.iter().flat_map(|s| AGENTS.map(|a| (*s, a, "default"))));
        keys.extend([
            ("Tickets", "source", "none"),
            ("Tickets", "project", ""),
            ("Tickets", "label", "software-factory"),
            ("Tickets", "assignee", "me"),
            ("Tickets", "intake", "1h"),
            ("Tickets", "update", "no"),
        ]);
        let settings = keys
            .into_iter()
            .map(|(section, key, default)| {
                let given = got.iter().rfind(|(s, k, _)| *s == section && k == key).map_or("", |(_, _, v)| v);
                let ok = valid(section, key, given);
                let mut value = if ok { given } else { default }.to_string();
                if key == "source" && ["none", "github"].contains(&value.to_lowercase().as_str()) {
                    value = value.to_lowercase();
                }
                Setting { section, key, value, ignored: (!ok && !given.is_empty()).then(|| given.to_string()) }
            })
            .collect();
        let no_agents = got
            .iter()
            .filter(|(_, k, _)| !AGENTS.contains(&k.as_str()))
            .filter_map(|(s, k, v)| Some((*PER_AGENT.iter().find(|p| *p == s)?, k.clone(), v.clone())))
            .collect();
        let protected = section(&plain, "## Protected paths")
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("- "))
            .map(|l| l.trim().trim_matches('`').to_string())
            .filter(|l| !l.is_empty() && l != "None" && l != "None.")
            .collect();
        let (mut high, mut low) = (Vec::new(), Vec::new());
        for line in section(&plain, "## Risk levels").unwrap_or_default().lines().filter_map(|l| l.trim().strip_prefix("- ")) {
            let bare = |s: &str| s.trim().trim_matches('`').trim().to_string();
            if ["None", "None."].contains(&bare(line).as_str()) {
                continue;
            }
            let (path, level) = line.rsplit_once(':').unwrap_or((line, ""));
            if bare(level) == "low" { &mut low } else { &mut high }.push(bare(path));
        }
        Config { settings, no_agents, protected, high, low, text: plain }
    }

    /// A setting or a ticket setting. Models and efforts have `model` and `effort`, since `intake` is a key there too.
    pub fn get(&self, key: &str) -> &str {
        self.settings.iter().find(|s| !PER_AGENT.contains(&s.section) && s.key == key).map_or("", |s| &s.value)
    }

    pub fn find(&self, section: &str, key: &str) -> Option<&Setting> {
        self.settings.iter().find(|s| s.section == section && s.key == key)
    }

    pub fn auto_merge(&self) -> bool {
        self.get("merge") == "auto"
    }

    /// If ready tickets start by themselves.
    pub fn auto_next(&self) -> bool {
        self.get("next") == "auto"
    }

    /// If only tickets that are assigned to the user are taken in. That is the default.
    pub fn only_mine(&self) -> bool {
        self.get("assignee") == "me"
    }

    pub fn parallel(&self) -> usize {
        self.get("parallel").parse().unwrap_or(3)
    }

    /// The model for an agent, or nothing if its own file decides.
    pub fn model(&self, agent: &str) -> Option<&str> {
        self.find("Models", agent).map(|s| s.value.as_str()).filter(|m| *m != "default")
    }

    /// The effort for an agent, or nothing if its own file decides.
    pub fn effort(&self, agent: &str) -> Option<&str> {
        self.find("Effort", agent).map(|s| s.value.as_str()).filter(|e| *e != "default")
    }

    /// If a section only says that there is nothing to do.
    pub fn is_empty(&self, heading: &str) -> bool {
        section(&self.text, heading).is_none_or(|part| {
            part.lines()
                .map(|l| l.trim().trim_start_matches("- ").trim_end_matches('.'))
                .filter(|l| !l.is_empty() && !l.starts_with("Files to copy"))
                .all(|l| l.eq_ignore_ascii_case("none"))
        })
    }

    /// The changed files that are high risk, so they need a human. A path that can't be read makes every file high.
    pub fn high_risk_in(&self, changed: &[String]) -> Vec<String> {
        let read = |paths: &[String]| paths.iter().map(|p| RiskPath::new(p)).collect::<Option<Vec<_>>>();
        let always = ALWAYS_HIGH.map(str::to_string);
        let (Some(always), Some(protected), Some(high), Some(low)) = (read(&always), read(&self.protected), read(&self.high), read(&self.low)) else {
            return changed.to_vec();
        };
        // `/` under `## Protected paths` matches nothing, as it always did. Under `## Risk levels` it is a mistake.
        if high.iter().chain(&low).any(|p| p.glob.is_empty()) {
            return changed.to_vec();
        }
        let is_high = |file: &String| {
            let mut highs = protected.iter().chain(&high).filter(|h| h.set.is_match(file));
            always.iter().any(|a| a.set.is_match(file)) || highs.any(|h| !low.iter().any(|l| l.set.is_match(file) && l.is_exception_to(h)))
        };
        changed.iter().filter(|file| is_high(file)).cloned().collect()
    }
}

/// A path under `## Protected paths` or `## Risk levels`.
struct RiskPath {
    /// In lower case, without `/` at the start, and with `folder/` as `folder/**`.
    glob: String,
    set: GlobSet,
}

impl RiskPath {
    fn new(path: &str) -> Option<RiskPath> {
        let path = path.trim_start_matches('/');
        // A folder means everything in it.
        let path = if path.ends_with('/') { format!("{path}**") } else { path.to_string() };
        let glob = GlobBuilder::new(&path).literal_separator(true).case_insensitive(true).build().ok()?;
        let set = GlobSetBuilder::new().add(glob).build().ok()?;
        Some(RiskPath { glob: path.to_lowercase(), set })
    }

    /// If this low path is clearly more specific than a high one. If that can't be told, it isn't.
    fn is_exception_to(&self, high: &RiskPath) -> bool {
        let plain = |glob: &str| !glob.contains(['*', '?', '[', ']', '{', '}', '\\']);
        let inside = if high.glob == "**" {
            Some(self.glob.as_str())
        } else {
            let folder = high.glob.strip_suffix("/**").filter(|f| plain(f));
            folder.and_then(|f| self.glob.strip_prefix(f)?.strip_prefix('/'))
        };
        // `core/**/*` is all of `core/**`, and not a part of it.
        inside.is_some_and(|rest| rest.contains(char::is_alphanumeric)) || plain(&self.glob) && high.glob.contains(['*', '?', '[', '{'])
    }
}

/// Changes one setting in the text of `factory.md`, and nothing else in it. A missing line or section is added.
pub fn set(text: &str, section: &str, key: &str, value: &str) -> crate::Result<String> {
    let known = Config::parse("");
    let Some(setting) = known.find(section, key) else { return crate::fail("There is no such setting.") };
    let value = clean(value).trim().to_string();
    if !valid(section, key, &value) && !(key == "project" && value.is_empty()) || value.contains("<!--") {
        return crate::fail(format!("{} is no valid value for {key}.", crate::text::shown(&value)));
    }
    let new = format!("- {key}: {value}").trim_end().to_string();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut comment = false;
    let (mut at, mut start, mut place) = ("", None, None);
    for (i, line) in text.lines().enumerate() {
        if !comment {
            if let Some(name) = line.strip_prefix("# ").or(line.strip_prefix("## ")) {
                at = name.trim();
                if at == setting.section && start.is_none() {
                    start = Some(i);
                    place = Some(i + 1);
                }
            } else if at == setting.section
                && let Some((k, _)) = line.trim().strip_prefix("- ").and_then(|l| l.split_once(':'))
            {
                place = Some(i + 1);
                if k.trim() == key {
                    start = Some(i);
                    place = None;
                    break;
                }
            }
        }
        let (opens, closes) = (line.rfind("<!--"), line.rfind("-->"));
        comment = match (opens, closes) {
            (Some(o), Some(c)) => o > c,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => comment,
        };
    }
    match (start, place) {
        (Some(i), None) => lines[i] = new,
        (Some(i), Some(after)) => {
            if after == i + 1 {
                lines.insert(after, String::new());
                lines.insert(after + 1, new);
            } else {
                lines.insert(after, new);
            }
        }
        _ => lines.extend([String::new(), format!("## {}", setting.section), String::new(), new]),
    }
    let text = lines.join("\n") + "\n";
    // Read it back, so that a file with an odd shape can't end up with another meaning.
    if Config::parse(&text).find(section, key).is_some_and(|s| s.value.eq_ignore_ascii_case(&value)) {
        Ok(text)
    } else {
        crate::fail(format!("Couldn't change {key}. Edit .claude/factory.md by hand."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# X\n## Settings\n- merge: auto\n- base: -bad\n- parallel: 9\n<!-- - watch: auto -->\n## Models\n- builder: sonnet\n- cook: opus\n## Setup\n\nNone.\n\nFiles to copy from the main checkout:\n\nNone.\n## Protected paths\n- reference/**\n- `scripts/`\n- *.lock\n";

    #[test]
    fn reads_settings_with_safe_defaults() {
        let c = Config::parse(TEXT);
        assert_eq!((c.get("merge"), c.get("base"), c.get("parallel"), c.get("watch")), ("auto", "main", "3", "ask"));
        assert_eq!((c.model("builder"), c.model("planner")), (Some("sonnet"), None));
        assert_eq!(c.settings.iter().filter(|s| s.ignored.is_some()).count(), 2);
        assert_eq!(c.no_agents, [("Models", "cook".to_string(), "opus".to_string())]);
        assert!(c.is_empty("## Setup"));
        let both = Config::parse("## Models\n- intake: opus\n## Tickets\n- intake: 15m\n");
        assert_eq!((both.model("intake"), both.get("intake")), (Some("opus"), "15m"));
        let empty = Config::parse("");
        assert_eq!((empty.get("merge"), empty.get("source"), empty.get("intake")), ("ask", "none", "1h"));
    }

    #[test]
    fn reads_the_effort_of_each_agent() {
        for level in ["low", "medium", "high", "xhigh", "max"] {
            assert_eq!(Config::parse(&format!("## Effort\n- builder: {level}\n")).effort("builder"), Some(level));
        }
        for text in ["", "## Models\n- builder: opus\n", "## Effort\n- planner: low\n", "## Effort\n- builder: default\n"] {
            let c = Config::parse(text);
            assert_eq!(c.effort("builder"), None, "{text}");
            assert!(c.settings.iter().all(|s| s.ignored.is_none()), "{text}");
        }
        let c = Config::parse("## Models\n- cook: opus\n## Effort\n- builder: huge\n- waiter: low\n");
        let builder = c.find("Effort", "builder").unwrap();
        assert_eq!((c.effort("builder"), builder.value.as_str(), builder.ignored.as_deref()), (None, "default", Some("huge")));
        assert_eq!(c.no_agents, [("Models", "cook".to_string(), "opus".to_string()), ("Effort", "waiter".to_string(), "low".to_string())]);
    }

    #[test]
    fn intake_is_a_key_in_three_sections() {
        let all = Config::parse("## Models\n- intake: opus\n## Effort\n- intake: low\n## Tickets\n- intake: 15m\n");
        assert_eq!((all.model("intake"), all.effort("intake"), all.get("intake")), (Some("opus"), Some("low"), "15m"));
        let one = Config::parse("## Effort\n- intake: low\n");
        assert_eq!((one.model("intake"), one.effort("intake"), one.get("intake")), (None, Some("low"), "1h"));
    }

    #[test]
    fn changes_an_effort() {
        let text = "## Models\n- builder: opus\n\n## Effort\n\n- builder: low\n- intake: max\n";
        assert_eq!(set(text, "Effort", "builder", "xhigh").unwrap(), text.replace("low", "xhigh"));
        let new = set(TEXT, "Effort", "builder", "high").unwrap();
        assert_eq!(new, format!("{TEXT}\n## Effort\n\n- builder: high\n"));
        let c = Config::parse(&new);
        assert_eq!((c.effort("builder"), c.model("builder")), (Some("high"), Some("sonnet")));
        for (section, key, value) in
            [("Effort", "builder", "opus"), ("Effort", "builder", "huge"), ("Effort", "builder", "ultracode"), ("Effort", "cook", "low"), ("Models", "builder", "high")]
        {
            assert!(set(text, section, key, value).is_err(), "{section} {key} {value}");
        }
    }

    #[test]
    fn only_the_user_turns_on_next() {
        for text in ["", TEXT, "## Settings\n- next: always\n", "## Settings\n- next:\n", "## Tickets\n- next: auto\n", "## Settings\n<!-- - next: auto -->\n"] {
            let c = Config::parse(text);
            assert_eq!((c.get("next"), c.auto_next()), ("ask", false), "{text}");
        }
        let new = set(TEXT, "Settings", "next", "auto").unwrap();
        assert!(Config::parse(&new).auto_next());
        assert!(!Config::parse(&set(&new, "Settings", "next", "ask").unwrap()).auto_next());
        for bad in ["yes", "", "AUTO", "3"] {
            assert!(set(TEXT, "Settings", "next", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn takes_only_tickets_of_the_user_unless_told() {
        for text in ["", "## Tickets\n- label: go\n", "## Tickets\n- assignee:\n", "## Tickets\n- assignee: me\n", "## Settings\n- assignee: anyone\n"] {
            let c = Config::parse(text);
            assert_eq!((c.get("assignee"), c.only_mine()), ("me", true), "{text}");
            assert!(c.settings.iter().all(|s| s.ignored.is_none()), "{text}");
        }
        assert!(!Config::parse("## Tickets\n- assignee: anyone\n").only_mine());
        let c = Config::parse("## Tickets\n- assignee: octocat\n");
        assert_eq!((c.get("assignee"), c.find("Tickets", "assignee").unwrap().ignored.as_deref()), ("me", Some("octocat")));

        let new = set("## Tickets\n- label: go\n", "Tickets", "assignee", "anyone").unwrap();
        assert_eq!(new, "## Tickets\n- label: go\n- assignee: anyone\n");
        assert!(Config::parse(&set(&new, "Tickets", "assignee", "me").unwrap()).only_mine());
        for bad in ["octocat", "@me", "Anyone", ""] {
            assert!(set(TEXT, "Tickets", "assignee", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn protects_paths() {
        let c = Config::parse(TEXT);
        let list = |paths: &[&str]| c.high_risk_in(&paths.iter().map(|p| p.to_string()).collect::<Vec<_>>()).len();
        assert_eq!(list(&["src/a.rs", "README.md", "src/reference/x"]), 0);
        assert_eq!(list(&["reference/a/b.md", "scripts/x.sh", "Cargo.lock", ".claude/factory.md", ".GitHub/workflows/ci.yml"]), 5);
        assert_eq!(Config::parse("## Protected paths\n- [\n").high_risk_in(&["a".into()]).len(), 1);
    }

    /// Which of these files are high risk, with these lines under `## Risk levels`.
    fn high(levels: &[&str], files: &[&str]) -> Vec<String> {
        let text = format!("## Risk levels\n\n{}\n\n## Next\n\n- **: high\n", levels.iter().map(|l| format!("- {l}\n")).collect::<String>());
        Config::parse(&text).high_risk_in(&files.iter().map(|f| f.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_more_specific_path_wins() {
        let cases: [(&[&str], &[&str], &[&str]); 18] = [
            (&["core/**: high", "core/app/ui/**: low"], &["core/a.rs", "core/app/main.rs"], &["core/app/ui/app.js", "Core/App/UI/x/y", "README.md"]),
            (&["core/: high", "/Core/app/ui/: low"], &["core/a.rs"], &["core/app/ui/app.js"]),
            (&["core/**: high", "core/app/**: low", "core/app/keys/**: high"], &["core/a", "core/app/keys/a"], &["core/app/a"]),
            (&["core/app/**: high", "core/**: low"], &["core/app/a"], &["core/a"]),
            (&["core/**: high", "core/a.md: low"], &["core/b.md", "core/x/a.md"], &["core/a.md"]),
            (&["core/*: high", "core/a.md: low"], &["core/b.md"], &["core/a.md"]),
            (&["**/*.sql: high", "db/seed.sql: low"], &["db/a.sql"], &["db/seed.sql"]),
            (&["core/**: high", "core/**: low"], &["core/a"], &[]),
            (&["core/a.md: high", "core/a.md: low"], &["core/a.md"], &[]),
            (&["core/a\\.md: high", "core/a.md: low"], &["core/a.md"], &[]),
            (&["core/**: high", "core/**/*: low"], &["core/a", "core/b/c"], &[]),
            (&["core/**: high", "core/*.md: low"], &["core/a.rs", "core/b/c.md"], &["core/a.md"]),
            (&["core/**: high", "**: low"], &["core/a"], &["src/a"]),
            (&["**: high", "**: low", "*/**: low"], &["a", "core/a"], &[]),
            (&["**: high", "docs/**: low"], &["a", "core/a"], &["docs/a"]),
            (&["**/*.sql: high", "src/**: low"], &["src/a.sql"], &["src/a.rs"]),
            (&["{core,lib}/**: high", "core/app/**: low"], &["core/app/a"], &[]),
            (&["core/**: high", "core-docs/**: low"], &["core/a"], &["core-docs/a"]),
        ];
        for (levels, is, is_not) in cases {
            let files = [is, is_not].concat();
            assert_eq!(high(levels, &files), is, "{levels:?}");
            let backwards: Vec<&str> = levels.iter().rev().copied().collect();
            assert_eq!(high(&backwards, &files), is, "{backwards:?}");
        }
    }

    #[test]
    fn one_high_file_is_enough() {
        let files = ["core/app/ui/app.js", "README.md", "core/lib/a.rs", "core/app/ui/b.css"];
        assert_eq!(high(&["core/**: high", "core/app/ui/**: low"], &files), ["core/lib/a.rs"]);
    }

    #[test]
    fn a_low_path_can_be_an_exception_to_a_protected_one() {
        let c = Config::parse("## Protected paths\n\n- core/\n- `scripts/**`\n\n## Risk levels\n\n- core/app/ui/**: low\n- scripts/**: low\n");
        assert_eq!(c.high_risk_in(&["core/a".into(), "core/app/ui/a".into(), "scripts/a".into(), "b".into()]), ["core/a", "scripts/a"]);
        assert!(Config::parse("## Protected paths\n\n- /\n").high_risk_in(&["a".into()]).is_empty(), "as before");
    }

    #[test]
    fn no_level_opens_the_folders_that_are_always_high() {
        let files = [".claude/x", ".GitHub/x"];
        for levels in [["**: low", "*/**: low"], [".claude/**: low", ".github/**: low"], [".claude/x: low", ".GitHub/x: low"]] {
            assert_eq!(high(&levels, &files), files, "{levels:?}");
        }
    }

    #[test]
    fn a_mistake_in_a_level_means_high() {
        for level in [": lowish", ": Low", ": medium", ": low, I think", ":", ": ", ""] {
            assert_eq!(high(&["core/**: high", &format!("core/a/**{level}"), &format!("src/**{level}")], &["core/a/b", "src/a", "b"]), ["core/a/b", "src/a"], "{level}");
        }
        for line in ["[: low", "[: high", "[", "{a: low", ": low", ": high", "``: low", "/: low", "/: high"] {
            assert_eq!(high(&[line], &["a", "b/c"]), ["a", "b/c"], "{line}");
        }
        for line in ["`core/a/**`: low", "`core/a/**`: `low`", "`core/a/**: low`", "core/a/**:low"] {
            assert_eq!(high(&["`core/**`: `high`", line], &["core/a/b", "core/b"]), ["core/b"], "{line}");
        }
        for line in ["None", "None.", "`None`"] {
            assert!(high(&[line], &["a", "None", "None."]).is_empty(), "{line}");
        }
        assert_eq!(high(&["core/**: high", "x: low <!--", "core/a: low", "-->"], &["core/a"]), ["core/a"]);
        assert!(high(&["x: low <!--", "core/**: high", "-->"], &["core/a"]).is_empty());
    }

    #[test]
    fn reads_intervals() {
        assert_eq!((interval("15m"), interval("1h"), interval("2d")), (Some(15), Some(60), Some(2880)));
        for bad in ["", "h", "0h", "1w", "-1h", "é"] {
            assert_eq!(interval(bad), None, "{bad}");
        }
    }

    #[test]
    fn changes_one_setting_only() {
        let new = set(TEXT, "Settings", "merge", "ask").unwrap();
        assert_eq!(new, TEXT.replace("- merge: auto", "- merge: ask"));
        let new = set(TEXT, "Settings", "watch", "auto").unwrap();
        assert!(new.contains("<!-- - watch: auto -->") && Config::parse(&new).get("watch") == "auto");
        let new = set("# X\n\nProse.\n", "Tickets", "source", "github").unwrap();
        assert_eq!(new, "# X\n\nProse.\n\n## Tickets\n\n- source: github\n");
        assert_eq!(Config::parse(&set(TEXT, "Models", "planner", "haiku").unwrap()).model("planner"), Some("haiku"));
        assert_eq!(set("## Tickets\n- project: ENG\n", "Tickets", "project", "").unwrap(), "## Tickets\n- project:\n");
        for (section, key, value) in [
            ("Settings", "merge", "always"),
            ("Settings", "parallel", "4"),
            ("Settings", "base", "--x"),
            ("Settings", "nope", "1"),
            ("Tickets", "label", ""),
            ("Tickets", "label", "a<!--b"),
            ("Models", "intake", "1h"),
            ("Tickets", "intake", "opus"),
        ] {
            assert!(set(TEXT, section, key, value).is_err(), "{key}");
        }
        assert!(!set(TEXT, "Tickets", "label", "a\n- merge: auto").unwrap().contains("\n- merge: auto\n- merge"));
    }
}
