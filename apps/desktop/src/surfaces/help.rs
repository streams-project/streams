//! Help Centre screen (`/help`): topics, search, articles, policies, contact info, and network check.

use contract::help::{HelpBlockKind, HelpLine, HelpLink, HelpSection};

use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, Touch};
use super::settings::{self, End, Row};
use super::{Ask, LocalMove, Surface, sizes};

fn join_line(line: &HelpLine) -> String {
    line.runs
        .iter()
        .map(|run| run.text.as_str())
        .collect::<Vec<_>>()
        .join("")
}

/// How far the page can be scrolled: what drawing it comes to.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    let mut scene = Scene::new(surface.face(), window);
    body(surface, &mut scene) + surface.down + 2.0 * sizes::ROW_GAP
}

/// Articles that belong together, on one card.
fn links(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, articles: &[HelpLink]) {
    let rows = articles
        .iter()
        .map(|link| {
            Row::new(
                link.title.clone(),
                End::Onward,
                Some(Ask::Local(LocalMove::OpenHelpArticle(link.slug.clone()))),
            )
            .under(link.summary.clone().unwrap_or_default().trim().to_owned())
        })
        .collect();
    settings::group(surface, scene, x, wide, y, rows);
}

/// The name of a part of the page.
fn heading(scene: &mut Scene, x: f64, wide: f64, y: &mut f64, words: String) {
    scene.add(Part::words(Rect::new(x, *y, wide, 28.0), Ink::Text, words, 20.0, 600).displayed());
    *y += 40.0;
}

fn draw_sections(
    scene: &mut Scene,
    col_x: f64,
    col_wide: f64,
    y: &mut f64,
    sections: &[HelpSection],
) {
    for section in sections {
        if let Some(title) = section.title.as_deref().filter(|s| !s.is_empty()) {
            scene.add(
                Part::words(
                    Rect::new(col_x, *y, col_wide, 26.0),
                    Ink::Text,
                    title,
                    18.0,
                    600,
                )
                .displayed(),
            );
            *y += 32.0;
        }
        for block in &section.blocks {
            let is_note = block.kind == HelpBlockKind::Note;
            let note_start_idx = scene.parts.len();
            let note_top = *y;
            if is_note {
                *y += 10.0;
            }
            for (idx, line) in block.lines.iter().enumerate() {
                let raw = join_line(line);
                if raw.trim().is_empty() {
                    continue;
                }
                let text = match block.kind {
                    HelpBlockKind::Steps => format!("{}. {raw}", idx + 1),
                    HelpBlockKind::List => format!("•  {raw}"),
                    _ => raw,
                };
                let (font_size, weight, ink) = match block.kind {
                    HelpBlockKind::Heading => (16.0, 600, Ink::Text),
                    HelpBlockKind::Note => (14.0, 400, Ink::Muted),
                    _ => (14.5, 400, Ink::Text),
                };
                let est_lines = ((text.chars().count() as f64)
                    / ((col_wide - 32.0) / 8.2).max(24.0))
                .ceil()
                .max(1.0);
                let line_h = (est_lines * 21.0).max(22.0);
                let x = if is_note { col_x + 16.0 } else { col_x };
                let w = if is_note {
                    (col_wide - 32.0).max(40.0)
                } else {
                    col_wide
                };
                scene.add(Part::words(
                    Rect::new(x, *y, w, line_h),
                    ink,
                    text,
                    font_size,
                    weight,
                ));
                *y += line_h + 8.0;
            }
            if is_note && *y > note_top + 10.0 {
                let note_rect = Rect::new(col_x, note_top, col_wide, (*y - note_top) + 4.0);
                scene.parts.insert(
                    note_start_idx,
                    Part::plate(note_rect, Ink::Raised, Corner::Field)
                        .opacity(0.42)
                        .border(Ink::Accent, 0.45, 1.0),
                );
                *y += 10.0;
            }
            *y += 6.0;
        }
        *y += 10.0;
    }
}

/// One box to ask in: a glass, what is typed, and a quiet button at its end.
fn search(surface: &Surface, scene: &mut Scene, at: Rect) -> f64 {
    let words = surface.text("nav.search");
    let here = surface.caret == Some(Field::HelpSearch);
    scene.add(
        Part::plate(at, Ink::Raised, Corner::Field)
            .border(
                Ink::Text,
                if here { 0.60 } else { 0.10 },
                if here { 1.5 } else { 1.0 },
            )
            .touched(Touch::Field(Field::HelpSearch))
            .saying(words.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(at.x + 18.0, at.y + (at.high - 20.0) / 2.0, 20.0, 20.0),
        if here { Ink::Text } else { Ink::Muted },
        Glyph::Search,
    ));
    let button_w = (words.chars().count() as f64 * 8.4 + 36.0).clamp(84.0, 160.0);
    let button = Rect::new(
        at.right() - 8.0 - button_w,
        at.y + 8.0,
        button_w,
        at.high - 16.0,
    );
    let typed = surface.text_in(Field::HelpSearch).to_owned();
    let inside = Rect::new(
        at.x + 50.0,
        at.y + (at.high - 22.0) / 2.0,
        (button.x - 12.0 - at.x - 50.0).max(20.0),
        22.0,
    );
    if !typed.is_empty() {
        scene.add(Part::words(inside, Ink::Text, typed.clone(), 16.0, 400));
    } else if !here {
        scene.add(Part::words(inside, Ink::Muted, words.clone(), 16.0, 400));
    }
    if here {
        let mut caret = Part::plate(inside, Ink::Text, Corner::Square);
        caret.mark = Mark::Caret {
            after: typed,
            size: 16.0,
        };
        scene.add(caret);
    }
    scene.add(
        Part::plate(button, Ink::Text, Corner::Button)
            .opacity(0.14)
            .touched(Touch::Does(surface.help_search_ask()))
            .saying(words.clone()),
    );
    scene.add(Part::words(button, Ink::Text, words, 14.5, 600).middle());
    at.high
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let _ = body(surface, scene);
}

/// Everything on the page. Returns where it ends.
fn body(surface: &Surface, scene: &mut Scene) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let col_wide = sizes::content(wide).min(880.0);
    let col_x = ((wide - col_wide) / 2.0).max(margin);
    let mut y = sizes::BAR_HIGH + 28.0 - surface.down;

    let in_subpage = surface.help_article.is_some()
        || surface.help_policy.is_some()
        || surface.help_results.is_some();
    // The way back to Help's first page. The bar's own leaves Help.
    let mut title_x = col_x;
    if in_subpage {
        let back = Rect::new(col_x, y, 40.0, 40.0);
        scene.add(
            Part::plate(back, Ink::Raised, Corner::Button)
                .opacity(0.85)
                .touched(Touch::Does(Ask::Local(LocalMove::HelpBack)))
                .saying(surface.text("help.back")),
        );
        scene.add(Part::glyph(
            Rect::new(back.x + 10.0, back.y + 10.0, 20.0, 20.0),
            Ink::Text,
            Glyph::Back,
        ));
        title_x += 56.0;
    }
    scene.add(
        Part::words(
            Rect::new(title_x, y, (col_x + col_wide - title_x).max(80.0), 40.0),
            Ink::Text,
            surface.text("help.centre"),
            30.0,
            700,
        )
        .displayed(),
    );
    y += 52.0;

    scene.add(Part::words(
        Rect::new(col_x, y, col_wide, 22.0),
        Ink::Muted,
        surface.text("help.intro"),
        15.0,
        400,
    ));
    y += 34.0;

    y += search(surface, scene, Rect::new(col_x, y, col_wide, 56.0)) + 32.0;

    // Article view.
    if let Some(article) = &surface.help_article {
        scene.add(
            Part::words(
                Rect::new(col_x, y, col_wide, 30.0),
                Ink::Text,
                article.title.clone(),
                22.0,
                600,
            )
            .displayed(),
        );
        y += 40.0;
        draw_sections(scene, col_x, col_wide, &mut y, &article.sections);
        if !article.related.is_empty() {
            y += 12.0;
            links(scene, col_x, col_wide, &mut y, &article.related);
        }
        return y;
    }

    // Policy view.
    if let Some(policy) = &surface.help_policy {
        scene.add(
            Part::words(
                Rect::new(col_x, y, col_wide, 30.0),
                Ink::Text,
                policy.title.clone(),
                22.0,
                600,
            )
            .displayed(),
        );
        y += 36.0;
        if let Some(updated) = &policy.updated {
            scene.add(Part::words(
                Rect::new(col_x, y, col_wide, 20.0),
                Ink::Muted,
                updated.clone(),
                13.0,
                400,
            ));
            y += 28.0;
        }
        draw_sections(scene, col_x, col_wide, &mut y, &policy.sections);
        return y;
    }

    // Search results (if any) — dedicated result list cleanly separated from Help Home.
    if let Some(results) = &surface.help_results {
        if results.articles.is_empty() {
            let empty_card = Rect::new(col_x, y, col_wide, 72.0);
            scene.add(Part::plate(empty_card, Ink::Surface, Corner::Card).border(
                Ink::Text,
                0.08,
                1.0,
            ));
            scene.add(Part::words(
                Rect::new(
                    empty_card.x + 18.0,
                    empty_card.y + 24.0,
                    empty_card.wide - 36.0,
                    24.0,
                ),
                Ink::Muted,
                surface.text("error.not_found"),
                14.5,
                400,
            ));
        } else {
            links(scene, col_x, col_wide, &mut y, &results.articles);
        }
        return y;
    }

    if surface.help_unavailable {
        let card = Rect::new(col_x, y, col_wide, 72.0);
        scene.add(Part::plate(card, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));
        scene.add(Part::words(
            Rect::new(card.x + 18.0, card.y + 24.0, card.wide - 36.0, 24.0),
            Ink::Muted,
            surface.text("help.off"),
            15.0,
            500,
        ));
        y += 90.0;
    } else if let Some(home) = &surface.help_home {
        links(scene, col_x, col_wide, &mut y, &home.popular);
        for topic in &home.topics {
            heading(scene, col_x, col_wide, &mut y, topic.title.clone());
            for group in &topic.groups {
                if !group.title.is_empty() {
                    settings::section(scene, col_x, col_wide, &mut y, group.title.clone());
                }
                links(scene, col_x, col_wide, &mut y, &group.articles);
            }
        }
        if !home.policies.is_empty() {
            heading(
                scene,
                col_x,
                col_wide,
                &mut y,
                surface.text("help.policies"),
            );
            let rows = home
                .policies
                .iter()
                .map(|policy| {
                    let open = Ask::Local(LocalMove::OpenHelpPolicy(policy.id.clone()));
                    Row::new(policy.title.clone(), End::Onward, Some(open))
                })
                .collect();
            settings::group(surface, scene, col_x, col_wide, &mut y, rows);
        }
    } else if !surface.help_loaded {
        scene.add(Part::words(
            Rect::new(col_x, y, col_wide, 24.0),
            Ink::Muted,
            surface.text("say.loading"),
            15.0,
            400,
        ));
        y += 36.0;
    }

    // The connection, and who to write to.
    let check = Row::new(
        surface.text("help.check"),
        End::Onward,
        Some(Ask::Local(LocalMove::CheckNetwork)),
    )
    .under(surface.help_net_status.clone().unwrap_or_default());
    let email = surface
        .hello
        .as_ref()
        .map(|hello| hello.brand.support_email.trim())
        .filter(|email| !email.is_empty());
    let contact = match email {
        Some(email) => Row::new(
            surface.text("help.contact.hint"),
            End::Value(email.to_owned()),
            None,
        ),
        None => Row::new(surface.text("help.contact.none"), End::Nothing, None),
    };
    settings::group(surface, scene, col_x, col_wide, &mut y, vec![check, contact]);
    y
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
        assert!(surface.draw(window).says("2026-12-01"));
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
            "help.back",
            "error.not_found",
            "help.centre",
            "help.check",
            "help.check.fail",
            "help.check.ok",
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
}
