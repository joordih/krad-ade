use krad_domain::UsageFailure;

const SIGNED_OUT_PHRASES: [&str; 1] = ["log in"];

const SIGNED_OUT_WORD_STARTS: [&str; 4] = ["login", "logged", "auth", "unauthori"];

const RATE_LIMITED_HINTS: [&str; 2] = ["rate limit", "429"];

pub(crate) fn usage_failure_of(error: &str) -> UsageFailure {
    let error = error.to_lowercase();
    let mentions = |hints: &[&str]| hints.iter().any(|hint| error.contains(hint));
    let signed_out_word = error
        .split(|char: char| !char.is_alphanumeric())
        .any(|word| {
            SIGNED_OUT_WORD_STARTS
                .iter()
                .any(|start| word.starts_with(start))
        });
    if mentions(&RATE_LIMITED_HINTS) {
        UsageFailure::RateLimited { retry_at: None }
    } else if signed_out_word || mentions(&SIGNED_OUT_PHRASES) {
        UsageFailure::SignedOut
    } else {
        UsageFailure::Unreachable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_reply_reads_as_signed_out_rate_limited_or_unreachable() {
        assert_eq!(
            usage_failure_of("Not logged in · Please run /login"),
            UsageFailure::SignedOut
        );
        assert_eq!(
            usage_failure_of("429 Rate limit exceeded"),
            UsageFailure::RateLimited { retry_at: None }
        );
        assert_eq!(
            usage_failure_of("socket hang up"),
            UsageFailure::Unreachable
        );
        for signed_out in [
            "Authentication required",
            "401 Unauthorized",
            "auth: token expired",
        ] {
            assert_eq!(
                usage_failure_of(signed_out),
                UsageFailure::SignedOut,
                "{signed_out}"
            );
        }
        assert_eq!(
            usage_failure_of("the oauth apps endpoint timed out"),
            UsageFailure::Unreachable
        );
    }
}
