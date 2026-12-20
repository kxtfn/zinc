//! Graphite and the original Instrument palette, shared with Radon.
//! Fonts (Segoe UI, Consolas) come from the system and are not embedded in the exe.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle,
};

/// Theme colors, exactly as in the mockup's token table.
#[derive(Clone, Copy)]
pub struct Tokens {
    /// Table and page background
    pub bg: Color32,
    /// Panels: toolbar, table headers, tabs, status bar
    pub panel: Color32,
    /// Section column and window title
    pub side: Color32,
    /// Input fields and framed values
    pub field: Color32,
    /// Button background
    pub btn: Color32,
    pub text: Color32,
    pub weak: Color32,
    /// Zeros and inactive items
    pub faint: Color32,
    /// Table grid
    pub sep: Color32,
    /// Panel and button borders
    pub line: Color32,
    /// Radio button and checkbox borders
    pub ctl: Color32,
    pub hover: Color32,
    /// Fill of the selected row and pressed button (text on it uses `seltext`)
    pub sel: Color32,
    pub seltext: Color32,
    pub accent: Color32,
    /// Warning: suspended, high load
    pub amber: Color32,
    /// Danger: not responding, critical
    pub red: Color32,
    /// Filled ticks of the gauge (disk usage, job progress)
    pub load: Color32,
    /// Empty gauge ticks
    pub track: Color32,
    /// Empty gauge ticks on the selected row
    #[allow(dead_code)] // Shared palette with Radon; the file table has no gauges in rows.
    pub tracksel: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const OLD_LIGHT: Tokens = Tokens {
    bg: hex(0xF7F7F5),
    panel: hex(0xE8E8E5),
    side: hex(0xDDDDD9),
    field: hex(0xFFFFFF),
    btn: hex(0xF7F7F5),
    text: hex(0x1D1E1F),
    weak: hex(0x5A5C5E),
    faint: hex(0x979894),
    sep: hex(0xE0E0DC),
    line: hex(0xBEBEB9),
    ctl: hex(0x77787A),
    hover: hex(0xECECE9),
    sel: hex(0x17666E),
    seltext: hex(0xFFFFFF),
    accent: hex(0x17666E),
    amber: hex(0x946000),
    red: hex(0xB3261E),
    load: hex(0x6C6E70),
    track: hex(0xDADAD6),
    tracksel: hex(0x4D8B91),
};

pub const OLD_DARK: Tokens = Tokens {
    bg: hex(0x2E2E2D),
    panel: hex(0x393938),
    side: hex(0x262625),
    field: hex(0x222221),
    btn: hex(0x444443),
    text: hex(0xE2E1DC),
    weak: hex(0xAAA9A3),
    faint: hex(0x777671),
    sep: hex(0x3B3B3A),
    line: hex(0x515150),
    ctl: hex(0x8B8A85),
    hover: hex(0x383837),
    sel: hex(0x1B6770),
    seltext: hex(0xFFFFFF),
    accent: hex(0x55B3BC),
    amber: hex(0xDDA83F),
    red: hex(0xE96B5F),
    load: hex(0x9B9A94),
    track: hex(0x414140),
    tracksel: hex(0x3F868E),
};

// Graphite uses the neutral window and precomposited Fluent surfaces from
// https://github.com/Ray-lea/Argus/blob/v0.9.1/resources/theme.json
// Panel = white over the window (3.5% dark / 50% light).
// Control face = white over the panel (6% dark / 72% light).
pub const DARK: Tokens = Tokens {
    bg: hex(0x202020),
    panel: hex(0x282828),
    side: hex(0x353535),
    field: hex(0x2d2d2d),
    btn: hex(0x353535),
    text: hex(0xf1f2f6),
    weak: hex(0xa9adbb),
    faint: hex(0xa1a1ab),
    sep: hex(0x373737),
    line: hex(0x373737),
    ctl: hex(0x989898),
    hover: hex(0x323232),
    sel: hex(0x424242),
    seltext: hex(0xf1f2f6),
    accent: hex(0x4cc2ff),
    amber: hex(0xf4b446),
    red: hex(0xff6a5c),
    load: hex(0x46cff4),
    track: hex(0x494949),
    tracksel: hex(0x414141),
};
pub const LIGHT: Tokens = Tokens {
    bg: hex(0xf3f3f3),
    panel: hex(0xf9f9f9),
    side: hex(0xfefefe),
    field: hex(0xfcfcfc),
    btn: hex(0xfdfdfd),
    text: hex(0x1b1c22),
    weak: hex(0x5b5f6d),
    faint: hex(0x646470),
    sep: hex(0xe6e6e6),
    line: hex(0xe6e6e6),
    ctl: hex(0x777777),
    hover: hex(0xefefef),
    sel: hex(0xffffff),
    seltext: hex(0x1b1c22),
    accent: hex(0x0067c0),
    amber: hex(0x805000),
    red: hex(0xc42b1c),
    load: hex(0x0a8bbd),
    track: hex(0xe9e9e9),
    tracksel: hex(0xeeeeee),
};

pub fn accent(ui: &egui::Ui) -> Color32 {
    let t = t(ui);
    if t.bg == OLD_DARK.bg || t.bg == OLD_LIGHT.bg {
        return t.accent;
    }
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    static SYSTEM: std::sync::OnceLock<Option<[Color32; 2]>> = std::sync::OnceLock::new();
    let palette = SYSTEM.get_or_init(|| {
        let settings = UISettings::new().ok()?;
        let shade = |kind| {
            settings
                .GetColorValue(kind)
                .ok()
                .map(|c| Color32::from_rgb(c.R, c.G, c.B))
        };
        Some([
            shade(UIColorType::AccentDark1)?,
            shade(UIColorType::AccentLight2)?,
        ])
    });
    palette.map_or(t.accent, |colors| colors[ui.visuals().dark_mode as usize])
}
/// Tokens of the current theme.
pub fn t(ui: &egui::Ui) -> &'static Tokens {
    tokens(ui.visuals())
}

fn tokens(v: &egui::Visuals) -> &'static Tokens {
    if v.panel_fill == OLD_DARK.bg {
        &OLD_DARK
    } else if v.panel_fill == OLD_LIGHT.bg {
        &OLD_LIGHT
    } else if v.dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

/// Sizes from the Radon mockup.
pub mod size {
    pub const ROW: f32 = 22.0;
    pub const CONTROL: f32 = 24.0;
    /// Body text and numbers
    pub const TEXT: f32 = 12.5;
    pub const SMALL: f32 = 11.5;
    pub const MONO: f32 = 12.0;
}

pub const SEMIBOLD: &str = "semibold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let load = |file: &str| std::fs::read(format!("{windir}\\Fonts\\{file}")).ok();

    let mut add = |name: &str, file: &str, family: FontFamily| -> bool {
        let Some(b) = load(file) else { return false };
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_owned(b)));
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
        true
    };
    add("symbols", "seguisym.ttf", FontFamily::Proportional);
    add("segoe", "segoeui.ttf", FontFamily::Proportional);
    add("consolas", "consola.ttf", FontFamily::Monospace);
    // Bold is for headers.
    if !add("segoe-sb", "seguisb.ttf", FontFamily::Name(SEMIBOLD.into())) {
        add("segoe-b", "segoeuib.ttf", FontFamily::Name(SEMIBOLD.into()));
    }
    // The bold family must have a fallback font even if the files are missing.
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .entry(FontFamily::Name(SEMIBOLD.into()))
        .or_default()
        .extend(fallback);
    let icon_family = FontFamily::Name("icons".into());
    let mut list = fonts.families[&FontFamily::Proportional].clone();
    if let Some(data) = load("segmdl2.ttf") {
        fonts
            .font_data
            .insert("mdl".into(), Arc::new(FontData::from_owned(data)));
        list.insert(0, "mdl".into());
    }
    fonts.families.insert(icon_family, list);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(size::SMALL)),
            (TextStyle::Body, FontId::proportional(size::TEXT)),
            (TextStyle::Button, FontId::proportional(size::TEXT)),
            (TextStyle::Heading, semibold(13.5)),
            (TextStyle::Monospace, FontId::monospace(size::MONO)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        s.spacing.interact_size.y = size::CONTROL;
        s.spacing.menu_margin = Margin::same(4);
        s.interaction.selectable_labels = false;
        // As in Windows Task Manager: no animations or smooth scrolling, everything changes at once,
        // so there are no extra frames (and no extra load).
        s.animation_time = 0.0;
        s.scroll_animation = egui::style::ScrollAnimation::none();
        // Solid scroll bars of a fixed width: no fade-in and no widening on hover.
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 5.;
        // No rubber-band springs or coasting: a position set by the program stays exactly there.
        s.spacing.scroll.kinetic.rubber_band = false;
        s.spacing.scroll.kinetic.decay_time = 0.0;
        // Tooltips: no delay animation games — short fixed delay, no grace period.
        s.interaction.tooltip_delay = 0.25;
        s.interaction.tooltip_grace_time = 0.0;
    });
    // The mouse wheel scrolls exactly three table rows.
    ctx.options_mut(|o| o.input_options.line_scroll_speed = 3.0 * (size::ROW + 1.0));
    palette(ctx, false);
}

pub fn palette(ctx: &egui::Context, instrument: bool) {
    let (dark, light) = if instrument {
        (&OLD_DARK, &OLD_LIGHT)
    } else {
        (&DARK, &LIGHT)
    };
    ctx.style_mut_of(egui::Theme::Dark, |s| visuals(&mut s.visuals, dark, true));
    ctx.style_mut_of(egui::Theme::Light, |s| {
        visuals(&mut s.visuals, light, false)
    });
}

fn visuals(v: &mut egui::Visuals, t: &Tokens, dark: bool) {
    v.dark_mode = dark;
    v.override_text_color = None;
    v.weak_text_color = Some(t.weak);
    v.panel_fill = t.bg;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0, t.line);
    v.window_corner_radius = CornerRadius::same(2);
    v.menu_corner_radius = CornerRadius::same(2);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.extreme_bg_color = t.field;
    v.text_edit_bg_color = Some(t.field);
    v.faint_bg_color = t.hover;
    v.hyperlink_color = t.accent;
    v.warn_fg_color = t.amber;
    v.error_fg_color = t.red;

    v.selection.bg_fill = t.sel;
    v.selection.stroke = Stroke::new(1.0, t.seltext);

    let r = CornerRadius::same(4);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.panel;
    w.noninteractive.weak_bg_fill = t.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = t.field;
    w.inactive.weak_bg_fill = t.btn;
    w.inactive.bg_stroke = Stroke::new(1.0, t.line);
    w.inactive.fg_stroke = Stroke::new(1.0, t.text);
    w.inactive.corner_radius = r;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = t.hover;
    w.hovered.weak_bg_fill = t.hover;
    w.hovered.bg_stroke = Stroke::new(1., t.ctl);
    w.hovered.fg_stroke = Stroke::new(1.0, t.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = t.sel;
    w.active.weak_bg_fill = t.sel;
    w.active.bg_stroke = Stroke::new(1., t.ctl);
    w.active.fg_stroke = Stroke::new(1.0, t.seltext);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open = w.active;

    // Tables: no striping, hairline row separators, fill on hover and selection.
    let tb = &mut v.table;
    tb.striped = false;
    tb.header_fill = t.panel;
    tb.header_stroke = Stroke::new(1.0, t.line);
    tb.row_stroke = Stroke::new(1.0, t.sep);
    tb.column_stroke = Stroke::new(1.0, t.sep);
    // Column grid in the table body (resizable columns draw resize_stroke instead of column_stroke).
    tb.resize_stroke = Some(Stroke::new(1.0, t.sep));
    tb.hovered_row_fill = Some(t.hover);
    tb.selected_row_fill = Some(t.sel);
    tb.outer_stroke = Stroke::NONE;
    tb.cell_margin = Margin::symmetric(8, 0);
}

#[test]
fn graphite_surfaces_are_neutral() {
    assert_eq!(DARK.bg, hex(0x202020));
    assert_eq!(LIGHT.bg, hex(0xf3f3f3));
    assert_eq!(DARK.panel, hex(0x282828));
    assert_eq!(LIGHT.panel, hex(0xf9f9f9));
    for t in [LIGHT, DARK] {
        for c in [
            t.bg, t.panel, t.side, t.field, t.btn, t.sel, t.hover, t.line, t.track,
        ] {
            assert_eq!(c.r(), c.g());
            assert_eq!(c.g(), c.b());
        }
    }
}

#[test]
fn graphite_contrast() {
    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }
    let check = |a, b, limit| {
        let (x, y) = (luminance(a), luminance(b));
        let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
        assert!(ratio >= limit, "{a:?} {b:?} {ratio}");
    };
    for t in [LIGHT, DARK] {
        for bg in [t.bg, t.panel, t.hover, t.field] {
            for color in [t.text, t.weak, t.faint, t.red, t.amber, t.accent] {
                check(color, bg, 4.5);
            }
            check(t.ctl, bg, 3.);
        }
        check(t.seltext, t.sel, 4.5);
        check(t.accent, t.sel, 3.);
        check(t.load, t.track, 3.);
        check(t.seltext, t.tracksel, 3.);
    }
}
