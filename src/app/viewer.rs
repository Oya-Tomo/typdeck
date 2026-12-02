//! The slides alone, for the audience: the current slide, optionally followed
//! by the next ones in a grid.

use std::num::IntErrorKind;

use topcoat::{
    Result,
    context::{Cx, app_context},
    router::{page, query_params},
    runtime::{Event, connected, signal},
    view::{Unescaped, View, component, emit, live, view},
};

use super::{current_slide, preview};
use crate::presentation::Presentation;

/// The most columns the grid can have.
const MAX_COLUMNS: usize = 8;

/// Lays the slides out in `--cols` columns of slides shaped by `--aspect`,
/// which are as wide as possible while one row still fits the window. The
/// explicit rows are the whole rows that fit. The remaining slides fall into
/// rows of zero height and are clipped. A single column has no padding, so
/// that it shows the slides like a plain slide view.
const STYLESHEET: &str = "\
    .grid { \
        --cell-w: min(100vw / var(--cols), 100vh * var(--aspect)); \
        --cell-h: calc(var(--cell-w) / var(--aspect)); \
        display: grid; \
        grid-template-columns: repeat(var(--cols), var(--cell-w)); \
        grid-template-rows: repeat(auto-fill, var(--cell-h)); \
        grid-auto-rows: 0; \
        justify-content: center; \
        align-content: center; \
        width: 100vw; \
        height: 100vh; \
        overflow: hidden; \
        background: black; \
        outline: none \
    } \
    .cell { \
        min-width: 0; \
        min-height: 0; \
        overflow: hidden; \
        box-sizing: border-box; \
        padding: calc(min(var(--cols) - 1, 1) * 4px) \
    }";

#[query_params]
struct ViewerQuery {
    /// The initial number of columns. Any text is accepted, so that a bad
    /// value falls back to one column instead of failing the page.
    cols: Option<String>,
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let query = query_params::<ViewerQuery>(cx).ok();
    let initial = initial_columns(query.and_then(|query| query.cols.as_deref()));
    // Each tab has its own number of columns, which only the browser reads.
    let cols = signal(cx, move || initial);

    // The grid takes the focus to receive the keys that change the columns.
    // Other keys bubble up to the shell, which moves through the slides.
    Ok(view! {
        <style>(Unescaped::new_unchecked(STYLESHEET))</style>
        <main
            class="grid"
            tabindex="-1"
            autofocus=""
            :style=$({
                let c = cols.get();
                raw!("'--cols: ' + ${c}", format!("--cols: {c}"))
            })
            // Runtime expressions have no `||`, and a `return` inside an `if`
            // does not leave the handler in the browser, so the conditions
            // are nested.
            @keydown=$(|e: Event| {
                // Shortcuts with modifiers, such as zooming, belong to the
                // browser.
                let shortcut = if e.ctrl_key {
                    true
                } else if e.meta_key {
                    true
                } else {
                    e.alt_key
                };
                // `=` is the `+` key without Shift on many keyboards.
                let key = if e.key == "=" { "+".to_owned() } else { e.key };
                if !shortcut {
                    if key == "+" {
                        if cols.get() < MAX_COLUMNS {
                            cols.increment();
                        }
                    } else if key == "-" {
                        if cols.get() > 1 {
                            cols.decrement();
                        }
                    }
                }
            })
        >
            <div class="cell">current_slide()</div>
            following_slides()
        </main>
    })
}

/// Every slide after the current one as an image, and the aspect ratio that
/// sizes the grid. The browser shows as many of them as fit.
#[component]
async fn following_slides(cx: &Cx) -> Result<impl View> {
    Ok(live! {
        let mut updates = app_context::<Presentation>(cx).updates();
        loop {
            let snapshot = updates.latest();
            let aspect = format!(".grid {{ --aspect: {} }}", snapshot.deck.aspect_ratio());
            let token = emit! {
                <style>(Unescaped::new_unchecked(aspect))</style>
                for slide in snapshot.deck.slides.iter().skip(snapshot.index + 1) {
                    <div class="cell">preview(slide: slide, style: "height: 100%")</div>
                }
            }?;
            if !connected(cx) {
                break Ok(token);
            }
            updates.changed().await;
        }
    })
}

/// Reads the `cols` query parameter. Values below one and anything that is not
/// a number give one column, and values above the limit give the most columns.
fn initial_columns(raw: Option<&str>) -> usize {
    match raw.map(str::parse::<usize>) {
        Some(Ok(cols)) => cols.clamp(1, MAX_COLUMNS),
        Some(Err(error)) if *error.kind() == IntErrorKind::PosOverflow => MAX_COLUMNS,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_one_column() {
        assert_eq!(initial_columns(None), 1);
        assert_eq!(initial_columns(Some("")), 1);
        assert_eq!(initial_columns(Some("abc")), 1);
        assert_eq!(initial_columns(Some("2.5")), 1);
    }

    #[test]
    fn raises_values_below_one() {
        assert_eq!(initial_columns(Some("0")), 1);
        assert_eq!(initial_columns(Some("-3")), 1);
    }

    #[test]
    fn keeps_values_in_range() {
        assert_eq!(initial_columns(Some("1")), 1);
        assert_eq!(initial_columns(Some("3")), 3);
        assert_eq!(initial_columns(Some("8")), MAX_COLUMNS);
    }

    #[test]
    fn caps_values_above_the_limit() {
        assert_eq!(initial_columns(Some("9")), MAX_COLUMNS);
        assert_eq!(
            initial_columns(Some("99999999999999999999999")),
            MAX_COLUMNS
        );
    }
}
