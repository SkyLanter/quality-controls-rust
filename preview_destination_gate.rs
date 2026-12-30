//! Offline destination quality gate.
//!
//! Inputs are already-extracted plain strings. This module performs no IO,
//! no network, no subprocess calls, and never logs or stores the destination
//! in a finding. A `Finding` carries only a record index and a `Reason`.
//!
//! `locally_mocked` is a trusted configuration flag supplied by the caller.
//! It must NEVER be derived from the destination string.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Checkout,
    Payment,
    Contact,
    StockWrite,
}

impl Action {
    /// Inert preview fragment that is only safe for a non-mutating/disabled state.
    fn inert_fragment(self) -> &'static str {
        match self {
            Action::Checkout => "#preview-checkout-disabled",
            Action::Payment => "#preview-payment-disabled",
            Action::Contact => "#preview-contact-disabled",
            Action::StockWrite => "#preview-stock-disabled",
        }
    }

    /// Exact locally-mocked fixture endpoint for this action kind.
    fn fixture_endpoint(self) -> &'static str {
        match self {
            Action::Checkout => "/__fixture/action/checkout",
            Action::Payment => "/__fixture/action/payment",
            Action::Contact => "/__fixture/action/contact",
            Action::StockWrite => "/__fixture/action/stock",
        }
    }
}

const KNOWN_FRAGMENTS: [&str; 4] = [
    "#preview-checkout-disabled",
    "#preview-payment-disabled",
    "#preview-contact-disabled",
    "#preview-stock-disabled",
];

const KNOWN_ENDPOINTS: [&str; 4] = [
    "/__fixture/action/checkout",
    "/__fixture/action/payment",
    "/__fixture/action/contact",
    "/__fixture/action/stock",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    EmptyDestinationWithMutation,
    ControlCharacter,
    PercentEncoded,
    Backslash,
    LocalhostDestination,
    JavascriptScheme,
    DisallowedScheme,
    ProtocolRelativeUrl,
    AbsoluteUrl,
    MutationOutsideMockedEndpoint,
    UnknownFragment,
    FragmentKindMismatch,
    FixtureNotLocallyMocked,
    FixtureKindMismatch,
    DestinationNotAllowed,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Deliberately contains no destination data.
        let s = match self {
            Reason::EmptyDestinationWithMutation => "empty destination with mutation",
            Reason::ControlCharacter => "control character in destination",
            Reason::PercentEncoded => "percent-encoded destination",
            Reason::Backslash => "backslash in destination",
            Reason::LocalhostDestination => "localhost destination outside mock allowlist",
            Reason::JavascriptScheme => "javascript scheme",
            Reason::DisallowedScheme => "disallowed scheme",
            Reason::ProtocolRelativeUrl => "protocol-relative url",
            Reason::AbsoluteUrl => "absolute url",
            Reason::MutationOutsideMockedEndpoint => "mutation outside mocked fixture endpoint",
            Reason::UnknownFragment => "unknown fragment",
            Reason::FragmentKindMismatch => "fragment does not match action kind",
            Reason::FixtureNotLocallyMocked => "fixture endpoint not locally mocked",
            Reason::FixtureKindMismatch => "fixture endpoint does not match action kind",
            Reason::DestinationNotAllowed => "destination not allowed",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub index: usize,
    pub reason: Reason,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub action: Action,
    pub destination: String,
    pub can_submit_or_mutate: bool,
    /// Trusted configuration flag. Not derived from `destination`.
    pub locally_mocked: bool,
}

/// Returns `Some(scheme)` when `dest` begins with a valid RFC-style scheme
/// followed by `:`, e.g. `javascript:`, `http:`, `data:`.
fn scheme_of(dest: &str) -> Option<&str> {
    let bytes = dest.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return None;
    }
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b':' {
            return Some(&dest[..i]);
        }
        if b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.' {
            i += 1;
        } else {
            return None;
        }
    }
    None
}

fn contains_ascii_case_insensitive(hay: &str, needle: &str) -> bool {
    let hay = hay.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || needle.len() > hay.len() {
        return false;
    }
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

pub fn check_record(index: usize, rec: &Record) -> Option<Finding> {
    let dest = rec.destination.as_str();

    // No destination is allowed only for a disabled / non-mutating state.
    if dest.is_empty() {
        if rec.can_submit_or_mutate {
            return Some(Finding {
                index,
                reason: Reason::EmptyDestinationWithMutation,
            });
        }
        return None;
    }

    // Reject embedded control characters: tab, CR, LF, NUL, DEL, C1, etc.
    if dest.chars().any(|c| c.is_control()) {
        return Some(Finding {
            index,
            reason: Reason::ControlCharacter,
        });
    }

    if dest.contains('%') {
        return Some(Finding {
            index,
            reason: Reason::PercentEncoded,
        });
    }

    if dest.contains('\\') {
        return Some(Finding {
            index,
            reason: Reason::Backslash,
        });
    }

    // Any reference to localhost is denied; the allowlisted fixture endpoint
    // is a path and never contains "localhost".
    if contains_ascii_case_insensitive(dest, "localhost") {
        return Some(Finding {
            index,
            reason: Reason::LocalhostDestination,
        });
    }

    // Scheme-bearing destinations: absolute URLs, javascript:, custom schemes.
    if let Some(scheme) = scheme_of(dest) {
        if scheme.eq_ignore_ascii_case("javascript") {
            return Some(Finding {
                index,
                reason: Reason::JavascriptScheme,
            });
        }
        return Some(Finding {
            index,
            reason: Reason::DisallowedScheme,
        });
    }

    // Protocol-relative URLs.
    if dest.starts_with("//") {
        return Some(Finding {
            index,
            reason: Reason::ProtocolRelativeUrl,
        });
    }

    // Defensive catch for absolute-looking values that slipped past scheme_of.
    if dest.contains("://") {
        return Some(Finding {
            index,
            reason: Reason::AbsoluteUrl,
        });
    }

    // Fragment destinations: only the exact inert fragment for this kind,
    // and only when not submitting/mutating.
    if dest.starts_with('#') {
        if dest == rec.action.inert_fragment() {
            if rec.can_submit_or_mutate {
                return Some(Finding {
                    index,
                    reason: Reason::MutationOutsideMockedEndpoint,
                });
            }
            return None;
        }
        if KNOWN_FRAGMENTS.iter().any(|f| *f == dest) {
            return Some(Finding {
                index,
                reason: Reason::FragmentKindMismatch,
            });
        }
        return Some(Finding {
            index,
            reason: Reason::UnknownFragment,
        });
    }

    // Path destinations: only the exact fixture endpoint for this kind,
    // and only when explicitly declared locally mocked.
    if dest.starts_with('/') {
        if dest == rec.action.fixture_endpoint() {
            if rec.locally_mocked {
                return None;
            }
            return Some(Finding {
                index,
                reason: Reason::FixtureNotLocallyMocked,
            });
        }
        if KNOWN_ENDPOINTS.iter().any(|e| *e == dest) {
            return Some(Finding {
                index,
                reason: Reason::FixtureKindMismatch,
            });
        }
        return Some(Finding {
            index,
            reason: Reason::DestinationNotAllowed,
        });
    }

    Some(Finding {
        index,
        reason: Reason::DestinationNotAllowed,
    })
}

/// Evaluate a batch, returning only offending record indices with reasons.
pub fn evaluate(records: &[Record]) -> Vec<Finding> {
    records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| check_record(i, r))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(action: Action, dest: &str, mutate: bool, mocked: bool) -> Record {
        Record {
            action,
            destination: dest.to_string(),
            can_submit_or_mutate: mutate,
            locally_mocked: mocked,
        }
    }

    fn reason_of(r: &Record) -> Option<Reason> {
        check_record(0, r).map(|f| f.reason)
    }

    #[test]
    fn empty_destination_allowed_when_non_mutating() {
        assert_eq!(reason_of(&rec(Action::Checkout, "", false, false)), None);
    }

    #[test]
    fn empty_destination_denied_when_mutating() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "", true, false)),
            Some(Reason::EmptyDestinationWithMutation)
        );
    }

    #[test]
    fn exact_inert_fragment_allowed_when_non_mutating() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#preview-checkout-disabled", false, false)),
            None
        );
        assert_eq!(
            reason_of(&rec(Action::Payment, "#preview-payment-disabled", false, false)),
            None
        );
        assert_eq!(
            reason_of(&rec(Action::Contact, "#preview-contact-disabled", false, false)),
            None
        );
        assert_eq!(
            reason_of(&rec(Action::StockWrite, "#preview-stock-disabled", false, false)),
            None
        );
    }

    #[test]
    fn inert_fragment_denied_when_mutating() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#preview-checkout-disabled", true, false)),
            Some(Reason::MutationOutsideMockedEndpoint)
        );
    }

    #[test]
    fn wrong_kind_fragment_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#preview-payment-disabled", false, false)),
            Some(Reason::FragmentKindMismatch)
        );
    }

    #[test]
    fn unknown_fragment_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#preview-checkout", false, false)),
            Some(Reason::UnknownFragment)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#anything", false, false)),
            Some(Reason::UnknownFragment)
        );
    }

    #[test]
    fn exact_fixture_endpoint_allowed_when_locally_mocked() {
        assert_eq!(
            reason_of(&rec(Action::Payment, "/__fixture/action/payment", true, true)),
            None
        );
        assert_eq!(
            reason_of(&rec(Action::StockWrite, "/__fixture/action/stock", true, true)),
            None
        );
    }

    #[test]
    fn fixture_endpoint_denied_when_not_locally_mocked() {
        assert_eq!(
            reason_of(&rec(Action::Payment, "/__fixture/action/payment", true, false)),
            Some(Reason::FixtureNotLocallyMocked)
        );
    }

    #[test]
    fn fixture_endpoint_wrong_kind_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action/payment", true, true)),
            Some(Reason::FixtureKindMismatch)
        );
    }

    #[test]
    fn absolute_http_destination_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "https://shop.example/pay", true, true)),
            Some(Reason::DisallowedScheme)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "http://example.com", false, false)),
            Some(Reason::DisallowedScheme)
        );
    }

    #[test]
    fn protocol_relative_destination_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "//example.com/__fixture/action/checkout", true, true)),
            Some(Reason::ProtocolRelativeUrl)
        );
    }

    #[test]
    fn embedded_control_characters_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action/checkout\t", true, true)),
            Some(Reason::ControlCharacter)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action/checkout\r\n", true, true)),
            Some(Reason::ControlCharacter)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "#preview-checkout-disabled\n", false, false)),
            Some(Reason::ControlCharacter)
        );
    }

    #[test]
    fn percent_encoded_destination_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action/%63heckout", true, true)),
            Some(Reason::PercentEncoded)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "%6aavascript:alert(1)", false, false)),
            Some(Reason::PercentEncoded)
        );
    }

    #[test]
    fn javascript_and_custom_schemes_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "javascript:alert(1)", false, false)),
            Some(Reason::JavascriptScheme)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "JaVaScRiPt:void(0)", false, false)),
            Some(Reason::JavascriptScheme)
        );
        assert_eq!(
            reason_of(&rec(Action::Payment, "data:text/html,<script>", true, true)),
            Some(Reason::DisallowedScheme)
        );
        assert_eq!(
            reason_of(&rec(Action::Payment, "tel:+10000000000", false, false)),
            Some(Reason::DisallowedScheme)
        );
    }

    #[test]
    fn backslash_destination_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "\\\\evil.example\\path", true, true)),
            Some(Reason::Backslash)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action/checkout\\..\\x", true, true)),
            Some(Reason::Backslash)
        );
    }

    #[test]
    fn localhost_outside_mock_allowlist_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "http://localhost:8080/__fixture/action/checkout", true, true)),
            Some(Reason::LocalhostDestination)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "//LOCALHOST/__fixture/action/checkout", true, true)),
            Some(Reason::LocalhostDestination)
        );
    }

    #[test]
    fn other_paths_and_relative_destinations_denied() {
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/__fixture/action", true, true)),
            Some(Reason::DestinationNotAllowed)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "/checkout", true, true)),
            Some(Reason::DestinationNotAllowed)
        );
        assert_eq!(
            reason_of(&rec(Action::Checkout, "checkout", true, true)),
            Some(Reason::DestinationNotAllowed)
        );
    }

    #[test]
    fn batch_reports_indices_and_reasons_only() {
        let records = vec![
            rec(Action::Checkout, "", false, false),                       // 0 ok
            rec(Action::Checkout, "javascript:alert(1)", false, false),    // 1 deny
            rec(Action::Payment, "/__fixture/action/payment", true, true), // 2 ok
            rec(Action::Contact, "#preview-payment-disabled", false, false), // 3 deny
        ];
        let findings = evaluate(&records);
        assert_eq!(
            findings,
            vec![
                Finding { index: 1, reason: Reason::JavascriptScheme },
                Finding { index: 3, reason: Reason::FragmentKindMismatch },
            ]
        );
    }
}