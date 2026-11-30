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

#[test]
fn path_glob_docs_star_txt() {
    assert!(is_index_hit("docs/*.txt", "/backup/docs/report.txt"));
    assert!(is_index_hit("docs/*.txt", "docs/report.txt"));
    assert!(!is_index_hit("docs/*.txt", "/backup/other/report.txt"));
    assert!(!is_index_hit("docs/*.txt", "/backup/docs/nested/report.txt"));
}

#[test]
fn path_glob_basename_and_suffix() {
    assert!(is_index_hit("*.txt", "/backup/docs/report.txt"));
    assert!(is_index_hit("*/report.txt", "/prefix/docs/report.txt"));
    assert!(!is_index_hit("docs/*", "/backup/docsub/foo"));
}

#[test]
fn path_glob_boundary_negative() {
    assert!(!is_index_hit("docs/*", "/backup/other/docsx/file"));
}

#[test]
fn absolute_glob_stays_anchored() {
    assert!(is_index_hit("/docs/*.txt", "/docs/report.txt"));
    assert!(!is_index_hit("/docs/*.txt", "/source/docs/report.txt"));
    assert!(is_index_hit("docs/*.txt", "/source/docs/report.txt"));
}
