//! Documentation lint for `README.md` and the public `docs/` tree.
//!
//! The lint checks prose style, link integrity, and drift between the code and
//! the documentation. It walks the files with the `ignore` crate and scans each
//! file with `grep-searcher` and `grep-regex`.

use std::path::{Path, PathBuf};

use crate::error::{Result, XtaskError};

mod drift;
mod links;
mod prose;

/// One `file:line: rule: message` diagnostic.
pub(crate) type Diagnostics = Vec<String>;

/// Run the documentation lint.
///
/// # Errors
///
/// Returns an error when a file cannot be read or when the lint finds at least
/// one violation. The violations are printed before the error returns.
pub fn run(root: &Path) -> Result<()> {
    let files = markdown_files(root)?;
    if files.is_empty() {
        return Err(XtaskError::Layout(
            "docs-lint found no Markdown files".into(),
        ));
    }
    let mut diagnostics: Diagnostics = Vec::new();
    for path in &files {
        prose::check(path, &label(root, path), &mut diagnostics)?;
    }
    links::check(root, &files, &mut diagnostics)?;
    drift::check(root, &files, &mut diagnostics)?;
    if diagnostics.is_empty() {
        println!("docs-lint: {} files checked, no violations", files.len());
        return Ok(());
    }
    for diagnostic in &diagnostics {
        println!("{diagnostic}");
    }
    Err(XtaskError::DocsLint(format!(
        "{} documentation violation(s) found",
        diagnostics.len()
    )))
}

/// Add one diagnostic in the canonical `file:line: rule: message` shape.
pub(crate) fn report(
    diagnostics: &mut Diagnostics,
    file: &str,
    line: usize,
    rule: &str,
    message: impl std::fmt::Display,
) {
    diagnostics.push(format!("{file}:{line}: {rule}: {message}"));
}

/// Return the path used in a diagnostic, relative to the workspace root.
pub(crate) fn label(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).map_or_else(
        |_| path.to_string_lossy().into_owned(),
        |relative| {
            relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        },
    )
}

/// Collect `README.md` and every public Markdown file under `docs/`.
fn markdown_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let readme = root.join("README.md");
    if readme.is_file() {
        files.push(readme);
    }
    let mut builder = ignore::WalkBuilder::new(root.join("docs"));
    builder.standard_filters(false);
    for entry in builder.build() {
        let entry = entry.map_err(|error| XtaskError::Io(std::io::Error::other(error)))?;
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "md")
            && !path
                .components()
                .any(|component| component.as_os_str() == "internal")
        {
            files.push(path.to_path_buf());
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::label;
    use std::path::Path;

    #[test]
    fn label_uses_forward_slashes() {
        let root = Path::new("root");
        let path = root.join("docs").join("guide.md");
        assert_eq!(label(root, &path), "docs/guide.md");
    }
}
