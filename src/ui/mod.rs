// The gpui window.
mod app;
mod jobs;
mod view;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

pub fn run() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let bounds = Bounds::centered(None, size(px(980.), px(720.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("Fate Trigger EN".into()), ..Default::default() }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            colors(cx);
            cx.new(|cx| app::FateApp::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}

/// Orange accent close to the game's own UI, and solid gray secondary buttons.
fn colors(cx: &mut App) {
    let orange = |l: f32| hsla(28. / 360., 0.92, l, 1.);
    let gray = |l: f32| hsla(0., 0., l, 1.);
    let theme = Theme::global_mut(cx);
    // Components read `tokens`; the plain color fields are kept in step for direct access.
    macro_rules! set {
        ($($field:ident = $color:expr),+ $(,)?) => {
            $(theme.$field = $color; theme.tokens.$field = $color.into();)+
        };
    }
    set!(
        button_primary = orange(0.55),
        button_primary_hover = orange(0.6),
        button_primary_active = orange(0.5),
        button_primary_foreground = gray(0.08),
        button_secondary = gray(0.2),
        button_secondary_hover = gray(0.25),
        button_secondary_active = gray(0.17),
        button_secondary_foreground = gray(0.95),
        primary = orange(0.55),
        primary_foreground = gray(0.08),
        ring = orange(0.55),
    );
}
