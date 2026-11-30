//! Path-aware index query filter (substring / path-like / glob).

pub(crate) fn is_index_hit(query: &str, path: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    if q.contains('*') || q.contains('?') {
        return path_glob_hit(q, path);
    }
    let segments: Vec<&str> = q
        .split(|c| c == '/' || c == '\\')
        .filter(|s| !s.is_empty())
        .collect();
    if segments.is_empty() {
        return false;
    }
    if segments.len() == 1 {
        return is_direct_name_hit(segments[0], path);
    }
    let parts: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return false;
    }
    let name = parts[parts.len() - 1];
    let ancestors = &parts[..parts.len() - 1];
    let mut from = 0usize;
    for seg in &segments[..segments.len() - 1] {
        let needle = seg.to_lowercase();
        let found = ancestors[from..]
            .iter()
            .position(|a| a.to_lowercase() == needle);
        match found {
            Some(i) => from += i + 1,
            None => return false,
        }
    }
    name.to_lowercase()
        .contains(&segments[segments.len() - 1].to_lowercase())
}

fn is_direct_name_hit(query: &str, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.to_lowercase().contains(&query.to_lowercase())
}

/// Restic-like path glob: `*` / `?` do not cross `/`.
/// Leading `/` on the pattern anchors at path start (no suffix match).
fn path_glob_hit(pattern: &str, path: &str) -> bool {
    let anchored = pattern.starts_with('/');
    let path = path.trim_start_matches('/');
    let pattern = pattern.trim_start_matches('/');
    if path_glob_segments(pattern, path) {
        return true;
    }
    if anchored {
        return false;
    }
    let mut rest = path;
    while let Some(i) = rest.find('/') {
        rest = &rest[i + 1..];
        if path_glob_segments(pattern, rest) {
            return true;
        }
    }
    false
}

fn path_glob_segments(pattern: &str, path: &str) -> bool {
    let p_segs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let t_segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match_segs(&p_segs, &t_segs)
}

fn match_segs(p: &[&str], t: &[&str]) -> bool {
    match (p.first(), t.first()) {
        (None, None) => true,
        (Some(pat), _) if *pat == "**" => (0..=t.len()).any(|i| match_segs(&p[1..], &t[i..])),
        (Some(pat), Some(seg)) => {
            if !seg_glob_ci(pat, seg) {
                return false;
            }
            match_segs(&p[1..], &t[1..])
        }
        _ => false,
    }
}

fn seg_glob_ci(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    fn rec(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => (0..=t.len()).any(|i| rec(&p[1..], &t[i..])),
            (Some('?'), Some(_)) => rec(&p[1..], &t[1..]),
            (Some(a), Some(b)) if a == b => rec(&p[1..], &t[1..]),
            _ => false,
        }
    }
    rec(&p, &t)
}

#[cfg(test)]
#[path = "search_index_filter_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "search_index_filter_find_tests.rs"]
mod find_tests;
