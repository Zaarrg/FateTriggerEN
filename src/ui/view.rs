// Layout: header, two columns of cards that follow the window size, status bar.
use super::app::FateApp;
use crate::game::save::{TEXT_FIELD, VOICE_FIELD};
use crate::{log, release};
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Disableable, h_flex, v_flex};
use gpui_kit::*;

/// Text languages in the game files (label, code); English first, as the patch completes it.
const TEXT_LANGUAGES: [(&str, &str); 14] = [
    ("English (patch)", "en-US"),
    ("Chinese (Simplified)", "zh-Hans"),
    ("Chinese (Traditional)", "zh-Hant"),
    ("Japanese", "ja-JP"),
    ("Korean", "ko-KR"),
    ("French", "fr-FR"),
    ("German", "de-DE"),
    ("Italian", "it-IT"),
    ("Polish", "pl-PL"),
    ("Portuguese (Brazil)", "pt-BR"),
    ("Russian", "ru-RU"),
    ("Spanish (Spain)", "es-ES"),
    ("Spanish (Mexico)", "es-MX"),
    ("Thai", "th-TH"),
];
/// Voice languages in the game files; the CN game itself only offers Chinese.
const VOICE_LANGUAGES: [(&str, &str); 4] = [("English", "en"), ("Chinese", "zh-Hans"), ("Japanese", "ja"), ("Korean", "ko")];

impl Render for FateApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_sm()
            .child(self.header(cx))
            .child(
                h_flex()
                    .id("body")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_start()
                    .gap_4()
                    .p_5()
                    .overflow_y_scroll()
                    .child(column().child(self.game_card(cx)).child(self.patch_card(cx)).child(self.language_card(cx)))
                    .child(column().child(self.translation_card(cx)).child(self.settings_card(cx)).child(self.backup_card(cx))),
            )
            .child(self.status_bar(cx))
    }
}

impl FateApp {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (color, text) = if self.game_running { (theme.danger, "Game running") } else { (theme.success, "Game closed") };
        h_flex()
            .w_full()
            .flex_shrink_0()
            .justify_between()
            .px_5()
            .py_4()
            .border_b_1()
            .border_color(theme.border)
            .child(v_flex().gap_0p5().child(div().text_lg().font_weight(FontWeight::BOLD).child("Fate Trigger EN")).child(muted("English text patch", cx)))
            .child(h_flex().gap_2().child(self.release_pill(cx)).child(pill(text, color)))
    }

    /// App version, or a link to the releases page when a newer version is published.
    fn release_pill(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        match self.latest_release.as_deref().filter(|latest| release::is_newer(latest, release::CURRENT)) {
            Some(latest) => pill(format!("Update available: v{latest}"), theme.warning)
                .id("update")
                .cursor_pointer()
                .on_click(|_, _, cx| cx.open_url(release::RELEASES_PAGE))
                .into_any_element(),
            None => pill(format!("v{}", release::CURRENT), theme.muted_foreground).into_any_element(),
        }
    }

    fn game_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(root) = self.root() else {
            let warning = cx.theme().warning;
            return card("Game", cx)
                .child(div().text_color(warning).child("Game folder not found. Click Browse and select the Fate Trigger folder, the one that contains S1Game."))
                .child(h_flex().child(self.button("browse", "Browse…", ButtonVariant::Primary, FateApp::browse, false, cx)));
        };
        let info = self.info.clone().unwrap_or_default();
        let text = info.text_language.clone().or(info.save_error.clone()).unwrap_or("-".into());
        let refresh = if self.refreshing { "Refreshing…" } else { "Refresh" };
        card("Game", cx)
            .child(row("Folder", root.display().to_string(), cx))
            .child(row("Version", or_dash(Some(info.version)), cx))
            .child(row("Text language", text, cx))
            .child(row("Voice language", or_dash(info.voice_language), cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.button("browse", "Browse…", ButtonVariant::Secondary, FateApp::browse, false, cx))
                    .child(self.button("refresh", refresh, ButtonVariant::Secondary, FateApp::refresh, false, cx)),
            )
    }

    fn patch_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let installed = self.info.as_ref().is_some_and(|i| i.patch_installed);
        let (color, text) = if installed { (theme.success, "Patch installed") } else { (theme.muted_foreground, "Patch not installed") };
        let install = if installed { "Reinstall English" } else { "Install English" };
        let no_game = self.root().is_none();
        card("English patch", cx)
            .child(h_flex().child(pill(text, color)))
            .child(muted("Adds the missing English texts as an extra pak, switches the text language to English and applies the lobby FPS. Game files are not modified. Run it again after a game update.", cx))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(self.button("install", install, ButtonVariant::Primary, FateApp::install, no_game, cx))
                    .child(self.button("remove", "Remove patch", ButtonVariant::Danger, FateApp::remove, !installed, cx)),
            )
    }

    fn translation_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = card("Translations", cx);
        body = match self.stats {
            Some(s) => body
                .child(row("Official English, moved keys", s.official_key.to_string(), cx))
                .child(row("Official English, same text", s.official_text.to_string(), cx))
                .child(row("base.json", s.base.to_string(), cx))
                .child(row("Official English, outdated", s.outdated.to_string(), cx))
                .child(row("user.json", s.user.to_string(), cx))
                .child(row("Untranslated", s.missing.to_string(), cx)),
            None => body.child(muted("Scan the game to see how much text is covered and to export untranslated texts.", cx)),
        };
        let no_game = self.root().is_none();
        let no_scan = self.analysis.is_none();
        body.child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(self.button("scan", "Scan game", ButtonVariant::Secondary, FateApp::scan, no_game, cx))
                .child(self.button("export", "Export new.json", ButtonVariant::Secondary, FateApp::export_new, no_scan, cx))
                .child(self.button("merge", "Merge new.json", ButtonVariant::Secondary, FateApp::merge_new, false, cx)),
        )
        .child(muted("Fill in new.json, then Merge moves the filled texts into user.json, which wins over base.json.", cx))
    }

    fn language_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let info = self.info.clone().unwrap_or_default();
        card("Languages", cx)
            .child(self.language_buttons("Text", TEXT_FIELD, info.text_language, &TEXT_LANGUAGES, cx))
            .child(muted("Only English is completed by the patch; the others use the game's own, partial translations. For full Chinese, also click Remove patch.", cx).text_xs())
            .child(self.language_buttons("Voices", VOICE_FIELD, info.voice_language, &VOICE_LANGUAGES, cx))
            .child(muted("English, Japanese and Korean voices need the patch: click Install or Reinstall English first, then choose here.", cx).text_xs())
    }

    /// One button per language, writing its code to `field` in the save. The current one is highlighted.
    fn language_buttons(&self, title: &'static str, field: &'static str, current: Option<String>, languages: &'static [(&'static str, &'static str)], cx: &mut Context<Self>) -> Div {
        let mut row = h_flex().gap_2().flex_wrap();
        for (index, &(label, code)) in languages.iter().enumerate() {
            let variant = if current.as_deref() == Some(code) { ButtonVariant::Primary } else { ButtonVariant::Secondary };
            row = row.child(self.button((field, index), label, variant, move |app, cx| app.set_language(field, code, cx), current.is_none(), cx));
        }
        v_flex().gap_1p5().child(muted(title, cx)).child(row)
    }

    fn settings_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card("Settings", cx)
            .child(field("Lobby FPS (0 = game default)", Input::new(&self.fps_input), cx))
            .child(self.fps_hint(cx))
            .child(field("Translation update URL (raw base.json; empty = this project's)", Input::new(&self.url_input), cx))
            .child(h_flex().child(self.button("update", "Check for update", ButtonVariant::Secondary, FateApp::update, false, cx)))
    }

    /// Tells whether the typed lobby FPS is already in the installed patch.
    fn fps_hint(&self, cx: &mut Context<Self>) -> Div {
        let installed = self.info.as_ref().is_some_and(|i| i.patch_installed);
        let applied = self.settings.installed_fps;
        let (warning, text) = match (self.typed_fps(cx), installed) {
            (None, _) => (true, "Enter 0 or a number from 30 to 1000.".to_string()),
            (Some(typed), true) if applied.is_some_and(|a| a != typed) => (true, "Changed: click Reinstall English to apply.".into()),
            (Some(_), true) if applied.is_some() => (false, "Applied in the installed patch.".into()),
            _ => (false, "Takes effect when you click Install / Reinstall English.".into()),
        };
        let theme = cx.theme();
        div().text_xs().text_color(if warning { theme.warning } else { theme.muted_foreground }).child(text)
    }

    fn backup_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let latest = self.info.as_ref().and_then(|i| i.latest_backup.as_ref()).map(|b| b.file_name().unwrap_or_default().to_string_lossy().to_string());
        let none = latest.is_none();
        card("Save backups", cx)
            .child(row("Latest", or_dash(latest), cx))
            .child(h_flex().child(self.button("restore", "Restore latest", ButtonVariant::Secondary, FateApp::restore_latest, none, cx)))
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (color, text) = match (&self.busy, &self.status) {
            (Some(label), _) => (theme.foreground, format!("{label}…")),
            (None, Some((true, message))) => (theme.success, message.clone()),
            (None, Some((false, message))) => (theme.danger, message.clone()),
            (None, None) => (theme.muted_foreground, "Ready".into()),
        };
        h_flex()
            .w_full()
            .flex_shrink_0()
            .justify_between()
            .gap_4()
            .px_5()
            .py_3()
            .border_t_1()
            .border_color(theme.border)
            .child(div().min_w_0().text_color(color).child(text))
            .children(log::written().map(|path| {
                Button::new("log").label("Show log file").with_variant(ButtonVariant::Secondary).on_click(move |_, _, cx| cx.reveal_path(&path))
            }))
    }

    fn button(
        &self,
        id: impl Into<ElementId>,
        label: &'static str,
        variant: ButtonVariant,
        action: impl Fn(&mut FateApp, &mut Context<FateApp>) + 'static,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(label)
            .with_variant(variant)
            .disabled(disabled || self.busy.is_some())
            .on_click(cx.listener(move |app, _, _, cx| action(app, cx)))
    }
}

/// Half of the window width; children shrink and wrap with it.
fn column() -> Div {
    v_flex().flex_1().flex_basis(relative(0.5)).min_w_0().gap_4()
}

fn card(title: &'static str, cx: &mut Context<FateApp>) -> Div {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_3()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .bg(hsla(0., 0., 0.11, 1.))
        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme.muted_foreground).child(title.to_uppercase()))
}

fn row(label: &'static str, value: impl Into<SharedString>, cx: &mut Context<FateApp>) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .gap_4()
        .child(muted(label, cx).flex_shrink_0())
        .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(value.into()))
}

fn field(label: &'static str, input: Input, cx: &mut Context<FateApp>) -> impl IntoElement {
    v_flex().gap_1p5().child(muted(label, cx)).child(input)
}

fn pill(text: impl Into<SharedString>, color: Hsla) -> Div {
    h_flex()
        .gap_2()
        .items_center()
        .px_3()
        .py_1()
        .rounded_full()
        .bg(color.opacity(0.15))
        .text_color(color)
        .child(div().size_2().rounded_full().bg(color))
        .child(text.into())
}

fn muted(text: impl Into<SharedString>, cx: &mut Context<FateApp>) -> Div {
    div().min_w_0().text_color(cx.theme().muted_foreground).child(text.into())
}

fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".into())
}
