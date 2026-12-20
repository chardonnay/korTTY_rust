//! Profile budget settings and the private ledger's current-period readout.

use std::collections::BTreeMap;
use std::sync::Arc;

use iced::widget::{button, column, progress_bar, row, text, text_input};
use iced::{Alignment, Element, Length};

use crate::ai_manager::search::{ProfileSetting, Reveal, Setting};
use crate::local_ai::{UsageBudget, UsageSnapshot, UsageWarning};
use crate::workspace::dialog_design;

use super::{Message, Profile, ProfileId, ProfileRef};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Field {
    Limit,
    Days,
    Anchor,
    Yellow,
    Red,
    InputPrice,
    OutputPrice,
    Currency,
}

impl Field {
    pub(in crate::ai_manager) fn label(self) -> &'static str {
        match self {
            Self::Limit => "Token quota (blank for unlimited)",
            Self::Days => "Reset period in days",
            Self::Anchor => "Token reset anchor date",
            Self::Yellow => "First warning (%)",
            Self::Red => "Second warning (%)",
            Self::InputPrice => "Input price per million tokens",
            Self::OutputPrice => "Output price per million tokens",
            Self::Currency => "Currency code",
        }
    }
}

pub(crate) struct Loaded {
    pub(crate) reference: ProfileRef,
    pub(crate) reset_days: u16,
    pub(crate) reset_anchor: Option<jiff::civil::Date>,
    pub(crate) result: Result<UsageSnapshot, String>,
}

#[derive(Default)]
pub(super) struct Editor {
    invalid: BTreeMap<(ProfileId, Field), String>,
    loaded: Option<Arc<Loaded>>,
    loading: bool,
    reload: bool,
}

impl Editor {
    pub(super) fn invalid(&self) -> bool {
        !self.invalid.is_empty()
    }

    pub(super) fn valid_period(&self, profile: &Profile) -> bool {
        profile.usage_budget.valid_reset_period()
            && !self.invalid.contains_key(&(profile.id, Field::Anchor))
            && !self.invalid.contains_key(&(profile.id, Field::Days))
    }

    pub(super) fn forget(&mut self, id: ProfileId) {
        self.invalid.retain(|(profile, _), _| *profile != id);
        if self
            .loaded
            .as_ref()
            .is_some_and(|loaded| {
                matches!(loaded.reference, ProfileRef::Numeric(saved) if ProfileId::from(saved) == id)
            })
        {
            self.loaded = None;
        }
    }

    pub(super) fn reset_for_catalog(&mut self) {
        self.invalid.clear();
        self.loaded = None;
        self.reload |= self.loading;
    }

    pub(super) fn finish(&mut self, loaded: Arc<Loaded>, current: bool) -> bool {
        if !std::mem::take(&mut self.loading) {
            return false;
        }
        let reload = std::mem::take(&mut self.reload);
        if current && !reload {
            self.loaded = Some(loaded);
        }
        reload
    }

    pub(super) fn begin(&mut self) -> bool {
        self.loaded = None;
        if self.loading {
            self.reload = true;
            return false;
        }
        self.loading = true;
        true
    }

    pub(super) fn edit(&mut self, profile: &mut Profile, field: Field, value: String) {
        if value.len() > 32 {
            return;
        }
        let key = (profile.id, field);
        if update(&mut profile.usage_budget, field, value.trim()).is_some() {
            self.invalid.remove(&key);
        } else {
            self.invalid.insert(key, value);
        }
    }

    pub(super) fn view<'a>(
        &'a self,
        profile: Option<&'a Profile>,
        editable: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let defaults = UsageBudget::default();
        let budget = profile.map_or(&defaults, |profile| &profile.usage_budget);
        let valid_period = profile.is_none_or(|profile| self.valid_period(profile));
        let input = |field: Field, value: String, width: u32| -> Element<'a, Message> {
            let invalid = profile.and_then(|profile| self.invalid.get(&(profile.id, field)));
            let invalid_field =
                invalid.is_some() || (field == Field::Anchor && !budget.valid_reset_period());
            let value = invalid.map_or(value.as_str(), String::as_str);
            let setting = Setting::Profile(ProfileSetting::Usage(field));
            let placeholder = if field == Field::Anchor {
                "YYYY-MM-DD"
            } else {
                ""
            };
            let enabled = profile.is_some() && editable;
            let field_input = text_input(placeholder, value)
                .size(13)
                .width(width)
                .style(move |theme, status| {
                    let mut style = dialog_design::form_input(theme, status);
                    if invalid_field {
                        style.border.color = theme.palette().danger;
                    }
                    style
                })
                .on_input_maybe(enabled.then_some(move |value| Message::EditUsage(field, value)));
            let field_input = if profile.is_some() {
                reveal.input(setting, editable, field_input)
            } else {
                field_input
            };
            let bounds = match field {
                Field::Days => Some(1..=3660),
                Field::Yellow | Field::Red => Some(0..=100),
                _ => None,
            };
            let field_input: Element<'a, Message> = match bounds {
                Some(bounds) => dialog_design::number_input(
                    field_input,
                    value,
                    bounds,
                    1,
                    enabled.then_some(move |value| Message::EditUsage(field, value)),
                    width as f32 - 24.0,
                ),
                None => field_input.into(),
            };
            if profile.is_some() {
                reveal.action(setting, field_input)
            } else {
                field_input
            }
        };
        let label = |caption| text(caption).size(13).width(116);
        let note = profile.map(|_| text("Quota warnings use provider-reported tokens and pending output reservations. Providers can report incomplete usage. Prices calculate an estimate from reported tokens.")
            .size(13)
            .wrapping(text::Wrapping::WordOrGlyph));
        column![
            row![
                label("Token quota"),
                input(
                    Field::Limit,
                    budget
                        .token_limit
                        .map_or_else(String::new, |value| value.to_string()),
                    130
                ),
                text("Blank for unlimited").size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            row![
                label("Warning thresholds"),
                text("Yellow %").size(13),
                input(Field::Yellow, budget.yellow_percent.to_string(), 75),
                text("Red %").size(13),
                input(Field::Red, budget.red_percent.to_string(), 75),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            row![
                label("Reset"),
                input(Field::Days, budget.reset_days.to_string(), 96),
                text("days").size(13),
                text("Anchor date").size(13),
                input(
                    Field::Anchor,
                    budget
                        .reset_anchor
                        .map_or_else(String::new, |date| date.to_string()),
                    126
                ),
                text("Blank uses first use").size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            (!valid_period).then(|| text("Enter a valid reset length and calendar date (YYYY-MM-DD), or leave the anchor blank.")
                .size(12)
                .style(text::danger)),
            row![
                label("Price per 1M tokens"),
                text("Input").size(13),
                input(
                    Field::InputPrice,
                    price_text(budget.input_micros_per_million),
                    88
                ),
                text("Output").size(13),
                input(
                    Field::OutputPrice,
                    price_text(budget.output_micros_per_million),
                    88
                ),
                text("Currency").size(13),
                input(Field::Currency, budget.currency.clone(), 62),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .wrap(),
            note,
            profile.map(|profile| self.recorded(profile, editable, reveal)),
        ]
        .spacing(10)
        .into()
    }

    pub(super) fn recorded<'a>(
        &'a self,
        profile: &'a Profile,
        can_load: bool,
        reveal: &Reveal,
    ) -> Element<'a, Message> {
        let budget = &profile.usage_budget;
        let reference = profile.reference();
        let valid_period = self.valid_period(profile);
        let snapshot = self.loaded.as_ref().filter(|loaded| {
            valid_period
                && loaded.reference == reference
                && loaded.reset_days == budget.reset_days
                && loaded.reset_anchor == budget.reset_anchor
        });
        column![
            reveal.button(
                Setting::Profile(ProfileSetting::RecordedUsage),
                button(if self.loading {
                    "Reading recorded usage…"
                } else {
                    "Refresh recorded usage"
                })
                .style(button::secondary),
                (can_load && !self.loading && valid_period).then_some(Message::LoadUsage),
            ),
            (!valid_period)
                .then(|| text("Correct the reset settings to preview recorded usage.").size(13)),
            snapshot.map(|loaded| match &loaded.result {
                Ok(snapshot) => summary(budget, *snapshot),
                Err(error) => column![text(error).size(13)].into(),
            }),
        ]
        .spacing(8)
        .into()
    }
}

fn update(budget: &mut UsageBudget, field: Field, value: &str) -> Option<()> {
    match field {
        Field::Limit => {
            budget.token_limit = if value.is_empty() {
                None
            } else {
                Some(value.parse::<u64>().ok().filter(|value| *value > 0)?)
            }
        }
        Field::Days => {
            budget.reset_days = value
                .parse::<u16>()
                .ok()
                .filter(|value| (1..=3660).contains(value))?
        }
        Field::Anchor => budget.reset_anchor = UsageBudget::parse_reset_anchor(value)?,
        Field::Yellow => {
            budget.yellow_percent = value.parse::<u8>().ok().filter(|value| *value <= 100)?
        }
        Field::Red => {
            budget.red_percent = value.parse::<u8>().ok().filter(|value| *value <= 100)?
        }
        Field::InputPrice => budget.input_micros_per_million = price(value)?,
        Field::OutputPrice => budget.output_micros_per_million = price(value)?,
        Field::Currency
            if value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_alphabetic()) =>
        {
            budget.currency = value.to_ascii_uppercase()
        }
        Field::Currency => return None,
    }
    Some(())
}

fn price(value: &str) -> Option<Option<u64>> {
    if value.is_empty() {
        return Some(None);
    }
    let (whole, decimals) = value.split_once(['.', ',']).unwrap_or((value, ""));
    if whole.is_empty()
        || decimals.len() > 6
        || !whole
            .bytes()
            .chain(decimals.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<u64>().ok()?.checked_mul(1_000_000)?;
    let fraction = if decimals.is_empty() {
        0
    } else {
        decimals.parse::<u64>().ok()? * 10u64.pow(6 - decimals.len() as u32)
    };
    whole
        .checked_add(fraction)
        .filter(|value| *value <= 1_000_000_000_000)
        .map(Some)
}

fn price_text(micros: Option<u64>) -> String {
    let Some(micros) = micros else {
        return String::new();
    };
    let decimal = micros % 1_000_000;
    if decimal == 0 {
        return (micros / 1_000_000).to_string();
    }
    format!("{}.{decimal:06}", micros / 1_000_000)
        .trim_end_matches('0')
        .to_owned()
}

fn summary(budget: &UsageBudget, snapshot: UsageSnapshot) -> Element<'_, Message> {
    let counts = snapshot.counts;
    let period = |days| {
        jiff::civil::date(1970, 1, 1)
            .checked_add(jiff::Span::new().days(days))
            .map_or_else(|_| "Unavailable".into(), |date| date.to_string())
    };
    column![
        text(format!("Period starts {} · Next reset {}", period(snapshot.start_day), period(snapshot.next_day))).size(13),
        text(format!("Reported tokens · {} input · {} output", counts.input_tokens, counts.output_tokens)).size(13),
        text(format!("{} request attempts · {} interrupted · {} missing input usage · {} missing output usage", counts.requests, counts.interrupted, counts.missing_input, counts.missing_output)).size(13),
        snapshot.recording_issue.then(|| text("Some attempts could not confirm usage recording during this app run.").size(13)),
        (snapshot.in_flight != 0).then(|| text(format!("{} in flight · {} output tokens reserved", snapshot.in_flight, snapshot.reserved_output)).size(13)),
        quota_meter(budget, snapshot),
        budget.estimated_cost(counts).map(|cost| {
            let cents = cost.numerator / 10_000_000_000;
            let amount = if cost.numerator != 0 && cents == 0 { "< 0.01".into() } else { format!("{}.{:02}", cents / 100, cents % 100) };
            let label = if cost.partial || snapshot.recording_issue { "Partial calculated cost" } else { "Calculated cost" };
            text(format!("{label} · {} {amount}", budget.currency)).size(13)
        }),
    ].spacing(4).into()
}

fn quota_meter(budget: &UsageBudget, snapshot: UsageSnapshot) -> Option<Element<'static, Message>> {
    let limit = u128::from(budget.token_limit?);
    let reported =
        u128::from(snapshot.counts.input_tokens) + u128::from(snapshot.counts.output_tokens);
    let reserved = u128::from(snapshot.reserved_output);
    let used = reported + reserved;
    let fraction = (used.min(limit) as f64 / limit as f64) as f32;
    let (warning, style): (_, fn(&iced::Theme) -> progress_bar::Style) =
        match budget.warning(snapshot, 0) {
            Some(UsageWarning::Red) => ("Second quota warning", progress_bar::danger),
            Some(UsageWarning::Yellow) => ("First quota warning", progress_bar::warning),
            None => ("Below quota warnings", progress_bar::primary),
        };
    let usage = if reserved == 0 {
        format!("{reported} of {limit} tokens")
    } else {
        format!("{reported} reported + {reserved} reserved of {limit} tokens")
    };
    Some(
        column![
            progress_bar(0.0..=1.0, fraction)
                .length(Length::Fill)
                .girth(8)
                .style(style),
            text(format!("{warning} · {usage}"))
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(4)
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage_fixture() -> UsageSnapshot {
        let mut snapshot = UsageSnapshot {
            counts: Default::default(),
            start_day: 20_000,
            next_day: 20_030,
            in_flight: 1,
            reserved_output: 20,
            recording_issue: false,
        };
        snapshot.counts.input_tokens = 41;
        snapshot.counts.output_tokens = 34;
        snapshot
    }

    #[test]
    fn quota_usage_drops_a_read_made_before_catalog_replacement() {
        let mut editor = Editor::default();
        let loaded = |reset_days| {
            Arc::new(Loaded {
                reference: ProfileRef::Numeric(1),
                reset_days,
                reset_anchor: None,
                result: Ok(usage_fixture()),
            })
        };
        assert!(editor.begin());
        editor.reset_for_catalog();
        assert!(!editor.begin());
        assert!(editor.finish(loaded(30), true));
        assert!(editor.loaded.is_none());
        assert!(editor.begin());
        assert!(!editor.finish(loaded(7), true));
        assert_eq!(editor.loaded.as_ref().unwrap().reset_days, 7);
    }

    #[test]
    fn quota_anchor_edit_retains_invalid_draft_and_round_trips_valid_date() {
        let mut editor = Editor::default();
        let mut profile = Profile::default();
        editor.edit(&mut profile, Field::Anchor, "2028-02-29".into());
        assert!(!editor.invalid());
        assert!(editor.valid_period(&profile));
        let expected = Some(jiff::civil::date(2028, 2, 29));
        assert_eq!(profile.usage_budget.reset_anchor, expected);
        editor.edit(&mut profile, Field::Anchor, "2027-02-29".into());
        assert!(editor.invalid());
        assert!(!editor.valid_period(&profile));
        assert_eq!(profile.usage_budget.reset_anchor, expected);
        let serialized = serde_json::to_vec(&profile.usage_budget).unwrap();
        let reopened: UsageBudget = serde_json::from_slice(&serialized).unwrap();
        assert_eq!(reopened.reset_anchor, expected);
        editor.edit(&mut profile, Field::Anchor, "9999-12-31".into());
        assert!(!editor.valid_period(&profile));
        editor.edit(&mut profile, Field::Anchor, String::new());
        assert!(!editor.invalid());
        assert!(profile.usage_budget.reset_anchor.is_none());
        assert!(editor.valid_period(&profile));
    }

    #[test]
    fn profile_quota_meter_fills_narrow_and_wide_rendered_rows() {
        use iced::advanced::{Layout, layout, widget::Tree};
        use iced::{Font, Renderer, Size};

        let budget = UsageBudget {
            token_limit: Some(100),
            ..UsageBudget::default()
        };
        let snapshot = usage_fixture();
        assert_eq!(budget.warning(snapshot, 0), Some(UsageWarning::Red));
        let renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        for width in [150.0, 480.0] {
            let size = Size::new(width, 180.0);
            let mut view = quota_meter(&budget, snapshot).unwrap();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, size),
            );
            let layout = Layout::new(&node);
            let mut children = layout.children();
            let meter = children.next().unwrap().bounds();
            let description = children.next().unwrap().bounds();
            assert_eq!(meter.width, width);
            assert_eq!(meter.height, 8.0);
            assert!(description.width <= width);
            assert!(description.y >= meter.y + meter.height);
            assert!(description.height > 0.0 && description.y + description.height <= size.height);
        }
        assert!(quota_meter(&UsageBudget::default(), snapshot).is_none());
    }

    #[test]
    fn prices_preserve_zero_and_exact_fractional_units() {
        for (value, expected) in [
            ("", None),
            ("0", Some(0)),
            ("1,005", Some(1_005_000)),
            ("2.000001", Some(2_000_001)),
        ] {
            assert_eq!(price(value), Some(expected));
            assert_eq!(price(&price_text(expected)), Some(expected));
        }
        assert_eq!(price("-1"), None);
        assert_eq!(price("0.0000001"), None);
    }
}
