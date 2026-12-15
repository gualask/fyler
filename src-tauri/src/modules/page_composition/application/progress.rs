use crate::shared::operation_progress::OperationProgressEnvelope;

pub(crate) trait ProgressSink: Send + Sync {
    fn emit(&self, progress: OperationProgressEnvelope);
}

/// The name page composition progress carries on the shared operation-progress event.
const PAGE_COMPOSITION_OPERATION: &str = "page-composition";

pub(crate) fn emit(sink: &dyn ProgressSink, phase: &'static str, percentage: u8) {
    sink.emit(OperationProgressEnvelope::new(
        PAGE_COMPOSITION_OPERATION,
        phase,
        percentage,
    ));
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::{emit, OperationProgressEnvelope, ProgressSink};

    #[derive(Default)]
    struct RecordingSink(Mutex<Vec<OperationProgressEnvelope>>);

    impl ProgressSink for RecordingSink {
        fn emit(&self, progress: OperationProgressEnvelope) {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(progress);
        }
    }

    #[test]
    fn page_composition_progress_carries_its_operation_name() {
        let sink = RecordingSink::default();

        emit(&sink, "composing", 55);

        let emitted = sink.0.lock().expect("recorded progress");
        assert_eq!(
            serde_json::to_value(emitted.as_slice()).expect("progress should serialize"),
            serde_json::json!([{
                "version": 1,
                "operation": "page-composition",
                "phase": "composing",
                "percentage": 55,
            }])
        );
    }
}
