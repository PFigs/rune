//! A flowchart node with a `click` link is pressable over its box: the app's hook takes the
//! press, or without one it opens the URL.

use rune::{Color, Cursor, Cx, El, ElementInfo, Env, Runtime, col};
use rune_kit::{Markdown, MarkdownStyle, mermaid};

const SRC: &str = "graph TD\n  A[Pull request] --> B[Review]\n  L[Lone]\n  click A href \"https://x.dev/pr/1\" \"Open\"\n  click L \"https://x.dev/lone\"\n";

fn find<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}"))
}

fn press<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let r = find(rt, key).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn pressing_a_linked_node_calls_the_apps_hook_with_its_url() {
    fn hooked(_: &Vec<String>, _: &mut Cx<Vec<String>>) -> El {
        col().w_full().children(mermaid::render_with_links(SRC, &MarkdownStyle::neutral(true), |s: &mut Vec<String>, url, _| s.push(url.to_owned())))
    }
    fn markdown(_: &Vec<String>, _: &mut Cx<Vec<String>>) -> El {
        let md = Markdown::new(format!("```mermaid\n{SRC}```\n")).on_link(|s: &mut Vec<String>, url| s.push(url.to_owned()));
        col().w_full().child(md.render(&MarkdownStyle::neutral(true)))
    }
    for view in [hooked, markdown] {
        let mut rt = Runtime::new(Vec::new(), view, (600.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        press(&mut rt, "n:A");
        assert_eq!(find(&rt, "hover:n:A").hover, 1.0, "the node still lights its edges");
        assert_eq!(rt.state, ["https://x.dev/pr/1"]);
        assert!(rt.take_url_requests().is_empty(), "the hook took the press");
    }
}

#[test]
fn without_a_hook_a_linked_node_opens_its_url() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let style = MarkdownStyle::neutral(true).diagram_hover(Color::TRANSPARENT, false);
        col().w_full().children(mermaid::render(SRC, &style))
    }
    let mut rt = Runtime::new((), view, (600.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    press(&mut rt, "n:L");
    assert_eq!(rt.cursor(), Cursor::Pointer);
    assert_eq!(rt.take_url_requests(), ["https://x.dev/lone"]);
    press(&mut rt, "n:B");
    assert!(rt.take_url_requests().is_empty(), "a node without a link opens nothing");
}
