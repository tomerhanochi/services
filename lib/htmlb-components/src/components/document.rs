use crate::prelude::Unset;
use htmlb::prelude::*;

/// A whole page: the doctype, `<html lang="en">` (or a custom [`lang`](Document::lang)),
/// and a `<head>` that already declares the charset, viewport and color schemes. Give it the
/// rest of the [`head`](Document::head) (title, stylesheets, ...) and a [`body`](Document::body).
pub fn document() -> Document<(), Unset, &'static str> {
    Document {
        head: (),
        body: Unset,
        lang: "en",
    }
}

pub struct Document<H, B, L = &'static str> {
    head: H,
    body: B,
    lang: L,
}

impl<H, B, L> Document<H, B, L> {
    /// Overrides the `<html lang="...">` attribute (defaults to `"en"`).
    pub fn lang<L2: AttrValue>(self, lang: L2) -> Document<H, B, L2> {
        Document {
            head: self.head,
            body: self.body,
            lang,
        }
    }

    /// Appended to the `<head>`.
    pub fn head<H2: IntoHtml>(self, head: H2) -> Document<H2, B, L> {
        Document {
            head,
            body: self.body,
            lang: self.lang,
        }
    }

    /// The `<body>`'s contents.
    pub fn body<B2: IntoHtml>(self, body: B2) -> Document<H, B2, L> {
        Document {
            head: self.head,
            body,
            lang: self.lang,
        }
    }
}

impl<H: IntoHtml, B: IntoHtml, L: AttrValue> Component for Document<H, B, L> {
    fn render(self) -> impl IntoHtml {
        (
            doctype(),
            html().lang(self.lang).child((
                head().child((
                    meta().charset("utf-8"),
                    viewport(),
                    color_scheme(),
                    self.head,
                )),
                body().child(self.body),
            )),
        )
    }
}
impl<H: IntoHtml, B: IntoHtml, L: AttrValue> RunTimeHtmlSizeHint for Document<H, B, L> {
    fn size_hint(&self) -> usize {
        self.lang.size_hint() + self.head.size_hint() + self.body.size_hint()
    }
}
