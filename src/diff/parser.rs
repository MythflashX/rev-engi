use crate::git::{DiffHunk, LineType};

#[allow(dead_code)]
pub fn count_line_changes(hunks: &[DiffHunk]) -> (usize, usize) {
    let mut additions = 0;
    let mut deletions = 0;

    for hunk in hunks {
        for line in &hunk.lines {
            match line.line_type {
                LineType::Addition => additions += 1,
                LineType::Deletion => deletions += 1,
                _ => {}
            }
        }
    }

    (additions, deletions)
}
