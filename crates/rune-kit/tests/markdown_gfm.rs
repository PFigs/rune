//! GitHub's extras in pull request text: alerts, a small set of HTML, and footnotes.
#![cfg(feature = "markdown")]

use rune::{Cx, El, Env, Runtime, col};
use rune_kit::{Kit, Markdown};

fn view(src: &String, _: &mut Cx<String>) -> El {
    thread_local! {
        static PICTURE: rune::Image = {
            let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
            let image = cache.rgba(64, 32, [40u8, 80, 120, 255].repeat(64 * 32));
            image.wait().unwrap();
            image
        };
    }
    let picture = PICTURE.with(|p| p.clone());
    col().w_full().child(Markdown::new(src.clone()).images(move |_| Some(picture.clone())).build(&Kit::neutral(true)))
}

fn laid_out(src: &str) -> Runtime<String> {
    let mut rt = Runtime::new(src.to_owned(), view, (480.0, 800.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

/// Each text as drawn, without the direction isolates around runs such as `Ctrl+x`.
fn texts(rt: &Runtime<String>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).map(|t| t.replace(['\u{2066}', '\u{2069}'], "")).collect()
}

/// The top of the first text that is `want`.
fn top_of(rt: &Runtime<String>, want: &str) -> f32 {
    let i = texts(rt).iter().position(|t| t == want).unwrap_or_else(|| panic!("no {want:?} in {:?}", texts(rt)));
    rt.elements().into_iter().filter(|e| e.text.is_some()).nth(i).unwrap().rect[1]
}

#[test]
fn an_alert_draws_its_title_and_bar_in_its_colour() {
    let k = Kit::neutral(true);
    let rt = laid_out("> [!WARNING]\n> Mind the gap.\n\n> Plain quote.\n");
    let title = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Warning")).expect("the alert's title");
    assert_eq!(title.text_color, Some(k.c.warning.icon));
    let bars: Vec<_> = rt.elements().into_iter().filter(|e| e.rect[2] == 2.0).map(|e| e.fill).collect();
    assert_eq!(bars, [k.c.warning.icon, k.c.layer_03], "the alert's bar takes its colour; a plain quote keeps its own");
    assert!(top_of(&rt, "Warning") < top_of(&rt, "Mind the gap."));
    assert!(!texts(&rt).iter().any(|t| t.contains("[!")), "{:?}", texts(&rt));
}

#[test]
fn a_comment_is_hidden_and_a_br_breaks_the_line() {
    let rt = laid_out("One<!-- a note -->two<br>three<br/>four<br />five\n\n<!--\nhidden block\n-->\n\nAfter.\n");
    let t = texts(&rt);
    assert!(t.iter().any(|t| t == "Onetwo\nthree\nfour\nfive"), "{t:?}");
    assert!(t.iter().any(|t| t == "After."), "{t:?}");
    assert!(!t.iter().any(|t| t.contains("note") || t.contains("hidden")), "{t:?}");
}

#[test]
fn details_shows_its_summary_and_its_body() {
    let rt = laid_out("<details>\n<summary>More <b>info</b></summary>\n\nThe **body**.\n\n</details>\n\nAfter.\n");
    assert_eq!(texts(&rt), ["More info", "The body.", "After."], "the summary is the summary, not a default and a paragraph");
    assert!(top_of(&rt, "More info") < top_of(&rt, "The body."));
    assert!(top_of(&rt, "The body.") < top_of(&rt, "After."));
}

#[test]
fn an_html_img_draws_as_an_image_at_its_width() {
    let rt = laid_out("<img src=\"a.png\" alt=\"Wide\">\n\nText <img alt='Narrow' width=\"40\" src='b.png'> after.\n");
    let widths: Vec<_> = rt.elements().into_iter().filter(|e| e.role == "image").map(|e| (e.label.unwrap_or_default(), e.rect[2])).collect();
    assert_eq!(widths, [("Wide".to_owned(), 64.0), ("Narrow".to_owned(), 40.0)]);
    assert!(!texts(&rt).iter().any(|t| t.contains('<')), "{:?}", texts(&rt));
}

#[test]
fn footnotes_draw_a_mark_and_their_definitions_at_the_end_in_order() {
    let rt = laid_out("Claim[^b], then[^a] and[^b] again.\n\n[^a]: Alpha.\n[^b]: Beta.\n[^c]: Never cited.\n\nLast paragraph.\n");
    let t = texts(&rt);
    assert!(t.iter().any(|t| t == "Claim¹, then² and¹ again."), "{t:?}");
    assert!(t.iter().any(|t| t == "1.") && t.iter().any(|t| t == "2."), "{t:?}");
    assert!(top_of(&rt, "Last paragraph.") < top_of(&rt, "Beta."), "definitions draw at the end");
    assert!(top_of(&rt, "Beta.") < top_of(&rt, "Alpha."), "numbered in order of first reference");
    let rule = rt.elements().into_iter().find(|e| e.rect[3] == 0.5).expect("a rule above the definitions");
    assert!(top_of(&rt, "Last paragraph.") < rule.rect[1] && rule.rect[1] < top_of(&rt, "Beta."));
    assert!(!t.iter().any(|t| t.contains("Never") || t.contains("[^")), "{t:?}");
}

#[test]
fn unknown_tags_never_show_as_text() {
    let rt = laid_out("Press <kbd>Ctrl</kbd>+<sub>x</sub> <span class=\"a\">now</span>.\n\n<div align=\"center\">\n  <p>Centered <i>text</i></p>\n</div>\n");
    let t = texts(&rt);
    assert!(t.iter().any(|t| t == "Press Ctrl+x now."), "{t:?}");
    assert!(t.iter().any(|t| t == "Centered text"), "{t:?}");
    assert!(!t.iter().any(|t| t.contains('<') || t.contains('>')), "{t:?}");
}
