//! Generate sibling versions from a single immutable edit. The caller owns
//! the project lock and authorizes publication only once, after all checks.
use crate::{director, edl::Project, events, story};
use std::path::Path;

fn near(a: &Project, b: &Project) -> bool {
    if a.story.screen.dissolve != b.story.screen.dissolve
        || a.story.screen.black != b.story.screen.black
        || a.story.screen.redact != b.story.screen.redact
        || a.story.screen.fade != b.story.screen.fade
    {
        return false;
    }
    let duration = |p: &Project| {
        p.timeline
            .iter()
            .map(|s| s.source_end - s.source_start)
            .sum::<f64>()
    };
    let mut common = 0.;
    for x in &a.timeline {
        for y in &b.timeline {
            if x.source_clip_id == y.source_clip_id
                && x.video_clip_id == y.video_clip_id
                && (x.video_start - x.source_start - y.video_start + y.source_start).abs() < 0.01
                && (x.zoom - y.zoom).abs() < 0.01
            {
                common +=
                    (x.source_end.min(y.source_end) - x.source_start.max(y.source_start)).max(0.);
            }
        }
    }
    common >= 0.94 * duration(a).max(duration(b))
}
pub fn generate(p: &mut Project, cache: &Path, review: bool) -> Result<(), String> {
    let mut history = std::mem::take(&mut p.saved_cuts);
    let base = Project::from_json(history.last().ok_or("Missing base version")?)?;
    let mut cuts = Vec::<Project>::new();
    for (i, strategy) in ["balanced", "action", "benefit"].into_iter().enumerate() {
        events::stage(&format!("Trying {strategy} opening · {} of 3", i + 1));
        let mut candidate = p.clone();
        candidate.story.strategy = strategy.into();
        candidate.story.review_notes.clear();
        director::direct_with_provider(&mut candidate, false)?;
        if near(&candidate, &base) || cuts.iter().any(|other| near(other, &candidate)) {
            continue;
        }
        story::finish(&mut candidate, cache)?;
        candidate.cut_id = p.cut_id.checked_add(cuts.len()).ok_or("Too many cuts")?;
        if review {
            crate::evidence::review(&mut candidate)?
        }
        cuts.push(candidate);
    }
    if cuts.is_empty() {
        return Err("All openings use the same footage as this cut. Change the brief or unpin a moment. No versions added.".into());
    }
    let count = cuts.len();
    let mut active = cuts.remove(0);
    for cut in cuts {
        history.push(cut.to_json())
    }
    active.saved_cuts = history;
    active.story.review_note(format!(
        "{count} distinct {} saved. {} similar openings skipped. See Versions.",
        if count == 1 { "cut" } else { "cuts" },
        3 - count
    ));
    *p = active;
    Ok(())
}
