//! Agent skills the app installs for its AI backends: a skill is a folder with a `SKILL.md` and
//! the files it refers to, which Claude Code and Codex load from a skills folder. The HyperFrames
//! skills (motion graphics: HTML animated and rendered to MP4) are vendored, unchanged, from
//! heygen-com/hyperframes (Apache-2.0, `vendor/hyperframes/LICENSE` and `NOTICE`), without their
//! tests and font files. The motion and editing skills in `skills_motion.rs` come from MIT
//! repositories (charlie947/motion-graphics-skills, iart-ai/motion-design-skills), edited to point
//! at HyperFrames, without fonts or binaries.

use std::path::Path;

/// The HyperFrames skills: name, then each file's path inside the skill and its bytes.
pub const HYPERFRAMES: [(&str, &[(&str, &[u8])]); 2] = [("hyperframes", HYPERFRAMES_MAIN), ("hyperframes-cli", HYPERFRAMES_CLI)];

/// The `fusemovie` skill: how to drive the editor, for Claude Code and Codex.
pub const FUSEMOVIE: &str = "fusemovie";
pub const FUSEMOVIE_SKILL: &str = include_str!("../skills/fusemovie/SKILL.md");

/// Installs the `fusemovie` skill in the skills folder `dir`; a failure is logged, never fatal (the
/// instructions carry the essentials).
pub fn install_fusemovie(dir: &Path) {
    if let Err(e) = install(dir, FUSEMOVIE, &[("SKILL.md", FUSEMOVIE_SKILL.as_bytes())]) {
        log::warn!("skill {FUSEMOVIE} not installed: {e}");
    }
}

/// The launcher every HyperFrames command goes through, inside a skills folder.
pub const HYPERFRAMES_LAUNCHER: &str = "hyperframes/scripts/plugin-cli.mjs";

/// Writes skill `name` (`files`: path inside the skill, bytes) to `dir/name`, rewriting only the
/// files that changed.
pub fn install(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> Result<(), String> {
    let root = dir.join(name);
    for (rel, bytes) in files {
        let path = root.join(rel);
        if std::fs::read(&path).is_ok_and(|old| old == *bytes) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Installs the HyperFrames skills and the open motion and editing skills (`skills_motion.rs`) in
/// `dir`; a failure is logged, never fatal (the chat still works without motion graphics).
pub fn install_hyperframes(dir: &Path) {
    for (name, files) in HYPERFRAMES.iter().chain(crate::skills_motion::MOTION_SKILLS) {
        if let Err(e) = install(dir, name, files) {
            log::warn!("skill {name} not installed: {e}");
        }
    }
}

const HYPERFRAMES_MAIN: &[(&str, &[u8])] = &[
    ("SKILL.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/SKILL.md")),
    ("assets/frame-presets/biennale-yellow/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/biennale-yellow/FRAME.md")),
    (
        "assets/frame-presets/biennale-yellow/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/biennale-yellow/caption-skin.html"),
    ),
    (
        "assets/frame-presets/biennale-yellow/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/biennale-yellow/frame-showcase.html"),
    ),
    ("assets/frame-presets/blockframe/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blockframe/FRAME.md")),
    (
        "assets/frame-presets/blockframe/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blockframe/caption-skin.html"),
    ),
    (
        "assets/frame-presets/blockframe/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blockframe/frame-showcase.html"),
    ),
    (
        "assets/frame-presets/blue-professional/FRAME.md",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blue-professional/FRAME.md"),
    ),
    (
        "assets/frame-presets/blue-professional/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blue-professional/caption-skin.html"),
    ),
    (
        "assets/frame-presets/blue-professional/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/blue-professional/frame-showcase.html"),
    ),
    ("assets/frame-presets/bold-poster/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/bold-poster/FRAME.md")),
    (
        "assets/frame-presets/bold-poster/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/bold-poster/caption-skin.html"),
    ),
    (
        "assets/frame-presets/bold-poster/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/bold-poster/frame-showcase.html"),
    ),
    ("assets/frame-presets/broadside/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/broadside/FRAME.md")),
    (
        "assets/frame-presets/broadside/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/broadside/caption-skin.html"),
    ),
    (
        "assets/frame-presets/broadside/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/broadside/frame-showcase.html"),
    ),
    ("assets/frame-presets/capsule/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/capsule/FRAME.md")),
    (
        "assets/frame-presets/capsule/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/capsule/caption-skin.html"),
    ),
    (
        "assets/frame-presets/capsule/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/capsule/frame-showcase.html"),
    ),
    ("assets/frame-presets/cartesian/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cartesian/FRAME.md")),
    (
        "assets/frame-presets/cartesian/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cartesian/caption-skin.html"),
    ),
    (
        "assets/frame-presets/cartesian/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cartesian/frame-showcase.html"),
    ),
    ("assets/frame-presets/cobalt-grid/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cobalt-grid/FRAME.md")),
    (
        "assets/frame-presets/cobalt-grid/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cobalt-grid/caption-skin.html"),
    ),
    (
        "assets/frame-presets/cobalt-grid/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/cobalt-grid/frame-showcase.html"),
    ),
    ("assets/frame-presets/code-editorial/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/code-editorial/FRAME.md")),
    (
        "assets/frame-presets/code-editorial/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/code-editorial/caption-skin.html"),
    ),
    (
        "assets/frame-presets/code-editorial/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/code-editorial/frame-showcase.html"),
    ),
    ("assets/frame-presets/coral/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/coral/FRAME.md")),
    ("assets/frame-presets/coral/caption-skin.html", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/coral/caption-skin.html")),
    (
        "assets/frame-presets/coral/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/coral/frame-showcase.html"),
    ),
    ("assets/frame-presets/creative-mode/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/creative-mode/FRAME.md")),
    (
        "assets/frame-presets/creative-mode/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/creative-mode/caption-skin.html"),
    ),
    (
        "assets/frame-presets/creative-mode/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/creative-mode/frame-showcase.html"),
    ),
    ("assets/frame-presets/daisy-days/FRAME.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/daisy-days/FRAME.md")),
    (
        "assets/frame-presets/daisy-days/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/daisy-days/caption-skin.html"),
    ),
    (
        "assets/frame-presets/daisy-days/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/daisy-days/frame-showcase.html"),
    ),
    (
        "assets/frame-presets/editorial-forest/FRAME.md",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/editorial-forest/FRAME.md"),
    ),
    (
        "assets/frame-presets/editorial-forest/caption-skin.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/editorial-forest/caption-skin.html"),
    ),
    (
        "assets/frame-presets/editorial-forest/frame-showcase.html",
        include_bytes!("../vendor/hyperframes/skills/hyperframes/assets/frame-presets/editorial-forest/frame-showcase.html"),
    ),
    ("references/captions.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/captions.md")),
    ("references/film.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/film.md")),
    ("references/format.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/format.md")),
    ("references/look.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/look.md")),
    ("references/motion.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/motion.md")),
    ("references/overlays.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/overlays.md")),
    ("references/path-tracing.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/path-tracing.md")),
    ("references/plugin-installation.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/plugin-installation.md")),
    ("references/review.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/review.md")),
    ("references/runtimes.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/runtimes.md")),
    ("references/skill-lifecycle.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/skill-lifecycle.md")),
    ("references/sound.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/sound.md")),
    ("references/spec.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/spec.md")),
    ("references/story.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/story.md")),
    ("references/storyboard-format.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/storyboard-format.md")),
    ("references/storyboard.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/storyboard.md")),
    ("references/types/3d.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/3d.md")),
    ("references/types/character.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/character.md")),
    ("references/types/data.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/data.md")),
    ("references/types/explainer.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/explainer.md")),
    ("references/types/launch.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/launch.md")),
    ("references/types/music.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/music.md")),
    ("references/types/vertical.md", include_bytes!("../vendor/hyperframes/skills/hyperframes/references/types/vertical.md")),
    ("scripts/bake-basemap.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/bake-basemap.mjs")),
    ("scripts/lib/link-safe-write.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/lib/link-safe-write.mjs")),
    ("scripts/lib/literal-media-input.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/lib/literal-media-input.mjs")),
    ("scripts/lib/main-module.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/lib/main-module.mjs")),
    ("scripts/lib/trusted-package.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/lib/trusted-package.mjs")),
    ("scripts/lib/windows-exe-search.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/lib/windows-exe-search.mjs")),
    ("scripts/locate.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/locate.mjs")),
    ("scripts/plugin-cli.mjs", include_bytes!("../vendor/hyperframes/skills/hyperframes/scripts/plugin-cli.mjs")),
];

const HYPERFRAMES_CLI: &[(&str, &[u8])] = &[
    ("SKILL.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/SKILL.md")),
    ("references/beats.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/beats.md")),
    ("references/cloud.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/cloud.md")),
    ("references/cloudrun.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/cloudrun.md")),
    ("references/compare-and-batch.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/compare-and-batch.md")),
    ("references/conventions.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/conventions.md")),
    ("references/doctor-browser.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/doctor-browser.md")),
    ("references/feedback.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/feedback.md")),
    ("references/init-and-scaffold.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/init-and-scaffold.md")),
    ("references/lambda.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/lambda.md")),
    ("references/lint-validate-inspect.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/lint-validate-inspect.md")),
    ("references/preview-render.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/preview-render.md")),
    ("references/unattended.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/unattended.md")),
    ("references/upgrade-info-misc.md", include_bytes!("../vendor/hyperframes/skills/hyperframes-cli/references/upgrade-info-misc.md")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_writes_the_skill_and_rewrites_only_what_changed() {
        let dir = std::env::temp_dir().join(format!("fusemovie-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let files: &[(&str, &[u8])] = &[("SKILL.md", b"---\nname: demo\n---\n"), ("scripts/run.mjs", b"1")];
        install(&dir, "demo", files).unwrap();
        assert_eq!(std::fs::read(dir.join("demo/SKILL.md")).unwrap(), files[0].1);
        assert_eq!(std::fs::read(dir.join("demo/scripts/run.mjs")).unwrap(), b"1");
        // A changed file is written back; the others are left alone.
        std::fs::write(dir.join("demo/scripts/run.mjs"), b"tampered").unwrap();
        install(&dir, "demo", files).unwrap();
        assert_eq!(std::fs::read(dir.join("demo/scripts/run.mjs")).unwrap(), b"1");
        // A folder where a file goes is an error, not a panic.
        let blocked = dir.join("blocked");
        std::fs::create_dir_all(blocked.join("x/SKILL.md")).unwrap();
        assert!(install(&blocked, "x", files).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fusemovie_skill_has_its_frontmatter_and_the_team_command() {
        let skill = FUSEMOVIE_SKILL.replace('\r', "");
        assert!(skill.starts_with("---\nname: fusemovie\ndescription: "), "{}", &skill[..60]);
        assert!(FUSEMOVIE_SKILL.contains("team.start") && !FUSEMOVIE_SKILL.contains("FilmCraft"));
        let dir = std::env::temp_dir().join(format!("fusemovie-skill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install_fusemovie(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("fusemovie/SKILL.md")).unwrap(), FUSEMOVIE_SKILL);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hyperframes_skills_are_embedded_with_their_launcher() {
        for (name, files) in HYPERFRAMES {
            assert!(files.iter().any(|(f, b)| *f == "SKILL.md" && b.starts_with(b"---")), "{name} has a SKILL.md");
            assert!(!files.iter().any(|(f, _)| f.ends_with(".woff2") || f.ends_with(".test.mjs")), "{name}: no fonts or tests");
        }
        assert!(HYPERFRAMES[0].1.iter().any(|(f, _)| format!("hyperframes/{f}") == HYPERFRAMES_LAUNCHER));
    }

    #[test]
    fn motion_skills_are_clean_and_install() {
        let banned = ["remotion", "gsap", "after effects", "davinci", "npx skills", "iart.ai"];
        assert!(crate::skills_motion::MOTION_SKILLS.len() >= 14);
        let dir = std::env::temp_dir().join(format!("fusemovie-motion-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install_hyperframes(&dir);
        for (name, files) in crate::skills_motion::MOTION_SKILLS {
            let skill = files.iter().find(|(f, _)| *f == "SKILL.md").map(|(_, b)| String::from_utf8_lossy(b).replace('\r', ""));
            let skill = skill.unwrap_or_default();
            assert!(skill.starts_with("---\n") && skill.contains(&format!("\nname: {name}\n")), "{name} has frontmatter with its name");
            for (f, bytes) in *files {
                let lower = f.to_lowercase();
                assert!(![".woff", ".woff2", ".ttf", ".otf", ".zip"].iter().any(|e| lower.ends_with(e)), "{name}/{f}: no fonts or archives");
                assert!(!lower.contains(".test."), "{name}/{f}: no tests");
                let text = String::from_utf8_lossy(bytes).to_lowercase();
                // The "Modified for Fusemovie" comment is the only place allowed to name what was removed.
                let text: String = text.lines().filter(|l| !l.starts_with("<!-- modified for fusemovie")).collect::<Vec<_>>().join("\n");
                for word in banned {
                    assert!(!text.contains(word), "{name}/{f} mentions {word}");
                }
                assert!(dir.join(name).join(f).is_file(), "{name}/{f} installed");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
