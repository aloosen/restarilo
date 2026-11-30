//! Path-aware index query filter (substring / path-like / glob).

pub(crate) fn is_index_hit(query: &str, path: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    if q.contains('*') || q.contains('?') {
        return path_glob_ci(q, path);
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

fn path_glob_ci(pattern: &str, path: &str) -> bool {
    let p: Vec<char> = pattern.chars().flat_map(|c| c.to_lowercase()).collect();
    let t: Vec<char> = path.chars().flat_map(|c| c.to_lowercase()).collect();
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
mod tests {
    use super::*;

    #[test]
    fn path_like_requires_ancestor_segment() {
        assert!(is_index_hit(
            "documents/report",
            "/backup/documents/2024/report.pdf"
        ));
        assert!(!is_index_hit("documents/report", "/backup/other/report.pdf"));
        assert!(is_index_hit("report", "/backup/other/report.pdf"));
    }
}
