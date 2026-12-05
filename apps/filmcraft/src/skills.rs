//! The `fusemovie` Agent Skill: how to drive the editor, for Claude Code and Codex. It is compiled
//! in and written where each provider looks for skills when its backend starts, so no loose file
//! has to ship with the app.

use std::path::Path;

/// The skill's name (its folder) and text.
pub const NAME: &str = "fusemovie";
pub const SKILL: &str = include_str!("../skills/fusemovie/SKILL.md");

/// Write `content` to `<root>/skills/<name>/SKILL.md`, only when it changed.
pub fn install(root: &Path, name: &str, content: &str) -> Result<(), String> {
    let dir = root.join("skills").join(name);
    let file = dir.join("SKILL.md");
    if std::fs::read_to_string(&file).is_ok_and(|old| old == content) {
        return Ok(());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    std::fs::write(&file, content).map_err(|e| format!("could not write {}: {e}", file.display()))
}

/// Install the `fusemovie` skill under each root; a failure is only logged (the chat still works,
/// the instructions carry the essentials).
pub fn install_all(roots: &[&Path]) {
    for root in roots {
        if let Err(e) = install(root, NAME, SKILL) {
            log::warn!("fusemovie skill: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skill_is_written_once_where_the_provider_looks() {
        let tmp = tempfile::tempdir().unwrap();
        install(tmp.path(), NAME, SKILL).unwrap();
        let file = tmp.path().join("skills").join("fusemovie").join("SKILL.md");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), SKILL);
        // unchanged: not written again
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        install(tmp.path(), NAME, SKILL).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);
        // changed: replaced
        install(tmp.path(), NAME, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
    }

    #[test]
    fn the_skill_has_its_frontmatter_and_the_team_command() {
        let skill = SKILL.replace('\r', "");
        assert!(skill.starts_with("---\nname: fusemovie\ndescription: "), "{}", &skill[..60]);
        assert!(SKILL.contains("team.start") && !SKILL.contains("FilmCraft"));
    }

    #[test]
    fn a_root_that_cannot_hold_it_is_an_error_not_a_panic() {
        let tmp = tempfile::tempdir().unwrap();
        let blocker = tmp.path().join("file");
        std::fs::write(&blocker, "x").unwrap();
        assert!(install(&blocker, NAME, SKILL).is_err());
        install_all(&[&blocker]);
    }
}
