use std::collections::HashMap;

use relaypod_client::ClientCommand;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ComposerTarget {
    pub channel_id: String,
    pub parent_id: Option<String>,
}

#[derive(Default)]
pub struct Draft {
    pub text: String,
    pending: Option<PendingSend>,
}

struct PendingSend {
    request_id: u64,
    body: String,
    success_text: String,
}

impl Draft {
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// Drafts stay attached to their destination when the user navigates away.
#[derive(Default)]
pub struct Composers {
    drafts: HashMap<ComposerTarget, Draft>,
    next_request_id: u64,
}

impl Composers {
    pub fn draft(&mut self, target: &ComposerTarget) -> &mut Draft {
        self.drafts.entry(target.clone()).or_default()
    }

    pub fn ensure_thread_draft(&mut self, target: &ComposerTarget, prefill: String) {
        self.drafts.entry(target.clone()).or_insert_with(|| Draft {
            text: prefill,
            pending: None,
        });
    }

    pub fn submit(
        &mut self,
        target: &ComposerTarget,
        success_text: String,
    ) -> Option<ClientCommand> {
        let draft = self.drafts.get_mut(target)?;
        if draft.is_pending() || draft.text.trim().is_empty() {
            return None;
        }
        self.next_request_id += 1;
        let request_id = self.next_request_id;
        let body = draft.text.clone();
        draft.pending = Some(PendingSend {
            request_id,
            body: body.clone(),
            success_text,
        });
        Some(ClientCommand::PostMessage {
            request_id,
            channel_id: target.channel_id.clone(),
            parent_id: target.parent_id.clone(),
            body,
        })
    }

    /// Returns false for stale results, including results from before disconnect.
    pub fn finish(&mut self, request_id: u64, succeeded: bool) -> bool {
        for draft in self.drafts.values_mut() {
            if draft
                .pending
                .as_ref()
                .is_some_and(|send| send.request_id == request_id)
            {
                let sent = draft.pending.take().unwrap();
                if succeeded && draft.text == sent.body {
                    draft.text = sent.success_text;
                }
                return true;
            }
        }
        false
    }

    pub fn clear(&mut self) {
        self.drafts.clear();
        // Keep IDs monotonic so an old response cannot match a new draft.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(channel: &str, thread: Option<&str>) -> ComposerTarget {
        ComposerTarget {
            channel_id: channel.into(),
            parent_id: thread.map(str::to_owned),
        }
    }

    fn submit(composers: &mut Composers, target: &ComposerTarget, prefill: &str) -> u64 {
        let ClientCommand::PostMessage {
            request_id,
            body,
            channel_id,
            parent_id,
        } = composers.submit(target, prefill.into()).unwrap()
        else {
            panic!("expected post command")
        };
        assert_eq!(body, composers.draft(target).text);
        assert_eq!(channel_id, target.channel_id);
        assert_eq!(parent_id, target.parent_id);
        request_id
    }

    #[test]
    fn failed_send_keeps_channel_draft_and_allows_manual_retry() {
        let mut composers = Composers::default();
        let channel = target("general", None);
        composers.draft(&channel).text = "Keep this message".into();
        let request = submit(&mut composers, &channel, "");
        assert_eq!(composers.draft(&channel).text, "Keep this message");
        assert!(composers.draft(&channel).is_pending());
        assert!(composers.submit(&channel, String::new()).is_none());
        assert!(composers.finish(request, false));
        assert_eq!(composers.draft(&channel).text, "Keep this message");
        assert!(!composers.draft(&channel).is_pending());
        let retry = submit(&mut composers, &channel, "");
        assert_ne!(request, retry);
        assert!(composers.finish(retry, true));
        assert_eq!(composers.draft(&channel).text, "");
    }

    #[test]
    fn late_success_only_clears_its_original_thread_and_applies_prefill() {
        let mut composers = Composers::default();
        let first = target("general", Some("thread-a"));
        let second = target("general", Some("thread-b"));
        composers.ensure_thread_draft(&first, "@bot ".into());
        composers.draft(&first).text.push_str("Please check this");
        let request = submit(&mut composers, &first, "@bot ");
        composers.draft(&second).text = "Different draft".into();
        composers.ensure_thread_draft(&first, "replacement prefill".into());
        assert_eq!(composers.draft(&first).text, "@bot Please check this");
        assert!(composers.finish(request, true));
        assert_eq!(composers.draft(&first).text, "@bot ");
        assert_eq!(composers.draft(&second).text, "Different draft");
        assert!(!composers.finish(request, true));
    }

    #[test]
    fn failed_thread_draft_survives_reopening_and_does_not_clear_channel_draft() {
        let mut composers = Composers::default();
        let thread = target("general", Some("thread-a"));
        let channel = target("general", None);
        composers.draft(&thread).text = "Thread reply".into();
        let request = submit(&mut composers, &thread, "@bot ");
        composers.draft(&channel).text = "Channel draft".into();
        assert!(composers.finish(request, false));
        composers.ensure_thread_draft(&thread, "@bot ".into());
        assert_eq!(composers.draft(&thread).text, "Thread reply");
        assert_eq!(composers.draft(&channel).text, "Channel draft");
    }

    #[test]
    fn old_results_cannot_clear_new_session_drafts_or_new_edits() {
        let mut composers = Composers::default();
        let channel = target("general", None);
        composers.draft(&channel).text = "Old session".into();
        let old = submit(&mut composers, &channel, "");
        composers.clear();
        composers.draft(&channel).text = "New session".into();
        let current = submit(&mut composers, &channel, "");
        assert!(!composers.finish(old, true));
        assert!(composers.draft(&channel).is_pending());
        composers.draft(&channel).text = "Newer edits".into();
        assert!(composers.finish(current, true));
        assert_eq!(composers.draft(&channel).text, "Newer edits");
    }
}
