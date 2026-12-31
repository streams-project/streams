//! Help: the centre's list of articles, one article, one policy, and what a search found.
//!
//! These are the web's own pages (`apps/web/src/surfaces/help.rs`, and `.help-frame` in its style
//! sheet), number for number, in the account pages' cards (`settings.rs`).

use contract::address;
use contract::help::{HelpBlockKind, HelpLine, HelpLink, HelpSection};

use super::letters::wide_of;
use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, Stretch, Touch};
use super::settings::{self, End, GAP, Item, LINE, Row, SOFT};
use super::{Ask, LocalMove, Surface, sizes};

/// The most the column is, what is between two parts of it, and what is under the last.
const COLUMN: f64 = 880.0;
const BETWEEN: f64 = 24.0;
/// The words of an article: size, line, and how strong they are.
const WORDS: (f64, f64) = (16.0, 26.0);
const STRONG: f64 = 0.85;
/// What keeps the words of a list from the edge its marks stand at.
const INDENT: f64 = 28.0;

/// How far the page can be scrolled: what drawing it comes to.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let mut scene = Scene::new(surface.face(), window);
    body(surface, &mut scene) + surface.down + settings::FOOT
}

/// The page an address written in the help text leads to. `None` for one outside Help, which stays
/// as words here: this window has no way to open a browser.
fn led_to(link: &str) -> Option<Ask> {
    let rest = link.strip_prefix(address::HELP)?;
    let to = match rest.trim_matches('/').split_once('/') {
        Some(("article", slug)) => LocalMove::OpenHelpArticle(slug.to_owned()),
        Some(("legal", id)) => LocalMove::OpenHelpPolicy(id.to_owned()),
        Some(_) => return None,
        None => LocalMove::HelpBack,
    };
    Some(Ask::Local(to))
}

/// One line of an article, as a part draws it.
struct Written {
    words: String,
    marked: Vec<Stretch>,
    /// Where its first link leads, and the words of that link.
    leads: Option<(Ask, String)>,
}

fn written(line: &HelpLine) -> Written {
    let mut out = Written {
        words: String::new(),
        marked: Vec::new(),
        leads: None,
    };
    for run in &line.runs {
        let from = out.words.encode_utf16().count();
        let long = run.text.encode_utf16().count();
        let to = run.link.as_deref().and_then(led_to);
        if to.is_some() || run.bold {
            out.marked.push(Stretch {
                from,
                long,
                link: to.is_some(),
                plain: false,
            });
        }
        if let (None, Some(ask)) = (&out.leads, to) {
            out.leads = Some((ask, run.text.clone()));
        }
        out.words.push_str(&run.text);
    }
    out
}

/// How many lines these words take, with the heavier of them counted as what they are.
fn lines(line: &Written, size: f64, weight: u16, wide: f64) -> f64 {
    let (mut at, mut count, mut along, mut word) = (0, 1.0, 0.0, 0.0);
    let space = wide_of(" ", size, weight);
    let mut close = |along: &mut f64, word: &mut f64| {
        if *word == 0.0 {
            return;
        }
        if *along > 0.0 && *along + space + *word > wide {
            count += 1.0;
            *along = *word;
        } else {
            *along += *word + if *along > 0.0 { space } else { 0.0 };
        }
        *word = 0.0;
    };
    let mut letter = [0; 4];
    for c in line.words.chars() {
        if c.is_whitespace() {
            close(&mut along, &mut word);
        } else {
            let heavy = line
                .marked
                .iter()
                .any(|mark| !mark.link && (mark.from..mark.from + mark.long).contains(&at));
            word += wide_of(
                c.encode_utf8(&mut letter),
                size,
                if heavy { 600 } else { weight },
            );
        }
        at += c.len_utf16();
    }
    close(&mut along, &mut word);
    count
}

/// One line of an article, wrapped. Returns how high it is.
fn line_at(
    scene: &mut Scene,
    at: Rect,
    line: &HelpLine,
    (size, high): (f64, f64),
    weight: u16,
    alpha: f64,
) -> f64 {
    let line = written(line);
    let tall = high * lines(&line, size, weight, at.wide);
    let mut part = Part::words(
        Rect::new(at.x, at.y, at.wide, tall),
        Ink::Text,
        line.words,
        size,
        weight,
    )
    .leading(high)
    .marked(line.marked)
    .opacity(alpha);
    if let Some((ask, words)) = line.leads {
        part = part.touched(Touch::Does(ask)).saying(words);
    }
    scene.add(part);
    tall
}

/// The words of one part of a page, from the top of `at`. Returns how high they are.
fn text(
    surface: &Surface,
    scene: &mut Scene,
    at: Rect,
    title: Option<&str>,
    section: &HelpSection,
) -> f64 {
    let mut y = at.y;
    if let Some(title) = title.filter(|title| !title.is_empty()) {
        y += 8.0;
        let words = Rect::new(at.x, y, at.wide, 0.0);
        y += settings::wrapped(scene, words, title.to_owned(), (20.0, 28.0, 600), 1.0) + GAP;
    }
    for block in &section.blocks {
        let filled: Vec<&HelpLine> = block
            .lines
            .iter()
            .filter(|line| line.runs.iter().any(|run| !run.text.trim().is_empty()))
            .collect();
        if filled.is_empty() {
            continue;
        }
        let full = |y: f64| Rect::new(at.x, y, at.wide, 0.0);
        match block.kind {
            HelpBlockKind::Heading => {
                for line in filled {
                    y += 8.0;
                    y += line_at(scene, full(y), line, (18.0, 27.0), 600, 1.0) + GAP;
                }
            }
            HelpBlockKind::Steps | HelpBlockKind::List => {
                for (place, line) in filled.into_iter().enumerate() {
                    let mark = if block.kind == HelpBlockKind::Steps {
                        surface.in_digits(&format!("{}.", place + 1))
                    } else {
                        "•".to_owned()
                    };
                    scene.add(
                        Part::words(
                            Rect::new(at.x, y, INDENT, WORDS.1),
                            Ink::Text,
                            mark,
                            WORDS.0,
                            400,
                        )
                        .leading(WORDS.1)
                        .opacity(STRONG),
                    );
                    let words = Rect::new(at.x + INDENT, y, at.wide - INDENT, 0.0);
                    y += line_at(scene, words, line, WORDS, 400, STRONG) + 8.0;
                }
                y += GAP - 8.0;
            }
            HelpBlockKind::Note => {
                let (frame, top) = (scene.parts.len(), y);
                scene.add(outline(full(y)));
                let side = settings::inset(scene);
                y += GAP;
                for line in filled {
                    let words = Rect::new(at.x + side, y, at.wide - 2.0 * side, 0.0);
                    y += line_at(scene, words, line, settings::UNDER, 400, STRONG) + 8.0;
                }
                y += GAP - 8.0;
                scene.parts[frame] = outline(Rect::new(at.x, top, at.wide, y - top));
                y += GAP;
            }
            _ => {
                for line in filled {
                    y += line_at(scene, full(y), line, WORDS, 400, STRONG) + GAP;
                }
            }
        }
    }
    (y - at.y - GAP).max(0.0)
}

fn outline(at: Rect) -> Part {
    Part::plate(at, Ink::Background, Corner::Card)
        .opacity(0.0)
        .border(Ink::Quiet, LINE, 1.0)
}

/// The parts of a page one after the other. Folded ones that follow each other share a card.
fn sections(
    surface: &Surface,
    scene: &mut Scene,
    x: f64,
    wide: f64,
    y: &mut f64,
    all: &[HelpSection],
) {
    let mut at = 0;
    while let Some(section) = all.get(at) {
        if !section.folded {
            *y += BETWEEN;
            let column = Rect::new(x, *y, wide, 0.0);
            *y += text(surface, scene, column, section.title.as_deref(), section);
            at += 1;
            continue;
        }
        let mut items: Vec<Item<'_>> = Vec::new();
        while let Some(section) = all.get(at).filter(|section| section.folded) {
            let open = surface.help_open.contains(&at);
            let row = Row::new(
                section.title.clone().unwrap_or_default(),
                End::Fold(open),
                Some(Ask::Local(LocalMove::HelpFold(at))),
            );
            items.push(row.into());
            if open {
                items.push(Item::Opened(Box::new(move |scene, at| {
                    let side = settings::inset(scene);
                    let inside = Rect::new(at.x + side, at.y, at.wide - 2.0 * side, 0.0);
                    text(surface, scene, inside, None, section) + BETWEEN
                })));
            }
            at += 1;
        }
        *y += 32.0;
        settings::card(surface, scene, x, wide, y, items);
    }
}

/// Articles that belong together, on one card.
fn links(
    surface: &Surface,
    scene: &mut Scene,
    x: f64,
    wide: f64,
    y: &mut f64,
    articles: &[HelpLink],
) {
    let rows = articles
        .iter()
        .map(|link| {
            Row::new(
                link.title.clone(),
                End::Onward,
                Some(Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone()))),
            )
            .under(link.summary.clone().unwrap_or_default().trim().to_owned())
            .into()
        })
        .collect();
    settings::card(surface, scene, x, wide, y, rows);
}

/// One quiet line where a list would be.
fn said(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, words: String) {
    let at = Rect::new(x, *y + 8.0, wide, 0.0);
    *y += settings::wrapped(scene, at, words, (16.0, 24.0, 400), SOFT) + 16.0;
}

/// The name of a part of the page.
fn heading(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, words: String) {
    *y += 32.0;
    let at = Rect::new(x, *y, wide, 0.0);
    *y += settings::wrapped(scene, at, words, (18.0, 27.0, 400), settings::HEADING) + 16.0;
}

/// One box to ask in: a glass, what is typed, and a quiet button at its end.
fn search(surface: &Surface, scene: &mut Scene, at: Rect) {
    let words = surface.text("nav.search");
    let here = surface.caret == Some(Field::HelpSearch);
    let (ink, alpha, line) = if here {
        (Ink::Text, 1.0, 2.0)
    } else {
        (Ink::Quiet, LINE, 1.0)
    };
    scene.add(
        Part::plate(at, Ink::Background, Corner::Field)
            .opacity(0.0)
            .border(ink, alpha, line)
            .touched(Touch::Field(Field::HelpSearch))
            .saying(words.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(at.x + 16.0, at.y + 16.0, 24.0, 24.0),
        Ink::Text,
        Glyph::Search,
    ));
    let button_wide = settings::small_wide(&words);
    let button = Rect::new(
        at.right() - 10.0 - button_wide,
        at.y + 10.0,
        button_wide,
        36.0,
    );
    let typed = surface.text_in(Field::HelpSearch).to_owned();
    let inside = Rect::new(
        at.x + 56.0,
        at.y + 15.0,
        (button.x - 12.0 - at.x - 56.0).max(20.0),
        26.0,
    );
    if !typed.is_empty() {
        scene.add(Part::words(inside, Ink::Text, typed.clone(), 17.0, 400));
    } else if !here {
        scene.add(Part::words(inside, Ink::Muted, words.clone(), 17.0, 400));
    }
    if here {
        let mut caret = Part::plate(inside, Ink::Text, Corner::Square);
        caret.mark = Mark::Caret {
            after: typed,
            size: 17.0,
        };
        scene.add(caret);
    }
    scene.add(
        Part::plate(button, Ink::Quiet, Corner::Button)
            .opacity(LINE)
            .touched(Touch::Does(surface.help_search_ask()))
            .saying(words.clone()),
    );
    scene.add(Part::words(button, Ink::Text, words, 14.0, 500).middle());
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let _ = body(surface, scene);
}

/// Everything on the page. Returns where it ends.
fn body(surface: &Surface, scene: &mut Scene) -> f64 {
    let wide = sizes::content(scene.window.wide).min(COLUMN);
    let x = (scene.window.wide - wide) / 2.0;
    let mut y = settings::TOP - surface.down;

    // A page goes back to the list it was opened from, what was found goes back to the whole list,
    // and the whole list goes back to where the viewer came from.
    let inside = surface.help_missing
        || surface.help_article.is_some()
        || surface.help_policy.is_some()
        || surface.help_results.is_some();
    let words = surface.text("common.back");
    let back = Rect::new(x - 12.0, y, 60.0 + wide_of(&words, 14.0, 500), 40.0);
    let (says, ask) = if inside {
        (surface.text("help.back"), LocalMove::HelpBack)
    } else {
        (words.clone(), LocalMove::LeavePage)
    };
    scene.add(
        Part::plate(back, Ink::Text, Corner::Field)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(ask)))
            .saying(says),
    );
    scene.add(Part::glyph(
        Rect::new(x, y + 8.0, 24.0, 24.0),
        Ink::Text,
        Glyph::Back,
    ));
    scene.add(Part::words(
        Rect::new(x + 36.0, y, back.right() - x - 36.0, 40.0),
        Ink::Text,
        words,
        14.0,
        500,
    ));
    y += 40.0 + 16.0;

    let title = match (&surface.help_article, &surface.help_policy) {
        _ if surface.help_missing => surface.text("help.centre"),
        (Some(article), _) => article.title.clone(),
        (None, Some(policy)) => policy.title.clone(),
        (None, None) => surface.text("help.centre"),
    };
    y += settings::heading(scene, Rect::new(x, y, wide, 0.0), y, title);
    let intro = |scene: &mut Scene, y: &mut f64, words: String| {
        let at = Rect::new(x, *y, wide, 0.0);
        *y += settings::wrapped(scene, at, words, (16.0, 24.0, 400), SOFT);
    };

    if surface.help_missing {
        said(scene, x, wide, &mut y, surface.text("error.not_found"));
        return y;
    }
    if let Some(article) = &surface.help_article {
        sections(surface, scene, x, wide, &mut y, &article.sections);
        if !article.related.is_empty() {
            y += 32.0;
            links(surface, scene, x, wide, &mut y, &article.related);
        }
        return y;
    }
    if let Some(policy) = &surface.help_policy {
        if let Some(updated) = &policy.updated {
            let readable = surface.readable_day(updated);
            if !readable.is_empty() {
                let before = scene.parts.len();
                intro(scene, &mut y, readable);
                for part in &mut scene.parts[before..] {
                    if let Mark::Words { day, .. } = &mut part.mark {
                        *day = Some(updated.clone());
                    }
                }
            }
        }
        sections(surface, scene, x, wide, &mut y, &policy.sections);
        return y;
    }

    intro(scene, &mut y, surface.text("help.intro"));
    y += BETWEEN;
    search(surface, scene, Rect::new(x, y, wide, 56.0));
    y += 56.0 + BETWEEN;
    list(surface, scene, x, wide, &mut y);
    y += 32.0;
    tools(surface, scene, x, wide, &mut y);
    y
}

/// What a search found, or every article there is.
fn list(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    if let Some(results) = &surface.help_results {
        if results.articles.is_empty() {
            said(scene, x, wide, y, surface.text("error.not_found"));
        } else {
            links(surface, scene, x, wide, y, &results.articles);
        }
        return;
    }
    if surface.help_unavailable {
        said(scene, x, wide, y, surface.text("help.off"));
        return;
    }
    let Some(home) = &surface.help_home else {
        said(scene, x, wide, y, surface.text("say.loading"));
        return;
    };
    links(surface, scene, x, wide, y, &home.popular);
    for topic in &home.topics {
        heading(scene, x, wide, y, topic.title.clone());
        for (place, group) in topic.groups.iter().enumerate() {
            if place > 0 {
                *y += BETWEEN;
            }
            if !group.title.is_empty() {
                let at = Rect::new(x, *y, wide, 0.0);
                let name = (14.0, 21.0, 500);
                *y += settings::wrapped(scene, at, group.title.clone(), name, SOFT) + 12.0;
            }
            links(surface, scene, x, wide, y, &group.articles);
        }
    }
    if !home.policies.is_empty() {
        heading(scene, x, wide, y, surface.text("help.policies"));
        let rows = home
            .policies
            .iter()
            .map(|policy| {
                let open = Ask::Local(LocalMove::OpenHelpPolicy(policy.id.clone()));
                Row::new(policy.title.clone(), End::Onward, Some(open)).into()
            })
            .collect();
        settings::card(surface, scene, x, wide, y, rows);
    }
}

/// The connection, and who to write to.
fn tools(surface: &Surface, scene: &mut Scene, x: f64, wide: f64, y: &mut f64) {
    let check = Row::new(
        surface.text("help.check"),
        End::Onward,
        Some(Ask::Local(LocalMove::CheckNetwork)),
    )
    .under(
        surface
            .help_net_status
            .clone()
            .unwrap_or_else(|| surface.text("help.check.hint")),
    )
    .glyph(Glyph::Globe);
    let email = surface
        .hello
        .as_ref()
        .map(|hello| hello.brand.support_email.trim())
        .filter(|email| !email.is_empty());
    let contact = Row::new(surface.text("help.contact"), End::Nothing, None)
        .under(match email {
            Some(email) => format!("{} {email}", surface.text("help.contact.hint")),
            None => surface.text("help.contact.none"),
        })
        .glyph(Glyph::Mail);
    settings::card(
        surface,
        scene,
        x,
        wide,
        y,
        vec![check.into(), contact.into()],
    );
}

#[cfg(test)]
mod tests {
    use contract::core_msg::{RouteTarget, Target, View};
    use contract::help::{HelpArticle, HelpHome, HelpPolicy, HelpResults};
    use contract::screen::ScreenName;

    use super::super::reading::{english, on_the_wire};
    use super::super::scene::Field;
    use super::super::{Ask, Surface, Window};
    use crate::host::{Reply, Turn};

    fn open_help() -> (Surface, Vec<Ask>) {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Help),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        let asks = surface.apply(&turn);
        (surface, asks)
    }

    #[test]
    fn help_centre_fetches_home_articles_policies_search_and_network_check() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let (mut surface, asks) = open_help();
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/help?lang=en")),
            "opening Help must request /v1/help?lang=en: {asks:?}"
        );

        let mut home_turn = Turn::default();
        home_turn.replies.push(Reply {
            request: "surface.help.home".to_owned(),
            status: 200,
            elapsed_ms: 12,
            body: on_the_wire::<HelpHome>(
                r#"{
                    "topics": [
                        {
                            "id": "playback",
                            "title": "Watching & Playback",
                            "groups": [
                                {
                                    "id": "subs",
                                    "title": "Subtitles",
                                    "articles": [
                                        {"slug": "subtitles-guide", "title": "How to use subtitles", "summary": "Turn subtitles on or off"}
                                    ]
                                }
                            ]
                        }
                    ],
                    "popular": [
                        {"slug": "getting-started", "title": "Getting Started", "summary": "Quick setup"}
                    ],
                    "policies": [
                        {"id": "privacy", "title": "Privacy Statement"}
                    ]
                }"#,
            ),
        });
        let _ = surface.apply(&home_turn);
        let scene = surface.draw(window);
        assert!(scene.says(&book["help.centre"]));
        assert!(scene.says("Getting Started"));
        assert!(scene.says("How to use subtitles"));
        assert!(scene.says("Privacy Statement"));
        assert!(scene.outside().is_empty());

        // Open an article.
        let art_asks = surface.press(window, "Getting Started");
        assert!(
            art_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/articles/getting-started?lang=en"
            )),
            "clicking article must fetch /v1/help/articles/getting-started?lang=en: {art_asks:?}"
        );
        let mut art_turn = Turn::default();
        art_turn.replies.push(Reply {
            request: "surface.help.article".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpArticle>(
                r#"{
                    "slug": "getting-started",
                    "title": "Getting Started",
                    "sections": [
                        {
                            "title": "First Steps",
                            "folded": false,
                            "blocks": [
                                {"kind": "paragraph", "lines": [{"runs": [{"text": "Pick any title to watch."}]}]}
                            ]
                        }
                    ],
                    "related": []
                }"#,
            ),
        });
        let _ = surface.apply(&art_turn);
        let art_scene = surface.draw(window);
        assert!(art_scene.says("First Steps"));
        assert!(art_scene.says("Pick any title to watch."));

        // Back returns to Help Home.
        let _ = surface.press(window, &book["help.back"]);
        assert!(surface.draw(window).says("Privacy Statement"));

        // Open a policy.
        let pol_asks = surface.press(window, "Privacy Statement");
        assert!(
            pol_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/policies/privacy?lang=en"
            )),
            "clicking policy must fetch /v1/help/policies/privacy?lang=en: {pol_asks:?}"
        );
        let mut pol_turn = Turn::default();
        pol_turn.replies.push(Reply {
            request: "surface.help.policy".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpPolicy>(
                r#"{
                    "id": "privacy",
                    "title": "Privacy Statement",
                    "updated": "2026-12-01",
                    "sections": []
                }"#,
            ),
        });
        let _ = surface.apply(&pol_turn);
        let pol_scene = surface.draw(window);
        assert!(pol_scene.says("1 December 2026"));
        assert!(!pol_scene.says("2026-12-01"));
        let _ = surface.press(window, &book["help.back"]);

        // Search help articles.
        surface.write(Field::HelpSearch, "subtitles");
        let search_asks = surface.submit();
        assert!(
            search_asks.iter().any(|a| matches!(
                a,
                Ask::Read { path, .. } if path == "/v1/help/search?q=subtitles&lang=en"
            )),
            "submitting help search must fetch /v1/help/search: {search_asks:?}"
        );
        let mut res_turn = Turn::default();
        res_turn.replies.push(Reply {
            request: "surface.help.search".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpResults>(
                r#"{"articles":[{"slug":"subtitles-guide","title":"Subtitle Fix"}]}"#,
            ),
        });
        let _ = surface.apply(&res_turn);
        assert!(surface.draw(window).says("Subtitle Fix"));

        // Back clears search results and returns to Help Home.
        let _ = surface.press(window, &book["help.back"]);

        // Network check calls /v1/hello.
        let net_asks = surface.press(window, &book["help.check"]);
        assert!(
            net_asks
                .iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/hello")),
            "network check must call /v1/hello: {net_asks:?}"
        );
    }

    #[test]
    fn help_unavailable_renders_honest_off_message() {
        let book = english();
        let (mut surface, _) = open_help();
        let mut err_turn = Turn::default();
        err_turn.replies.push(Reply {
            request: "surface.help.home".to_owned(),
            status: 404,
            elapsed_ms: 4,
            body: Vec::new(),
        });
        let _ = surface.apply(&err_turn);
        let scene = surface.draw(Window::new(1280.0, 800.0));
        assert!(scene.says(&book["help.off"]));
    }

    #[test]
    fn every_label_help_names_is_in_the_strings_file() {
        let book = english();
        for key in [
            "common.back",
            "help.back",
            "error.not_found",
            "help.centre",
            "help.check",
            "help.check.fail",
            "help.check.hint",
            "help.check.ok",
            "help.contact",
            "help.contact.hint",
            "help.contact.none",
            "help.intro",
            "help.off",
            "help.policies",
            "nav.search",
            "say.loading",
        ] {
            assert!(book.contains_key(key), "missing {key} in strings/en.json");
        }
    }

    /// The style sheet is the one place these are decided.
    #[test]
    fn the_column_is_the_web_s_own() {
        let sheet = super::super::reading::source("apps/web/style.css");
        for line in [
            ".help-frame { width: min(100% - 2 * var(--edge), 880px); margin-inline: auto; padding-top: 104px;",
            ".help-text { display: grid; gap: 16px; margin-top: 24px;",
            "& li { display: grid; grid-template-columns: 28px minmax(0, 1fr); }",
            "& input { width: 100%; height: 56px; padding: 0 56px;",
        ] {
            assert!(sheet.contains(line), "the web no longer says {line}");
        }
        assert!((super::COLUMN - 880.0).abs() < 0.01);
        assert!((super::INDENT - 28.0).abs() < 0.01);
    }

    #[test]
    fn an_article_marks_its_words_follows_its_links_and_opens_what_is_folded() {
        let window = Window::new(1440.0, 900.0);
        let (mut surface, _) = open_help();
        let mut turn = Turn::default();
        let policy_link = format!("{}/legal/privacy", contract::address::HELP);
        let article_json = format!(
            r#"{{
                    "slug": "a",
                    "title": "An article",
                    "sections": [
                        {{"folded": false, "blocks": [
                            {{"kind": "paragraph", "lines": [{{"runs": [
                                {{"text": "Choose "}}, {{"text": "Save", "bold": true}},
                                {{"text": ". See "}}, {{"text": "the policy", "link": "{policy_link}"}}
                            ]}}]}},
                            {{"kind": "steps", "lines": [{{"runs": [{{"text": "First"}}]}}, {{"runs": [{{"text": "Second"}}]}}]}}
                        ]}},
                        {{"title": "It did not work", "folded": true, "blocks": [
                            {{"kind": "paragraph", "lines": [{{"runs": [{{"text": "Try again."}}]}}]}}
                        ]}}
                    ]
                }}"#
        );
        turn.replies.push(Reply {
            request: "surface.help.article".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<HelpArticle>(&article_json),
        });
        let _ = surface.apply(&turn);
        let scene = surface.draw(window);
        assert!(scene.says("Choose Save. See the policy"));
        assert!(scene.says("2."));
        let marks = scene
            .parts
            .iter()
            .find_map(|part| match &part.mark {
                super::Mark::Words { text, marked, .. } if text.starts_with("Choose") => {
                    Some(marked.clone())
                }
                _ => None,
            })
            .expect("the paragraph");
        assert_eq!(
            marks
                .iter()
                .map(|mark| (mark.from, mark.long, mark.link))
                .collect::<Vec<_>>(),
            [(7, 4, false), (17, 10, true)]
        );

        assert!(!scene.says("Try again."), "a folded part starts shut");
        let _ = surface.press(window, "It did not work");
        assert!(surface.draw(window).says("Try again."));
        let _ = surface.press(window, "It did not work");
        assert!(!surface.draw(window).says("Try again."));

        let asks = surface.press(window, "the policy");
        assert!(asks.iter().any(|ask| matches!(
            ask,
            Ask::Read { path, .. } if path == "/v1/help/policies/privacy?lang=en"
        )));
    }

    #[test]
    fn a_page_that_cannot_be_read_says_so_and_leads_back() {
        let book = english();
        let window = Window::new(1280.0, 800.0);
        let (mut surface, _) = open_help();
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: "surface.help.policy".to_owned(),
            status: 404,
            elapsed_ms: 4,
            body: Vec::new(),
        });
        let _ = surface.apply(&turn);
        assert!(surface.draw(window).says(&book["error.not_found"]));
        let _ = surface.press(window, &book["help.back"]);
        assert!(!surface.draw(window).says(&book["error.not_found"]));
    }

    #[test]
    fn policy_updated_date_formats_readably_and_skips_unparseable() {
        use contract::help::HelpPolicy;

        let window = Window::new(1280.0, 800.0);
        let (mut surface, _) = open_help();
        let mut turn = Turn::default();
        turn.replies.push(Reply {
            request: "surface.help.policy".to_owned(),
            status: 200,
            elapsed_ms: 4,
            body: on_the_wire::<HelpPolicy>(
                r#"{"id":"privacy","title":"Privacy","updated":"2026-12-01","sections":[]}"#,
            ),
        });
        let _ = surface.apply(&turn);
        let scene = surface.draw(window);
        assert!(
            scene.says("1 December 2026"),
            "policy updated date must format readably, got {:?}",
            scene.words()
        );
        assert!(
            !scene.says("2026-12-01"),
            "raw ISO date must not appear in policy view"
        );
        let has_day_tag = scene.parts.iter().any(|p| match &p.mark {
            super::Mark::Words { day, .. } => day.as_deref() == Some("2026-12-01"),
            _ => false,
        });
        assert!(
            has_day_tag,
            "policy updated date part must carry on_day tag for painter localization"
        );

        // Unreadable date draws nothing rather than raw wire text.
        let mut bad_turn = Turn::default();
        bad_turn.replies.push(Reply {
            request: "surface.help.policy".to_owned(),
            status: 200,
            elapsed_ms: 4,
            body: on_the_wire::<HelpPolicy>(
                r#"{"id":"privacy","title":"Privacy","updated":"not-a-date","sections":[]}"#,
            ),
        });
        let _ = surface.apply(&bad_turn);
        assert!(!surface.draw(window).says("not-a-date"));
    }
}
