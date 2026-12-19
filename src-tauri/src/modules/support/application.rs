//! Support policy and payloads.
//!
//! The commands are responsible only for choosing native dialogs/openers and delegate validation
//! and file persistence here.

use std::path::Path;

/// Runtime port for writing support text selected through the native dialog.
pub(crate) trait TextFileWriter: Send + Sync {
    fn write(&self, path: &Path, content: &str) -> anyhow::Result<()>;
}

// The frontend names the page it wants and never sends an address.
const NEW_ISSUE_URL: &str = "https://github.com/gualask/fyler/issues/new";
pub(crate) const LATEST_RELEASE_URL: &str = "https://github.com/gualask/fyler/releases/latest";
/// GitHub rejects an address that is too long: past this length the form opens blank.
const MAX_NEW_ISSUE_URL_LENGTH: usize = 8_000;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
/// Minimal app metadata surfaced to the frontend for diagnostics/UI.
pub(crate) struct AppMetadataPayload {
    pub(crate) app_name: String,
    pub(crate) version: String,
    pub(crate) identifier: String,
    pub(crate) platform: String,
    pub(crate) arch: String,
}

/// Builds the stable diagnostics payload from values supplied by the runtime.
pub(crate) fn app_metadata(
    app_name: String,
    version: String,
    identifier: String,
    platform: String,
    arch: String,
) -> AppMetadataPayload {
    AppMetadataPayload {
        app_name,
        version,
        identifier,
        platform,
        arch,
    }
}

/// How the new-issue form opens: with the text already in it, or blank when it does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NewIssueForm {
    Prefilled,
    BlankFallback,
}

/// Address of the new-issue form for a report, and the way it opens.
pub(crate) fn new_issue_page(title: &str, body: &str) -> (String, NewIssueForm) {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("title", title)
        .append_pair("body", body)
        .finish();
    let prefilled = format!("{NEW_ISSUE_URL}?{query}");
    if prefilled.len() <= MAX_NEW_ISSUE_URL_LENGTH {
        (prefilled, NewIssueForm::Prefilled)
    } else {
        (NEW_ISSUE_URL.to_string(), NewIssueForm::BlankFallback)
    }
}

/// Saves support text through the focused runtime writer.
pub(crate) fn save_text_file<W: TextFileWriter + ?Sized>(
    writer: &W,
    path: &Path,
    content: &str,
) -> anyhow::Result<()> {
    writer.write(path, content)
}

#[cfg(test)]
mod tests {
    use super::{MAX_NEW_ISSUE_URL_LENGTH, NEW_ISSUE_URL, NewIssueForm, new_issue_page};

    #[test]
    fn a_report_that_fits_is_written_in_the_form() {
        let (page, form) = new_issue_page("Export & merge failed", "Line one\nPiù pagine?");

        assert_eq!(form, NewIssueForm::Prefilled);
        let page = url::Url::parse(&page).expect("new issue address");
        assert!(page.as_str().starts_with(NEW_ISSUE_URL));
        assert_eq!(
            page.query_pairs().into_owned().collect::<Vec<_>>(),
            [
                ("title".to_string(), "Export & merge failed".to_string()),
                ("body".to_string(), "Line one\nPiù pagine?".to_string()),
            ]
        );
    }

    #[test]
    fn a_report_too_long_for_an_address_opens_a_blank_form() {
        let body = "x".repeat(MAX_NEW_ISSUE_URL_LENGTH);

        assert_eq!(
            new_issue_page("Export failed", &body),
            (NEW_ISSUE_URL.to_string(), NewIssueForm::BlankFallback)
        );
    }

    #[test]
    fn form_names_keep_the_wire_contract() {
        assert_eq!(
            serde_json::to_value([NewIssueForm::Prefilled, NewIssueForm::BlankFallback]).unwrap(),
            serde_json::json!(["prefilled", "blank_fallback"])
        );
    }
}
