use std::sync::OnceLock;

use iced::font::Weight;
use iced::widget::{column, container, image, text};
use iced::{Border, ContentFit, Element, Length};

use super::{Design, Desktop, dialog_design};

pub(super) fn view(design: Design) -> Element<'static, Desktop> {
    let font = dialog_design::ui_font(Weight::Normal);
    let content: Element<'static, Desktop> = match handle(design) {
        Some(handle) => image(handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Contain)
            .into(),
        None => text("No preview is available for this design.")
            .font(font)
            .size(11)
            .style(text::secondary)
            .into(),
    };
    container(
        column![
            text("Preview:").font(font).size(13),
            container(content)
                .center_x(Length::Fill)
                .center_y(276)
                .padding([8, 4]),
        ]
        .spacing(6),
    )
    .padding(6)
    .width(460)
    .style(move |theme| {
        let mut style = container::Style {
            border: Border {
                width: 1.0,
                color: theme.extended_palette().background.weak.color,
                ..Border::default()
            },
            ..container::Style::default()
        };
        if let Some(palette) = design.palette() {
            style = style.background(palette.background.color());
            style.text_color = Some(palette.foreground.color());
            style.border.color = palette.border.color();
        }
        style
    })
    .into()
}

fn handle(design: Design) -> Option<image::Handle> {
    static HANDLES: OnceLock<[Option<image::Handle>; Design::ALL.len()]> = OnceLock::new();
    HANDLES.get_or_init(|| Design::ALL.map(|design| bytes(design).map(image::Handle::from_bytes)))
        [design as usize]
        .clone()
}

// Original preview images from the korTTY Java v2.26.0 release.
fn bytes(design: Design) -> Option<&'static [u8]> {
    use Design::*;

    Some(match design {
        AtlantaFxPrimerDark => include_bytes!("previews/atlantafx-primer-dark-preview.png"),
        AtlantaFxPrimerLight => include_bytes!("previews/atlantafx-primer-light-preview.png"),
        AtlantaFxNordDark => include_bytes!("previews/atlantafx-nord-dark-preview.png"),
        AtlantaFxNordLight => include_bytes!("previews/atlantafx-nord-light-preview.png"),
        AtlantaFxCupertinoDark => include_bytes!("previews/atlantafx-cupertino-dark-preview.png"),
        AtlantaFxCupertinoLight => include_bytes!("previews/atlantafx-cupertino-light-preview.png"),
        AtlantaFxDracula => include_bytes!("previews/atlantafx-dracula-preview.png"),
        Normal => return None,
        MatrixTerminal => include_bytes!("previews/matrix-terminal-preview.png"),
        HolographicInterface => include_bytes!("previews/holographic-preview.png"),
        KlingonTactical => include_bytes!("previews/klingon-tactical-preview.png"),
        ElegantDark => include_bytes!("previews/elegant-dark-preview.png"),
        AmberCrt => include_bytes!("previews/amber-crt-preview.png"),
        Synthwave84 => include_bytes!("previews/synthwave-84-preview.png"),
        GruvboxRetro => include_bytes!("previews/gruvbox-retro-preview.png"),
        NordArctic => include_bytes!("previews/nord-arctic-preview.png"),
        Dracula => include_bytes!("previews/dracula-preview.png"),
    })
}
