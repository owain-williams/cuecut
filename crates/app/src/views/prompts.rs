//! Native confirmation prompts where Cancel is always the safe default.
//!
//! GPUI's native prompts differ per platform: on Windows the first button is the
//! default and a `PromptButton::Cancel` also answers Escape; on macOS the first
//! button added gets Return, and a `PromptButton::Cancel` would have that replaced
//! by Escape. So Cancel always goes first, as a plain titled button on macOS (keeps
//! Return; AppKit treats a "Cancel" title specially) and as a real Cancel elsewhere.
use futures::channel::oneshot;
use gpui::{App, PromptButton, PromptLevel, Window};

/// What the user picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Cancel,
    /// Index into the `others` slice passed to [`ask`].
    Other(usize),
}

/// Map the prompt's answer index (Cancel is index 0) back to a [`Choice`].
/// A dropped prompt counts as Cancel.
pub fn to_choice(answer: Result<usize, oneshot::Canceled>) -> Choice {
    match answer {
        Ok(0) | Err(_) => Choice::Cancel,
        Ok(i) => Choice::Other(i - 1),
    }
}

fn buttons(others: &[&str]) -> Vec<PromptButton> {
    let cancel = if cfg!(target_os = "macos") {
        PromptButton::new("Cancel")
    } else {
        PromptButton::cancel("Cancel")
    };
    std::iter::once(cancel)
        .chain(others.iter().map(|o| PromptButton::new(o.to_string())))
        .collect()
}

/// Show a prompt with Cancel (default, safe) followed by `others`. On macOS the last
/// entry of `others` gets keyboard focus, so put the least destructive one last.
pub fn ask(
    window: &mut Window,
    cx: &mut App,
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    others: &[&str],
) -> impl std::future::Future<Output = Choice> + 'static {
    let rx = window.prompt(level, message, detail, &buttons(others), cx);
    async move { to_choice(rx.await) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_first_and_maps_back() {
        let b = buttons(&["Don't Save", "Save"]);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0].label().as_ref(), "Cancel");
        assert_eq!(b[2].label().as_ref(), "Save");
        assert_eq!(to_choice(Ok(0)), Choice::Cancel);
        assert_eq!(to_choice(Ok(2)), Choice::Other(1));
        assert_eq!(to_choice(Err(oneshot::Canceled)), Choice::Cancel);
    }
}
