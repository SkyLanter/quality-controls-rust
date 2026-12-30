#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    Unclaimed,
    Overdue,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobState {
    Queued {
        runnable: bool,
        age_seconds: u64,
    },
    Running {
        overdue: bool,
    },
    Failed {
        terminal_evidence: bool,
        idempotent: bool,
        retries_taken: u32,
    },
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncidentReport {
    pub job_id: String,
    pub kind: IssueKind,
    pub may_retry: bool,
}

pub const UNCLAIMED_MIN_AGE_SECONDS: u64 = 900;
pub const JOB_ID_MAX_BYTES: usize = 64;

pub fn validate_job_id(job_id: &str) -> bool {
    let bytes = job_id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= JOB_ID_MAX_BYTES
        && bytes
            .iter()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

fn issue_kind_for(state: &JobState) -> Option<IssueKind> {
    match state {
        JobState::Queued {
            runnable,
            age_seconds,
        } => {
            if *runnable && *age_seconds >= UNCLAIMED_MIN_AGE_SECONDS {
                Some(IssueKind::Unclaimed)
            } else {
                None
            }
        }
        JobState::Running { overdue } => {
            if *overdue {
                Some(IssueKind::Overdue)
            } else {
                None
            }
        }
        JobState::Failed {
            terminal_evidence, ..
        } => {
            if *terminal_evidence {
                Some(IssueKind::Failed)
            } else {
                None
            }
        }
        JobState::Other => None,
    }
}

fn retry_permitted_for(state: &JobState) -> bool {
    match state {
        JobState::Failed {
            terminal_evidence,
            idempotent,
            retries_taken,
        } => *terminal_evidence && *idempotent && *retries_taken == 0,
        _ => false,
    }
}

pub fn select_incident(
    job_id: &str,
    state: &JobState,
    prior_delivered: Option<(&str, IssueKind)>,
) -> Option<IncidentReport> {
    if !validate_job_id(job_id) {
        return None;
    }

    let kind = issue_kind_for(state)?;

    if let Some((prior_id, prior_kind)) = prior_delivered {
        if prior_id == job_id && prior_kind == kind {
            return None;
        }
    }

    let may_retry = retry_permitted_for(state);

    Some(IncidentReport {
        job_id: job_id.to_owned(),
        kind,
        may_retry,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(terminal_evidence: bool, idempotent: bool, retries_taken: u32) -> JobState {
        JobState::Failed {
            terminal_evidence,
            idempotent,
            retries_taken,
        }
    }

    #[test]
    fn same_id_changed_kind_from_unclaimed_to_failed_alerts() {
        let state = failed(true, true, 0);
        let report = select_incident("job-1", &state, Some(("job-1", IssueKind::Unclaimed)))
            .expect("changed issue kind must alert");
        assert_eq!(report.job_id, "job-1");
        assert_eq!(report.kind, IssueKind::Failed);
        assert!(report.may_retry);
    }

    #[test]
    fn same_id_same_kind_is_suppressed_even_when_retryable() {
        let state = failed(true, true, 0);
        assert!(retry_permitted_for(&state));
        let report = select_incident("job-1", &state, Some(("job-1", IssueKind::Failed)));
        assert_eq!(report, None);
    }

    #[test]
    fn different_id_emits() {
        let state = JobState::Queued {
            runnable: true,
            age_seconds: 900,
        };
        let report = select_incident("job-2", &state, Some(("job-1", IssueKind::Unclaimed)))
            .expect("different job id must not be suppressed");
        assert_eq!(report.job_id, "job-2");
        assert_eq!(report.kind, IssueKind::Unclaimed);
        assert!(!report.may_retry);
    }

    #[test]
    fn missing_terminal_evidence_is_rejected() {
        let state = failed(false, true, 0);
        assert_eq!(select_incident("job-1", &state, None), None);
    }

    #[test]
    fn invalid_job_ids_are_rejected() {
        let state = JobState::Running { overdue: true };

        for bad in [
            "",
            "Job-1",
            "job_1",
            "job 1",
            "job/1",
            "jöb-1",
        ] {
            assert!(!validate_job_id(bad), "expected invalid: {bad:?}");
            assert_eq!(select_incident(bad, &state, None), None);
        }

        let sixty_four = "a".repeat(64);
        let sixty_five = "a".repeat(65);
        assert!(validate_job_id(&sixty_four));
        assert!(!validate_job_id(&sixty_five));
        assert_eq!(select_incident(&sixty_five, &state, None), None);
        assert!(select_incident(&sixty_four, &state, None).is_some());
    }

    #[test]
    fn threshold_and_nonactionable_states() {
        let below = JobState::Queued {
            runnable: true,
            age_seconds: 899,
        };
        let at = JobState::Queued {
            runnable: true,
            age_seconds: 900,
        };
        let not_runnable = JobState::Queued {
            runnable: false,
            age_seconds: 10_000,
        };
        let running_ok = JobState::Running { overdue: false };
        let running_overdue = JobState::Running { overdue: true };

        assert_eq!(select_incident("job-1", &below, None), None);
        assert_eq!(
            select_incident("job-1", &at, None).map(|r| r.kind),
            Some(IssueKind::Unclaimed)
        );
        assert_eq!(select_incident("job-1", &not_runnable, None), None);
        assert_eq!(select_incident("job-1", &running_ok, None), None);

        let overdue = select_incident("job-1", &running_overdue, None)
            .expect("overdue running job must alert");
        assert_eq!(overdue.kind, IssueKind::Overdue);
        assert!(!overdue.may_retry);

        assert_eq!(select_incident("job-1", &JobState::Other, None), None);
    }

    #[test]
    fn retry_permission_is_exclusive_to_retryable_failed_incidents() {
        let retryable = select_incident("job-1", &failed(true, true, 0), None)
            .expect("terminal failed job must alert");
        assert_eq!(retryable.kind, IssueKind::Failed);
        assert!(retryable.may_retry);

        let not_idempotent = select_incident("job-1", &failed(true, false, 0), None)
            .expect("terminal failed job must alert");
        assert_eq!(not_idempotent.kind, IssueKind::Failed);
        assert!(!not_idempotent.may_retry);

        let retried = select_incident("job-1", &failed(true, true, 1), None)
            .expect("terminal failed job must alert");
        assert_eq!(retried.kind, IssueKind::Failed);
        assert!(!retried.may_retry);

        let queued = select_incident(
            "job-1",
            &JobState::Queued {
                runnable: true,
                age_seconds: 900,
            },
            None,
        )
        .expect("unclaimed job must alert");
        assert!(!queued.may_retry);

        let overdue = select_incident("job-1", &JobState::Running { overdue: true }, None)
            .expect("overdue job must alert");
        assert!(!overdue.may_retry);
    }

    #[test]
    fn issue_kinds_are_distinct_for_same_job() {
        let id = "same-job";
        let unclaimed = select_incident(
            id,
            &JobState::Queued {
                runnable: true,
                age_seconds: 900,
            },
            None,
        )
        .unwrap();
        let overdue = select_incident(id, &JobState::Running { overdue: true }, None).unwrap();
        let failed_report = select_incident(id, &failed(true, true, 0), None).unwrap();

        assert_ne!(unclaimed.kind, overdue.kind);
        assert_ne!(unclaimed.kind, failed_report.kind);
        assert_ne!(overdue.kind, failed_report.kind);
    }
}