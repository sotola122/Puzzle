//! Transform 6 and the figures of transform 5: numbered figures and bare images.

use std::sync::LazyLock;

use regex::Regex;
use weavon_ast::{Attr, Block, Caption, Inline, Target};

use super::{Ctx, classes};
use crate::document::{Format, Image};
use crate::emit::{self, raw_block};

/// An alt text that says nothing: empty, `図` or `図1`.
static NUMBER_ONLY: LazyLock<Regex> = LazyLock::new(|| crate::static_regex(r"^図\s*\d*$"));

/// The marker that `number::finish_html` replaces by the figure number.
pub(super) const FIG_NUM: &str = "fig-num";

struct Picture {
    path: String,
    alt: String,
    attr: Attr,
}

/// The caption of a figure: the alt text, or nothing when it is only a number.
fn caption_of(alt: &str) -> String {
    let alt = alt.split_whitespace().collect::<Vec<_>>().join(" ");
    if NUMBER_ONLY.is_match(&alt) {
        String::new()
    } else {
        alt
    }
}

impl Ctx<'_> {
    /// A paragraph that holds only an image, at the top level.
    pub(super) fn markdown_figure(&mut self, image: (Attr, Vec<Inline>, Target)) -> Block {
        let (mut attr, alt, target) = image;
        attr.attributes
            .retain(|(k, _)| !matches!(k.as_str(), "width" | "height" | "data-pos"));
        let alt = Self::plain(&alt);
        let picture = Picture {
            path: target.url.to_string(),
            alt: alt.clone(),
            attr,
        };
        self.figure(vec![picture], &alt, true)
    }

    /// Images from a renderer; the caption is the alt text of the first.
    pub(super) fn image_blocks(&mut self, images: &[Image], numbered: bool) -> Vec<Block> {
        let Some(first) = images.first() else {
            return Vec::new();
        };
        let pictures = images
            .iter()
            .map(|i| {
                let mut attr = Attr::default();
                if self.fmt == Format::Html {
                    attr.attributes
                        .push(("width".into(), format!("{}", i.width.round() as i64).into()));
                }
                Picture {
                    path: i.path.clone(),
                    alt: i.alt.clone(),
                    attr,
                }
            })
            .collect();
        vec![self.figure(pictures, &first.alt, numbered)]
    }

    fn figure(&mut self, pictures: Vec<Picture>, alt: &str, numbered: bool) -> Block {
        match self.fmt {
            Format::Typst => {
                let pairs: Vec<(&str, &str)> = pictures
                    .iter()
                    .map(|p| (p.path.as_str(), p.alt.as_str()))
                    .collect();
                if !numbered {
                    return raw_block(Format::Typst, format!("#{}", emit::typst::picture(&pairs)));
                }
                let caption = caption_of(alt);
                let markup = if caption.is_empty() {
                    String::new()
                } else {
                    self.write_fragment(vec![Block::Plain(vec![Inline::Str(caption.into())])])
                };
                raw_block(Format::Typst, emit::typst::figure(&pairs, &markup))
            }
            Format::Html => {
                let images: Vec<Inline> = pictures
                    .into_iter()
                    .map(|p| {
                        let alt = if p.alt.is_empty() {
                            Vec::new()
                        } else {
                            vec![Inline::Str(p.alt.into())]
                        };
                        Inline::image(p.attr, alt, Target::new(p.path, ""))
                    })
                    .collect();
                if !numbered {
                    return Block::Para(images);
                }
                let mut long = vec![Inline::span(
                    classes(&[FIG_NUM]),
                    vec![Inline::Str("".into())],
                )];
                let caption = caption_of(alt);
                if !caption.is_empty() {
                    long.push(Inline::Space);
                    long.push(Inline::Str(caption.into()));
                }
                Block::figure(
                    Attr::default(),
                    Caption {
                        short: None,
                        long: vec![Block::Plain(long)],
                    },
                    images.into_iter().map(|i| Block::Plain(vec![i])).collect(),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions() {
        assert_eq!(caption_of(""), "");
        assert_eq!(caption_of("図"), "");
        assert_eq!(caption_of("図1"), "");
        assert_eq!(caption_of("図 12"), "");
        assert_eq!(caption_of("  通知  フレーム "), "通知 フレーム");
        assert_eq!(caption_of("図1 通知"), "図1 通知");
        assert_eq!(caption_of("Figure 1"), "Figure 1");
    }
}
