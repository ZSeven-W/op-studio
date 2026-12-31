//! Jian's default link action targets HTTP(S) and falls back to the platform.
//! Studio Preview also supports contact links and delivers exclusively through
//! the bounded host queue. A refused effect must leave later actions runnable.

use jian_core::action::context::EffectRequestContext;
use jian_core::action::services::effect_sink::{EffectOutcome, EffectRequest};
use jian_core::action::{ActionContext, ActionError, ActionImpl, ActionResult, BoxedAction};
use jian_core::capability::Capability;
use jian_core::expression::{DiagKind, Diagnostic, Expression, Span};
use serde_json::Value;

struct PreviewLink(Expression);

pub(super) fn parse(body: &Value) -> Result<BoxedAction, ActionError> {
    let source = jian_core::action::value::take_str(body, "open_url", "url")?;
    Ok(Box::new(PreviewLink(Expression::compile(source)?)))
}

#[async_trait::async_trait(?Send)]
impl ActionImpl for PreviewLink {
    fn name(&self) -> &'static str {
        "open_url"
    }

    async fn execute(&self, ctx: &ActionContext) -> ActionResult {
        let at_ms = ctx.now_ms();
        if !ctx
            .capabilities
            .check(Capability::Network, self.name(), at_ms)
        {
            return Err(ActionError::CapabilityDenied {
                action: self.name(),
                needed: Capability::Network,
            });
        }
        let (target, warnings) = self.0.eval_with_locals(
            &ctx.state,
            ctx.page_id.as_deref(),
            ctx.node_id.as_deref(),
            &ctx.locals_snapshot(),
        );
        for warning in warnings {
            ctx.warn(warning);
        }

        let source = EffectRequestContext {
            at_ms,
            activation: ctx.effective_activation(),
            document_generation: ctx.document_generation,
            handler: ctx.handler.clone(),
            node_id: ctx.node_id.clone(),
        };
        let request = EffectRequest::OpenUrl {
            url: target.as_str().unwrap_or_default().to_owned(),
        };
        if let EffectOutcome::Rejected(reason) = ctx.effect_sink.request(&source, &request) {
            ctx.warn(Diagnostic {
                kind: DiagKind::RuntimeWarning,
                message: format!("open_url: host rejected: {reason}"),
                span: Span::zero(),
            });
        }
        Ok(())
    }
}

pub(super) fn validate(url: &str) -> Result<(), &'static str> {
    const SCHEME: &str = "invalid url scheme (allowed: http, https, mailto, tel)";
    let (scheme, value) = url.split_once(':').ok_or(SCHEME)?;
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return jian_core::action::services::validate_open_url(url).map_err(|err| err.code());
    }
    if !scheme.eq_ignore_ascii_case("tel") && !scheme.eq_ignore_ascii_case("mailto") {
        return Err(SCHEME);
    }
    if value.is_empty()
        || value.starts_with("//")
        || value.contains(['\\', '"'])
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("invalid contact link");
    }
    // Keep encoded header separators and malformed escapes out of contact URIs.
    for part in value.split('%').skip(1) {
        let Some(byte) = part
            .get(..2)
            .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|s| u8::from_str_radix(s, 16).ok())
        else {
            return Err("invalid percent encoding");
        };
        if byte.is_ascii_control() {
            return Err("invalid contact link");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn preview_keeps_contact_schemes_and_checks_web_links_with_jian() {
        for url in [
            "MAILTO:studio@example.org?subject=My%20design",
            "tel:+15550100",
            "https://example.org/board?q=1",
            "HTTP://example.org:8080",
        ] {
            assert!(validate(url).is_ok(), "{url}");
        }
        for url in [
            "https://user@example.org/",
            "http://",
            "https://example.org:invalid/",
            "https://example.org/%zz",
            "file:///tmp/board.op",
            "tel:",
            "tel://host",
            "mailto:me@example.org%0d%0a",
            "mailto:me@example.org?subject=%",
            "mailto:me@example.org?subject=\n",
            "unknown:contact",
        ] {
            assert!(validate(url).is_err(), "{url}");
        }
    }
}
