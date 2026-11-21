// OpenGodAI compatibility adapter, AGPL-3.0-only.
// Only explicit syntax diagnostics are intercepted; unexpected panics propagate.
use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
};
thread_local! { static ERROR: RefCell<Option<syn::Error>> = const { RefCell::new(None) }; }
struct SyntaxAbort;

pub(crate) trait DiagnosticSpan {
    fn diagnostic_span(&self) -> proc_macro2::Span;
}
impl DiagnosticSpan for proc_macro2::Span {
    fn diagnostic_span(&self) -> proc_macro2::Span {
        *self
    }
}
impl<T: quote::ToTokens + ?Sized> DiagnosticSpan for &T {
    fn diagnostic_span(&self) -> proc_macro2::Span {
        syn::spanned::Spanned::span(*self)
    }
}
pub(crate) fn abort_error(error: syn::Error) -> ! {
    ERROR.with(|slot| *slot.borrow_mut() = Some(error));
    resume_unwind(Box::new(SyntaxAbort))
}
fn catch<T>(f: impl FnOnce() -> T) -> Result<T, syn::Error> {
    let previous = ERROR.with(|slot| slot.take());
    let result = catch_unwind(AssertUnwindSafe(f));
    let error = ERROR.with(|slot| slot.replace(previous));
    match result {
        Ok(value) => Ok(value),
        Err(payload) if payload.is::<SyntaxAbort>() => {
            Err(error.expect("syntax diagnostic missing"))
        }
        Err(payload) => resume_unwind(payload),
    }
}
pub(crate) fn entry(f: impl FnOnce() -> proc_macro::TokenStream) -> proc_macro::TokenStream {
    catch(f).unwrap_or_else(|error| error.to_compile_error().into())
}
macro_rules! abort {
    ($span:expr, $message:expr $(,)?) => {{
        use crate::diagnostics::DiagnosticSpan as _;
        crate::diagnostics::abort_error(syn::Error::new((&$span).diagnostic_span(), $message))
    }};
    ($span:expr, $message:literal, $($arg:expr),+ $(,)?) => {{
        abort!($span, format!($message, $($arg),+))
    }};
    ($span:expr, $message:expr; note = $note:expr => $text:expr) => {{
        use crate::diagnostics::DiagnosticSpan as _;
        let mut error = syn::Error::new((&$span).diagnostic_span(), $message);
        error.combine(syn::Error::new((&$note).diagnostic_span(), concat!("note: ", $text)));
        crate::diagnostics::abort_error(error)
    }};
}
macro_rules! abort_call_site {
    ($message:expr $(,)?) => {
        crate::diagnostics::abort_error(syn::Error::new(proc_macro2::Span::call_site(), $message))
    };
    ($message:literal, $($arg:expr),+ $(,)?) => {
        abort_call_site!(format!($message, $($arg),+))
    };
}
pub(crate) use {abort, abort_call_site};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn syntax_errors_and_unexpected_panics_are_distinct() {
        assert_eq!(catch(|| 42).unwrap(), 42);
        let error = catch(|| {
            abort_error(syn::Error::new(
                proc_macro2::Span::call_site(),
                "invalid syntax",
            ))
        })
        .unwrap_err();
        assert_eq!(error.to_string(), "invalid syntax");
        assert!(catch_unwind(|| catch(|| panic!("unexpected bug"))).is_err());
        assert!(ERROR.with(|slot| slot.borrow().is_none()));
    }
}
