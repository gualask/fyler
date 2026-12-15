use serde::Serialize;

/// Versioned progress payload shared by workflow-owned operation transports.
///
/// The event name is stable across workflows; `operation` and `phase` keep the payload
/// extensible without making one workflow depend on another workflow's phase vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OperationProgressEnvelope {
    pub(crate) version: u8,
    pub(crate) operation: &'static str,
    pub(crate) phase: &'static str,
    pub(crate) percentage: u8,
}

pub(crate) const OPERATION_PROGRESS_EVENT: &str = "operation-progress";

impl OperationProgressEnvelope {
    pub(crate) const VERSION: u8 = 1;

    /// The envelope of one progress step; each workflow passes its own operation name.
    pub(crate) const fn new(operation: &'static str, phase: &'static str, percentage: u8) -> Self {
        Self {
            version: Self::VERSION,
            operation,
            phase,
            percentage,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OperationProgressEnvelope;

    #[test]
    fn serializes_the_versioned_envelope_with_the_operation_it_is_given() {
        let payload = OperationProgressEnvelope::new("some-operation", "some-phase", 42);

        assert_eq!(
            serde_json::to_value(payload).expect("progress envelope should serialize"),
            serde_json::json!({
                "version": 1,
                "operation": "some-operation",
                "phase": "some-phase",
                "percentage": 42,
            })
        );
    }
}
