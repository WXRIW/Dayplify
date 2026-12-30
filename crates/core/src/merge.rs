//! Replaying a later-arriving edit can change an earlier automatic merge.
//! Keep the provenance of the value the editor actually saw, not just the
//! last raw operation. No merge produces an extra upload or a new task.
use crate::model::MAX_NOTES;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

// Bound both the wire overhead and the work needed to reconstruct a base.
const MAX_SOURCES: usize = 32;

#[derive(Debug)]
struct Revision {
    value: Value,
    parent: Option<Uuid>,
    // A synthetic revision combines the previous head and this raw edit.
    incoming: Option<Uuid>,
    // Only a positional merge against this exact base proves its rows
    // still correspond. Never infer that from the resulting text alone.
    aligned_to: Option<Uuid>,
}

#[derive(Debug, Default)]
pub(crate) struct History(BTreeMap<Uuid, Revision>);

fn revision_id(field: &str, event: Uuid, value: &Value) -> Uuid {
    let mut hash = Sha256::new();
    if let Some(text) = value.as_str() {
        // Preserve the note IDs used by existing databases.
        hash.update(b"dayplify:notes:v1");
        hash.update(event.as_bytes());
        hash.update(text);
    } else {
        hash.update(b"dayplify:step:v1");
        hash.update(event.as_bytes());
        hash.update(field);
        hash.update(value.to_string());
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

// Preserve the position of edits to adjacent or identical lines. If a line
// moved or the counts differ, let diff3 align the insertions and deletions.
fn merge_aligned(base: &str, current: &str, edit: &str, mode: NoteMerge) -> Option<(String, bool)> {
    let originals: HashSet<_> = base.split_inclusive('\n').collect();
    let mut current = current.split_inclusive('\n');
    let mut edit = edit.split_inclusive('\n');
    let mut merged = String::new();
    let mut conflict = false;
    let mut changes = [0; 2];
    let mut reused = [false; 2];
    for original in base.split_inclusive('\n') {
        let (left, right) = (current.next()?, edit.next()?);
        for (side, line) in [left, right].into_iter().enumerate() {
            if line == original || (side == 0 && matches!(mode, NoteMerge::ContinueAligned)) {
                continue;
            }
            changes[side] += 1;
            reused[side] |= originals.contains(line);
            // A single replacement can copy an existing line, but cannot
            // relocate it. Legacy editors treated even one copy as a move.
            if reused[side] && (changes[side] > 1 || mode.diff_first()) {
                return None;
            }
        }
        if right == original {
            merged.push_str(left);
        } else {
            conflict |= left != original && left != right;
            merged.push_str(right);
        }
    }
    (current.next().is_none() && edit.next().is_none()).then_some((merged, conflict))
}

// Windows and web editors submit LF even for imported CRLF notes. Compare
// logical lines during a merge, leaving the raw revisions intact for history.
fn note_lines(versions: [&str; 3]) -> [Cow<'_, str>; 3] {
    // Keep existing CRLF merges byte-for-byte, including their revision IDs.
    if !versions.iter().any(|s| s.contains('\r'))
        || !versions
            .iter()
            .flat_map(|s| s.split_inclusive('\n'))
            .any(|line| line.ends_with('\n') && !line.ends_with("\r\n"))
    {
        return versions.map(Cow::Borrowed);
    }
    versions.map(|text| {
        if text.contains('\r') {
            Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
        } else {
            Cow::Borrowed(text)
        }
    })
}

#[derive(Clone, Copy)]
enum NoteMerge {
    AlignedFirst,
    ContinueAligned,
    // Used only to reconstruct an exact revision named by an older editor.
    LegacyNormalized,
    LegacyRaw,
}

impl NoteMerge {
    fn for_base(previous: Option<Uuid>, base: Uuid) -> Self {
        if previous == Some(base) {
            Self::ContinueAligned
        } else {
            Self::AlignedFirst
        }
    }

    fn diff_first(self) -> bool {
        matches!(self, Self::LegacyNormalized | Self::LegacyRaw)
    }
}

struct Merged {
    value: Value,
    conflict: bool,
    aligned: bool,
}

// A line diff can treat the newline before an append as a replacement
// of the last line, conflicting even with a change to the preceding line.
// Accept only a pure append and one replacement among the original rows.
fn merge_append(base: &str, current: &str, edit: &str) -> Option<String> {
    append_to_revised(base, current, edit).or_else(|| append_to_revised(base, edit, current))
}

fn append_to_revised(base: &str, extended: &str, revised: &str) -> Option<String> {
    let suffix = extended.strip_prefix(base)?;
    if base.is_empty()
        || suffix.is_empty()
        || (!base.ends_with('\n') && !suffix.starts_with('\n') && !suffix.starts_with("\r\n"))
        || base.ends_with('\n') != revised.ends_with('\n')
        || base.lines().count() != revised.lines().count()
        || base.lines().last() == extended.lines().last()
    {
        return None;
    }
    let mut changes = base.lines().zip(revised.lines()).filter(|(a, b)| a != b);
    changes.next()?;
    changes
        .next()
        .is_none()
        .then(|| format!("{revised}{suffix}"))
}

// Without a standalone LF, a bare CR can hide multiple rows in one diff
// line. Retry only ambiguous merges with a clean positional match or append.
fn merge_cr_rows(versions: [&str; 3]) -> Option<String> {
    if !versions
        .iter()
        .any(|s| s.lines().any(|line| line.contains('\r')))
    {
        return None;
    }
    let [base, current, edit] = versions.map(|s| s.replace("\r\n", "\n").replace('\r', "\n"));
    let text = match merge_aligned(&base, &current, &edit, NoteMerge::AlignedFirst) {
        Some((text, false)) => text,
        Some((_, true)) => return None,
        None => merge_append(&base, &current, &edit)?,
    };
    if versions.iter().all(|s| !s.contains('\n')) {
        Some(text.replace('\n', "\r"))
    } else {
        Some(text)
    }
}

fn merge_notes(versions: [&str; 3], mode: NoteMerge) -> Option<Merged> {
    let [base, current, edit] = match mode {
        NoteMerge::LegacyRaw => versions.map(Cow::Borrowed),
        _ => note_lines(versions),
    };
    let aligned = || {
        merge_aligned(&base, &current, &edit, mode).map(|(text, conflict)| (text, conflict, true))
    };
    let diff = || {
        diffy::merge(&base, &current, &edit)
            .ok()
            .map(|text| (text, false, false))
    };
    // Even a successful diff can align a repeated line to the wrong copy,
    // turning two independent replacements into an insertion and a replacement.
    let merged = if mode.diff_first() {
        diff().or_else(aligned)
    } else {
        aligned().or_else(diff)
    }
    .or_else(|| merge_append(&base, &current, &edit).map(|text| (text, false, false)));
    let (text, conflict, aligned) = if !mode.diff_first() && !matches!(merged, Some((_, false, _)))
    {
        merge_cr_rows([&base, &current, &edit])
            .map(|text| (text, false, false))
            .or(merged)
    } else {
        merged
    }?;
    (text.len() <= MAX_NOTES).then_some(Merged {
        value: Value::String(text),
        conflict,
        aligned,
    })
}

// A partial merge has both a new head and a conflict to retain. Only the
// conflicting property or line uses the later edit in the replay order.
fn combine(
    field: &str,
    base: &Value,
    current: &Value,
    edit: &Value,
    mode: NoteMerge,
) -> Option<Merged> {
    if field == "notes" {
        return merge_notes([base.as_str()?, current.as_str()?, edit.as_str()?], mode);
    }
    // Renaming and checking a step are independent. Never turn a deletion
    // into an empty step, or silently combine incompatible renames.
    let (base, current, edit) = (base.as_object()?, current.as_object()?, edit.as_object()?);
    let mut merged = edit.clone();
    let mut conflict = false;
    for key in base.keys().chain(current.keys()) {
        let left = current.get(key);
        if left == base.get(key) || left == edit.get(key) {
            continue;
        }
        if edit.get(key) != base.get(key) {
            conflict = true;
            continue;
        }
        match left {
            Some(v) => {
                merged.insert(key.clone(), v.clone());
            }
            None => {
                merged.remove(key);
            }
        }
    }
    Some(Merged {
        value: Value::Object(merged),
        conflict,
        aligned: false,
    })
}

impl History {
    pub(crate) fn remember(&mut self, id: Uuid, value: Value, parent: Option<Uuid>) {
        self.0.insert(
            id,
            Revision {
                value,
                parent,
                incoming: None,
                aligned_to: None,
            },
        );
    }

    // Extra entries in the existing parent map are ignored by older readers.
    // They contain only operation IDs, never a duplicate copy of the note.
    pub(crate) fn describe(
        &self,
        field: &str,
        mut head: Uuid,
        parents: &mut BTreeMap<String, Uuid>,
    ) {
        let mut sources = Vec::new();
        while let Some(rev) = self.0.get(&head) {
            if sources.len() == MAX_SOURCES {
                return;
            }
            if let (Some(left), Some(right)) = (rev.parent, rev.incoming) {
                sources.push(right);
                head = left;
            } else {
                if !sources.is_empty() {
                    sources.push(head);
                    for (i, id) in sources.into_iter().rev().enumerate() {
                        parents.insert(format!("@{field}:{i}"), id);
                    }
                }
                return;
            }
        }
    }

    fn reconstruct(
        &self,
        field: &str,
        parents: &BTreeMap<String, Uuid>,
        target: Uuid,
    ) -> Option<Value> {
        let first = *parents.get(&format!("@{field}:0"))?;
        let replay = |legacy: Option<NoteMerge>| {
            let mut id = first;
            let mut value = self.0.get(&id)?.value.clone();
            let mut aligned_to = None;
            for i in 1..MAX_SOURCES {
                let Some(right) = parents.get(&format!("@{field}:{i}")) else {
                    break;
                };
                let raw = self.0.get(right)?;
                let parent = raw.parent?;
                let base = &self.0.get(&parent)?.value;
                let mode = legacy.unwrap_or_else(|| NoteMerge::for_base(aligned_to, parent));
                let merged = combine(field, base, &value, &raw.value, mode)?;
                aligned_to = merged.aligned.then_some(parent);
                value = merged.value;
                id = revision_id(field, *right, &value);
            }
            // Only use the exact version named by the editor.
            (id == target).then_some(value)
        };
        let current = replay(None);
        if current.is_some() || field != "notes" {
            return current;
        }
        // The earlier positional merge checked both sides anew at every step.
        replay(Some(NoteMerge::AlignedFirst))
            .or_else(|| replay(Some(NoteMerge::LegacyNormalized)))
            .or_else(|| replay(Some(NoteMerge::LegacyRaw)))
    }

    pub(crate) fn apply(
        &mut self,
        field: &str,
        event: Uuid,
        parents: &BTreeMap<String, Uuid>,
        previous: Option<Uuid>,
        value: &mut Value,
    ) -> Option<(Uuid, bool)> {
        let parent = parents.get(field).copied();
        if let Some(id) = parent
            && !self.0.contains_key(&id)
            && let Some(base) = self.reconstruct(field, parents, id)
        {
            self.remember(id, base, None);
        }
        self.remember(event, value.clone(), parent);
        let Some(previous) = previous else {
            return Some((event, false));
        };
        let current = self.0.get(&previous)?;
        if parent == Some(previous) || current.value == *value {
            return Some((event, false));
        }
        let parent = parent?;
        let base = &self.0.get(&parent)?.value;
        let mode = NoteMerge::for_base(current.aligned_to, parent);
        let merged = combine(field, base, &current.value, value, mode)?;
        if *value == merged.value {
            return Some((event, merged.conflict));
        }
        let id = revision_id(field, event, &merged.value);
        self.0.insert(
            id,
            Revision {
                value: merged.value.clone(),
                parent: Some(previous),
                incoming: Some(event),
                aligned_to: merged.aligned.then_some(parent),
            },
        );
        *value = merged.value;
        Some((id, merged.conflict))
    }
}
