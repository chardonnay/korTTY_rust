use std::fmt;
use std::ops::RangeInclusive;

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::{
    self, button, checkbox, column, container, opaque, pick_list, row, rule, scrollable, slider,
    space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Color, Element, Length, Padding, Size, Task, window};
use kortty_ssh::KeepAlive;
use kortty_terminal::TextEncoding;
use kortty_vault::{StartupUnlockState, Vault};

use crate::clipboard_policy::ClipboardPolicy;
use crate::connection_store::{
    MAX_TERMINAL_COLUMNS, MAX_TERMINAL_ROWS, MIN_TERMINAL_COLUMNS, MIN_TERMINAL_ROWS,
};
use crate::profile::{self, session::RestoreMode};
use crate::profile_backup::preferences::Preferences as BackupPreferences;
use crate::session_security::IsolationLevel;
use crate::sftp_window::ConflictDefault;
#[cfg(test)]
use crate::terminal_agent::design::Preset as AgentDesign;
use crate::terminal_theme::{BoldTextMode, MONOSPACED, installed_families, installed_font};
use crate::workspace::dialog_placement::{Kind as DialogKind, escape::on_escape};
use kortty_terminal::ScrollbackConfig;

use super::{
    Message as Desktop, Workspace,
    appearance::Design,
    chrome::TOOLBAR_ICON_SIZE,
    dialog_design, highlight,
    key_bindings::{Edit, Editor as KeyboardEditor, TableLayout as KeyboardTableLayout},
    paste_protection::{MAX_PASTE_KIB, WarningMode},
    session_restore,
    sftp_access::SftpConflictPolicy,
    tab_titles::{
        MAX_TERMINAL_SILENCE_SECONDS, MIN_TERMINAL_SILENCE_SECONDS, RemoteSidebarPosition,
        WindowSettings,
    },
};

const TITLE: &str = "Settings";
const MAX_SEARCH_BYTES: usize = 192;
const SEARCH_MAX_WIDTH: f32 = 640.0;
const SEARCH_RESULTS_MAX_HEIGHT: f32 = 380.0;
const SEARCH_ROW_HEIGHT: f32 = 32.0;
const TERMINAL_LABEL_WIDTH: f32 = 162.0;
const PASTE_KIB_BOUNDS: RangeInclusive<u8> = 0..=MAX_PASTE_KIB;
const PASTE_DELAY_BOUNDS: RangeInclusive<u16> =
    0..=crate::connection_store::MAX_PASTE_LINE_DELAY_MS;
const KEEPALIVE_BOUNDS: RangeInclusive<u16> = KeepAlive::MIN_SECONDS..=KeepAlive::MAX_SECONDS;

mod agent_design_name;
pub(super) mod agent_design_settings;
mod appearance_settings;
mod backup;
mod color_settings;
mod editor_settings;
mod export_settings;
#[cfg(test)]
mod focus_tests;
mod folder_picker;
mod frame;
mod highlight_settings;
mod logging_settings;
mod messaging_settings;
mod quick_select_settings;
#[cfg(test)]
mod remaining_focus_tests;
mod search_controls;
#[cfg(test)]
mod search_controls_tests;
mod search_input;
mod search_toggle;
#[cfg(test)]
mod search_toggle_tests;
mod section_tabs;
mod security_settings;
mod settings_palette;
pub(super) mod sftp_settings;
mod snippet_editor_settings;
mod startup_settings;
mod theme_settings;
#[cfg(test)]
mod transparency_tests;
mod updates_settings;
mod video_settings;
mod window_page;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Section {
    Font,
    Colors,
    Themes,
    Appearance,
    Terminal,
    Messaging,
    Video,
    Backup,
    Logging,
    Export,
    Window,
    Keyboard,
    Security,
    Editor,
    SnippetEditor,
    AgentDesign,
    Updates,
    Sftp,
}

impl Section {
    pub(in crate::workspace) const ALL: [Self; 18] = [
        Self::Font,
        Self::Colors,
        Self::Themes,
        Self::Appearance,
        Self::Terminal,
        Self::Messaging,
        Self::Video,
        Self::Backup,
        Self::Logging,
        Self::Export,
        Self::Updates,
        Self::Window,
        Self::Keyboard,
        Self::Security,
        Self::Sftp,
        Self::Editor,
        Self::SnippetEditor,
        Self::AgentDesign,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Font => "Font",
            Self::Colors => "Colors",
            Self::Themes => "Themes",
            Self::Appearance => "Appearance",
            Self::Terminal => "Terminal",
            Self::Messaging => "Messaging",
            Self::Video => "Video",
            Self::Backup => "Backup",
            Self::Logging => "Logging",
            Self::Export => "Export",
            Self::Window => "Window",
            Self::Keyboard => "Keyboard",
            Self::Security => "Security",
            Self::Editor => "Editor",
            Self::SnippetEditor => "Snippet Editor",
            Self::AgentDesign => "AI Agent Design",
            Self::Updates => "Updates",
            Self::Sftp => "SFTP",
        }
    }

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|section| *section == self)
            .expect("all settings sections have a tab")
    }

    pub(super) fn guide_chapter(self) -> String {
        format!("Settings · {}", self.label())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SearchTarget {
    Page(Section),
    Setting(Setting),
}

impl SearchTarget {
    fn candidate(self) -> crate::settings_search::Candidate<'static, Self> {
        let (label, detail, page, is_page) = match self {
            Self::Page(section) => (section.label(), "", section.label(), true),
            Self::Setting(setting) => (
                setting.label(),
                setting.keywords(),
                setting.section().label(),
                false,
            ),
        };
        crate::settings_search::Candidate {
            label: label.into(),
            detail,
            page,
            is_page,
            identity: None,
            target: self,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setting {
    FontFamily,
    FontSize,
    Colors,
    TerminalColorProfile,
    TerminalCursorBlink,
    TerminalSgrColors,
    Themes,
    AppDesign,
    PreviousAppDesign,
    NextAppDesign,
    DesignAnimations,
    UiFontScale,
    UiFontScaleAuto,
    ChatColorProfile,
    PasteWarning,
    LargePasteWarning,
    PasteLineDelay,
    ClipboardWrite,
    ClipboardRead,
    CommandMarks,
    AutomaticLocalShellIntegration,
    CommandTimestamps,
    RemoteSidebar,
    SftpParallel,
    SftpResume,
    SftpKeepPartial,
    SftpConflictDefault,
    SftpArchive,
    SftpArchiveCompression,
    SftpIdle,
    SftpIdleMinutes,
    SftpExternalEditor,
    SftpRsyncProgram,
    TerminalColumns,
    TerminalRows,
    SerialDefaultEncoding,
    SshDefaultEncoding,
    ConfirmBusyTerminalClose,
    SkipTerminalGroupCloseConfirmation,
    TerminalLinkDetection,
    TerminalDragDrop,
    TerminalCopyOnSelect,
    QuickSelectAlphabet,
    QuickSelectPatterns,
    Highlighting,
    TerminalScrollbar,
    ScrollbackLines,
    ScrollbackMemory,
    ScrollbackCompression,
    SshKeepAlive,
    SshKeepAliveInterval,
    SshConnectionRetries,
    SshAutoReconnect,
    CodingAgentDetection,
    CodingAgentAppBadge,
    CodingAgentNotifications,
    TerminalNotifications,
    CommandNotificationSeconds,
    CodingAgentDockAutomatic,
    BoldTextMode,
    SilenceThreshold,
    RecordingAfterRestart,
    RecordingColors,
    BackupRetention,
    BackupCredential,
    AutomaticBackup,
    LogDirectory,
    LogRetention,
    JournalDirectory,
    JournalLogFormat,
    JournalClickableLinks,
    JournalAiProfile,
    JournalAiSummaries,
    JournalSummaryInterval,
    JournalSummaryMaxLines,
    JournalSummaryFullOutput,
    JournalSummaryAutomaticTitle,
    JournalRecordingProfile,
    JournalAutomationProfile,
    JournalScreenshotAnalysis,
    JournalVision,
    JournalAutomaticVision,
    ExportWatermark,
    ExportWatermarkText,
    ExportWatermarkColor,
    ExportFooter,
    ExportFooterText,
    ExportSnippetCode,
    ToolbarIconSize,
    StartupMasterPassword,
    ChangeMasterPassword,
    AutomaticVaultUnlock,
    TemporarySshKey,
    DefaultIsolation,
    SandboxAvailability,
    RememberGeometry,
    RememberDashboard,
    RestoreOutput,
    RestoreOutputLines,
    ImportedSessionRestore,
    FixedGeometry,
    FixedWidth,
    FixedHeight,
    FixedX,
    FixedY,
    FixedMaximized,
    ToolWindowTabs,
    TabGrouping,
    ConnectionColorBorder,
    SplitPaneFocusRing,
    ShellTitles,
    RecentTabs,
    Restore,
    Transparency,
    Shortcuts,
    EditorCursorStyle,
    EditorCursorColor,
    SnippetFontFamily,
    SnippetFontSize,
    SnippetForeground,
    SnippetBackground,
    SnippetCursorStyle,
    SnippetCursorColor,
    SnippetLineNumbers,
    SnippetWordWrap,
    SnippetAnalysisHistory,
    SnippetVersionHistory,
    SnippetAlternativeCount,
    SnippetCompletionShortcut,
    SnippetAiAdditionalInstructions,
    SnippetAnalysisContentLimit,
    AgentDesign,
    ApplicationUpdates,
    ApplicationUpdateInterval,
}

impl Setting {
    const ALL: &'static [Self] = &[
        Self::FontFamily,
        Self::FontSize,
        Self::Colors,
        Self::TerminalColorProfile,
        Self::TerminalCursorBlink,
        Self::TerminalSgrColors,
        Self::Themes,
        Self::AppDesign,
        Self::PreviousAppDesign,
        Self::NextAppDesign,
        Self::DesignAnimations,
        Self::UiFontScale,
        Self::UiFontScaleAuto,
        Self::ChatColorProfile,
        Self::PasteWarning,
        Self::LargePasteWarning,
        Self::PasteLineDelay,
        Self::ClipboardWrite,
        Self::ClipboardRead,
        Self::CommandMarks,
        Self::AutomaticLocalShellIntegration,
        Self::CommandTimestamps,
        Self::RemoteSidebar,
        Self::SftpParallel,
        Self::SftpResume,
        Self::SftpKeepPartial,
        Self::SftpConflictDefault,
        Self::SftpArchive,
        Self::SftpArchiveCompression,
        Self::SftpIdle,
        Self::SftpIdleMinutes,
        Self::SftpExternalEditor,
        Self::SftpRsyncProgram,
        Self::TerminalColumns,
        Self::TerminalRows,
        Self::SerialDefaultEncoding,
        Self::SshDefaultEncoding,
        Self::ConfirmBusyTerminalClose,
        Self::SkipTerminalGroupCloseConfirmation,
        Self::TerminalLinkDetection,
        Self::TerminalDragDrop,
        Self::TerminalCopyOnSelect,
        Self::QuickSelectAlphabet,
        Self::QuickSelectPatterns,
        Self::Highlighting,
        Self::TerminalScrollbar,
        Self::ScrollbackLines,
        Self::ScrollbackMemory,
        Self::ScrollbackCompression,
        Self::SshKeepAlive,
        Self::SshKeepAliveInterval,
        Self::SshConnectionRetries,
        Self::SshAutoReconnect,
        Self::CodingAgentDetection,
        Self::CodingAgentAppBadge,
        Self::CodingAgentNotifications,
        Self::TerminalNotifications,
        Self::CommandNotificationSeconds,
        Self::CodingAgentDockAutomatic,
        Self::BoldTextMode,
        Self::SilenceThreshold,
        Self::RecordingAfterRestart,
        Self::RecordingColors,
        Self::BackupRetention,
        Self::BackupCredential,
        Self::AutomaticBackup,
        Self::LogDirectory,
        Self::LogRetention,
        Self::JournalDirectory,
        Self::JournalLogFormat,
        Self::JournalClickableLinks,
        Self::JournalAiProfile,
        Self::JournalAiSummaries,
        Self::JournalSummaryInterval,
        Self::JournalSummaryMaxLines,
        Self::JournalSummaryFullOutput,
        Self::JournalSummaryAutomaticTitle,
        Self::JournalRecordingProfile,
        Self::JournalAutomationProfile,
        Self::JournalScreenshotAnalysis,
        Self::JournalVision,
        Self::JournalAutomaticVision,
        Self::ExportWatermark,
        Self::ExportWatermarkText,
        Self::ExportWatermarkColor,
        Self::ExportFooter,
        Self::ExportFooterText,
        Self::ExportSnippetCode,
        Self::ToolbarIconSize,
        Self::StartupMasterPassword,
        Self::ChangeMasterPassword,
        Self::AutomaticVaultUnlock,
        Self::TemporarySshKey,
        Self::DefaultIsolation,
        Self::SandboxAvailability,
        Self::RememberGeometry,
        Self::RememberDashboard,
        Self::RestoreOutput,
        Self::RestoreOutputLines,
        Self::ImportedSessionRestore,
        Self::FixedGeometry,
        Self::FixedWidth,
        Self::FixedHeight,
        Self::FixedX,
        Self::FixedY,
        Self::FixedMaximized,
        Self::ToolWindowTabs,
        Self::TabGrouping,
        Self::ConnectionColorBorder,
        Self::SplitPaneFocusRing,
        Self::ShellTitles,
        Self::RecentTabs,
        Self::Restore,
        Self::Transparency,
        Self::Shortcuts,
        Self::EditorCursorStyle,
        Self::EditorCursorColor,
        Self::SnippetFontFamily,
        Self::SnippetFontSize,
        Self::SnippetForeground,
        Self::SnippetBackground,
        Self::SnippetCursorStyle,
        Self::SnippetCursorColor,
        Self::SnippetLineNumbers,
        Self::SnippetWordWrap,
        Self::SnippetAnalysisHistory,
        Self::SnippetVersionHistory,
        Self::SnippetAlternativeCount,
        Self::SnippetCompletionShortcut,
        Self::SnippetAiAdditionalInstructions,
        Self::SnippetAnalysisContentLimit,
        Self::AgentDesign,
        Self::ApplicationUpdates,
        Self::ApplicationUpdateInterval,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::FontFamily => "Terminal font family",
            Self::FontSize => "Terminal font size",
            Self::Colors => "Terminal colors",
            Self::TerminalColorProfile => "Color Profile",
            Self::TerminalCursorBlink => "Cursor blinks",
            Self::TerminalSgrColors => "Enable terminal colors",
            Self::Themes => "Terminal themes",
            Self::AppDesign => "App Design",
            Self::PreviousAppDesign => "Previous design",
            Self::NextAppDesign => "Next design",
            Self::DesignAnimations => "Enable design animations",
            Self::UiFontScale => "UI font size",
            Self::UiFontScaleAuto => "Match display resolution",
            Self::ChatColorProfile => "Chat color profile",
            Self::PasteWarning => "Warn about line breaks and control characters",
            Self::LargePasteWarning => "Warn about pastes larger than",
            Self::PasteLineDelay => "Pause between pasted lines",
            Self::ClipboardWrite => {
                "Let programs in the terminal copy text to the clipboard (OSC 52 and OSC 5522)"
            }
            Self::ClipboardRead => {
                "Let programs in the terminal ask to read the clipboard (OSC 5522)"
            }
            Self::CommandMarks => {
                "Use the command marks of shells set up for shell integration (OSC 133)"
            }
            Self::AutomaticLocalShellIntegration => "Allow automatic integration for local shells",
            Self::CommandTimestamps => "Show command timestamps",
            Self::RemoteSidebar => "Remote files sidebar",
            Self::SftpExternalEditor => "External editor executable",
            Self::SftpRsyncProgram => "Rsync executable",
            Self::SftpParallel => "Parallel file transfers",
            Self::SftpResume => "Resume interrupted transfers",
            Self::SftpKeepPartial => "Keep the partial file when a transfer is cancelled",
            Self::SftpConflictDefault => "Default transfer conflict action",
            Self::SftpArchive => "Default ZIP path",
            Self::SftpArchiveCompression => "Default ZIP compression (0–9)",
            Self::SftpIdle => "Auto-close SFTP tabs after inactivity",
            Self::SftpIdleMinutes => "SFTP timeout (minutes)",
            Self::TerminalColumns => "Initial terminal columns",
            Self::TerminalRows => "Initial terminal rows",
            Self::SerialDefaultEncoding => "Default serial character encoding",
            Self::SshDefaultEncoding => "Default SSH character encoding",
            Self::ConfirmBusyTerminalClose => "Confirm before closing busy or split terminals",
            Self::SkipTerminalGroupCloseConfirmation => {
                "Skip terminal confirmation when closing windows or groups of tabs"
            }
            Self::TerminalLinkDetection => {
                "Detect web addresses, e-mail addresses and file paths in terminal text"
            }
            Self::TerminalDragDrop => "Allow drag and drop onto terminals",
            Self::TerminalCopyOnSelect => "Copy selection to clipboard automatically",
            Self::QuickSelectAlphabet => "Quick select label letters",
            Self::QuickSelectPatterns => "Quick select patterns",
            Self::Highlighting => "Keyword highlighting",
            Self::TerminalScrollbar => "Show scrollbar in terminal",
            Self::ScrollbackLines => "Maximum scrollback lines",
            Self::ScrollbackMemory => "Scrollback memory limit",
            Self::ScrollbackCompression => "Compress the scrollback in the background while idle",
            Self::SshKeepAlive => "Enable SSH keepalive",
            Self::SshKeepAliveInterval => "SSH keepalive interval",
            Self::SshConnectionRetries => "Retry SSH and Telnet connections",
            Self::SshAutoReconnect => "Automatically reconnect SSH sessions",
            Self::CodingAgentDetection => "Detect coding agents in local shell tabs",
            Self::CodingAgentAppBadge => {
                "Show the number of agents waiting for a decision on the app icon"
            }
            Self::CodingAgentNotifications => {
                "Notify when a coding agent needs a decision or finishes in an unfocused pane"
            }
            Self::TerminalNotifications => "Terminal desktop notifications",
            Self::CommandNotificationSeconds => "Minimum command runtime",
            Self::CodingAgentDockAutomatic => "Automatically show and hide the Coding Agents panel",
            Self::BoldTextMode => "Bold text",
            Self::SilenceThreshold => "Monitor for Inactivity reports after",
            Self::RecordingAfterRestart => "Enable terminal recording after app restart",
            Self::RecordingColors => "Capture terminal colors in recordings",
            Self::BackupRetention => "Maximum number of backups",
            Self::BackupCredential => "Backup encryption and credentials",
            Self::AutomaticBackup => "Automatic backup schedule and folder",
            Self::LogDirectory => "Application log directory",
            Self::LogRetention => "Keep application logs",
            Self::JournalDirectory => "Session journal storage folder",
            Self::JournalLogFormat => "Session journal capture log format",
            Self::JournalClickableLinks => "Make web addresses in journals clickable",
            Self::JournalAiProfile => "Enable local journal AI profile",
            Self::JournalAiSummaries => "Allow journal AI summaries",
            Self::JournalSummaryInterval => "Default summary interval",
            Self::JournalSummaryMaxLines => "Maximum terminal lines per AI evaluation",
            Self::JournalSummaryFullOutput => "Read long commands in full in several prompts",
            Self::JournalSummaryAutomaticTitle => {
                "Let local AI title the journal when the session ends"
            }
            Self::JournalRecordingProfile => "AI profile for summaries",
            Self::JournalAutomationProfile => "AI profile for automation journals",
            Self::JournalScreenshotAnalysis => "Allow journal screenshot analysis",
            Self::JournalVision => "Allow image input for this local model",
            Self::JournalAutomaticVision => "Automatically analyze screenshots with AI",
            Self::ExportWatermark => "Add a watermark to exported documents",
            Self::ExportWatermarkText => "Watermark text",
            Self::ExportWatermarkColor => "Watermark color",
            Self::ExportFooter => "Show a footer in exported documents",
            Self::ExportFooterText => "Footer text",
            Self::ExportSnippetCode => "Include full script in analysis reports by default",
            Self::ToolbarIconSize => "Toolbar icon size",
            Self::StartupMasterPassword => "Require master password at startup",
            Self::ChangeMasterPassword => "Change master password",
            Self::AutomaticVaultUnlock => "Automatic vault unlock",
            Self::TemporarySshKey => "Enable temporary SSH key option",
            Self::DefaultIsolation => "Default isolation",
            Self::SandboxAvailability => "Sandbox availability",
            Self::RememberGeometry => "Remember window geometry",
            Self::RememberDashboard => "Remember dashboard state",
            Self::FixedGeometry => "Use fixed window geometry",
            Self::FixedWidth => "Width",
            Self::FixedHeight => "Height",
            Self::FixedX => "X Position",
            Self::FixedY => "Y Position",
            Self::FixedMaximized => "Start maximized",
            Self::RestoreOutput => "Keep terminal output after a normal exit (encrypted)",
            Self::RestoreOutputLines => "Lines of output per pane",
            Self::ImportedSessionRestore => "Use imported session settings",
            Self::ToolWindowTabs => "Open tool windows as tabs",
            Self::TabGrouping => "Group terminal tabs",
            Self::ConnectionColorBorder => "Frame the terminal in its connection's tab color",
            Self::SplitPaneFocusRing => "Frame the split pane the keyboard is in",
            Self::ShellTitles => "Name terminal tabs after the title the shell sets",
            Self::RecentTabs => "Ctrl+Tab switches tabs in the order they were last used",
            Self::Restore => "At startup",
            Self::Transparency => "Terminal transparency",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::EditorCursorStyle => "Cursor style",
            Self::EditorCursorColor => "Cursor color",
            Self::SnippetFontFamily => "Font family",
            Self::SnippetFontSize => "Font size",
            Self::SnippetForeground => "Foreground color",
            Self::SnippetBackground => "Background color",
            Self::SnippetCursorStyle => "Cursor style",
            Self::SnippetCursorColor => "Cursor color",
            Self::SnippetLineNumbers => "Line numbers",
            Self::SnippetWordWrap => "Word wrap",
            Self::SnippetAnalysisHistory => "Saved analysis reports per snippet or folder",
            Self::SnippetVersionHistory => "Default saved snippet versions",
            Self::SnippetAlternativeCount => "AI alternative solutions per request",
            Self::SnippetCompletionShortcut => "Completion shortcut",
            Self::SnippetAiAdditionalInstructions => "Allow additional AI instructions in snippets",
            Self::SnippetAnalysisContentLimit => "Stored source per analysis field (bytes)",
            Self::AgentDesign => "Default AI agent design",
            Self::ApplicationUpdates => "Check automatically for Rust updates",
            Self::ApplicationUpdateInterval => "Update check interval",
        }
    }

    fn section(self) -> Section {
        match self {
            Self::FontFamily | Self::FontSize => Section::Font,
            Self::Colors
            | Self::TerminalColorProfile
            | Self::TerminalCursorBlink
            | Self::TerminalSgrColors => Section::Colors,
            Self::Themes => Section::Themes,
            Self::AppDesign
            | Self::PreviousAppDesign
            | Self::NextAppDesign
            | Self::DesignAnimations
            | Self::UiFontScale
            | Self::UiFontScaleAuto
            | Self::ChatColorProfile => Section::Appearance,
            Self::AgentDesign => Section::AgentDesign,
            Self::ApplicationUpdates | Self::ApplicationUpdateInterval => Section::Updates,
            Self::SftpParallel
            | Self::SftpResume
            | Self::SftpKeepPartial
            | Self::SftpConflictDefault
            | Self::SftpArchive
            | Self::SftpArchiveCompression
            | Self::SftpIdle
            | Self::SftpIdleMinutes
            | Self::SftpExternalEditor
            | Self::SftpRsyncProgram => Section::Sftp,
            Self::PasteWarning
            | Self::LargePasteWarning
            | Self::PasteLineDelay
            | Self::ClipboardWrite
            | Self::ClipboardRead
            | Self::CommandMarks
            | Self::AutomaticLocalShellIntegration
            | Self::CommandTimestamps
            | Self::RemoteSidebar
            | Self::TerminalColumns
            | Self::TerminalRows
            | Self::SerialDefaultEncoding
            | Self::SshDefaultEncoding
            | Self::ConfirmBusyTerminalClose
            | Self::SkipTerminalGroupCloseConfirmation
            | Self::TerminalLinkDetection
            | Self::TerminalCopyOnSelect
            | Self::QuickSelectAlphabet
            | Self::QuickSelectPatterns
            | Self::Highlighting
            | Self::TerminalScrollbar
            | Self::ScrollbackLines
            | Self::ScrollbackMemory
            | Self::ScrollbackCompression
            | Self::SshKeepAlive
            | Self::SshKeepAliveInterval
            | Self::SshConnectionRetries
            | Self::SshAutoReconnect
            | Self::CodingAgentDetection
            | Self::CodingAgentAppBadge
            | Self::CodingAgentDockAutomatic
            | Self::BoldTextMode => Section::Terminal,
            Self::TerminalDragDrop => Section::Terminal,
            Self::CodingAgentNotifications
            | Self::TerminalNotifications
            | Self::CommandNotificationSeconds
            | Self::SilenceThreshold => Section::Messaging,
            Self::RecordingAfterRestart | Self::RecordingColors => Section::Video,
            Self::BackupRetention | Self::BackupCredential | Self::AutomaticBackup => {
                Section::Backup
            }
            Self::LogDirectory
            | Self::LogRetention
            | Self::JournalDirectory
            | Self::JournalLogFormat
            | Self::JournalClickableLinks
            | Self::JournalAiProfile
            | Self::JournalAiSummaries
            | Self::JournalSummaryInterval
            | Self::JournalSummaryMaxLines
            | Self::JournalSummaryFullOutput
            | Self::JournalSummaryAutomaticTitle
            | Self::JournalRecordingProfile
            | Self::JournalAutomationProfile
            | Self::JournalScreenshotAnalysis
            | Self::JournalVision
            | Self::JournalAutomaticVision => Section::Logging,
            Self::ExportWatermark
            | Self::ExportWatermarkText
            | Self::ExportWatermarkColor
            | Self::ExportFooter
            | Self::ExportFooterText
            | Self::ExportSnippetCode => Section::Export,
            Self::StartupMasterPassword
            | Self::ChangeMasterPassword
            | Self::AutomaticVaultUnlock
            | Self::TemporarySshKey
            | Self::DefaultIsolation
            | Self::SandboxAvailability => Section::Security,
            Self::ToolbarIconSize
            | Self::RememberGeometry
            | Self::RememberDashboard
            | Self::FixedGeometry
            | Self::FixedWidth
            | Self::FixedHeight
            | Self::FixedX
            | Self::FixedY
            | Self::FixedMaximized
            | Self::RestoreOutput
            | Self::RestoreOutputLines
            | Self::ImportedSessionRestore
            | Self::ToolWindowTabs
            | Self::TabGrouping
            | Self::ConnectionColorBorder
            | Self::SplitPaneFocusRing
            | Self::ShellTitles
            | Self::RecentTabs
            | Self::Restore
            | Self::Transparency => Section::Window,
            Self::Shortcuts => Section::Keyboard,
            Self::EditorCursorStyle | Self::EditorCursorColor => Section::Editor,
            Self::SnippetFontFamily
            | Self::SnippetFontSize
            | Self::SnippetForeground
            | Self::SnippetBackground
            | Self::SnippetCursorStyle
            | Self::SnippetCursorColor
            | Self::SnippetLineNumbers
            | Self::SnippetWordWrap
            | Self::SnippetAnalysisHistory
            | Self::SnippetVersionHistory
            | Self::SnippetAlternativeCount
            | Self::SnippetCompletionShortcut
            | Self::SnippetAiAdditionalInstructions
            | Self::SnippetAnalysisContentLimit => Section::SnippetEditor,
        }
    }

    fn keywords(self) -> &'static str {
        match self {
            Self::FontFamily => "monospace typeface typography font face",
            Self::FontSize => "monospace text typography zoom appearance",
            Self::Colors => {
                "color profile palette foreground background cursor blink selection ANSI SGR TrueColor"
            }
            Self::TerminalColorProfile => "terminal colour scheme theme preset custom",
            Self::TerminalCursorBlink => "terminal cursor caret blink blinking animation",
            Self::TerminalSgrColors => "ansi sgr escape sequences normal bright palette",
            Self::Themes => "palette background foreground cursor colors appearance light dark",
            Self::AppDesign => "application design windows dialogs menus toolbar theme light dark",
            Self::PreviousAppDesign => "previous app design",
            Self::NextAppDesign => "next app design",
            Self::DesignAnimations => "animation reduced motion transitions",
            Self::UiFontScale => "application chrome menus labels manual text scaling percentage",
            Self::UiFontScaleAuto => "automatic UI font size primary monitor DPI HiDPI",
            Self::ChatColorProfile => "AI Chat Swarm palette theme",
            Self::PasteWarning => {
                "paste safety protection multiline bracketed escape bidi confirmation"
            }
            Self::LargePasteWarning => "paste size limit threshold KiB bytes confirmation",
            Self::PasteLineDelay => "clipboard paste line delay pace pacing milliseconds",
            Self::ClipboardWrite => "paste write",
            Self::ClipboardRead => "paste access consent",
            Self::CommandMarks => "prompt navigation jumps setup bash zsh fish",
            Self::AutomaticLocalShellIntegration => "shell integration local startup wrapper",
            Self::CommandTimestamps => "terminal time gutter command date",
            Self::RemoteSidebar => "sftp ssh folder dock left right hidden",
            Self::SftpExternalEditor => {
                "sftp external editor command executable path program remote files"
            }
            Self::SftpRsyncProgram => "sftp scheduler rsync executable binary path program",
            Self::SftpParallel => {
                "sftp simultaneous parallel uploads downloads transfer queue channels"
            }
            Self::SftpResume => "sftp resume interrupted partial upload download",
            Self::SftpKeepPartial => "sftp transfer partial cancellation cancel keep retain",
            Self::SftpConflictDefault => {
                "sftp default conflict ask skip overwrite replace existing files"
            }
            Self::SftpArchive => "sftp archive remote destination directory path zip",
            Self::SftpArchiveCompression => "sftp archive compression level zip",
            Self::SftpIdle => "sftp idle auto close inactive enable",
            Self::SftpIdleMinutes => "sftp auto close timeout duration minutes",
            Self::TerminalColumns => {
                "initial terminal size grid dimensions width columns pty shell ssh"
            }
            Self::TerminalRows => "initial terminal size grid dimensions height rows pty shell ssh",
            Self::SerialDefaultEncoding => {
                "serial device port character set charset utf-8 latin1 latin9 iso-8859 windows-1252"
            }
            Self::SshDefaultEncoding => {
                "ssh character set charset utf-8 latin1 latin9 iso-8859 windows-1252"
            }
            Self::ConfirmBusyTerminalClose => {
                "close tab window pane confirmation terminal shell running"
            }
            Self::SkipTerminalGroupCloseConfirmation => "close all other right tabs quit window",
            Self::TerminalLinkDetection => "links clickable open URL email hyperlink path OSC 8",
            Self::TerminalDragDrop => "paste external text files drag drop",
            Self::TerminalCopyOnSelect => {
                "copy on select automatic mouse drag terminal text clipboard PRIMARY"
            }
            Self::QuickSelectAlphabet => "links quick select labels alphabet shortcut keys",
            Self::QuickSelectPatterns => {
                "links quick select custom match regex regular expressions"
            }
            Self::Highlighting => {
                "highlight rule set default full screen alternate screen trigger notifications snippets"
            }
            Self::TerminalScrollbar => "scroll back scrollback history vertical right",
            Self::ScrollbackLines => "scrollback history maximum lines rows",
            Self::ScrollbackMemory => "scrollback history memory bytes MiB",
            Self::ScrollbackCompression => "scrollback history memory compress idle background",
            Self::SshKeepAlive => "ssh keep-alive heartbeat idle connection network",
            Self::SshKeepAliveInterval => "ssh keep-alive heartbeat seconds interval",
            Self::SshConnectionRetries => "ssh telnet connection startup network retries attempts",
            Self::SshAutoReconnect => "ssh automatically reconnect lost connection transport",
            Self::CodingAgentDetection => {
                "coding agents Claude Code Codex Gemini local status monitor tab badge"
            }
            Self::CodingAgentAppBadge => {
                "coding agents blocked count application badge window title taskbar Dock"
            }
            Self::CodingAgentNotifications => {
                "coding agents desktop notifications alerts waiting blocked finished completion"
            }
            Self::TerminalNotifications => {
                "desktop notifications bell BEL OSC 9 777 programs long commands duration AI approval"
            }
            Self::CommandNotificationSeconds => {
                "long command duration minimum runtime finish notification seconds"
            }
            Self::CodingAgentDockAutomatic => {
                "coding agents sidebar dock panel automatic visibility"
            }
            Self::BoldTextMode => "terminal font weight bright ansi colors palette sgr xterm",
            Self::SilenceThreshold => {
                "silence threshold monitor notification quiet timeout seconds terminal output"
            }
            Self::RecordingAfterRestart => "video capture startup availability session replay",
            Self::RecordingColors => "video capture preserve style foreground background replay",
            Self::BackupRetention => "backup retention maximum archive rotate unlimited",
            Self::BackupCredential => {
                "backup encrypted ZIP AES-256 password vault OpenPGP GPG recipient fingerprint"
            }
            Self::AutomaticBackup => "backup off daily weekly monthly schedule folder directory",
            Self::LogDirectory => {
                "logging kortty.log application diagnostic support troubleshooting path folder"
            }
            Self::LogRetention => "logging retention days archive rotation compress gzip unlimited",
            Self::JournalDirectory => {
                "logging session journal storage directory path folder recording notes screenshots"
            }
            Self::JournalLogFormat => "session journal capture recording format XML JSON YAML",
            Self::JournalClickableLinks => {
                "session journal links hyperlink URL browser notes AI summaries"
            }
            Self::JournalAiProfile => {
                "session journal AI profile model server loopback address filter journal exports by topic"
            }
            Self::JournalVision => "session journal screenshot image vision consent local AI model",
            Self::JournalAiSummaries => "session journal summary generation AI",
            Self::JournalSummaryInterval => "session journal recording summary interval minutes",
            Self::JournalSummaryMaxLines => {
                "session journal AI summary evidence line limit context"
            }
            Self::JournalSummaryFullOutput => {
                "session journal AI summary chunking full terminal output"
            }
            Self::JournalSummaryAutomaticTitle => {
                "session journal AI automatic rename title summary"
            }
            Self::JournalRecordingProfile => {
                "session journal terminal recording summary model provider"
            }
            Self::JournalAutomationProfile => {
                "scheduler job swarm automation journal summary model provider"
            }
            Self::JournalScreenshotAnalysis => "session journal screenshot descriptions tags AI",
            Self::JournalAutomaticVision => {
                "session journal automatically analyze screenshot capture description tags"
            }
            Self::ExportWatermark => {
                "pdf html snippet analysis branding text color mark document page"
            }
            Self::ExportWatermarkText => "pdf html export branding text",
            Self::ExportWatermarkColor => "pdf html export watermark colour rgb hex",
            Self::ExportFooter => "pdf markdown html branding text document page",
            Self::ExportFooterText => "pdf markdown html export branding text",
            Self::ExportSnippetCode => {
                "snippet analysis source script code report appendix pdf html markdown"
            }
            Self::ToolbarIconSize => "symbol size toolbar button pixels appearance",
            Self::StartupMasterPassword => "vault unlock startup login authentication security",
            Self::ChangeMasterPassword => "vault rotate credential password security",
            Self::AutomaticVaultUnlock => {
                "skip master password prompt remember device keyring startup"
            }
            Self::TemporarySshKey => "quick connect sftp paste in memory expires private key",
            Self::DefaultIsolation => {
                "session isolation local shell ssh containment separate process managed minimum"
            }
            Self::SandboxAvailability => {
                "session isolation security sandbox backend status local shell ssh"
            }
            Self::RememberGeometry => "startup normal bounds size position maximized",
            Self::RememberDashboard => "startup show hide dashboard state navigation dock",
            Self::FixedGeometry => "startup fixed window geometry dimensions",
            Self::FixedWidth => "startup fixed window size horizontal pixels width geometry",
            Self::FixedHeight => "startup fixed window size vertical pixels height geometry",
            Self::FixedX => "startup fixed window horizontal position coordinates geometry",
            Self::FixedY => "startup fixed window vertical position coordinates geometry",
            Self::FixedMaximized => "startup maximize window geometry",
            Self::RestoreOutput => "session restore terminal output encrypted scrollback",
            Self::RestoreOutputLines => "session restore output lines limit history scrollback",
            Self::ImportedSessionRestore => "Java session restore migration preferences adoption",
            Self::ToolWindowTabs => "management manager separate embedded presentation",
            Self::TabGrouping => "tab bar named groups dashboard",
            Self::ConnectionColorBorder => "connection color border environment frame",
            Self::SplitPaneFocusRing => "active split pane focus ring border outline",
            Self::ShellTitles => "OSC 0 OSC 2 title",
            Self::RecentTabs => "MRU most recently used switch previous next cycle control tab",
            Self::Restore => "session restore previous automatic",
            Self::Transparency => "opacity background see-through",
            Self::EditorCursorStyle => "file editor caret shape block line underscore",
            Self::EditorCursorColor => "file editor caret colour color hex rgb",
            Self::SnippetFontFamily => "monospace typeface typography font face",
            Self::SnippetFontSize => "zoom typography text size",
            Self::SnippetForeground => "text color hex rgb",
            Self::SnippetBackground => "editor background color hex rgb",
            Self::SnippetCursorStyle => "caret shape block line underscore",
            Self::SnippetCursorColor => "caret colour color hex rgb",
            Self::SnippetLineNumbers => "source gutter numbering preview",
            Self::SnippetWordWrap => "source horizontal scrolling long lines preview",
            Self::SnippetAnalysisHistory => "code analysis history retention limit pinned reports",
            Self::SnippetVersionHistory => "source version editing history snapshots",
            Self::SnippetAlternativeCount => "snippet AI code alternatives count",
            Self::SnippetCompletionShortcut => {
                "snippet code completion keyboard shortcut key binding"
            }
            Self::SnippetAiAdditionalInstructions => "snippet AI extra instructions",
            Self::SnippetAnalysisContentLimit => {
                "script text UTF-8 maximum size checkpoint storage"
            }
            Self::Shortcuts => "key bindings accelerator record commands keymap",
            Self::AgentDesign => {
                "AI agent presentation activity status floating classic standard auto hide delay reduced animations"
            }
            Self::ApplicationUpdates => {
                "software application release background GitHub stable check"
            }
            Self::ApplicationUpdateInterval => {
                "update schedule frequency every days automatic background"
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Open(window::Id),
    OpenAt(window::Id, Section),
    Focus(window::Id),
    Section(window::Id, Section),
    Guide(window::Id),
    SectionGuide(window::Id, Section, &'static str),
    Search(window::Id, String),
    SearchStep(window::Id, isize),
    SearchChoose(window::Id),
    SearchClear(window::Id),
    SearchFocus(window::Id),
    Escape(window::Id),
    Reveal(window::Id, SearchTarget),
    FontFamily(window::Id, String),
    FontSize(window::Id, u8),
    FontSizeInput(window::Id, String),
    Color(window::Id, color_settings::Edit),
    EditorCaret(window::Id, editor_settings::Edit),
    SnippetAppearance(window::Id, snippet_editor_settings::Edit),
    SnippetAnalysisHistory(window::Id, String),
    SnippetVersionHistory(window::Id, u8),
    SnippetAlternativeCount(window::Id, u8),
    RecordSnippetCompletionShortcut(window::Id),
    SnippetCompletionKey(window::Id, Key, Modifiers),
    ResetSnippetCompletionShortcut(window::Id),
    SnippetAiAdditionalInstructions(window::Id, bool),
    SnippetAnalysisContentLimit(window::Id, String),
    SnippetAnalysisHistoryPreview(
        window::Id,
        std::sync::Weak<()>,
        Option<crate::snippet_analysis::store::RetentionPreview>,
    ),
    Theme(window::Id, theme_settings::Edit),
    ThemeForm(window::Id, theme_settings::form_window::Action),
    Design(window::Id, Design),
    DesignAnimations(window::Id, bool),
    UiFontScaleStep(window::Id, bool),
    UiFontScaleAuto(window::Id, bool),
    ChatColorProfile(window::Id, super::chat_appearance::Profile),
    AgentDesignCatalog(window::Id, agent_design_settings::Edit),
    AgentDesignName(window::Id, agent_design_name::Action),
    Palette(window::Id, crate::connection_window::color_picker::Edit),
    CustomColor(window::Id, crate::connection_window::custom_color::Event),
    ApplicationUpdates(window::Id, bool),
    ApplicationUpdateInterval(window::Id, u8),
    PasteWarning(window::Id, WarningMode),
    LargePasteWarning(window::Id, String),
    PasteLineDelay(window::Id, String),
    ToolbarIconSize(window::Id, u16),
    Transparency(window::Id, u8),
    ToolbarIconSizeSaved(window::Id, Result<(), String>),
    Video(window::Id, video_settings::Edit),
    VideoSaved(
        window::Id,
        Result<crate::recording_window::preferences::Preferences, String>,
    ),
    Startup(window::Id, startup_settings::Edit),
    ChangeMasterPassword(window::Id),
    AutomaticVaultUnlock(window::Id, bool),
    TemporarySshKey(window::Id, bool),
    DefaultIsolation(window::Id, IsolationLevel),
    SandboxAvailability(window::Id, String),
    ToolWindowTabs(window::Id, bool),
    TabGrouping(window::Id, bool),
    ConnectionColorBorder(window::Id, bool),
    SplitPaneFocusRing(window::Id, bool),
    ShellTitles(window::Id, bool),
    RecentTabs(window::Id, bool),
    CommandMarks(window::Id, bool),
    AutomaticLocalShellIntegration(window::Id, bool),
    CommandTimestamps(window::Id, bool),
    RemoteSidebar(window::Id, RemoteSidebarPosition),
    SftpNumber(window::Id, sftp_settings::Number, String),
    SftpResume(window::Id, bool),
    SftpKeepPartial(window::Id, bool),
    SftpXml(window::Id, sftp_settings::java::Action),
    SftpConflictDefault(window::Id, ConflictDefault),
    SftpArchiveDirectory(window::Id, String),
    SftpIdleEnabled(window::Id, bool),
    SftpProgram(window::Id, sftp_settings::Program, String),
    SftpBrowseProgram(window::Id, sftp_settings::Program),
    SftpProgramPicked(window::Id, std::sync::Arc<()>, Option<std::path::PathBuf>),
    TerminalColumns(window::Id, String),
    TerminalRows(window::Id, String),
    SerialDefaultEncoding(window::Id, TextEncoding),
    SshDefaultEncoding(window::Id, super::ssh_access::DefaultEncoding),
    ConfirmBusyTerminalClose(window::Id, bool),
    SkipTerminalGroupCloseConfirmation(window::Id, bool),
    TerminalLinkDetection(window::Id, bool),
    TerminalDragDrop(window::Id, bool),
    TerminalCopyOnSelect(window::Id, bool),
    QuickSelect(window::Id, quick_select_settings::Edit),
    TerminalScrollbar(window::Id, bool),
    ScrollbackCompression(window::Id, bool),
    ScrollbackLines(window::Id, String),
    ScrollbackMemory(window::Id, u8),
    SshKeepAlive(window::Id, bool),
    SshKeepAliveInterval(window::Id, String),
    SshConnectionRetries(window::Id, bool),
    SshAutoReconnect(window::Id, bool),
    CodingAgentDetection(window::Id, bool),
    CodingAgentAppBadge(window::Id, bool),
    CodingAgentNotifications(window::Id, bool),
    TerminalNotifications(window::Id, super::terminal_notifications::Edit),
    CommandNotificationSeconds(window::Id, String),
    CodingAgentDockAutomatic(window::Id, bool),
    BoldTextMode(window::Id, BoldTextMode),
    SilenceSeconds(window::Id, String),
    ClipboardWrite(window::Id, bool),
    ClipboardRead(window::Id, bool),
    Restore(window::Id, RestoreMode),
    RestoreOutput(window::Id, bool),
    RestoreOutputLinesInput(window::Id, String),
    UseJavaSessionRestore(window::Id),
    KeyBinding(window::Id, Edit),
    Backup(window::Id, backup::Edit),
    FolderPicked(window::Id, std::sync::Arc<()>, Option<std::path::PathBuf>),
    JournalSummaryOptions(window::Id),
    Logging(window::Id, logging_settings::Edit),
    Export(window::Id, export_settings::Edit),
    Highlighting(window::Id, highlight_settings::Edit),
    LoggingPrepared(
        window::Id,
        u64,
        crate::app_logging::Settings,
        Result<crate::app_logging::Delivery, String>,
    ),
    Save(window::Id),
    Cancel(window::Id),
}

#[derive(Clone)]
struct Draft {
    preferences: WindowSettings,
    restore: Option<RestoreMode>,
    backup: BackupPreferences,
}

impl Draft {
    fn merge_preferences(
        &self,
        initial: &Self,
        mut current: WindowSettings,
        policy: &ClipboardPolicy,
    ) -> WindowSettings {
        let edit = &self.preferences;
        let before = &initial.preferences;
        if edit.terminal_transparency != before.terminal_transparency {
            current.terminal_transparency = edit.terminal_transparency.min(100);
        }
        if edit.key_bindings != before.key_bindings {
            current.key_bindings = edit.key_bindings.clone();
        }
        if edit.terminal_font != before.terminal_font {
            current.terminal_font = edit.terminal_font;
        }
        if edit.terminal_font_family != before.terminal_font_family {
            current
                .terminal_font_family
                .clone_from(&edit.terminal_font_family);
        }
        if edit.themes != before.themes {
            current.themes = edit.themes.clone();
        }
        if edit.colors != before.colors {
            current.colors = edit.colors;
        }
        if edit.appearance.design != before.appearance.design {
            current.appearance.design = edit.appearance.design;
        }
        if edit.appearance.animations != before.appearance.animations {
            current.appearance.animations = edit.appearance.animations;
        }
        if edit.appearance.ui_font_scale_percent != before.appearance.ui_font_scale_percent {
            current.appearance.ui_font_scale_percent = edit.appearance.ui_font_scale_percent;
        }
        if edit.appearance.ui_font_scale_auto != before.appearance.ui_font_scale_auto {
            current.appearance.ui_font_scale_auto = edit.appearance.ui_font_scale_auto;
        }
        if edit.appearance.chat_color_profile != before.appearance.chat_color_profile {
            current.appearance.chat_color_profile = edit.appearance.chat_color_profile;
        }
        if edit.ai_agent_design != before.ai_agent_design {
            current.ai_agent_design = edit.ai_agent_design;
        }
        if edit.ai_agent_designs != before.ai_agent_designs {
            current.ai_agent_designs = edit.ai_agent_designs.clone();
        }
        if edit.ai_agent_panel.placement != before.ai_agent_panel.placement {
            current.ai_agent_panel.placement = edit.ai_agent_panel.placement;
        }
        if edit.ai_agent_panel.width != before.ai_agent_panel.width {
            current.ai_agent_panel.width = edit.ai_agent_panel.width;
        }
        if edit.ai_agent_design_auto_hide_seconds != before.ai_agent_design_auto_hide_seconds {
            current.ai_agent_design_auto_hide_seconds = edit.ai_agent_design_auto_hide_seconds;
        }
        if edit.ai_agent_design_reduced_animations != before.ai_agent_design_reduced_animations {
            current.ai_agent_design_reduced_animations = edit.ai_agent_design_reduced_animations;
        }
        if policy.problem.is_none() && policy.updates_allowed {
            if edit.application_updates.enabled != before.application_updates.enabled {
                current.application_updates.enabled = edit.application_updates.enabled;
            }
            if edit.application_updates.interval_days != before.application_updates.interval_days {
                current.application_updates.interval_days = edit.application_updates.interval_days;
            }
        }
        if edit.editor_caret != before.editor_caret {
            current.editor_caret = edit.editor_caret;
        }
        if policy.problem.is_none() && policy.session_restore_output.is_none() {
            if edit.restore_output.enabled != before.restore_output.enabled {
                current.restore_output.enabled = edit.restore_output.enabled;
            }
            if edit.restore_output.lines != before.restore_output.lines
                && session_restore::OutputPreferences::LINES.contains(&edit.restore_output.lines)
            {
                current.restore_output.lines = edit.restore_output.lines;
            }
        }
        if edit.snippet_appearance != before.snippet_appearance {
            let line_numbers = current.snippet_appearance.line_numbers;
            let word_wrap = current.snippet_appearance.word_wrap;
            current
                .snippet_appearance
                .clone_from(&edit.snippet_appearance);
            if edit.snippet_appearance.line_numbers == before.snippet_appearance.line_numbers {
                current.snippet_appearance.line_numbers = line_numbers;
            }
            if edit.snippet_appearance.word_wrap == before.snippet_appearance.word_wrap {
                current.snippet_appearance.word_wrap = word_wrap;
            }
        }
        if edit.snippet_analysis_history_limit != before.snippet_analysis_history_limit {
            current.snippet_analysis_history_limit = edit.snippet_analysis_history_limit;
        }
        if edit.snippet_history_limit != before.snippet_history_limit {
            current.snippet_history_limit = edit.snippet_history_limit;
        }
        if edit.snippet_alternative_count != before.snippet_alternative_count {
            current.snippet_alternative_count = edit.snippet_alternative_count;
        }
        if edit.snippet_completion_shortcut != before.snippet_completion_shortcut {
            current.snippet_completion_shortcut = edit.snippet_completion_shortcut;
        }
        if edit.snippet_ai_additional_instructions != before.snippet_ai_additional_instructions {
            current.snippet_ai_additional_instructions = edit.snippet_ai_additional_instructions;
        }
        if edit.snippet_analysis_content_limit != before.snippet_analysis_content_limit {
            current.snippet_analysis_content_limit = edit.snippet_analysis_content_limit;
        }
        if edit.export_branding != before.export_branding {
            current.export_branding = edit.export_branding.clone();
        }
        if edit.snippet_analysis_export_include_code != before.snippet_analysis_export_include_code
        {
            current.snippet_analysis_export_include_code =
                edit.snippet_analysis_export_include_code;
        }
        if edit.startup != before.startup {
            if policy.problem.is_none()
                && !policy.require_master_password
                && edit.startup.require_master_password != before.startup.require_master_password
            {
                current.startup.require_master_password = edit.startup.require_master_password;
            }
            current.startup.remember_geometry = edit.startup.remember_geometry;
            current.startup.remember_dashboard = edit.startup.remember_dashboard;
            current.startup.use_fixed_geometry = edit.startup.use_fixed_geometry;
            if edit.startup.use_fixed_geometry {
                current.startup.fixed = edit.startup.fixed;
            }
        }
        if policy.problem.is_none()
            && edit.temporary_ssh_key_enabled != before.temporary_ssh_key_enabled
        {
            current.temporary_ssh_key_enabled = edit.temporary_ssh_key_enabled;
        }
        if policy.problem.is_none()
            && edit.default_session_isolation != before.default_session_isolation
            && edit
                .default_session_isolation
                .is_some_and(|level| level >= policy.minimum_isolation)
        {
            current.default_session_isolation = edit.default_session_isolation;
        }
        if edit.paste_warning != before.paste_warning {
            current.paste_warning = edit.paste_warning.max(policy.minimum_paste_warning);
        }
        if edit.paste_large_warning_kib != before.paste_large_warning_kib {
            current.paste_large_warning_kib = edit.paste_large_warning_kib;
        }
        if edit.paste_line_delay_ms != before.paste_line_delay_ms {
            current.paste_line_delay_ms = edit.paste_line_delay_ms;
        }
        if edit.open_tool_windows_as_tabs != before.open_tool_windows_as_tabs {
            current.open_tool_windows_as_tabs = edit.open_tool_windows_as_tabs;
        }
        if edit.tab_grouping_enabled != before.tab_grouping_enabled {
            current.tab_grouping_enabled = edit.tab_grouping_enabled;
        }
        if edit.connection_color_border_enabled != before.connection_color_border_enabled {
            current.connection_color_border_enabled = edit.connection_color_border_enabled;
        }
        if edit.split_pane_focus_ring_enabled != before.split_pane_focus_ring_enabled {
            current.split_pane_focus_ring_enabled = edit.split_pane_focus_ring_enabled;
        }
        if edit.tab_title_from_shell_enabled != before.tab_title_from_shell_enabled {
            current.tab_title_from_shell_enabled = edit.tab_title_from_shell_enabled;
        }
        if edit.tab_switch_most_recent_first != before.tab_switch_most_recent_first {
            current.tab_switch_most_recent_first = edit.tab_switch_most_recent_first;
        }
        if edit.prompt_navigation_enabled != before.prompt_navigation_enabled {
            current.prompt_navigation_enabled = edit.prompt_navigation_enabled;
        }
        if edit.automatic_local_shell_integration != before.automatic_local_shell_integration {
            current.automatic_local_shell_integration = edit.automatic_local_shell_integration;
        }
        if edit.command_timestamps_enabled != before.command_timestamps_enabled {
            current.command_timestamps_enabled = edit.command_timestamps_enabled;
        }
        if edit.remote_sidebar_position != before.remote_sidebar_position {
            current.remote_sidebar_position = edit.remote_sidebar_position;
        }
        if policy.problem.is_none() && policy.file_transfer_allowed {
            let cap = crate::sftp_window::parallel::managed_cap(policy.sftp_max_parallel);
            if cap > 1 && edit.sftp_parallel_transfers != before.sftp_parallel_transfers {
                current.sftp_parallel_transfers = edit.sftp_parallel_transfers.clamp(1, cap);
            }
            if edit.sftp_resume_partial_transfers != before.sftp_resume_partial_transfers {
                current.sftp_resume_partial_transfers = edit.sftp_resume_partial_transfers;
            }
            if edit.sftp_keep_partial_on_cancel != before.sftp_keep_partial_on_cancel {
                current.sftp_keep_partial_on_cancel = edit.sftp_keep_partial_on_cancel;
            }
        }
        if SftpConflictPolicy::from_policy(policy).editable()
            && edit.sftp_conflict_default != before.sftp_conflict_default
        {
            current.sftp_conflict_default = edit.sftp_conflict_default;
        }
        if edit.sftp_external_editor != before.sftp_external_editor {
            current
                .sftp_external_editor
                .clone_from(&edit.sftp_external_editor);
        }
        if edit.job_scheduler_rsync_program != before.job_scheduler_rsync_program {
            current
                .job_scheduler_rsync_program
                .clone_from(&edit.job_scheduler_rsync_program);
        }
        if edit.sftp_idle_minutes != before.sftp_idle_minutes {
            current.sftp_idle_minutes = edit.sftp_idle_minutes;
        }
        if edit.sftp_archive.remote_directory != before.sftp_archive.remote_directory {
            current.sftp_archive.remote_directory = edit.sftp_archive.remote_directory.clone();
        }
        if edit.sftp_archive.level != before.sftp_archive.level {
            current.sftp_archive.level = edit.sftp_archive.level;
        }
        if edit.terminal_link_detection_enabled != before.terminal_link_detection_enabled {
            current.terminal_link_detection_enabled = edit.terminal_link_detection_enabled;
        }
        if edit.terminal_drag_drop != before.terminal_drag_drop {
            current.terminal_drag_drop = edit.terminal_drag_drop;
        }
        if edit.serial_default_encoding != before.serial_default_encoding {
            current.serial_default_encoding = edit.serial_default_encoding;
        }
        if edit.ssh_default_encoding != before.ssh_default_encoding {
            current.ssh_default_encoding = edit.ssh_default_encoding;
        }
        if edit.confirm_busy_terminal_close != before.confirm_busy_terminal_close {
            current.confirm_busy_terminal_close = edit.confirm_busy_terminal_close;
        }
        if edit.skip_terminal_group_close_confirmation
            != before.skip_terminal_group_close_confirmation
        {
            current.skip_terminal_group_close_confirmation =
                edit.skip_terminal_group_close_confirmation;
        }
        if edit.terminal_copy_on_select_enabled != before.terminal_copy_on_select_enabled {
            current.terminal_copy_on_select_enabled = edit.terminal_copy_on_select_enabled;
        }
        if edit.show_terminal_scrollbar != before.show_terminal_scrollbar {
            current.show_terminal_scrollbar = edit.show_terminal_scrollbar;
        }
        if edit.terminal_columns != before.terminal_columns {
            current.terminal_columns = edit.terminal_columns;
        }
        if edit.terminal_rows != before.terminal_rows {
            current.terminal_rows = edit.terminal_rows;
        }
        if edit.scrollback_compression_enabled != before.scrollback_compression_enabled {
            current.scrollback_compression_enabled = edit.scrollback_compression_enabled;
        }
        if edit.scrollback_lines != before.scrollback_lines {
            current.scrollback_lines = edit.scrollback_lines;
        }
        if edit.scrollback_memory_mib != before.scrollback_memory_mib {
            current.scrollback_memory_mib = edit.scrollback_memory_mib;
        }
        if edit.ssh_keepalive_enabled != before.ssh_keepalive_enabled {
            current.ssh_keepalive_enabled = edit.ssh_keepalive_enabled;
        }
        if edit.ssh_keepalive_interval != before.ssh_keepalive_interval {
            current.ssh_keepalive_interval = edit.ssh_keepalive_interval;
        }
        if edit.ssh_connection_retries_enabled != before.ssh_connection_retries_enabled {
            current.ssh_connection_retries_enabled = edit.ssh_connection_retries_enabled;
        }
        if edit.ssh_auto_reconnect_enabled != before.ssh_auto_reconnect_enabled {
            current.ssh_auto_reconnect_enabled = edit.ssh_auto_reconnect_enabled;
        }
        if edit.coding_agent_detection_enabled != before.coding_agent_detection_enabled {
            current.coding_agent_detection_enabled = edit.coding_agent_detection_enabled;
        }
        if edit.coding_agent_app_badge_enabled != before.coding_agent_app_badge_enabled {
            current.coding_agent_app_badge_enabled = edit.coding_agent_app_badge_enabled;
        }
        if policy.desktop_notifications_allowed
            && policy.problem.is_none()
            && edit.coding_agent_notifications_enabled != before.coding_agent_notifications_enabled
        {
            current.coding_agent_notifications_enabled = edit.coding_agent_notifications_enabled;
        }
        if edit.coding_agent_dock_automatic != before.coding_agent_dock_automatic {
            current.coding_agent_dock_automatic = edit.coding_agent_dock_automatic;
        }
        if edit.terminal_bold_text_mode != before.terminal_bold_text_mode {
            current.terminal_bold_text_mode = edit.terminal_bold_text_mode;
        }
        if edit.terminal_silence_seconds != before.terminal_silence_seconds {
            current.terminal_silence_seconds = edit.terminal_silence_seconds;
        }
        if policy.desktop_notifications_allowed
            && policy.problem.is_none()
            && edit.terminal_notifications != before.terminal_notifications
        {
            current.terminal_notifications = edit.terminal_notifications.clone();
        }
        if policy.read_allowed && edit.clipboard_read_enabled != before.clipboard_read_enabled {
            current.clipboard_read_enabled = edit.clipboard_read_enabled;
        }
        if policy.write_allowed && edit.clipboard_write_enabled != before.clipboard_write_enabled {
            current.clipboard_write_enabled = edit.clipboard_write_enabled;
        }
        current
    }
}

struct Dialog {
    id: window::Id,
    owner: window::Id,
    standalone_agent_design: bool,
    journal_options: bool,
    initial: Draft,
    draft: Draft,
    sandbox_availability: Option<String>,
    installed_sftp_conflict_policy: SftpConflictPolicy,
    sftp_numbers: sftp_settings::Numbers,
    sftp_program_picker: Option<(sftp_settings::Program, std::sync::Arc<()>)>,
    sftp_xml: sftp_settings::java::Exchange,
    initial_highlighting: highlight::Preferences,
    highlighting: highlight::Preferences,
    section: Section,
    search_input: widget::Id,
    search_scroll: widget::Id,
    focus_scope: widget::Id,
    page_focus_scope: widget::Id,
    tab_scroll: widget::Id,
    tab_menu: widget::Id,
    selected_tab: widget::Id,
    page_scroll: widget::Id,
    revealed_row: widget::Id,
    revealed_input: widget::Id,
    search: String,
    search_selection: usize,
    font_size_input: Option<String>,
    editor_cursor_color_input: Option<String>,
    command_notification_seconds_input: Option<String>,
    silence_seconds_input: Option<String>,
    restore_output_lines_input: Option<String>,
    terminal_columns_input: Option<String>,
    terminal_rows_input: Option<String>,
    scrollback_lines_input: Option<String>,
    paste_large_warning_input: Option<String>,
    paste_line_delay_input: Option<String>,
    ssh_keepalive_interval_input: Option<String>,
    toolbar_icon_size: Option<u16>,
    saving_toolbar_icon_size: bool,
    saving_logging: bool,
    saving_video: bool,
    logging_revision: u64,
    startup: startup_settings::Editor,
    revealed: Option<Setting>,
    problem: Option<String>,
    keyboard: KeyboardEditor,
    colors: color_settings::Editor,
    snippet_appearance: snippet_editor_settings::Editor,
    themes: theme_settings::Editor,
    theme_window: Option<theme_settings::form_window::Window>,
    agent_design: agent_design_settings::Editor,
    agent_design_name: Option<agent_design_name::Prompt>,
    backup: backup::Editor,
    folder_picker: Option<folder_picker::Pending>,
    logging: logging_settings::Editor,
    export: export_settings::Editor,
    palette: crate::connection_window::color_picker::Picker,
    custom_color: Option<settings_palette::CustomColor>,
    quick_select: quick_select_settings::Editor,
    video: video_settings::Editor,
}

impl Dialog {
    fn saving(&self) -> bool {
        self.saving_toolbar_icon_size
            || self.saving_logging
            || self.saving_video
            || self.sftp_program_picker.is_some()
            || self.sftp_xml.busy()
            || self.themes.exchanging().is_some()
    }

    fn search_results(
        &self,
        has_transparency: bool,
        policy: &ClipboardPolicy,
    ) -> impl Iterator<Item = SearchTarget> {
        search_targets(&self.search, |setting| match setting {
            Setting::Restore => self.draft.restore.is_some(),
            Setting::ImportedSessionRestore => !self
                .draft
                .preferences
                .java_session_restore
                .available(self.draft.restore.is_some(), policy)
                .is_empty(),
            Setting::Transparency => has_transparency,
            _ => true,
        })
    }

    fn focus_next(&self, backwards: bool) -> Task<Desktop> {
        dialog_design::focus::cycle(self.focus_scope.clone(), backwards).chain(
            dialog_design::scroll::reveal_focused(
                self.page_focus_scope.clone(),
                self.page_scroll.clone(),
            ),
        )
    }

    fn select_section(&mut self, section: Section) {
        self.section = section;
        self.palette.close();
        if section == Section::Sftp {
            self.installed_sftp_conflict_policy = SftpConflictPolicy::load();
        }
        self.sftp_program_picker = None;
        self.folder_picker = None;
        if section != Section::Themes {
            self.themes.leave();
        }
        self.revealed = None;
        self.snippet_appearance.stop_recording_shortcut();
    }

    fn reveal(&mut self, setting: Setting) -> Task<Desktop> {
        self.select_section(setting.section());
        self.revealed = Some(setting);
        self.search.clear();
        let focus = match setting {
            Setting::QuickSelectAlphabet | Setting::QuickSelectPatterns => {
                self.quick_select.focus(setting)
            }
            Setting::AgentDesign => {
                widget::operation::focus(agent_design_settings::combination_picker_id(self.id))
            }
            _ => Task::none(),
        };
        let scroll =
            dialog_design::scroll::reveal_row(self.page_scroll.clone(), self.revealed_row.clone());
        Task::batch([self.reveal_tab(), scroll.chain(focus)])
    }

    fn reveal_result(&mut self, setting: Setting) -> Task<Desktop> {
        let branding = &self.draft.preferences.export_branding;
        let setting = match setting {
            Setting::ExportWatermarkText | Setting::ExportWatermarkColor
                if !branding.watermark_enabled =>
            {
                Setting::ExportWatermark
            }
            Setting::ExportFooterText if !branding.footer_enabled => Setting::ExportFooter,
            _ => setting,
        };
        self.reveal(setting)
            .chain(crate::settings_search::focus_if_present(
                self.revealed_input.clone(),
            ))
            .chain(dialog_design::scroll::reveal_row(
                self.page_scroll.clone(),
                if setting == Setting::AgentDesign {
                    agent_design_settings::combination_picker_id(self.id)
                } else {
                    self.revealed_input.clone()
                },
            ))
    }

    fn reveal_search_target(&mut self, target: SearchTarget) -> Task<Desktop> {
        match target {
            SearchTarget::Setting(setting) => self.reveal_result(setting),
            SearchTarget::Page(section) => {
                self.search.clear();
                self.search_selection = 0;
                self.select_section(section);
                self.reveal_page_start()
            }
        }
    }

    fn input_target(&self, setting: Setting, editable: bool) -> Option<&widget::Id> {
        (editable && self.revealed == Some(setting)).then_some(&self.revealed_input)
    }

    fn reveal_input<'a>(
        &self,
        setting: Setting,
        editable: bool,
        input: widget::TextInput<'a, Desktop>,
    ) -> widget::TextInput<'a, Desktop> {
        crate::settings_search::mark_input(input, self.input_target(setting, editable))
    }

    fn reveal_tab(&self) -> Task<Desktop> {
        crate::settings_search::reveal_tab(self.tab_scroll.clone(), self.selected_tab.clone())
    }

    fn reveal_page_start(&self) -> Task<Desktop> {
        Task::batch([
            self.reveal_tab(),
            widget::operation::snap_to(
                self.page_scroll.clone(),
                widget::operation::RelativeOffset::START,
            ),
        ])
    }

    fn backup_problem(&mut self, message: String) {
        self.select_section(Section::Backup);
        self.search.clear();
        self.problem = Some(message);
    }

    fn reveal_invalid_input(&mut self, policy: &ClipboardPolicy) -> Option<Task<Desktop>> {
        if let Some(setting) = self.startup.first_problem() {
            self.problem = None;
            return Some(self.reveal_result(setting));
        }
        if self.restore_output_lines_input.is_some()
            && policy.problem.is_none()
            && policy.session_restore_output.is_none()
        {
            self.problem = None;
            return Some(self.reveal_result(Setting::RestoreOutputLines));
        }
        if let Some(setting) = [
            (
                Setting::TerminalColumns,
                self.terminal_columns_input.is_some(),
            ),
            (Setting::TerminalRows, self.terminal_rows_input.is_some()),
            (
                Setting::ScrollbackLines,
                self.scrollback_lines_input.is_some(),
            ),
        ]
        .into_iter()
        .find_map(|(setting, invalid)| invalid.then_some(setting))
        {
            self.problem = None;
            return Some(self.reveal_result(setting));
        }
        if let Some(setting) = self.quick_select.first_problem() {
            self.problem = None;
            return Some(self.reveal_result(setting));
        }
        if self.paste_large_warning_input.is_some() {
            self.problem = None;
            return Some(self.reveal_result(Setting::LargePasteWarning));
        }
        if self.paste_line_delay_input.is_some() {
            self.problem = None;
            return Some(self.reveal_result(Setting::PasteLineDelay));
        }
        if self.ssh_keepalive_interval_input.is_some() {
            self.problem = None;
            return Some(self.reveal_result(Setting::SshKeepAliveInterval));
        }
        if self.command_notification_seconds_input.is_some()
            && messaging_settings::command_seconds_editable(&self.draft.preferences, policy)
        {
            self.problem = None;
            return Some(self.reveal_result(Setting::CommandNotificationSeconds));
        }
        if self.silence_seconds_input.is_some() {
            self.problem = None;
            return Some(self.reveal_result(Setting::SilenceThreshold));
        }
        if self.editor_cursor_color_input.is_some() {
            self.problem = None;
            return Some(self.reveal_result(Setting::EditorCursorColor));
        }
        if let Some(setting) = self.snippet_appearance.first_problem() {
            self.problem = None;
            return Some(self.reveal_result(setting));
        }
        None
    }

    fn reveal_invalid_sftp_number(&mut self, policy: SftpConflictPolicy) -> Option<Task<Desktop>> {
        let setting = self
            .sftp_numbers
            .first_problem(&self.draft.preferences, policy)?;
        self.problem = None;
        Some(self.reveal_result(setting))
    }
}

#[derive(Default)]
pub(super) struct Settings(Option<Dialog>);

impl Settings {
    pub(super) fn rebase_snippet_defaults(
        &mut self,
        values: super::ai_general_defaults::SnippetValues,
    ) {
        let Some(dialog) = &mut self.0 else {
            return;
        };
        if dialog.draft.preferences.snippet_ai_additional_instructions
            == dialog
                .initial
                .preferences
                .snippet_ai_additional_instructions
        {
            dialog.draft.preferences.snippet_ai_additional_instructions = Some(values.instructions);
            dialog
                .initial
                .preferences
                .snippet_ai_additional_instructions = Some(values.instructions);
        }
        if dialog.draft.preferences.snippet_alternative_count
            == dialog.initial.preferences.snippet_alternative_count
        {
            dialog.draft.preferences.snippet_alternative_count = Some(values.alternatives);
            dialog.initial.preferences.snippet_alternative_count = Some(values.alternatives);
        }
    }

    pub(super) fn logging_preparing(&self) -> Option<(window::Id, window::Id)> {
        self.0
            .as_ref()
            .filter(|dialog| dialog.saving_logging)
            .map(|dialog| (dialog.owner, dialog.id))
    }

    pub(super) fn title(&self, id: window::Id) -> Option<&'static str> {
        let dialog = self.0.as_ref()?;
        if let Some(prompt) = dialog
            .custom_color
            .as_ref()
            .filter(|prompt| prompt.id == id)
        {
            return Some(prompt.title());
        }
        if let Some(prompt) = dialog
            .theme_window
            .as_ref()
            .filter(|prompt| prompt.id == id)
        {
            return Some(prompt.title());
        }
        if dialog
            .agent_design_name
            .as_ref()
            .is_some_and(|prompt| prompt.id == id)
            || dialog.id == id && dialog.standalone_agent_design
        {
            Some(agent_design_name::TITLE)
        } else {
            (dialog.id == id).then_some(if dialog.journal_options {
                "Session Journal Options"
            } else {
                TITLE
            })
        }
    }

    pub(super) fn owner_closed(&mut self, owner: window::Id) -> Option<window::Id> {
        self.for_owner(owner)?;
        self.0.take().map(|dialog| dialog.id)
    }

    pub(super) fn for_owner(&self, owner: window::Id) -> Option<window::Id> {
        self.0
            .as_ref()
            .filter(|dialog| dialog.owner == owner)
            .map(|dialog| dialog.id)
    }

    fn dialog_mut(&mut self, id: window::Id) -> Option<&mut Dialog> {
        self.0.as_mut().filter(|dialog| dialog.id == id)
    }
}

impl Workspace {
    pub(super) fn capture_settings_shortcut(
        &mut self,
        id: window::Id,
        key: &Key,
        modifiers: Modifiers,
    ) -> bool {
        self.settings.dialog_mut(id).is_some_and(|dialog| {
            if dialog.saving() {
                return false;
            }
            dialog.section == Section::SnippetEditor
                && dialog.snippet_appearance.capture_shortcut(
                    &mut dialog.draft.preferences.snippet_completion_shortcut,
                    key,
                    modifiers,
                )
        })
    }

    pub(super) fn initialize_saved_clipboard_settings(&mut self) {
        self.apply_clipboard_read(self.window_settings.clipboard_read_enabled);
        self.apply_clipboard_write(self.window_settings.clipboard_write_enabled);
    }

    pub(super) fn close_settings(&mut self, id: window::Id) -> Option<Task<Desktop>> {
        if let Some(close) = self.close_agent_design_name(id) {
            return Some(close);
        }
        if let Some(close) = self.close_settings_color(id) {
            return Some(close);
        }
        if let Some(child) = self.settings_color_for(id) {
            return Some(window::gain_focus(child));
        }
        if let Some(close) = self.close_theme_form(id) {
            return Some(close);
        }
        if let Some(child) = self.theme_form_for(id) {
            return Some(window::gain_focus(child));
        }
        let dialog = self.settings.0.as_ref().filter(|dialog| dialog.id == id)?;
        if self.journal_summaries.has_review(id) {
            self.journal_summaries.close_review(id);
            return Some(self.focus_settings_summary_options(id));
        }
        if let Some(prompt) = &dialog.agent_design_name {
            return Some(window::gain_focus(prompt.id));
        }
        if dialog.saving() || dialog.folder_picker.is_some() {
            return Some(Task::none());
        }
        if let Some(dialog) = self.openpgp_for_source(id) {
            return Some(window::gain_focus(dialog));
        }
        if let Some(dialog) = self.highlight_rules_for_settings(id) {
            return Some(window::gain_focus(dialog));
        }
        let owner = dialog.owner;
        self.settings.0 = None;
        let close = self.close_placed_dialog_and_focus(id, owner);
        Some(self.close_shell_integration_owner_then(id, close))
    }

    pub(super) fn focus_settings_search(&self, id: window::Id) -> Option<Task<Desktop>> {
        let dialog = self.settings.0.as_ref().filter(|dialog| dialog.id == id)?;
        Some(
            widget::operation::focus(dialog.search_input.clone())
                .chain(widget::operation::select_all(dialog.search_input.clone())),
        )
    }

    pub(super) fn focus_settings_next(
        &self,
        id: window::Id,
        backwards: bool,
    ) -> Option<Task<Desktop>> {
        let dialog = self.settings.0.as_ref().filter(|dialog| dialog.id == id)?;
        Some(dialog.focus_next(backwards))
    }

    pub(super) fn focus_settings_summary_options(&self, id: window::Id) -> Task<Desktop> {
        let Some(dialog) = self
            .settings
            .0
            .as_ref()
            .filter(|dialog| dialog.id == id && dialog.section == Section::Logging)
        else {
            return Task::none();
        };
        let target = logging_settings::summary_options_id(id);
        dialog_design::scroll::reveal_row(dialog.page_scroll.clone(), target.clone())
            .chain(widget::operation::focus(target))
    }

    pub(super) fn clear_logging_summary_draft(&mut self, id: window::Id) {
        if let Some(dialog) = self.settings.dialog_mut(id) {
            dialog.logging.summary = Default::default();
        }
    }

    pub(super) fn update_settings(&mut self, message: Message) -> Task<Desktop> {
        if !matches!(
            &message,
            Message::Focus(_)
                | Message::ToolbarIconSizeSaved(..)
                | Message::LoggingPrepared(..)
                | Message::VideoSaved(..)
                | Message::SftpProgramPicked(..)
                | Message::SftpXml(_, sftp_settings::java::Action::Finished(..))
                | Message::Theme(
                    _,
                    theme_settings::Edit::Java(theme_settings::exchange::Action::Finished(..))
                )
        ) && let Some(dialog) = self.settings.0.as_ref().filter(|dialog| dialog.saving())
        {
            return if matches!(message, Message::Open(_) | Message::OpenAt(..)) {
                window::gain_focus(dialog.id)
            } else {
                Task::none()
            };
        }
        let (id, message) = match message {
            Message::Open(owner) => {
                return self.open_settings(owner, None);
            }
            Message::OpenAt(owner, section) => {
                return self.open_settings(owner, Some(section));
            }
            Message::Focus(id) => {
                if let Some(dialog) = self
                    .settings
                    .dialog_mut(id)
                    .filter(|dialog| dialog.section == Section::Sftp)
                {
                    dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                }
                return self.settings.title(id).map_or_else(Task::none, |_| {
                    window::gain_focus(
                        self.openpgp_for_source(id)
                            .or_else(|| self.highlight_rules_for_settings(id))
                            .or_else(|| self.agent_design_name_for(id))
                            .or_else(|| self.settings_color_for(id))
                            .or_else(|| {
                                self.theme_form_for(id)
                                    .map(|child| self.settings_color_for(child).unwrap_or(child))
                            })
                            .unwrap_or(id),
                    )
                });
            }
            Message::SearchFocus(id) => {
                return self.focus_settings_search(id).unwrap_or_else(Task::none);
            }
            Message::Guide(id) => {
                return self
                    .settings
                    .0
                    .as_ref()
                    .filter(|dialog| dialog.id == id)
                    .map(|dialog| dialog.section.guide_chapter())
                    .map_or_else(Task::none, |chapter| self.show_manual_chapter(&chapter));
            }
            Message::SectionGuide(id, section, anchor) => {
                if self
                    .settings
                    .0
                    .as_ref()
                    .is_some_and(|dialog| dialog.id == id && dialog.section == section)
                {
                    return self.show_manual_section(anchor);
                }
                return Task::none();
            }
            message
            @ (Message::ChangeMasterPassword(id) | Message::AutomaticVaultUnlock(id, _)) => {
                let Some(dialog) = self
                    .settings
                    .0
                    .as_ref()
                    .filter(|dialog| dialog.id == id && dialog.section == Section::Security)
                else {
                    return Task::none();
                };
                let action = match message {
                    Message::AutomaticVaultUnlock(_, true) => {
                        crate::vault_window::Message::ReviewStartupUnlock
                    }
                    Message::AutomaticVaultUnlock(_, false) => {
                        crate::vault_window::Message::ForgetStartupUnlock
                    }
                    _ => crate::vault_window::Message::ChangeMaster,
                };
                let opened = self.show_vault(dialog.owner);
                return match self.vault_id {
                    Some(vault) => opened.chain(Task::done(Desktop::Vault(vault, action))),
                    None => opened,
                };
            }
            Message::SandboxAvailability(id, availability) => {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog.sandbox_availability = Some(availability);
                }
                return Task::none();
            }
            Message::Escape(id) => {
                return self.dismiss_settings(id);
            }
            Message::Cancel(id) => return self.close_settings(id).unwrap_or_else(Task::none),
            Message::Save(id) => {
                return if let Some(prompt) = self
                    .agent_design_name_for(id)
                    .or_else(|| self.settings_color_for(id))
                    .or_else(|| self.theme_form_for(id))
                {
                    window::gain_focus(prompt)
                } else {
                    self.save_settings(id)
                };
            }
            Message::AgentDesignName(id, edit) => return self.update_agent_design_name(id, edit),
            Message::ThemeForm(id, action) => return self.update_theme_form(id, action),
            Message::CustomColor(id, event) => {
                return self.update_settings_custom_color(id, event);
            }
            Message::Palette(id, edit) => {
                return if let Some(child) = self.settings_color_for(id) {
                    window::gain_focus(child)
                } else {
                    self.update_settings_palette(id, edit)
                };
            }
            Message::ToolbarIconSizeSaved(id, result) => {
                return self.toolbar_icon_size_saved(id, result);
            }
            Message::Video(id, edit) => {
                let allowed = self.recording_allowed();
                if let Some(dialog) = self
                    .settings
                    .dialog_mut(id)
                    .filter(|dialog| dialog.section == Section::Video)
                {
                    dialog.video.update(edit, allowed);
                    dialog.problem = None;
                }
                return Task::none();
            }
            Message::VideoSaved(id, result) => return self.video_settings_saved(id, result),
            Message::FolderPicked(id, ticket, path) => {
                return self.finish_settings_folder(id, ticket, path);
            }
            Message::JournalSummaryOptions(id) => {
                if self.journal_summaries_allowed()
                    && !self.journal_summaries.has_review(id)
                    && self.settings.0.as_ref().is_some_and(|dialog| {
                        dialog.id == id
                            && dialog.section == Section::Logging
                            && dialog.folder_picker.is_none()
                    })
                {
                    return self.update_journal_summary_review(
                        id,
                        super::journal_access::summaries::Event::Settings,
                    );
                }
                return Task::none();
            }
            Message::Backup(id, edit) => return self.update_backup_settings(id, edit),
            Message::Logging(id, edit) => return self.update_logging_settings(id, edit),
            Message::Highlighting(id, edit) => return self.update_highlight_settings(id, edit),
            Message::LoggingPrepared(id, revision, settings, result) => {
                return self.logging_settings_prepared(id, revision, settings, result);
            }
            Message::SnippetAnalysisHistoryPreview(id, ticket, result) => {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog
                        .snippet_appearance
                        .finish_history_preview(ticket, result);
                }
                return Task::none();
            }
            message @ (Message::Section(id, _)
            | Message::Search(id, _)
            | Message::SearchStep(id, _)
            | Message::SearchChoose(id)
            | Message::SearchClear(id)
            | Message::Reveal(id, _)
            | Message::FontFamily(id, _)
            | Message::FontSize(id, _)
            | Message::FontSizeInput(id, _)
            | Message::Color(id, _)
            | Message::SnippetAppearance(id, _)
            | Message::SnippetAnalysisHistory(id, _)
            | Message::SnippetVersionHistory(id, _)
            | Message::SnippetAlternativeCount(id, _)
            | Message::RecordSnippetCompletionShortcut(id)
            | Message::SnippetCompletionKey(id, _, _)
            | Message::ResetSnippetCompletionShortcut(id)
            | Message::SnippetAiAdditionalInstructions(id, _)
            | Message::SnippetAnalysisContentLimit(id, _)
            | Message::EditorCaret(id, _)
            | Message::Theme(id, _)
            | Message::Export(id, _)
            | Message::Design(id, _)
            | Message::DesignAnimations(id, _)
            | Message::UiFontScaleStep(id, _)
            | Message::UiFontScaleAuto(id, _)
            | Message::ChatColorProfile(id, _)
            | Message::AgentDesignCatalog(id, _)
            | Message::ApplicationUpdates(id, _)
            | Message::ApplicationUpdateInterval(id, _)
            | Message::PasteWarning(id, _)
            | Message::LargePasteWarning(id, _)
            | Message::PasteLineDelay(id, _)
            | Message::ToolbarIconSize(id, _)
            | Message::Transparency(id, _)
            | Message::Startup(id, _)
            | Message::TemporarySshKey(id, _)
            | Message::DefaultIsolation(id, _)
            | Message::ToolWindowTabs(id, _)
            | Message::TabGrouping(id, _)
            | Message::ConnectionColorBorder(id, _)
            | Message::SplitPaneFocusRing(id, _)
            | Message::ShellTitles(id, _)
            | Message::RecentTabs(id, _)
            | Message::CommandMarks(id, _)
            | Message::AutomaticLocalShellIntegration(id, _)
            | Message::CommandTimestamps(id, _)
            | Message::RemoteSidebar(id, _)
            | Message::SftpNumber(id, _, _)
            | Message::SftpResume(id, _)
            | Message::SftpKeepPartial(id, _)
            | Message::SftpXml(id, _)
            | Message::SftpConflictDefault(id, _)
            | Message::SftpArchiveDirectory(id, _)
            | Message::SftpIdleEnabled(id, _)
            | Message::SftpProgram(id, _, _)
            | Message::SftpBrowseProgram(id, _)
            | Message::SftpProgramPicked(id, _, _)
            | Message::TerminalColumns(id, _)
            | Message::TerminalRows(id, _)
            | Message::SerialDefaultEncoding(id, _)
            | Message::SshDefaultEncoding(id, _)
            | Message::ConfirmBusyTerminalClose(id, _)
            | Message::SkipTerminalGroupCloseConfirmation(id, _)
            | Message::TerminalLinkDetection(id, _)
            | Message::TerminalDragDrop(id, _)
            | Message::TerminalCopyOnSelect(id, _)
            | Message::QuickSelect(id, _)
            | Message::TerminalScrollbar(id, _)
            | Message::ScrollbackLines(id, _)
            | Message::ScrollbackMemory(id, _)
            | Message::ScrollbackCompression(id, _)
            | Message::SshKeepAlive(id, _)
            | Message::SshKeepAliveInterval(id, _)
            | Message::SshConnectionRetries(id, _)
            | Message::SshAutoReconnect(id, _)
            | Message::CodingAgentDetection(id, _)
            | Message::CodingAgentAppBadge(id, _)
            | Message::CodingAgentNotifications(id, _)
            | Message::TerminalNotifications(id, _)
            | Message::CommandNotificationSeconds(id, _)
            | Message::CodingAgentDockAutomatic(id, _)
            | Message::BoldTextMode(id, _)
            | Message::SilenceSeconds(id, _)
            | Message::ClipboardWrite(id, _)
            | Message::ClipboardRead(id, _)
            | Message::Restore(id, _)
            | Message::RestoreOutput(id, _)
            | Message::RestoreOutputLinesInput(id, _)
            | Message::UseJavaSessionRestore(id)
            | Message::KeyBinding(id, _)) => (id, message),
        };
        if self.journal_summaries.has_review(id) {
            return Task::none();
        }
        let has_transparency = matches!(
            message,
            Message::SearchStep(..) | Message::SearchChoose(_) | Message::Reveal(..)
        ) && self
            .settings
            .0
            .as_ref()
            .filter(|dialog| dialog.id == id)
            .is_some_and(|dialog| {
                super::transparency::platform_candidate()
                    && self.windows.contains_key(&dialog.owner)
            });
        if let Some(child) = self.highlight_rules_for_settings(id) {
            return window::gain_focus(child);
        }
        if let Some(child) = self.settings_color_for(id) {
            return window::gain_focus(child);
        }
        if let Some(child) = self.theme_form_for(id) {
            return window::gain_focus(self.settings_color_for(child).unwrap_or(child));
        }
        if let Some(prompt) = self.agent_design_name_for(id)
            && !matches!(
                message,
                Message::AgentDesignCatalog(_, agent_design_settings::Edit::Demo(_))
            )
        {
            return window::gain_focus(prompt);
        }
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        if dialog.journal_options
            && matches!(
                message,
                Message::Section(..)
                    | Message::Search(..)
                    | Message::SearchStep(..)
                    | Message::SearchChoose(..)
                    | Message::SearchClear(..)
                    | Message::Reveal(..)
            )
        {
            return Task::none();
        }
        match message {
            Message::Section(_, section) => {
                dialog.select_section(section);
                return dialog.reveal_page_start();
            }
            Message::Search(_, mut query) => {
                query.truncate(query.floor_char_boundary(MAX_SEARCH_BYTES));
                dialog.search = query;
                dialog.search_selection = 0;
                dialog.revealed = None;
                dialog.snippet_appearance.stop_recording_shortcut();
                return widget::operation::snap_to(
                    dialog.search_scroll.clone(),
                    widget::operation::RelativeOffset::START,
                );
            }
            Message::SearchStep(_, direction) => {
                let last = dialog
                    .search_results(has_transparency, &self.clipboard.policy)
                    .count()
                    .saturating_sub(1);
                dialog.search_selection = dialog
                    .search_selection
                    .saturating_add_signed(direction)
                    .min(last);
                return widget::operation::snap_to(
                    dialog.search_scroll.clone(),
                    widget::operation::RelativeOffset {
                        x: None,
                        y: Some(dialog.search_selection as f32 / last.max(1) as f32),
                    },
                );
            }
            Message::SearchChoose(_) => {
                let choice = dialog
                    .search_results(has_transparency, &self.clipboard.policy)
                    .nth(dialog.search_selection);
                return choice
                    .map_or_else(Task::none, |target| dialog.reveal_search_target(target));
            }
            Message::SearchClear(_) => {
                dialog.search.clear();
                dialog.search_selection = 0;
                dialog.revealed = None;
                return widget::operation::focus(dialog.search_input.clone());
            }
            Message::Reveal(_, target) => {
                return if dialog
                    .search_results(has_transparency, &self.clipboard.policy)
                    .any(|result| result == target)
                {
                    dialog.reveal_search_target(target)
                } else {
                    Task::none()
                };
            }
            Message::FontFamily(_, family) if dialog.section == Section::Font => {
                if installed_font(&family).is_some() {
                    dialog.draft.preferences.set_terminal_font_family(family);
                }
            }
            Message::FontSize(_, size) if dialog.section == Section::Font => {
                dialog.draft.preferences.terminal_font =
                    size.clamp(profile::MIN_TERMINAL_FONT, profile::MAX_TERMINAL_FONT);
                dialog.font_size_input = None;
                dialog.problem = None;
            }
            Message::FontSizeInput(_, mut value) if dialog.section == Section::Font => {
                let size = value.parse::<u8>().ok().filter(|size| {
                    (profile::MIN_TERMINAL_FONT..=profile::MAX_TERMINAL_FONT).contains(size)
                });
                if let Some(size) = size {
                    dialog.draft.preferences.terminal_font = size;
                    dialog.font_size_input = None;
                    dialog.problem = None;
                } else {
                    value.truncate(value.floor_char_boundary(8));
                    dialog.font_size_input = Some(value);
                }
            }
            Message::Color(_, edit) if dialog.section == Section::Colors => {
                let selected = dialog.draft.preferences.themes.selected();
                dialog.colors.update(&mut dialog.draft.preferences, edit);
                if let Some(crate::connection_window::color_picker::Target::Terminal(channel)) =
                    dialog.palette.active_target()
                    && channel.palette_color(&dialog.draft.preferences).is_none()
                {
                    dialog.palette.close();
                }
                let themes = &dialog.draft.preferences.themes;
                if themes.apply_font && themes.selected() != selected && themes.selected().is_some()
                {
                    dialog.font_size_input = None;
                }
                dialog.problem = None;
            }
            Message::Theme(_, edit) if dialog.section == Section::Themes => {
                if matches!(
                    edit,
                    theme_settings::Edit::New
                        | theme_settings::Edit::Modify
                        | theme_settings::Edit::Duplicate
                ) {
                    return self.open_theme_form(id, edit);
                }
                let selected = dialog.draft.preferences.themes.selected();
                let task = dialog
                    .themes
                    .update(&mut dialog.draft.preferences.themes, edit);
                if dialog.draft.preferences.themes.selected() != selected {
                    dialog.colors.profile_changed();
                }
                dialog.problem = None;
                return task.map(move |edit| Desktop::Settings(Message::Theme(id, edit)));
            }
            Message::Export(_, edit) if dialog.section == Section::Export => {
                if matches!(edit, export_settings::Edit::Watermark(false)) {
                    dialog.palette.close();
                }
                dialog.export.update(&mut dialog.draft.preferences, edit);
                dialog.problem = None;
            }
            Message::Design(_, design) if dialog.section == Section::Appearance => {
                dialog.draft.preferences.appearance.design = Some(design);
                dialog.problem = None;
            }
            Message::DesignAnimations(_, enabled) if dialog.section == Section::Appearance => {
                dialog.draft.preferences.appearance.animations = Some(enabled);
                dialog.problem = None;
            }
            Message::UiFontScaleStep(_, larger)
                if dialog.section == Section::Appearance
                    && !dialog
                        .draft
                        .preferences
                        .appearance
                        .ui_font_scale_auto
                        .unwrap_or(false) =>
            {
                let appearance = &mut dialog.draft.preferences.appearance;
                appearance.ui_font_scale_percent =
                    Some(super::ui_font_scale::step(*appearance, larger));
                dialog.problem = None;
            }
            Message::UiFontScaleAuto(_, auto) if dialog.section == Section::Appearance => {
                dialog.draft.preferences.appearance.ui_font_scale_auto = Some(auto);
                dialog.problem = None;
                if auto {
                    return iced_runtime::window::primary_monitor_size(dialog.owner)
                        .map(Desktop::UiDisplaySize);
                }
            }
            Message::ChatColorProfile(_, profile) if dialog.section == Section::Appearance => {
                dialog.draft.preferences.appearance.chat_color_profile = Some(profile);
                dialog.problem = None;
            }
            Message::EditorCaret(_, edit) if dialog.section == Section::Editor => {
                editor_settings::update(dialog, edit);
                dialog.problem = None;
            }
            Message::SnippetAppearance(_, edit) if dialog.section == Section::SnippetEditor => {
                dialog
                    .snippet_appearance
                    .update(&mut dialog.draft.preferences.snippet_appearance, edit);
                dialog.problem = None;
            }
            Message::SnippetAnalysisHistory(_, value)
                if dialog.section == Section::SnippetEditor =>
            {
                dialog.problem = None;
                let Some(limit) = dialog.snippet_appearance.update_history_limit(
                    &mut dialog.draft.preferences.snippet_analysis_history_limit,
                    value,
                ) else {
                    return Task::none();
                };
                let initial = dialog
                    .initial
                    .preferences
                    .snippet_analysis_history_limit
                    .unwrap_or(crate::snippet_analysis::store::DEFAULT_HISTORY_LIMIT);
                return dialog
                    .snippet_appearance
                    .preview_history_limit(id, initial, limit);
            }
            Message::SnippetVersionHistory(_, limit)
                if dialog.section == Section::SnippetEditor
                    && crate::snippets::history::LIMITS.contains(&limit) =>
            {
                dialog.draft.preferences.snippet_history_limit = Some(limit);
                dialog.problem = None;
            }
            Message::SnippetAlternativeCount(_, count)
                if dialog.section == Section::SnippetEditor
                    && crate::snippet_window::ai_assist::ALTERNATIVE_COUNTS.contains(&count) =>
            {
                dialog.draft.preferences.snippet_alternative_count = Some(count);
                dialog.problem = None;
            }
            Message::RecordSnippetCompletionShortcut(_)
                if dialog.section == Section::SnippetEditor =>
            {
                dialog.snippet_appearance.record_shortcut();
            }
            Message::SnippetCompletionKey(_, key, modifiers)
                if dialog.section == Section::SnippetEditor =>
            {
                dialog.snippet_appearance.capture_shortcut(
                    &mut dialog.draft.preferences.snippet_completion_shortcut,
                    &key,
                    modifiers,
                );
            }
            Message::ResetSnippetCompletionShortcut(_)
                if dialog.section == Section::SnippetEditor =>
            {
                dialog.snippet_appearance.stop_recording_shortcut();
                dialog.draft.preferences.snippet_completion_shortcut = Some(Default::default());
                dialog.problem = None;
            }
            Message::SnippetAiAdditionalInstructions(_, enabled)
                if dialog.section == Section::SnippetEditor =>
            {
                dialog.draft.preferences.snippet_ai_additional_instructions = Some(enabled);
                dialog.problem = None;
            }
            Message::SnippetAnalysisContentLimit(_, value)
                if dialog.section == Section::SnippetEditor
                    && self
                        .clipboard
                        .policy
                        .snippets
                        .analysis_max_stored_content_bytes
                        != Some(0) =>
            {
                dialog.snippet_appearance.update_content_limit(
                    &mut dialog.draft.preferences.snippet_analysis_content_limit,
                    value,
                );
                dialog.problem = None;
            }
            Message::PasteWarning(_, mode)
                if mode >= self.clipboard.policy.minimum_paste_warning =>
            {
                dialog.draft.preferences.paste_warning = mode;
            }
            Message::LargePasteWarning(_, value) if dialog.section == Section::Terminal => {
                update_bounded_number(
                    &mut dialog.draft.preferences.paste_large_warning_kib,
                    &mut dialog.paste_large_warning_input,
                    value,
                    PASTE_KIB_BOUNDS,
                );
            }
            Message::PasteLineDelay(_, value) if dialog.section == Section::Terminal => {
                update_bounded_number(
                    &mut dialog.draft.preferences.paste_line_delay_ms,
                    &mut dialog.paste_line_delay_input,
                    value,
                    PASTE_DELAY_BOUNDS,
                );
            }
            Message::Transparency(_, percent)
                if dialog.section == Section::Window
                    && super::transparency::platform_candidate() =>
            {
                dialog.draft.preferences.terminal_transparency = percent.min(100);
            }
            Message::ToolbarIconSize(_, size) if dialog.section == Section::Window => {
                let size = size.clamp(*TOOLBAR_ICON_SIZE.start(), *TOOLBAR_ICON_SIZE.end());
                dialog.toolbar_icon_size =
                    (size != self.chrome.toolbar_icon_size()).then_some(size);
                dialog.problem = None;
            }
            Message::Startup(_, edit)
                if match edit {
                    startup_settings::Edit::MasterPassword(_) => {
                        dialog.section == Section::Security
                            && self.clipboard.policy.problem.is_none()
                            && !self.clipboard.policy.require_master_password
                    }
                    _ => dialog.section == Section::Window,
                } =>
            {
                dialog
                    .startup
                    .update(&mut dialog.draft.preferences.startup, edit);
                dialog.problem = None;
            }
            Message::TemporarySshKey(_, enabled)
                if dialog.section == Section::Security
                    && self.clipboard.policy.problem.is_none() =>
            {
                dialog.draft.preferences.temporary_ssh_key_enabled = enabled;
            }
            Message::DefaultIsolation(_, level)
                if dialog.section == Section::Security
                    && self.clipboard.policy.problem.is_none()
                    && level >= self.clipboard.policy.minimum_isolation =>
            {
                dialog.draft.preferences.default_session_isolation = Some(level);
            }
            Message::ToolWindowTabs(_, enabled) => {
                dialog.draft.preferences.open_tool_windows_as_tabs = enabled;
            }
            Message::TabGrouping(_, enabled) => {
                dialog.draft.preferences.tab_grouping_enabled = enabled;
            }
            Message::ConnectionColorBorder(_, enabled) => {
                dialog.draft.preferences.connection_color_border_enabled = enabled;
            }
            Message::SplitPaneFocusRing(_, enabled) => {
                dialog.draft.preferences.split_pane_focus_ring_enabled = enabled;
            }
            Message::ShellTitles(_, value) => {
                dialog.draft.preferences.tab_title_from_shell_enabled = value
            }
            Message::RecentTabs(_, value) => {
                dialog.draft.preferences.tab_switch_most_recent_first = value
            }
            Message::CommandMarks(_, value) => {
                dialog.draft.preferences.prompt_navigation_enabled = value
            }
            Message::AutomaticLocalShellIntegration(_, enabled)
                if dialog.section == Section::Terminal =>
            {
                dialog.draft.preferences.automatic_local_shell_integration = Some(enabled);
            }
            Message::CommandTimestamps(_, value) => {
                dialog.draft.preferences.command_timestamps_enabled = value;
            }
            Message::RemoteSidebar(_, position) => {
                dialog.draft.preferences.remote_sidebar_position = position;
            }
            Message::SftpNumber(_, number, input) if dialog.section == Section::Sftp => {
                dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                let policy = dialog
                    .installed_sftp_conflict_policy
                    .restrict(&self.clipboard.policy);
                dialog
                    .sftp_numbers
                    .update(&mut dialog.draft.preferences, policy, number, input);
            }
            Message::SftpResume(_, enabled) if dialog.section == Section::Sftp => {
                dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                if dialog
                    .installed_sftp_conflict_policy
                    .restrict(&self.clipboard.policy)
                    .transfer_allowed
                {
                    dialog.draft.preferences.sftp_resume_partial_transfers = enabled;
                }
            }
            Message::SftpKeepPartial(_, enabled) if dialog.section == Section::Sftp => {
                dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                if dialog.draft.preferences.sftp_resume_partial_transfers
                    && dialog
                        .installed_sftp_conflict_policy
                        .restrict(&self.clipboard.policy)
                        .transfer_allowed
                {
                    dialog.draft.preferences.sftp_keep_partial_on_cancel = enabled;
                }
            }
            Message::SftpXml(_, action) => {
                dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                let policy = dialog
                    .installed_sftp_conflict_policy
                    .restrict(&self.clipboard.policy);
                let exporting = dialog.sftp_xml.busy();
                let (imported, task) = dialog.sftp_xml.update(
                    action,
                    (&self.window_settings).into(),
                    dialog.section == Section::Sftp && policy.transfer_allowed,
                );
                if let Some(imported) = imported {
                    let preferences = &mut dialog.draft.preferences;
                    if policy.parallel_cap > 1 {
                        preferences.sftp_parallel_transfers =
                            imported.parallel.min(policy.parallel_cap);
                        dialog.sftp_numbers.clear(sftp_settings::Number::Parallel);
                    }
                    preferences.sftp_resume_partial_transfers = imported.resume;
                    preferences.sftp_keep_partial_on_cancel = imported.keep;
                    if let Some(directory) = imported.archive_directory {
                        preferences.sftp_archive.remote_directory = directory;
                    }
                    if let Some(level) = imported.archive_level {
                        preferences.sftp_archive.level = level;
                        dialog
                            .sftp_numbers
                            .clear(sftp_settings::Number::Compression);
                    }
                }
                let task = task.map(move |action| Desktop::Settings(Message::SftpXml(id, action)));
                if exporting && !dialog.sftp_xml.busy() {
                    return Task::batch([
                        task,
                        dialog.reveal_tab(),
                        widget::operation::snap_to(
                            dialog.page_scroll.clone(),
                            widget::operation::RelativeOffset::END,
                        ),
                    ]);
                }
                return task;
            }
            Message::SftpConflictDefault(_, preference) if dialog.section == Section::Sftp => {
                dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
                if dialog
                    .installed_sftp_conflict_policy
                    .restrict(&self.clipboard.policy)
                    .editable()
                {
                    dialog.draft.preferences.sftp_conflict_default = preference;
                }
            }
            Message::SftpProgram(_, program, path) if dialog.section == Section::Sftp => {
                dialog.sftp_program_picker = None;
                program.set(&mut dialog.draft.preferences, path);
            }
            Message::SftpBrowseProgram(_, program)
                if dialog.section == Section::Sftp && dialog.sftp_program_picker.is_none() =>
            {
                let ticket = std::sync::Arc::new(());
                dialog.sftp_program_picker = Some((program, ticket.clone()));
                return sftp_settings::pick_program(id, program, &dialog.draft.preferences).map(
                    move |path| {
                        Desktop::Settings(Message::SftpProgramPicked(id, ticket.clone(), path))
                    },
                );
            }
            Message::SftpProgramPicked(_, ticket, path) => {
                if let Some((program, pending)) = &dialog.sftp_program_picker
                    && std::sync::Arc::ptr_eq(pending, &ticket)
                {
                    if let Some(path) = path.and_then(|path| path.to_str().map(str::to_owned)) {
                        program.set(&mut dialog.draft.preferences, path);
                    }
                    dialog.sftp_program_picker = None;
                }
            }
            Message::SftpIdleEnabled(_, enabled) if dialog.section == Section::Sftp => {
                dialog
                    .sftp_numbers
                    .set_idle_enabled(&mut dialog.draft.preferences, enabled);
            }
            Message::SftpArchiveDirectory(_, path)
                if dialog.section == Section::Sftp && path.len() <= 4096 =>
            {
                dialog.draft.preferences.sftp_archive.remote_directory = path;
            }
            Message::TerminalColumns(_, value) if dialog.section == Section::Terminal => {
                update_grid_dimension(
                    &mut dialog.draft.preferences.terminal_columns,
                    &mut dialog.terminal_columns_input,
                    value,
                    MIN_TERMINAL_COLUMNS..=MAX_TERMINAL_COLUMNS,
                );
            }
            Message::TerminalRows(_, value) if dialog.section == Section::Terminal => {
                update_grid_dimension(
                    &mut dialog.draft.preferences.terminal_rows,
                    &mut dialog.terminal_rows_input,
                    value,
                    MIN_TERMINAL_ROWS..=MAX_TERMINAL_ROWS,
                );
            }
            Message::SerialDefaultEncoding(_, encoding) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.serial_default_encoding = encoding;
            }
            Message::SshDefaultEncoding(_, encoding) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.ssh_default_encoding = Some(encoding);
            }
            Message::ConfirmBusyTerminalClose(_, enabled)
                if dialog.section == Section::Terminal =>
            {
                dialog.draft.preferences.confirm_busy_terminal_close = enabled;
            }
            Message::SkipTerminalGroupCloseConfirmation(_, skip)
                if dialog.section == Section::Terminal =>
            {
                dialog
                    .draft
                    .preferences
                    .skip_terminal_group_close_confirmation = Some(skip);
            }
            Message::TerminalDragDrop(_, enabled) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.terminal_drag_drop = Some(enabled);
            }
            Message::TerminalLinkDetection(_, value) => {
                dialog.draft.preferences.terminal_link_detection_enabled = value;
            }
            Message::TerminalCopyOnSelect(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.terminal_copy_on_select_enabled = value;
            }
            Message::QuickSelect(_, edit) if dialog.section == Section::Terminal => {
                dialog.quick_select.update(edit);
            }
            Message::TerminalScrollbar(_, value) => {
                dialog.draft.preferences.show_terminal_scrollbar = value;
            }
            Message::ScrollbackCompression(_, value) => {
                dialog.draft.preferences.scrollback_compression_enabled = value;
            }
            Message::ScrollbackLines(_, input) if dialog.section == Section::Terminal => {
                update_bounded_number(
                    &mut dialog.draft.preferences.scrollback_lines,
                    &mut dialog.scrollback_lines_input,
                    input,
                    ScrollbackConfig::MIN_LINES..=ScrollbackConfig::MAX_LINES,
                );
            }
            Message::ScrollbackMemory(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.scrollback_memory_mib = value.clamp(
                    ScrollbackConfig::MIN_MEMORY_MIB,
                    ScrollbackConfig::MAX_MEMORY_MIB,
                );
            }
            Message::SshKeepAlive(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.ssh_keepalive_enabled = value;
                if !value {
                    dialog.ssh_keepalive_interval_input = None;
                }
            }
            Message::SshKeepAliveInterval(_, value)
                if dialog.section == Section::Terminal
                    && dialog.draft.preferences.ssh_keepalive_enabled =>
            {
                update_bounded_number(
                    &mut dialog.draft.preferences.ssh_keepalive_interval,
                    &mut dialog.ssh_keepalive_interval_input,
                    value,
                    KEEPALIVE_BOUNDS,
                );
            }
            Message::SshConnectionRetries(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.ssh_connection_retries_enabled = value;
            }
            Message::SshAutoReconnect(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.ssh_auto_reconnect_enabled = value;
            }
            Message::CodingAgentDetection(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.coding_agent_detection_enabled = value;
            }
            Message::CodingAgentAppBadge(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.coding_agent_app_badge_enabled = value;
            }
            Message::CodingAgentNotifications(_, value)
                if dialog.section == Section::Messaging
                    && self.clipboard.policy.desktop_notifications_allowed
                    && self.clipboard.policy.problem.is_none() =>
            {
                dialog.draft.preferences.coding_agent_notifications_enabled = value;
            }
            Message::TerminalNotifications(_, edit)
                if dialog.section == Section::Messaging
                    && messaging_settings::notifications_allowed(&self.clipboard.policy)
                    && (dialog.draft.preferences.prompt_navigation_enabled
                        || !matches!(edit, super::terminal_notifications::Edit::Commands(_))) =>
            {
                dialog.draft.preferences.terminal_notifications.edit(edit);
            }
            Message::CommandNotificationSeconds(_, value)
                if dialog.section == Section::Messaging
                    && messaging_settings::command_seconds_editable(
                        &dialog.draft.preferences,
                        &self.clipboard.policy,
                    ) =>
            {
                messaging_settings::set_duration(
                    &mut dialog
                        .draft
                        .preferences
                        .terminal_notifications
                        .command_seconds,
                    &mut dialog.command_notification_seconds_input,
                    super::terminal_notifications::Preferences::COMMAND_SECONDS,
                    value,
                );
            }
            Message::CodingAgentDockAutomatic(_, value) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.coding_agent_dock_automatic = value;
            }
            Message::BoldTextMode(_, mode) if dialog.section == Section::Terminal => {
                dialog.draft.preferences.terminal_bold_text_mode = mode;
            }
            Message::AgentDesignCatalog(_, edit) if dialog.section == Section::AgentDesign => {
                use agent_design_settings::Edit;
                let standalone = dialog.standalone_agent_design;
                let preferences = &mut dialog.draft.preferences;
                if let Edit::PromptName(operation) = edit {
                    return self.open_agent_design_name(id, operation);
                }
                if let Edit::FocusPreview(backwards) = edit {
                    return if standalone {
                        agent_design_settings::focus_preview(
                            id,
                            dialog.page_scroll.clone(),
                            backwards,
                        )
                    } else {
                        dialog.focus_next(backwards)
                    };
                }
                if let Some(task) =
                    dialog
                        .agent_design
                        .edit_preferences(preferences, id, &dialog.page_scroll, edit)
                {
                    return task;
                }
                if standalone
                    && (preferences.ai_agent_design != self.window_settings.ai_agent_design
                        || preferences.ai_agent_designs != self.window_settings.ai_agent_designs
                        || preferences.ai_agent_panel != self.window_settings.ai_agent_panel
                        || preferences.ai_agent_design_auto_hide_seconds
                            != self.window_settings.ai_agent_design_auto_hide_seconds
                        || preferences.ai_agent_design_reduced_animations
                            != self.window_settings.ai_agent_design_reduced_animations)
                {
                    let mut next = self.window_settings.clone();
                    next.ai_agent_design = preferences.ai_agent_design;
                    next.ai_agent_designs = preferences.ai_agent_designs.clone();
                    next.ai_agent_panel = preferences.ai_agent_panel;
                    next.ai_agent_design_auto_hide_seconds =
                        preferences.ai_agent_design_auto_hide_seconds;
                    next.ai_agent_design_reduced_animations =
                        preferences.ai_agent_design_reduced_animations;
                    match profile::window_settings_path().and_then(|path| next.save(&path)) {
                        Ok(()) => {
                            self.window_settings = next;
                            dialog.initial.preferences = preferences.clone();
                            dialog.problem = None;
                        }
                        Err(error) => {
                            dialog.problem =
                                Some(format!("Could not save agent design settings ({error})."))
                        }
                    }
                }
            }
            Message::ApplicationUpdates(_, enabled)
                if dialog.section == Section::Updates
                    && self.clipboard.policy.problem.is_none()
                    && self.clipboard.policy.updates_allowed =>
            {
                dialog.draft.preferences.application_updates.enabled = enabled;
            }
            Message::ApplicationUpdateInterval(_, days)
                if dialog.section == Section::Updates
                    && self.clipboard.policy.problem.is_none()
                    && self.clipboard.policy.updates_allowed
                    && dialog.draft.preferences.application_updates.enabled
                    && crate::application_update::Preferences::INTERVAL_DAYS.contains(&days) =>
            {
                dialog.draft.preferences.application_updates.interval_days = days;
            }
            Message::SilenceSeconds(_, value) if dialog.section == Section::Messaging => {
                messaging_settings::set_duration(
                    &mut dialog.draft.preferences.terminal_silence_seconds,
                    &mut dialog.silence_seconds_input,
                    messaging_settings::SILENCE_SECONDS,
                    value,
                );
            }
            Message::ClipboardWrite(_, value) if self.clipboard.policy.write_allowed => {
                dialog.draft.preferences.clipboard_write_enabled = value;
            }
            Message::ClipboardRead(_, value) if self.clipboard.policy.read_allowed => {
                dialog.draft.preferences.clipboard_read_enabled = value;
            }
            Message::Restore(_, mode)
                if dialog.draft.restore.is_some()
                    && self.clipboard.policy.session_restore_mode.is_none() =>
            {
                dialog.draft.restore = Some(mode)
            }
            Message::RestoreOutput(_, enabled)
                if dialog.section == Section::Window
                    && self.clipboard.policy.problem.is_none()
                    && self.clipboard.policy.session_restore_output.is_none() =>
            {
                dialog.draft.preferences.restore_output.enabled = enabled;
            }
            Message::RestoreOutputLinesInput(_, mut value)
                if dialog.section == Section::Window
                    && self.clipboard.policy.problem.is_none()
                    && self.clipboard.policy.session_restore_output.is_none() =>
            {
                if let Ok(lines) = value.parse::<u16>()
                    && session_restore::OutputPreferences::LINES.contains(&lines)
                {
                    dialog.draft.preferences.restore_output.lines = lines;
                    dialog.restore_output_lines_input = None;
                } else {
                    value.truncate(value.floor_char_boundary(8));
                    dialog.restore_output_lines_input = Some(value);
                }
            }
            Message::UseJavaSessionRestore(_) if dialog.section == Section::Window => {
                let imported = dialog.draft.preferences.java_session_restore;
                if imported == self.window_settings.java_session_restore {
                    imported
                        .available(dialog.draft.restore.is_some(), &self.clipboard.policy)
                        .apply(
                            &mut dialog.draft.restore,
                            &mut dialog.draft.preferences.restore_output,
                        );
                    dialog.restore_output_lines_input = None;
                    dialog.problem = None;
                } else {
                    dialog.problem = Some(
                        "The imported session settings changed. Reopen Settings to review them."
                            .into(),
                    );
                }
            }
            Message::KeyBinding(_, edit) if dialog.section == Section::Keyboard => {
                let focus_table = matches!(edit, Edit::RecordKey(..) | Edit::FocusTable);
                let update = dialog
                    .keyboard
                    .update(&mut dialog.draft.preferences.key_bindings, edit);
                return if focus_table {
                    update.chain(dialog_design::scroll::reveal_focused(
                        dialog.page_focus_scope.clone(),
                        dialog.page_scroll.clone(),
                    ))
                } else {
                    update
                };
            }
            _ => {}
        }
        Task::none()
    }

    fn open_settings(&mut self, owner: window::Id, section: Option<Section>) -> Task<Desktop> {
        self.open_settings_surface(owner, section, false)
    }

    fn open_settings_surface(
        &mut self,
        owner: window::Id,
        section: Option<Section>,
        journal_options: bool,
    ) -> Task<Desktop> {
        if !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some((_, focus)) = self.owner_dialog(owner)
            && !matches!(focus, Desktop::Settings(Message::Focus(_)))
        {
            return self.update(focus);
        }
        if let Some(dialog) = &mut self.settings.0 {
            if self.journal_summaries.has_review(dialog.id) {
                return window::gain_focus(dialog.id);
            }
            if let Some(prompt) = &dialog.agent_design_name {
                return window::gain_focus(prompt.id);
            }
            if let Some(prompt) = &dialog.custom_color {
                return window::gain_focus(prompt.id);
            }
            if let Some(prompt) = &dialog.theme_window {
                return window::gain_focus(prompt.id);
            }
            let id = dialog.id;
            let reveal = section
                .filter(|_| !dialog.standalone_agent_design && !dialog.journal_options)
                .map_or_else(Task::none, |section| {
                    dialog.select_section(section);
                    dialog.search.clear();
                    dialog.reveal_page_start()
                });
            return self.update_settings(Message::Focus(id)).chain(reveal);
        }
        let draft = Draft {
            preferences: self.window_settings.clone(),
            restore: self.session_restore.preference(),
            backup: self.backup_preferences.clone(),
        };
        let highlighting = self.highlight.preferences();
        let standalone_agent_design = section == Some(Section::AgentDesign);
        let agent_design_minimum = Size::new(940.0, 480.0);
        let agent_design_size = Size::new(1200.0, 662.0);
        #[cfg(all(debug_assertions, feature = "dialog-preview"))]
        let agent_design_size =
            if std::env::var("KORTTY_DIALOG_PREVIEW").as_deref() == Ok("agent-design-compact") {
                agent_design_minimum
            } else {
                agent_design_size
            };
        let quick_select = quick_select_settings::Editor::new(&draft.preferences.quick_select);
        if let Some(window) = self.windows.get_mut(&owner) {
            window.cancel_paste();
        }
        let (id, opened) = self.open_owned_placed_dialog(
            owner,
            if journal_options {
                DialogKind::JournalOptions
            } else {
                DialogKind::GlobalSettings
            },
            window::Settings {
                size: if journal_options {
                    Size::new(700.0, 590.0)
                } else if standalone_agent_design {
                    agent_design_size
                } else {
                    super::ui_font_scale::dialog_size(
                        Size::new(1120.0, 1080.0),
                        super::ui_font_scale::ratio(
                            self.window_settings.appearance,
                            self.ui_display_size,
                        ),
                        self.ui_display_size,
                    )
                },
                min_size: Some(if journal_options {
                    Size::new(560.0, 400.0)
                } else if standalone_agent_design {
                    agent_design_minimum
                } else {
                    Size::new(620.0, 450.0)
                }),
                position: window::Position::Centered,
                exit_on_close_request: false,
                ..window::Settings::default()
            },
            None,
        );
        self.settings.0 = Some(Dialog {
            id,
            owner,
            standalone_agent_design,
            journal_options,
            initial: draft.clone(),
            draft,
            sandbox_availability: None,
            installed_sftp_conflict_policy: SftpConflictPolicy::load(),
            sftp_numbers: sftp_settings::Numbers::default(),
            sftp_program_picker: None,
            sftp_xml: sftp_settings::java::Exchange::default(),
            initial_highlighting: highlighting.clone(),
            highlighting,
            section: section.unwrap_or(Section::Font),
            search_input: widget::Id::unique(),
            search_scroll: widget::Id::unique(),
            focus_scope: widget::Id::unique(),
            page_focus_scope: widget::Id::unique(),
            tab_scroll: widget::Id::unique(),
            tab_menu: widget::Id::unique(),
            selected_tab: widget::Id::unique(),
            page_scroll: widget::Id::unique(),
            revealed_row: widget::Id::unique(),
            revealed_input: widget::Id::unique(),
            search: String::new(),
            search_selection: 0,
            font_size_input: None,
            editor_cursor_color_input: None,
            command_notification_seconds_input: None,
            silence_seconds_input: None,
            restore_output_lines_input: None,
            terminal_columns_input: None,
            terminal_rows_input: None,
            scrollback_lines_input: None,
            paste_large_warning_input: None,
            paste_line_delay_input: None,
            ssh_keepalive_interval_input: None,
            toolbar_icon_size: None,
            saving_toolbar_icon_size: false,
            saving_logging: false,
            saving_video: false,
            logging_revision: 0,
            startup: startup_settings::Editor::default(),
            revealed: None,
            problem: None,
            keyboard: KeyboardEditor::default(),
            colors: color_settings::Editor::default(),
            snippet_appearance: snippet_editor_settings::Editor::default(),
            themes: theme_settings::Editor::default(),
            theme_window: None,
            agent_design: agent_design_settings::Editor::default(),
            agent_design_name: None,
            backup: backup::Editor::default(),
            folder_picker: None,
            logging: logging_settings::Editor::default(),
            export: export_settings::Editor::default(),
            palette: crate::connection_window::color_picker::Picker::default(),
            custom_color: None,
            quick_select,
            video: video_settings::Editor::new(self.video.preferences()),
        });
        let reveal = opened.chain(
            self.settings
                .0
                .as_ref()
                .map_or_else(Task::none, Dialog::reveal_tab),
        );
        #[cfg(all(debug_assertions, feature = "dialog-preview"))]
        let reveal = if section == Some(Section::Sftp) {
            if let Some(path) = std::env::var_os("KORTTY_SFTP_FIXTURE_FRAME") {
                reveal.chain(window::screenshot(id).then(move |frame| {
                    if let Err(error) = image::save_buffer(
                        &path,
                        &frame.rgba,
                        frame.size.width,
                        frame.size.height,
                        image::ColorType::Rgba8,
                    ) {
                        eprintln!("could not save SFTP fixture frame: {error}");
                    }
                    Task::none()
                }))
            } else {
                reveal
            }
        } else {
            reveal
        };
        if standalone_agent_design || journal_options {
            reveal
        } else {
            Task::batch([
                reveal,
                Task::perform(
                    async { probe_sandbox_availability() },
                    move |availability| {
                        Desktop::Settings(Message::SandboxAvailability(id, availability))
                    },
                ),
            ])
        }
    }

    pub(super) fn open_journal_options(&mut self, owner: window::Id) -> Task<Desktop> {
        if !self.windows.contains_key(&owner) {
            return Task::none();
        }
        if let Some((_, focus)) = self.owner_dialog(owner)
            && !matches!(focus, Desktop::Settings(Message::Focus(_)))
        {
            return self.update(focus);
        }
        if let Some(dialog) = self.settings.0.as_ref().filter(|dialog| dialog.saving()) {
            return window::gain_focus(dialog.id);
        }
        let open = self.open_settings_surface(owner, Some(Section::Logging), true);
        if let Some(dialog) = self.settings.0.as_mut().filter(|dialog| {
            !dialog.saving() && !dialog.journal_options && !dialog.standalone_agent_design
        }) {
            return open.chain(dialog.reveal(Setting::JournalAutomaticVision));
        }
        open
    }

    fn save_settings(&mut self, id: window::Id) -> Task<Desktop> {
        if let Some(dialog) = self.openpgp_for_source(id) {
            return window::gain_focus(dialog);
        }
        if let Some(dialog) = self.highlight_rules_for_settings(id) {
            return window::gain_focus(dialog);
        }
        let manager_profile_ready = self.manager_journal_profile_ready();
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        if let Some(reveal) = dialog.reveal_invalid_input(&self.clipboard.policy) {
            return reveal;
        }
        dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
        let policy = dialog
            .installed_sftp_conflict_policy
            .restrict(&self.clipboard.policy);
        if let Some(reveal) = dialog.reveal_invalid_sftp_number(policy) {
            return reveal;
        }
        if dialog.folder_picker.is_some() || self.journal_summaries.has_review(id) {
            return Task::none();
        }
        if let Err(error) = dialog.logging.merge_journal(
            &dialog.initial.preferences.session_journal,
            &self.window_settings.session_journal,
            &self.clipboard.policy,
        ) {
            dialog.select_section(Section::Logging);
            dialog.search.clear();
            dialog.revealed = Some(Setting::JournalDirectory);
            dialog.problem = Some(error);
            return Task::none();
        }
        if let Err(error) = dialog.logging.merge_journal_ai(
            &dialog.initial.preferences.journal_ai,
            &self.window_settings.journal_ai,
            &self.clipboard.policy,
            manager_profile_ready,
        ) {
            dialog.select_section(Section::Logging);
            dialog.search.clear();
            dialog.revealed = Some(Setting::JournalAiProfile);
            dialog.problem = Some(error);
            return Task::none();
        }
        let settings = match dialog.logging.merge(
            &dialog.initial.preferences.app_logging,
            &self.window_settings.app_logging,
            self.clipboard.policy.app_logging.directory().is_some(),
            self.clipboard.policy.app_logging.retention_days().is_some(),
        ) {
            Ok(settings) => settings,
            Err(error) => {
                dialog.select_section(Section::Logging);
                dialog.search.clear();
                dialog.problem = Some(error);
                return Task::none();
            }
        };
        if settings == self.window_settings.app_logging {
            return self.save_settings_to(id, save_preferences);
        }
        let plan = match self.plan_app_logging(&settings) {
            Ok(Some(plan)) => plan,
            Ok(None) => return self.save_settings_to(id, save_preferences),
            Err(error) => {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog.select_section(Section::Logging);
                    dialog.search.clear();
                    dialog.problem =
                        Some(format!("Could not prepare application logging ({error})."));
                }
                return Task::none();
            }
        };
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        dialog.saving_logging = true;
        dialog.logging_revision = dialog.logging_revision.wrapping_add(1);
        let revision = dialog.logging_revision;
        Task::perform(
            async move { plan.prepare().map_err(|error| error.to_string()) },
            move |result| {
                Desktop::Settings(Message::LoggingPrepared(
                    id,
                    revision,
                    settings.clone(),
                    result,
                ))
            },
        )
    }

    fn logging_settings_prepared(
        &mut self,
        id: window::Id,
        revision: u64,
        settings: crate::app_logging::Settings,
        result: Result<crate::app_logging::Delivery, String>,
    ) -> Task<Desktop> {
        let candidate = result.as_ref().ok().and_then(|delivery| delivery.take());
        let Some(dialog) = self
            .settings
            .dialog_mut(id)
            .filter(|dialog| dialog.saving_logging && dialog.logging_revision == revision)
        else {
            self.abort_app_logging(candidate);
            return Task::none();
        };
        dialog.saving_logging = false;
        if let Err(error) = result {
            dialog.select_section(Section::Logging);
            dialog.search.clear();
            dialog.problem = Some(format!("Could not open the log folder ({error})."));
            return Task::none();
        }
        let current = dialog.logging.merge(
            &dialog.initial.preferences.app_logging,
            &self.window_settings.app_logging,
            self.clipboard.policy.app_logging.directory().is_some(),
            self.clipboard.policy.app_logging.retention_days().is_some(),
        );
        if current.as_ref().ok() != Some(&settings) {
            self.abort_app_logging(candidate);
            return self.save_settings(id);
        }
        self.save_settings_prepared(id, save_preferences, candidate)
    }

    fn toolbar_icon_size_saved(
        &mut self,
        id: window::Id,
        result: Result<(), String>,
    ) -> Task<Desktop> {
        let Some(dialog) = self
            .settings
            .dialog_mut(id)
            .filter(|dialog| dialog.saving_toolbar_icon_size)
        else {
            return Task::none();
        };
        dialog.saving_toolbar_icon_size = false;
        if let Err(error) = result {
            dialog.select_section(Section::Window);
            dialog.search.clear();
            dialog.problem = Some(format!("Could not save the toolbar icon size ({error})."));
            Task::none()
        } else {
            self.close_settings(id).unwrap_or_else(Task::none)
        }
    }

    fn video_settings_saved(
        &mut self,
        id: window::Id,
        result: Result<crate::recording_window::preferences::Preferences, String>,
    ) -> Task<Desktop> {
        let Some(result) = self.video.finish_global_preferences(id, result) else {
            return Task::none();
        };
        let Some(dialog) = self
            .settings
            .dialog_mut(id)
            .filter(|dialog| dialog.saving_video)
        else {
            return Task::none();
        };
        dialog.saving_video = false;
        if let Err(error) = result {
            dialog.select_section(Section::Video);
            dialog.search.clear();
            dialog.problem = Some(format!("Could not save recording settings ({error})."));
            return Task::none();
        }
        dialog.video = video_settings::Editor::new(self.video.preferences());
        self.finish_toolbar_settings(id)
    }

    fn finish_toolbar_settings(&mut self, id: window::Id) -> Task<Desktop> {
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        let Some(size) = dialog
            .toolbar_icon_size
            .filter(|&size| size != self.chrome.toolbar_icon_size())
        else {
            return self.close_settings(id).unwrap_or_else(Task::none);
        };
        if self.chrome.toolbar_save_pending() {
            dialog.select_section(Section::Window);
            dialog.search.clear();
            dialog.problem = Some("The toolbar is still being saved. Try again shortly.".into());
            return Task::none();
        }
        dialog.saving_toolbar_icon_size = true;
        self.chrome.save_toolbar_icon_size(dialog.owner, id, size)
    }

    fn save_settings_to(
        &mut self,
        id: window::Id,
        save: impl FnOnce(&WindowSettings) -> std::io::Result<()>,
    ) -> Task<Desktop> {
        self.save_settings_prepared(id, save, None)
    }

    fn save_settings_prepared(
        &mut self,
        id: window::Id,
        save: impl FnOnce(&WindowSettings) -> std::io::Result<()>,
        mut prepared: Option<crate::app_logging::Candidate>,
    ) -> Task<Desktop> {
        let task = self.apply_settings_to(id, save, &mut prepared, profile::root);
        self.abort_app_logging(prepared);
        task
    }

    fn apply_settings_to(
        &mut self,
        id: window::Id,
        save: impl FnOnce(&WindowSettings) -> std::io::Result<()>,
        prepared: &mut Option<crate::app_logging::Candidate>,
        highlight_root: impl FnOnce() -> std::io::Result<std::path::PathBuf>,
    ) -> Task<Desktop> {
        use super::journal_access::summaries::BasicsSave;
        if let Some(dialog) = self.openpgp_for_source(id) {
            return window::gain_focus(dialog);
        }
        let recording_allowed = self.recording_allowed();
        let manager_profile_ready = self.manager_journal_profile_ready();
        let summary_save = self
            .settings
            .0
            .as_ref()
            .filter(|dialog| dialog.id == id)
            .map_or(Ok(BasicsSave::None), |dialog| {
                self.plan_journal_summary_basics(&dialog.logging.summary)
            });
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        dialog.installed_sftp_conflict_policy = SftpConflictPolicy::load();
        let sftp_conflict_policy = dialog
            .installed_sftp_conflict_policy
            .restrict(&self.clipboard.policy);
        if let Some(reveal) = dialog.reveal_invalid_input(&self.clipboard.policy) {
            return reveal;
        }
        if let Some(reveal) = dialog.reveal_invalid_sftp_number(sftp_conflict_policy) {
            return reveal;
        }
        if dialog.themes.editing() {
            dialog.section = Section::Themes;
            dialog.problem = Some("Finish or cancel the theme edit before saving Settings.".into());
            return Task::none();
        }
        if let Some(channel) = dialog.colors.first_invalid() {
            let reveal = dialog.reveal_result(Setting::Colors);
            dialog.problem = Some("Enter terminal colors as #RRGGBB.".into());
            if matches!(channel, color_settings::Channel::Ansi(_)) {
                return reveal.chain(dialog.palette.focus_trigger(
                    crate::connection_window::color_picker::Target::Terminal(channel),
                ));
            }
            return reveal;
        }
        if !dialog
            .export
            .valid(&dialog.draft.preferences.export_branding)
        {
            let reveal = dialog.reveal_result(Setting::ExportWatermarkColor);
            dialog.problem = Some("Enter a watermark color as #RRGGBB.".into());
            return reveal;
        }
        if dialog.font_size_input.is_some() {
            dialog.select_section(Section::Font);
            dialog.search.clear();
            return Task::none();
        }
        if !dialog.startup.valid() {
            dialog.select_section(Section::Window);
            dialog.search.clear();
            dialog.revealed = Some(Setting::FixedGeometry);
            return Task::none();
        }
        if dialog.folder_picker.is_some() || self.journal_summaries.has_review(id) {
            return Task::none();
        }
        let toolbar_icon_size = dialog
            .toolbar_icon_size
            .filter(|&size| size != self.chrome.toolbar_icon_size());
        if toolbar_icon_size.is_some() && self.chrome.toolbar_save_pending() {
            dialog.select_section(Section::Window);
            dialog.search.clear();
            dialog.problem = Some("The toolbar is still being saved. Try again shortly.".into());
            return Task::none();
        }
        let video = dialog
            .video
            .merge(self.video.preferences(), recording_allowed);
        if video.is_some() && self.video.save_pending() {
            dialog.select_section(Section::Video);
            dialog.search.clear();
            dialog.problem =
                Some("Recording settings are still being saved. Try again shortly.".into());
            return Task::none();
        }
        let (draft, initial) = (&dialog.draft, &dialog.initial);
        let initial_highlighting = dialog.initial_highlighting.clone();
        let edited_highlighting = dialog.highlighting.clone();
        if let Some((_, actions)) = draft.preferences.key_bindings.conflicts().first() {
            dialog.select_section(Section::Keyboard);
            dialog.search.clear();
            dialog.problem = None;
            return dialog.keyboard.reveal(actions[0]).chain(
                dialog_design::scroll::reveal_focused(
                    dialog.page_focus_scope.clone(),
                    dialog.page_scroll.clone(),
                ),
            );
        }
        let backup = match dialog.backup.merge(
            &draft.backup,
            &initial.backup,
            &self.backup_preferences,
            self.clipboard.policy.backup.interval.is_some(),
            self.clipboard.policy.backup.directory.is_some(),
        ) {
            Ok(backup) => backup,
            Err(error) => {
                dialog.backup_problem(error.into());
                return Task::none();
            }
        };
        let app_logging = match dialog.logging.merge(
            &initial.preferences.app_logging,
            &self.window_settings.app_logging,
            self.clipboard.policy.app_logging.directory().is_some(),
            self.clipboard.policy.app_logging.retention_days().is_some(),
        ) {
            Ok(settings) => settings,
            Err(error) => {
                dialog.select_section(Section::Logging);
                dialog.search.clear();
                dialog.problem = Some(error);
                return Task::none();
            }
        };
        let restore = draft.restore.filter(|mode| {
            self.clipboard.policy.problem.is_none()
                && self.clipboard.policy.session_restore_mode.is_none()
                && Some(*mode) != initial.restore
        });
        let session_journal = match dialog.logging.merge_journal(
            &initial.preferences.session_journal,
            &self.window_settings.session_journal,
            &self.clipboard.policy,
        ) {
            Ok(settings) => settings,
            Err(error) => {
                dialog.select_section(Section::Logging);
                dialog.search.clear();
                dialog.revealed = Some(Setting::JournalDirectory);
                dialog.problem = Some(error);
                return Task::none();
            }
        };
        let journal_ai = match dialog.logging.merge_journal_ai(
            &initial.preferences.journal_ai,
            &self.window_settings.journal_ai,
            &self.clipboard.policy,
            manager_profile_ready,
        ) {
            Ok(settings) => settings,
            Err(error) => {
                dialog.select_section(Section::Logging);
                dialog.search.clear();
                dialog.revealed = Some(Setting::JournalAiProfile);
                dialog.problem = Some(error);
                return Task::none();
            }
        };
        let snippet_conflict = (draft.preferences.snippet_ai_additional_instructions
            != initial.preferences.snippet_ai_additional_instructions
            && self.window_settings.snippet_ai_additional_instructions
                != initial.preferences.snippet_ai_additional_instructions)
            || (draft.preferences.snippet_alternative_count
                != initial.preferences.snippet_alternative_count
                && self.window_settings.snippet_alternative_count
                    != initial.preferences.snippet_alternative_count);
        if snippet_conflict {
            dialog.problem = Some("Snippet defaults changed in AI Manager. Reopen Settings to review them before saving.".into());
            return Task::none();
        }
        let mut next = draft.merge_preferences(
            initial,
            self.window_settings.clone(),
            &self.clipboard.policy,
        );
        if let Some(program) = sftp_settings::Program::ALL
            .into_iter()
            .find(|program| !program.valid(&next))
        {
            if let Some(dialog) = self.settings.dialog_mut(id) {
                dialog.select_section(Section::Sftp);
                dialog.search.clear();
                dialog.revealed = Some(program.setting());
                dialog.problem = Some(
                    "Enter an absolute executable path without arguments, or leave it blank."
                        .into(),
                );
                return dialog.reveal_result(program.setting());
            }
            return Task::none();
        }
        if !next.sftp_archive.valid() {
            if let Some(dialog) = self.settings.dialog_mut(id) {
                dialog.select_section(Section::Sftp);
                dialog.search.clear();
                dialog.revealed = Some(Setting::SftpArchive);
                dialog.problem =
                    Some("Enter an absolute SFTP archive directory or leave it blank.".into());
            }
            return Task::none();
        }
        if !sftp_conflict_policy.editable() {
            next.sftp_conflict_default = self.window_settings.sftp_conflict_default;
        }
        if !sftp_conflict_policy.transfer_allowed || sftp_conflict_policy.parallel_cap == 1 {
            next.sftp_parallel_transfers = self.window_settings.sftp_parallel_transfers;
        } else if next.sftp_parallel_transfers != self.window_settings.sftp_parallel_transfers {
            next.sftp_parallel_transfers = next
                .sftp_parallel_transfers
                .min(sftp_conflict_policy.parallel_cap);
        }
        if !sftp_conflict_policy.transfer_allowed {
            next.sftp_resume_partial_transfers = self.window_settings.sftp_resume_partial_transfers;
            next.sftp_keep_partial_on_cancel = self.window_settings.sftp_keep_partial_on_cancel;
        }
        next.app_logging = app_logging;
        next.session_journal = session_journal;
        next.journal_ai = journal_ai;
        dialog
            .quick_select
            .merge(&initial.preferences.quick_select, &mut next.quick_select);
        let logging_changed = next.app_logging != self.window_settings.app_logging;
        let journal_directory_changed =
            next.session_journal.directory != self.window_settings.session_journal.directory;
        let summary_save = match summary_save {
            Ok(BasicsSave::None) => None,
            Ok(BasicsSave::Save(preferences)) => Some(preferences),
            Ok(BasicsSave::Review(draft)) => {
                if journal_directory_changed || !next.journal_ai.allows_summaries() {
                    dialog.select_section(Section::Logging);
                    dialog.problem = Some(
                        if journal_directory_changed {
                            "Save the journal folder separately before approving profiles for it."
                        } else {
                            "Enable journal summaries before approving an outbound profile."
                        }
                        .into(),
                    );
                } else {
                    self.open_journal_summary_settings(id, Some(&draft));
                }
                return Task::none();
            }
            Err(error) => {
                let reveal = if dialog
                    .logging
                    .summary
                    .interval
                    .as_deref()
                    .is_some_and(|value| {
                        super::journal_access::summaries::summary_interval(value).is_none()
                    }) {
                    dialog.reveal_result(Setting::JournalSummaryInterval)
                } else if dialog
                    .logging
                    .summary
                    .max_lines
                    .as_deref()
                    .is_some_and(|value| {
                        super::journal_access::summaries::summary_max_lines(value).is_none()
                    })
                {
                    dialog.reveal_result(Setting::JournalSummaryMaxLines)
                } else {
                    dialog.select_section(Section::Logging);
                    Task::none()
                };
                dialog.problem = Some(error.into());
                return reveal;
            }
        };
        let preferences_changed = next != self.window_settings;
        let backgrounds_changed = !next
            .themes
            .background_assets()
            .collect::<std::collections::BTreeSet<_>>()
            .eq(&self.window_settings.themes.background_assets().collect());
        let appearance = next.terminal_appearance();
        let appearance_changed = appearance != self.window_settings.terminal_appearance()
            || next.themes != self.window_settings.themes;
        let prompt_changed =
            next.prompt_navigation_enabled != self.window_settings.prompt_navigation_enabled;
        let sidebar_changed =
            next.remote_sidebar_position != self.window_settings.remote_sidebar_position;
        let read = (self.clipboard.policy.read_allowed
            && draft.preferences.clipboard_read_enabled
                != initial.preferences.clipboard_read_enabled)
            .then_some(next.clipboard_read_enabled);
        let write = (self.clipboard.policy.write_allowed
            && draft.preferences.clipboard_write_enabled
                != initial.preferences.clipboard_write_enabled)
            .then_some(next.clipboard_write_enabled);
        let logging_candidate = if logging_changed && prepared.is_some() {
            prepared.take()
        } else if logging_changed {
            match self.prepare_app_logging(&next.app_logging) {
                Ok(candidate) => candidate,
                Err(error) => {
                    if let Some(dialog) = self.settings.dialog_mut(id) {
                        dialog.select_section(Section::Logging);
                        dialog.search.clear();
                        dialog.problem = Some(format!("Could not open the log folder ({error})."));
                    }
                    return Task::none();
                }
            }
        } else {
            None
        };
        if read == Some(false) {
            self.apply_clipboard_read(false);
        }
        if write == Some(false) {
            self.apply_clipboard_write(false);
        }
        let mut geometry = Task::none();
        let mut transparency = Task::none();
        if preferences_changed {
            let saved = self
                .settings
                .0
                .as_ref()
                .filter(|dialog| dialog.id == id)
                .map_or(Ok(()), |dialog| {
                    if dialog.themes.has_staged_backgrounds() {
                        profile::root()
                            .and_then(|root| dialog.themes.publish_backgrounds(&next.themes, &root))
                    } else {
                        Ok(())
                    }
                })
                .and_then(|()| save(&next));
            if let Err(error) = saved {
                self.abort_app_logging(logging_candidate);
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    let detail = if read == Some(false) || write == Some(false) {
                        " Revoked clipboard permissions are off for this run."
                    } else {
                        ""
                    };
                    dialog.problem = Some(format!("Could not save settings ({error}).{detail}"));
                }
                return Task::none();
            }
            if next.tab_switch_most_recent_first
                != self.window_settings.tab_switch_most_recent_first
            {
                self.commit_all_tab_cycles();
            }
            if next.terminal_font != self.window_settings.terminal_font {
                for pane in self
                    .sessions
                    .values_mut()
                    .filter(|pane| pane.inherits_font_size)
                {
                    pane.font = next.terminal_font;
                    pane.font_baseline = next.terminal_font;
                }
            }
            let scrollback_changed =
                next.scrollback_config() != self.window_settings.scrollback_config();
            let detection_changed = next.coding_agent_detection_enabled
                != self.window_settings.coding_agent_detection_enabled;
            let dock_changed = next.coding_agent_dock_automatic
                != self.window_settings.coding_agent_dock_automatic;
            if detection_changed {
                for pane in self.sessions.values_mut() {
                    pane.session
                        .set_coding_agent_detection(next.coding_agent_detection_enabled);
                    pane.coding_agent.clear_detection();
                }
            }
            let journal_ai_changed = next.journal_ai != self.window_settings.journal_ai;
            geometry = self
                .dialog_placement
                .set_remembering(next.startup.remember_geometry);
            if next.ai_agent_panel != self.window_settings.ai_agent_panel {
                self.cancel_agent_dock_resizes();
            }
            let agent_animations_changed =
                next.agent_animations() != self.window_settings.agent_animations();
            let previous_transparency = self.window_settings.terminal_transparency;
            let enable_grouping =
                next.tab_grouping_enabled && !self.window_settings.tab_grouping_enabled;
            self.window_settings = next;
            if enable_grouping {
                self.arrange_open_tab_groups();
            }
            if !self.window_settings.ssh_auto_reconnect_enabled {
                self.disable_ssh_auto_reconnects();
            }
            self.sync_ai_general_snippet_defaults();
            transparency = self.activate_transparency(previous_transparency);
            self.sync_quick_temporary_key_preference();
            if agent_animations_changed {
                self.refresh_agent_inline_animations();
            }
            if backgrounds_changed {
                self.refresh_terminal_backgrounds();
            }
            if scrollback_changed {
                self.sync_open_scrollback();
            }
            self.refresh_sftp_preferences();
            if let Some(scheduler) = self.scheduler.as_mut() {
                scheduler
                    .set_rsync_program(self.window_settings.job_scheduler_rsync_program.clone());
            }
            if detection_changed || dock_changed {
                self.reconcile_coding_agent_docks();
            }
            if journal_ai_changed {
                self.renew_journal_screenshot_ai_consents();
                self.cancel_obsolete_journal_screenshot_analyses();
                self.cancel_obsolete_journal_note_translations();
            }
            self.commit_app_logging(logging_candidate);
            if prompt_changed {
                self.apply_prompt_navigation();
            }
            if appearance_changed {
                for &session in self.sessions.keys() {
                    self.sync_pane_appearance(session);
                }
            }
        }
        self.refresh_sftp_conflict_defaults(sftp_conflict_policy);
        if read == Some(true) {
            self.apply_clipboard_read(true);
        }
        if write == Some(true) {
            self.apply_clipboard_write(true);
        }
        let restore_changed = restore.is_some();
        let restore = restore.map_or_else(Task::none, |mode| {
            self.update_session_restore(session_restore::Message::Mode(mode))
        });
        let sidebar = if sidebar_changed {
            self.remote_sidebar_preferences_changed()
        } else {
            Task::none()
        };
        let journals = if journal_directory_changed {
            self.refresh_inherited_journal_managers()
        } else {
            Task::none()
        };
        match self.commit_highlight_preferences(
            &initial_highlighting,
            &edited_highlighting,
            highlight_root,
        ) {
            Ok(committed) => {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog.initial_highlighting = committed.clone();
                    dialog.highlighting = committed;
                }
            }
            Err(error) => {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog.select_section(Section::Terminal);
                    dialog.search.clear();
                    dialog.revealed = Some(Setting::Highlighting);
                    dialog.problem =
                        Some(format!("Could not save keyword highlighting ({error})."));
                }
                return Task::batch([restore, sidebar, journals, geometry, transparency]);
            }
        }
        if let Some(preferences) = summary_save {
            if let Err(error) = self.commit_journal_summary_preferences(*preferences) {
                if let Some(dialog) = self.settings.dialog_mut(id) {
                    dialog.select_section(Section::Logging);
                    dialog.problem = Some(format!(
                        "Could not save journal summary settings ({error})."
                    ));
                }
                return Task::batch([restore, sidebar, journals, geometry, transparency]);
            }
            self.clear_logging_summary_draft(id);
        }
        let complete = if backup != self.backup_preferences
            && let Err(error) = self.commit_backup_preferences(backup)
        {
            if let Some(dialog) = self.settings.dialog_mut(id) {
                let detail = if preferences_changed || restore_changed {
                    " Other settings were handled separately."
                } else {
                    ""
                };
                dialog.backup_problem(format!("Could not save backup settings ({error}).{detail}"));
            }
            Task::none()
        } else if let Some(video) = video {
            match self.save_global_video_preferences(id, video) {
                Ok(task) => {
                    if let Some(dialog) = self.settings.dialog_mut(id) {
                        dialog.saving_video = true;
                    }
                    task.map(move |result| Desktop::Settings(Message::VideoSaved(id, result)))
                }
                Err(error) => {
                    if let Some(dialog) = self.settings.dialog_mut(id) {
                        dialog.select_section(Section::Video);
                        dialog.search.clear();
                        dialog.problem =
                            Some(format!("Could not save recording settings ({error})."));
                    }
                    Task::none()
                }
            }
        } else {
            self.finish_toolbar_settings(id)
        };
        Task::batch([restore, sidebar, journals, geometry, transparency, complete])
    }

    pub(super) fn settings_view(&self, id: window::Id) -> Option<Element<'_, Desktop>> {
        let dialog = self.settings.0.as_ref()?;
        if let Some(custom) = dialog
            .custom_color
            .as_ref()
            .filter(|prompt| prompt.id == id)
        {
            return Some(custom.view());
        }
        if let Some(prompt) = dialog
            .theme_window
            .as_ref()
            .filter(|prompt| prompt.id == id)
        {
            let content = dialog.themes.window_view(
                prompt,
                &dialog.draft.preferences,
                &self.terminal_backgrounds,
            )?;
            let modal = self
                .settings_color_for(id)
                .map(|child| Desktop::Settings(Message::Focus(child)));
            return Some(super::profile_tools::vault_modal::gate(content, modal));
        }
        if let Some(prompt) = dialog
            .agent_design_name
            .as_ref()
            .filter(|prompt| prompt.id == id)
        {
            return Some(prompt.view(&dialog.draft.preferences.ai_agent_designs));
        }
        if dialog.id != id {
            return None;
        }
        if let Some(review) = self.journal_summary_review(id) {
            return Some(on_escape(review, Desktop::Settings(Message::Escape(id))));
        }
        let naming_modal = self
            .agent_design_name_for(id)
            .map(|id| Desktop::Settings(Message::Focus(id)));
        if dialog.standalone_agent_design {
            let preferences = &dialog.draft.preferences;
            let content = column![
                scrollable(dialog.agent_design.view(preferences, id))
                    .id(dialog.page_scroll.clone())
                    .translate_cursor_moves(true)
                    .height(Length::Fill),
                dialog
                    .problem
                    .as_deref()
                    .map(|problem| text(problem).size(13).style(text::danger)),
                row![
                    space::horizontal(),
                    button(container(text("Close").size(13)).center_x(Length::Fill))
                        .width(76)
                        .style(dialog_design::secondary_button)
                        .on_press(Desktop::Settings(Message::Cancel(id))),
                ],
            ]
            .spacing(8)
            .padding(12)
            .height(Length::Fill)
            .into();
            let content = on_escape(content, Desktop::Settings(Message::Escape(id)));
            let content = dialog
                .agent_design
                .preview_keyboard(content, preferences, id);
            return Some(super::profile_tools::vault_modal::gate(
                content,
                naming_modal,
            ));
        }
        if dialog.saving() {
            return Some(
                container(text(if dialog.saving_logging {
                    "Preparing application logging…"
                } else if dialog.saving_video {
                    "Saving recording settings…"
                } else if dialog.sftp_xml.busy() {
                    "Exporting Java transfer settings…"
                } else {
                    dialog
                        .themes
                        .exchanging()
                        .unwrap_or("Saving toolbar icon size…")
                }))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
            );
        }
        if dialog.journal_options {
            let save = dialog
                .folder_picker
                .is_none()
                .then_some(Desktop::Settings(Message::Save(id)));
            let cancel = Desktop::Settings(Message::Cancel(id));
            let body = container(
                scrollable(
                    container(self.journal_settings(dialog)).padding(iced::padding::right(14)),
                )
                .id(dialog.page_scroll.clone())
                .translate_cursor_moves(true)
                .height(Length::Fill),
            )
            .id(dialog.page_focus_scope.clone());
            let content = container(
                column![
                    body,
                    dialog
                        .problem
                        .as_deref()
                        .map(|error| text(error).size(13).style(text::danger)),
                    row![
                        space::horizontal(),
                        dialog_design::keyboard_table::action_with_id(
                            dialog_design::secondary_action("Cancel")
                                .on_press(cancel.clone())
                                .into(),
                            Some(cancel),
                            true,
                            Some(widget::Id::new("settings-cancel")),
                        ),
                        dialog_design::keyboard_table::action_with_id(
                            button(text("OK").size(13))
                                .padding([7, 24])
                                .on_press_maybe(save.clone())
                                .into(),
                            save,
                            true,
                            Some(widget::Id::new("settings-save")),
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center)
                ]
                .spacing(10)
                .padding(12)
                .height(Length::Fill),
            )
            .id(dialog.focus_scope.clone())
            .into();
            return Some(on_escape(content, Desktop::Settings(Message::Escape(id))));
        }
        let msg = Desktop::Settings;
        let transparency = self
            .windows
            .get(&dialog.owner)
            .filter(|_| super::transparency::platform_candidate())
            .map(|window| window_page::transparency_control(dialog, window));
        let mut matches = dialog
            .search_results(transparency.is_some(), &self.clipboard.policy)
            .peekable();
        let mut input = stack![search_input::view(
            text_input(
                "Search settings… (e.g. font size, proxy, backup)",
                &dialog.search
            )
            .size(13)
            .font(dialog_design::ui_font(iced::font::Weight::Normal))
            .style(frame::input)
            .padding(Padding {
                top: 6.0,
                right: 28.0,
                bottom: 6.0,
                left: 8.0
            })
            .id(dialog.search_input.clone())
            .on_input(move |query| msg(Message::Search(id, query)))
            .on_submit(msg(Message::SearchChoose(id))),
            id,
        )];
        if !dialog.search.is_empty() {
            input = input.push(
                container(
                    button("×")
                        .padding([2, 6])
                        .style(button::text)
                        .on_press(msg(Message::SearchClear(id))),
                )
                .padding([0, 4])
                .align_x(Alignment::End)
                .center_y(Length::Fill)
                .width(Length::Fill),
            );
        }
        let search = container(container(input).max_width(SEARCH_MAX_WIDTH)).center_x(Length::Fill);
        let results = matches.peek().is_some().then(|| {
            let items = column(matches.enumerate().map(|(index, target)| {
                let candidate = target.candidate();
                button(
                    row![
                        text(candidate.label)
                            .wrapping(text::Wrapping::None)
                            .width(Length::Fill),
                        (!candidate.is_page).then(|| text(candidate.page).size(13)),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(10),
                )
                .style(if dialog.search_selection == index {
                    button::primary
                } else {
                    button::secondary
                })
                .height(SEARCH_ROW_HEIGHT)
                .width(Length::Fill)
                .on_press(msg(Message::Reveal(id, target)))
                .into()
            }))
            .spacing(4)
            .width(Length::Fill);
            let panel = container(
                scrollable(items)
                    .id(dialog.search_scroll.clone())
                    .height(Length::Shrink),
            )
            .padding(6)
            .width(Length::Fill)
            .max_width(SEARCH_MAX_WIDTH)
            .max_height(SEARCH_RESULTS_MAX_HEIGHT)
            .style(container::bordered_box);
            container(opaque(panel)).center_x(Length::Fill)
        });

        let navigation = frame::navigation(id, dialog.section);
        let tabs = section_tabs::view(dialog);
        let ui_scale =
            super::ui_font_scale::ratio(self.window_settings.appearance, self.ui_display_size);
        let page = move || match dialog.section {
            Section::Font => font_settings_page(
                dialog,
                ui_scale,
                self.window_settings.appearance.design() == Design::AtlantaFxPrimerLight,
            ),
            Section::Colors => highlighted(dialog, Setting::Colors, color_settings::view(dialog)),
            Section::Themes => unreachable!("Themes uses its viewport height"),
            Section::Appearance => {
                appearance_settings::view(dialog, self.ui_display_size, ui_scale)
            }
            Section::Terminal => self.terminal_settings_page(dialog),
            Section::Sftp => self.sftp_settings_page(dialog),
            Section::Messaging => messaging_settings::view(dialog, &self.clipboard.policy),
            Section::Video => video_settings::view(dialog, self.recording_allowed()),
            Section::Backup => self.backup_settings_page(dialog),
            Section::Logging => self.logging_settings_page(dialog),
            Section::Export => export_settings::view(dialog),
            Section::Window => self.window_settings_page(dialog, transparency),
            Section::Security => self.security_settings_page(dialog),
            Section::Keyboard => unreachable!("Keyboard uses its viewport size"),
            Section::Editor => editor_settings::view(dialog, ui_scale),
            Section::SnippetEditor => snippet_editor_settings::view(
                dialog,
                self.clipboard
                    .policy
                    .snippets
                    .analysis_max_stored_content_bytes,
            ),
            Section::AgentDesign => {
                let preferences = &dialog.draft.preferences;
                highlighted(
                    dialog,
                    Setting::AgentDesign,
                    dialog.agent_design.view(preferences, id),
                )
            }
            Section::Updates => updates_settings::view(
                dialog,
                &self.clipboard.policy,
                self.application_update_channel(),
                self.application_update_status(),
            ),
        };
        let scroll_page = move |page| {
            scrollable(container(page).width(Length::Fill).padding(20))
                .id(dialog.page_scroll.clone())
                .translate_cursor_moves(dialog.section == Section::AgentDesign)
                .height(Length::Fill)
                .width(Length::Fill)
        };
        let panel = if dialog.section == Section::Themes {
            container(iced::widget::responsive(move |size| {
                let page = highlighted(
                    dialog,
                    Setting::Themes,
                    dialog
                        .themes
                        .view(
                            &dialog.draft.preferences,
                            &self.terminal_backgrounds,
                            dialog.input_target(Setting::Themes, true),
                            size.height,
                        )
                        .map(move |edit| msg(Message::Theme(id, edit))),
                );
                scroll_page(page).into()
            }))
        } else if dialog.section == Section::Keyboard {
            container(iced::widget::responsive(move |size| {
                let page = highlighted(
                    dialog,
                    Setting::Shortcuts,
                    dialog.keyboard.view(
                        &dialog.draft.preferences.key_bindings,
                        id,
                        dialog.input_target(Setting::Shortcuts, true),
                        KeyboardTableLayout {
                            viewport: size,
                            scale: ui_scale,
                            primer_light: self.window_settings.appearance.design()
                                == Design::AtlantaFxPrimerLight,
                        },
                    ),
                );
                scroll_page(page).into()
            }))
        } else {
            container(scroll_page(page()))
        };
        let save = dialog
            .folder_picker
            .is_none()
            .then(|| msg(Message::Save(id)));
        let cancel = msg(Message::Cancel(id));
        let footer = row![
            space::horizontal(),
            dialog_design::keyboard_table::action_with_id(
                button(container(text("Cancel").size(13)).center_x(Length::Fill))
                    .width(70)
                    .padding([7, 5])
                    .style(frame::secondary)
                    .on_press(cancel.clone())
                    .into(),
                Some(cancel),
                true,
                Some(widget::Id::new("settings-cancel")),
            ),
            dialog_design::keyboard_table::action_with_id(
                button(container(text("Save").size(13)).center_x(Length::Fill))
                    .width(70)
                    .padding([7, 5])
                    .on_press_maybe(save.clone())
                    .into(),
                save,
                true,
                Some(widget::Id::new("settings-save")),
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let footer = column![
            dialog.problem.as_deref().map(|error| text(error).size(14)),
            footer
        ]
        .spacing(8);
        let page = column![
            navigation,
            column![
                frame::divider(),
                tabs,
                frame::divider(),
                panel
                    .id(dialog.page_focus_scope.clone())
                    .style(dialog_design::page),
            ],
        ]
        .spacing(8)
        .height(Length::Fill);
        // The suggestions occupy a layer over the section, leaving the footer in place.
        let mut body = stack![page].height(Length::Fill).width(Length::Fill);
        if let Some(results) = results {
            body = body.push(results);
        }

        let content = column![
            frame::header(),
            column![search, body, footer]
                .spacing(8)
                .padding(Padding {
                    top: 16.0,
                    ..Padding::new(12.0)
                })
                .height(Length::Fill),
        ]
        .height(Length::Fill)
        .into();
        let settings_key = move |key: &Key, modifiers| {
            if crate::settings_search::find_shortcut(key, modifiers) {
                Some(msg(Message::SearchFocus(id)))
            } else {
                (*key == Key::Named(Named::Escape)).then(|| msg(Message::Escape(id)))
            }
        };
        let content = if dialog.section == Section::SnippetEditor
            && dialog.snippet_appearance.recording_shortcut()
        {
            super::dialog_placement::escape::on_key_press(content, move |key, modifiers| {
                Some(msg(Message::SnippetCompletionKey(
                    id,
                    key.clone(),
                    modifiers,
                )))
            })
        } else if dialog.section == Section::Keyboard {
            super::dialog_placement::escape::on_unhandled_key_press(content, settings_key)
        } else {
            super::dialog_placement::escape::on_key_press(content, settings_key)
        };
        let content = if dialog.section == Section::AgentDesign {
            dialog
                .agent_design
                .preview_keyboard(content, &dialog.draft.preferences, id)
        } else {
            content
        };
        let modal = self
            .highlight_rules_for_settings(id)
            .map(|id| Desktop::Highlight(highlight::Message::Focus(id)))
            .or(naming_modal)
            .or_else(|| {
                self.theme_form_for(id)
                    .map(|child| Desktop::Settings(Message::Focus(child)))
            })
            .or_else(|| {
                self.settings_color_for(id).map(|child| {
                    Desktop::Settings(Message::CustomColor(
                        child,
                        crate::connection_window::custom_color::Event::Focus,
                    ))
                })
            });
        let content = container(content)
            .id(dialog.focus_scope.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        Some(super::profile_tools::vault_modal::gate(content, modal))
    }

    fn dismiss_settings(&mut self, id: window::Id) -> Task<Desktop> {
        if self
            .settings
            .0
            .as_ref()
            .is_some_and(|dialog| dialog.id == id)
            && self.journal_summaries.has_review(id)
        {
            self.journal_summaries.close_review(id);
            return self.focus_settings_summary_options(id);
        }
        if let Some(close) = self.close_agent_design_name(id) {
            return close;
        }
        if let Some(close) = self.close_settings_color(id) {
            return close;
        }
        if let Some(child) = self
            .openpgp_for_source(id)
            .or_else(|| self.highlight_rules_for_settings(id))
            .or_else(|| self.agent_design_name_for(id))
            .or_else(|| self.settings_color_for(id))
            .or_else(|| self.theme_form_for(id))
        {
            return window::gain_focus(child);
        }
        if let Some(close) = self.close_theme_form(id) {
            return close;
        }
        if self.capture_settings_shortcut(id, &Key::Named(Named::Escape), Modifiers::empty()) {
            return Task::none();
        }
        let Some(dialog) = self.settings.dialog_mut(id) else {
            return Task::none();
        };
        let message = if !dialog.search.is_empty() {
            Message::SearchClear(id)
        } else {
            match dialog.section {
                Section::Colors | Section::Export | Section::Editor | Section::SnippetEditor => {
                    if let Some(close) = dialog.dismiss_palette() {
                        return close;
                    }
                    Message::Cancel(id)
                }
                Section::Themes => dialog
                    .themes
                    .cancel_message()
                    .map_or(Message::Cancel(id), |edit| Message::Theme(id, edit)),
                _ => Message::Cancel(id),
            }
        };
        self.update_settings(message)
    }

    fn terminal_settings_page<'a>(&'a self, dialog: &'a Dialog) -> Element<'a, Desktop> {
        let id = dialog.id;
        let settings = &dialog.draft.preferences;
        let policy = &self.clipboard.policy;
        let paste = terminal_paste_protection(dialog, policy.minimum_paste_warning);
        let clipboard = column![
            highlighted(
                dialog,
                Setting::ClipboardWrite,
                dialog.toggle_with(
                    Setting::ClipboardWrite,
                    settings.clipboard_write_enabled && policy.write_allowed,
                    policy.write_allowed.then_some(move |enabled| {
                        Desktop::Settings(Message::ClipboardWrite(id, enabled))
                    }),
                    true,
                    Some(13),
                ),
            ),
            highlighted(
                dialog,
                Setting::ClipboardRead,
                dialog.toggle_with(
                    Setting::ClipboardRead,
                    settings.clipboard_read_enabled && policy.read_allowed,
                    policy.read_allowed.then_some(move |enabled| {
                        Desktop::Settings(Message::ClipboardRead(id, enabled))
                    }),
                    true,
                    Some(13),
                ),
            ),
        ]
        .spacing(7);
        use super::ssh_access::DefaultEncoding;
        let mut page = column![
            terminal_size_and_scrollback(dialog),
            highlighted(
                dialog,
                Setting::ScrollbackCompression,
                terminal_help(
                    dialog.toggle_with(Setting::ScrollbackCompression, settings.scrollback_compression_enabled, Some(move |enabled| {
                            Desktop::Settings(Message::ScrollbackCompression(id, enabled))
                        }), true, Some(13)),
                    "Packs older scrollback lines while the terminal is idle. Applies to open panes when saved.",
                ),
            ),
            highlighted(
                dialog,
                Setting::SshDefaultEncoding,
                column![
                    terminal_control_row(
                        "SSH encoding",
                        terminal_help(
                            pick_list(DefaultEncoding::ALL, Some(settings.ssh_default_encoding.unwrap_or_default()), move |encoding| {
                                Desktop::Settings(Message::SshDefaultEncoding(id, encoding))
                            }).text_size(13).width(180).keyboard_navigation(dialog.control_id(Setting::SshDefaultEncoding, true)).into(),
                            "Applies to SSH connections that use the default. Reconnect to apply changes.",
                        ),
                    ),
                    settings.java_ssh_encoding_hint.filter(|_| settings.ssh_default_encoding.is_none()).map(|encoding| {
                        button(text(format!("Use Java encoding ({encoding})"))).on_press(
                            Desktop::Settings(Message::SshDefaultEncoding(id, DefaultEncoding::Text(encoding)))
                        )
                    }),
                ].spacing(5),
            ),
            highlighted(
                dialog,
                Setting::SerialDefaultEncoding,
                terminal_control_row(
                    "Serial encoding",
                    terminal_help(
                        pick_list(TextEncoding::ALL, Some(settings.serial_default_encoding), move |encoding| {
                            Desktop::Settings(Message::SerialDefaultEncoding(id, encoding))
                        }).text_size(13).width(180).keyboard_navigation(dialog.control_id(Setting::SerialDefaultEncoding, true)).into(),
                        "Applies when a serial connection uses the default. Reconnect to apply changes.",
                    ),
                ),
            ),
            highlighted(
                dialog,
                Setting::BoldTextMode,
                terminal_control_row(
                    Setting::BoldTextMode.label(),
                    terminal_help(
                        pick_list(BoldTextMode::ALL, Some(settings.terminal_bold_text_mode), move |mode| {
                            Desktop::Settings(Message::BoldTextMode(id, mode))
                        }).text_size(13).width(190).keyboard_navigation(dialog.control_id(Setting::BoldTextMode, true)).into(),
                        "Bright colors uses the bright ANSI palette for bold text in the eight basic colors. Applies to open terminals and styled recordings when saved.",
                    ),
                ),
            ),
            highlighted(
                dialog,
                Setting::TerminalScrollbar,
                dialog.toggle_with(Setting::TerminalScrollbar, settings.show_terminal_scrollbar, Some(move |enabled| {
                        Desktop::Settings(Message::TerminalScrollbar(id, enabled))
                    }), true, Some(13)),
            ),
            highlighted(
                dialog,
                Setting::CommandTimestamps,
                terminal_help(
                    dialog.toggle_with(Setting::CommandTimestamps, settings.command_timestamps_enabled, Some(move |enabled| {
                            Desktop::Settings(Message::CommandTimestamps(id, enabled))
                        }), true, Some(13)),
                    "Default for new terminal tabs.",
                ),
            ),
            highlighted(
                dialog,
                Setting::TerminalDragDrop,
                dialog.toggle_with(
                    Setting::TerminalDragDrop,
                    settings.terminal_drag_drop.unwrap_or(true),
                    Some(move |enabled| Desktop::Settings(Message::TerminalDragDrop(id, enabled))),
                    true,
                    Some(13),
                ),
            ),
            highlighted(
                dialog,
                Setting::TerminalCopyOnSelect,
                dialog.toggle_with(Setting::TerminalCopyOnSelect, settings.terminal_copy_on_select_enabled, Some(move |enabled| Desktop::Settings(Message::TerminalCopyOnSelect(id, enabled))), true, Some(13)),
            ),
            clipboard,
            highlighted(
                dialog,
                Setting::ConfirmBusyTerminalClose,
                dialog.toggle_with(Setting::ConfirmBusyTerminalClose, settings.confirm_busy_terminal_close, Some(move |enabled| Desktop::Settings(Message::ConfirmBusyTerminalClose(id, enabled))), true, Some(13)),
            ),
            highlighted(
                dialog,
                Setting::SkipTerminalGroupCloseConfirmation,
                dialog.toggle_with(Setting::SkipTerminalGroupCloseConfirmation, settings.skip_terminal_group_close_confirmation.unwrap_or_default(), Some(move |skip| Desktop::Settings(Message::SkipTerminalGroupCloseConfirmation(id, skip))), true, Some(13)),
            ),
        ];
        if !policy.read_allowed || !policy.write_allowed {
            page = page.push(
                text("Unavailable clipboard permissions are managed by your organization.")
                    .size(13),
            );
        }
        if policy.internal {
            page = page.push(
                text("Terminal clipboard requests use the managed internal clipboard.").size(13),
            );
        }
        page.extend([
            rule::horizontal(1).into(),
            self.highlight_settings_section(dialog),
            rule::horizontal(1).into(),
            terminal_group_heading("Links").into(),
            highlighted(
                dialog,
                Setting::TerminalLinkDetection,
                dialog.toggle_with(Setting::TerminalLinkDetection, settings.terminal_link_detection_enabled, Some(move |enabled| {
                        Desktop::Settings(Message::TerminalLinkDetection(id, enabled))
                    }), true, Some(13)),
            ),
            dialog.quick_select.view(dialog),
            rule::horizontal(1).into(),
            terminal_group_heading("Paste protection").into(),
            paste,
            rule::horizontal(1).into(),
        ])
            .push(terminal_group_heading("Shell integration"))
            .push(highlighted(
                dialog,
                Setting::AutomaticLocalShellIntegration,
                dialog.toggle_with(Setting::AutomaticLocalShellIntegration, settings.automatic_local_shell_integration(), Some(move |enabled| {
                        Desktop::Settings(Message::AutomaticLocalShellIntegration(id, enabled))
                    }), true, Some(13)),
            ))
            .push(highlighted(
                dialog,
                Setting::CommandMarks,
                dialog.toggle_with(Setting::CommandMarks, settings.prompt_navigation_enabled, Some(move |enabled| {
                        Desktop::Settings(Message::CommandMarks(id, enabled))
                    }), true, Some(13)),
            ))
            .push(
                button(text("Set Up Shell Integration…").size(13))
                    .style(dialog_design::secondary_button)
                    .on_press(Desktop::ShellIntegration(
                        id,
                        super::shell_integration::Message::Open(None),
                    )),
            )
            .push(highlighted(
                dialog,
                Setting::RemoteSidebar,
                terminal_control_row(
                    Setting::RemoteSidebar.label(),
                    pick_list(
                        RemoteSidebarPosition::ALL,
                        Some(settings.remote_sidebar_position),
                        move |position| Desktop::Settings(Message::RemoteSidebar(id, position)),
                    ).text_size(13).width(106).keyboard_navigation(dialog.control_id(Setting::RemoteSidebar, true)).into(),
                ),
            ))
            .push(rule::horizontal(1))
            .push(terminal_ssh_connection(dialog))
            .push(rule::horizontal(1))
            .push(text("Coding agents").size(16))
            .push(highlighted(
                dialog,
                Setting::CodingAgentDetection,
                column![
                    dialog.toggle(Setting::CodingAgentDetection, settings.coding_agent_detection_enabled, move |enabled| {
                            Desktop::Settings(Message::CodingAgentDetection(id, enabled))
                        }),
                    text("Shows the state of supported coding agents in local terminal tabs. Applies to open panes when saved.").size(12),
                ]
                .spacing(3),
            ))
            .push(highlighted(
                dialog,
                Setting::CodingAgentAppBadge,
                dialog.toggle(Setting::CodingAgentAppBadge, settings.coding_agent_app_badge_enabled, move |enabled| {
                        Desktop::Settings(Message::CodingAgentAppBadge(id, enabled))
                    }),
            ))
            .push(highlighted(
                dialog,
                Setting::CodingAgentDockAutomatic,
                dialog.toggle(Setting::CodingAgentDockAutomatic, settings.coding_agent_dock_automatic, move |enabled| {
                        Desktop::Settings(Message::CodingAgentDockAutomatic(id, enabled))
                    }),
            ))
            .spacing(9)
            .into()
    }
}

fn update_grid_dimension(
    dimension: &mut Option<u16>,
    invalid: &mut Option<String>,
    mut input: String,
    range: RangeInclusive<u16>,
) {
    input.truncate(input.floor_char_boundary(16));
    let value = input.trim();
    if value.is_empty() {
        *dimension = None;
        *invalid = None;
    } else if let Some(value) = value.parse().ok().filter(|value| range.contains(value)) {
        *dimension = Some(value);
        *invalid = None;
    } else {
        *invalid = Some(input);
    }
}

fn update_bounded_number<T: std::str::FromStr + PartialOrd>(
    value: &mut T,
    invalid: &mut Option<String>,
    mut input: String,
    bounds: RangeInclusive<T>,
) {
    if let Some(number) = input
        .trim()
        .parse()
        .ok()
        .filter(|number| bounds.contains(number))
    {
        *value = number;
        *invalid = None;
    } else {
        input.truncate(input.floor_char_boundary(16));
        *invalid = Some(input);
    }
}

fn terminal_number_error(
    invalid: &Option<String>,
    min: i64,
    max: i64,
) -> Option<text::Text<'static>> {
    invalid.is_some().then(|| {
        text(format!("Enter a whole number between {min} and {max}."))
            .size(13)
            .style(text::danger)
    })
}

fn terminal_size_and_scrollback(dialog: &Dialog) -> Element<'_, Desktop> {
    let id = dialog.id;
    let settings = &dialog.draft.preferences;
    let defaults = crate::session::GridSize::default();
    let columns = settings.terminal_columns.map(|value| value.to_string());
    let rows = settings.terminal_rows.map(|value| value.to_string());
    let lines = settings.scrollback_lines.to_string();
    let column_bounds = i64::from(MIN_TERMINAL_COLUMNS)..=i64::from(MAX_TERMINAL_COLUMNS);
    let row_bounds = i64::from(MIN_TERMINAL_ROWS)..=i64::from(MAX_TERMINAL_ROWS);
    let line_bounds =
        i64::from(ScrollbackConfig::MIN_LINES)..=i64::from(ScrollbackConfig::MAX_LINES);

    column![
        terminal_number_row(
            dialog,
            Setting::TerminalColumns,
            text_input(
                "Automatic",
                dialog.terminal_columns_input.as_deref().or(columns.as_deref()).unwrap_or_default(),
            ),
            i64::from(settings.terminal_columns.unwrap_or(defaults.columns)),
            column_bounds.clone(),
            1,
            Some(move |value| Desktop::Settings(Message::TerminalColumns(id, value))),
        ),
        terminal_number_error(&dialog.terminal_columns_input, *column_bounds.start(), *column_bounds.end()),
        terminal_number_row(
            dialog,
            Setting::TerminalRows,
            text_input(
                "Automatic",
                dialog.terminal_rows_input.as_deref().or(rows.as_deref()).unwrap_or_default(),
            ),
            i64::from(settings.terminal_rows.unwrap_or(defaults.rows)),
            row_bounds.clone(),
            1,
            Some(move |value| Desktop::Settings(Message::TerminalRows(id, value))),
        ),
        terminal_number_error(&dialog.terminal_rows_input, *row_bounds.start(), *row_bounds.end()),
        terminal_number_row(
            dialog,
            Setting::ScrollbackLines,
            text_input("", dialog.scrollback_lines_input.as_deref().unwrap_or(&lines)),
            i64::from(settings.scrollback_lines),
            line_bounds.clone(),
            1000,
            Some(move |value| Desktop::Settings(Message::ScrollbackLines(id, value))),
        ),
        terminal_number_error(&dialog.scrollback_lines_input, *line_bounds.start(), *line_bounds.end()),
        highlighted(
            dialog,
            Setting::ScrollbackMemory,
            terminal_control_row(
                "Scrollback memory",
                terminal_help(
                    row![
                        dialog.slider(
                            Setting::ScrollbackMemory,
                            ScrollbackConfig::MIN_MEMORY_MIB..=ScrollbackConfig::MAX_MEMORY_MIB,
                            settings.scrollback_memory_mib,
                            260,
                            move |value| Desktop::Settings(Message::ScrollbackMemory(id, value)),
                        ),
                        text(format!("{} MiB", settings.scrollback_memory_mib)).size(13),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .wrap()
                    .into(),
                    "The first limit reached removes the oldest lines. Applies to open panes when saved.",
                ),
            ),
        ),
    ]
    .spacing(5)
    .into()
}

fn terminal_number_row<'a>(
    dialog: &Dialog,
    setting: Setting,
    input: text_input::TextInput<'a, Desktop>,
    value: i64,
    bounds: RangeInclusive<i64>,
    step: i64,
    on_input: Option<impl Fn(String) -> Desktop + Copy + 'a>,
) -> Element<'a, Desktop> {
    let input = dialog.reveal_input(setting, on_input.is_some(), input.on_input_maybe(on_input));
    let control =
        dialog_design::number_input(input, &value.to_string(), bounds, step, on_input, 74.0);
    let (label, help, unit) = match setting {
        Setting::TerminalColumns => (
            "Columns",
            "Leave blank to choose columns automatically when starting a local shell or SSH session.",
            None,
        ),
        Setting::TerminalRows => (
            "Rows",
            "Leave blank to choose rows automatically when starting a local shell or SSH session.",
            None,
        ),
        Setting::LargePasteWarning => (
            "Large paste warning",
            "Set 0 to turn off the size warning. The warning for line breaks and control characters is independent.",
            Some("KiB (0 = off)"),
        ),
        Setting::PasteLineDelay => (
            "Paste line delay",
            "Set 0 to turn off pacing. Press Esc in the terminal to interrupt a paced paste.",
            Some("ms (0 = off)"),
        ),
        Setting::SshKeepAliveInterval => (
            "Keepalive interval",
            "Sends an encrypted heartbeat when an SSH connection is idle. Applies to new connections and reconnects.",
            Some("seconds"),
        ),
        _ => (
            "Scrollback",
            "Set the maximum number of retained lines. Applies to open panes when saved.",
            None,
        ),
    };
    let control = terminal_help(control, help);
    let control = if let Some(unit) = unit {
        row![control, text(unit).size(13)]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
    } else {
        control
    };
    highlighted(dialog, setting, terminal_control_row(label, control))
}

fn terminal_paste_protection(dialog: &Dialog, floor: WarningMode) -> Element<'_, Desktop> {
    let id = dialog.id;
    let settings = &dialog.draft.preferences;
    let modes: Vec<_> = WarningMode::ALL
        .into_iter()
        .filter(|mode| *mode >= floor)
        .collect();
    let threshold = settings.paste_large_warning_kib.to_string();
    let delay = settings.paste_line_delay_ms.to_string();
    let max_kib = i64::from(*PASTE_KIB_BOUNDS.end());
    let max_delay = i64::from(*PASTE_DELAY_BOUNDS.end());
    column![
        highlighted(
            dialog,
            Setting::PasteWarning,
            terminal_control_row(
                "Paste warning",
                pick_list(
                    modes,
                    Some(settings.paste_warning.max(floor)),
                    move |mode| { Desktop::Settings(Message::PasteWarning(id, mode)) }
                )
                .text_size(13)
                .width(270)
                .keyboard_navigation(dialog.control_id(Setting::PasteWarning, true))
                .into(),
            ),
        ),
        terminal_number_row(
            dialog,
            Setting::LargePasteWarning,
            text_input(
                "",
                dialog
                    .paste_large_warning_input
                    .as_deref()
                    .unwrap_or(&threshold)
            ),
            i64::from(settings.paste_large_warning_kib),
            0..=max_kib,
            1,
            Some(move |value| Desktop::Settings(Message::LargePasteWarning(id, value))),
        ),
        terminal_number_error(&dialog.paste_large_warning_input, 0, max_kib),
        terminal_number_row(
            dialog,
            Setting::PasteLineDelay,
            text_input(
                "",
                dialog.paste_line_delay_input.as_deref().unwrap_or(&delay)
            ),
            i64::from(settings.paste_line_delay_ms),
            0..=max_delay,
            10,
            Some(move |value| Desktop::Settings(Message::PasteLineDelay(id, value))),
        ),
        terminal_number_error(&dialog.paste_line_delay_input, 0, max_delay),
        (floor != WarningMode::Off)
            .then(|| text("Your organization sets the minimum paste warning level.").size(13)),
    ]
    .spacing(8)
    .into()
}

fn terminal_group_heading(label: &str) -> text::Text<'_> {
    text(label)
        .size(13)
        .font(dialog_design::ui_font(iced::font::Weight::Bold))
}

fn terminal_ssh_connection(dialog: &Dialog) -> Element<'_, Desktop> {
    let id = dialog.id;
    let settings = &dialog.draft.preferences;
    let interval = settings.ssh_keepalive_interval.to_string();
    let min = i64::from(*KEEPALIVE_BOUNDS.start());
    let max = i64::from(*KEEPALIVE_BOUNDS.end());
    column![
        terminal_group_heading("SSH keepalive"),
        highlighted(
            dialog,
            Setting::SshKeepAlive,
            dialog.toggle_with(
                Setting::SshKeepAlive,
                settings.ssh_keepalive_enabled,
                Some(move |enabled| Desktop::Settings(Message::SshKeepAlive(id, enabled))),
                true,
                Some(13),
            ),
        ),
        terminal_number_row(
            dialog,
            Setting::SshKeepAliveInterval,
            text_input(
                "",
                dialog
                    .ssh_keepalive_interval_input
                    .as_deref()
                    .unwrap_or(&interval)
            ),
            i64::from(settings.ssh_keepalive_interval),
            min..=max,
            5,
            settings.ssh_keepalive_enabled.then_some(move |value| {
                Desktop::Settings(Message::SshKeepAliveInterval(id, value))
            }),
        ),
        terminal_number_error(&dialog.ssh_keepalive_interval_input, min, max),
        rule::horizontal(1),
        terminal_group_heading("SSH connection"),
        highlighted(
            dialog,
            Setting::SshConnectionRetries,
            terminal_help(
                dialog.toggle(
                    Setting::SshConnectionRetries,
                    settings.ssh_connection_retries_enabled,
                    move |enabled| Desktop::Settings(Message::SshConnectionRetries(id, enabled)),
                ),
                "Use the connection's attempt limit for a terminal login. Turn off to try once.",
            ),
        ),
        highlighted(
            dialog,
            Setting::SshAutoReconnect,
            terminal_help(
                dialog.toggle(
                    Setting::SshAutoReconnect,
                    settings.ssh_auto_reconnect_enabled,
                    move |enabled| Desktop::Settings(Message::SshAutoReconnect(id, enabled)),
                ),
                "Reconnect saved SSH sessions after transport loss when sign-in can be completed in the background.",
            ),
        ),
    ]
    .spacing(8)
    .into()
}

fn terminal_control_row<'a>(
    label: &'static str,
    control: Element<'a, Desktop>,
) -> Element<'a, Desktop> {
    row![text(label).size(13).width(TERMINAL_LABEL_WIDTH), control]
        .spacing(10)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}

fn terminal_help<'a>(control: Element<'a, Desktop>, help: &'static str) -> Element<'a, Desktop> {
    tooltip(control, text(help).size(13), tooltip::Position::Bottom)
        .hide_on_content_overlay(true)
        .style(container::rounded_box)
        .into()
}

fn font_settings_page(dialog: &Dialog, ui_scale: f32, primer_light: bool) -> Element<'_, Desktop> {
    let id = dialog.id;
    let preferences = &dialog.draft.preferences;
    let family = preferences
        .terminal_font_family
        .as_deref()
        .unwrap_or(MONOSPACED);
    let font = installed_font(family);
    let size = preferences.terminal_font;
    let formatted_size = size.to_string();
    let ui_font = dialog_design::ui_font(iced::font::Weight::Normal);
    let label_width = ["Font Family:", "Font Size:", "Preview:"]
        .map(|label| dialog_design::label_width(label, ui_font))
        .into_iter()
        .fold(0.0, f32::max)
        .ceil()
        * ui_scale;
    let label = |value| {
        text(value)
            .font(ui_font)
            .size(13)
            .width(label_width)
            .wrapping(text::Wrapping::None)
    };
    column![
        highlight_setting(
            dialog,
            Setting::FontFamily,
            container(
                row![
                    label("Font Family:"),
                    pick_list(
                        installed_families(),
                        Some(family.to_owned()),
                        move |value| { Desktop::Settings(Message::FontFamily(id, value)) }
                    )
                    .keyboard_navigation(dialog.control_id(Setting::FontFamily, true))
                    .width(200.0 * ui_scale)
                    .text_size(13)
                    .font(ui_font)
                    .padding([if primer_light { 7 } else { 5 }, 8])
                    .style(frame::select),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
            )
            .padding([0, 1])
            .width(Length::Fill),
        ),
        font.is_none()
            .then(|| text("The selected font is unavailable. Using Monospaced.").size(13)),
        highlight_setting(
            dialog,
            Setting::FontSize,
            container(
                row![
                    label("Font Size:"),
                    dialog_design::number_input(
                        dialog.reveal_input(
                            Setting::FontSize,
                            true,
                            text_input(
                                "8–72",
                                dialog.font_size_input.as_deref().unwrap_or(&formatted_size)
                            )
                            .font(ui_font)
                            .on_input(move |value| Desktop::Settings(Message::FontSizeInput(
                                id, value
                            ))),
                        ),
                        &formatted_size,
                        i64::from(profile::MIN_TERMINAL_FONT)
                            ..=i64::from(profile::MAX_TERMINAL_FONT),
                        1,
                        Some(move |value: String| Desktop::Settings(Message::FontSize(
                            id,
                            value.parse().unwrap_or(size)
                        ))),
                        54.0 * ui_scale,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
            )
            .padding([0, 1])
            .width(Length::Fill),
        ),
        dialog
            .font_size_input
            .as_ref()
            .map(|_| text("Enter a font size between 8 and 72.")
                .size(13)
                .style(text::danger)),
        row![
            label("Preview:"),
            container(super::ui_font_scale::unscaled(
                text("AaBbCcDdEe 0123456789")
                    .font(font.unwrap_or(iced::Font::MONOSPACE))
                    .size(f32::from(size))
                    .color(Color::WHITE)
                    .into()
            ))
            .padding(10)
            .style(|_| container::Style::default().background(Color::from_rgb8(30, 30, 30))),
        ]
        .padding([0, 1])
        .spacing(10)
        .align_y(Alignment::Center),
        preferences
            .themes
            .apply_font
            .then(|| text("The selected theme can override font family and size.").size(13)),
    ]
    .spacing(9)
    .into()
}

fn probe_sandbox_availability() -> String {
    let local = kortty_pty::local_sandbox_backend().map_err(|error| error.to_string());
    let ssh = crate::ssh_worker::sandbox_availability();
    let status = |result: &Result<&str, String>| match result {
        Ok(backend) => format!("available ({backend})"),
        Err(reason) => format!("unavailable ({reason})"),
    };
    format!(
        "Local shell sandbox: {}\nSSH sandbox: {}",
        status(&local),
        status(ssh)
    )
}

fn highlighted<'a>(
    dialog: &Dialog,
    setting: Setting,
    content: impl Into<Element<'a, Desktop>>,
) -> Element<'a, Desktop> {
    // Both pages contain long runs of individually highlighted rows.
    // Keep their vertical insets small while retaining the search highlight.
    let padding = if matches!(dialog.section, Section::Terminal | Section::SnippetEditor) {
        [2, 4]
    } else {
        [4, 4]
    };
    highlight_setting(
        dialog,
        setting,
        container(content).width(Length::Fill).padding(padding),
    )
    .into()
}

fn highlight_setting<'a>(
    dialog: &Dialog,
    setting: Setting,
    row: widget::Container<'a, Desktop>,
) -> widget::Container<'a, Desktop> {
    if dialog.revealed == Some(setting) {
        row.id(dialog.revealed_row.clone())
            .style(frame::revealed_setting)
    } else {
        row.style(container::transparent)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct RestoreChoice(RestoreMode);

impl fmt::Display for RestoreChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.0 {
            RestoreMode::Ask => "Offer to restore the previous session",
            RestoreMode::Auto => "Restore the previous session automatically",
            RestoreMode::Off => "Do nothing",
        })
    }
}

fn search_targets(
    query: &str,
    available: impl Fn(Setting) -> bool,
) -> std::vec::IntoIter<SearchTarget> {
    let available = &available;
    crate::settings_search::rank(
        query,
        Section::ALL
            .into_iter()
            .flat_map(|section| {
                std::iter::once(SearchTarget::Page(section)).chain(
                    Setting::ALL
                        .iter()
                        .copied()
                        .filter(move |setting| setting.section() == section && available(*setting))
                        .map(SearchTarget::Setting),
                )
            })
            .map(SearchTarget::candidate),
    )
}

#[cfg(test)]
fn search_matches(query: &str) -> impl Iterator<Item = Setting> {
    search_targets(query, |_| true).filter_map(|target| match target {
        SearchTarget::Setting(setting) => Some(setting),
        SearchTarget::Page(_) => None,
    })
}

fn save_preferences(preferences: &WindowSettings) -> std::io::Result<()> {
    profile::window_settings_path().and_then(|path| preferences.save(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_snippet_defaults_rebase_an_untouched_settings_dialog() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        workspace.settings.rebase_snippet_defaults(
            super::super::ai_general_defaults::SnippetValues {
                instructions: true,
                alternatives: 8,
            },
        );
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.draft.preferences.snippet_alternative_count, Some(8));
        assert_eq!(
            dialog.initial.preferences.snippet_alternative_count,
            Some(8)
        );
        assert!(
            dialog
                .draft
                .preferences
                .snippet_ai_additional_instructions()
        );
    }

    #[test]
    fn shared_snippet_defaults_reject_stale_settings_edits() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::SnippetAlternativeCount(id, 6));
        workspace.window_settings.snippet_alternative_count = Some(8);
        workspace.settings.rebase_snippet_defaults(
            super::super::ai_general_defaults::SnippetValues {
                instructions: false,
                alternatives: 8,
            },
        );
        let _ = workspace.save_settings_to(id, |_| panic!("stale defaults reached persistence"));
        assert!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .problem
                .as_ref()
                .unwrap()
                .contains("changed in AI Manager")
        );
        assert_eq!(workspace.window_settings.snippet_alternative_count, Some(8));
    }

    #[test]
    fn settings_keep_their_owner_and_route_close_requests_until_dismissed() {
        use super::super::chrome::Action;
        use iced::futures::{StreamExt, executor::block_on};
        use iced_runtime::{Action as RuntimeAction, task, window::Action as WindowAction};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let (other, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::Open(owner));
        let dialog = workspace.settings.for_owner(owner).unwrap();
        #[cfg(target_os = "windows")]
        let _ = workspace.finish_owned_dialog_open(dialog, owner, None);
        let _ = workspace.update_settings(Message::OpenAt(other, Section::Appearance));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().section,
            Section::Appearance
        );
        assert!(matches!(
            workspace.owner_dialog(owner),
            Some((id, Desktop::Settings(Message::Focus(target)))) if id == dialog && target == dialog
        ));
        assert!(workspace.owner_dialog(other).is_none());
        assert!(!workspace.chrome_enabled(owner, Action::QuickConnect));
        assert!(workspace.chrome_enabled(other, Action::QuickConnect));

        let close_owner = workspace.update(Desktop::Window(owner, window::Event::CloseRequested));
        let mut actions = task::into_stream(close_owner).unwrap();
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::GainFocus(id))) if id == dialog
        ));
        assert!(workspace.windows.contains_key(&owner));

        let close = workspace.update_settings(Message::Cancel(dialog));
        let mut actions = task::into_stream(close).unwrap();
        #[cfg(target_os = "windows")]
        {
            assert!(matches!(
                block_on(actions.next()),
                Some(RuntimeAction::Window(WindowAction::Run(id, _))) if id == dialog
            ));
        }
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::Close(id))) if id == dialog
        ));
        assert!(matches!(
            block_on(actions.next()),
            Some(RuntimeAction::Window(WindowAction::GainFocus(id))) if id == owner
        ));
        assert!(workspace.owner_dialog(owner).is_none());
        assert!(workspace.chrome_enabled(owner, Action::QuickConnect));
    }

    #[test]
    fn app_design_save_is_atomic_and_keeps_terminal_and_editor_colors() {
        use super::super::chat_appearance::Profile;
        use super::super::chrome::{Action, Message as ChromeMessage};
        use crate::terminal_theme::{Id, Preset};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let (other, _) = workspace.open_window(false);
        workspace
            .window_settings
            .themes
            .select(Some(Id::BuiltIn(Preset::Dark)));
        let terminal = workspace.window_settings.terminal_appearance();
        let editor = workspace.editor_content_theme();
        let original = workspace.window_theme(owner);
        let original_chat = workspace.chat_palette();
        let _ = workspace.update_chrome(ChromeMessage::Invoke(owner, Action::AppearanceSettings));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Appearance);
        let id = dialog.id;
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.update_settings(Message::Design(id, Design::AmberCrt));
        let _ = workspace.update_settings(Message::ChatColorProfile(id, Profile::Ocean));
        let _ =
            workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write failure")));
        assert_eq!(workspace.window_theme(owner), original);
        assert_eq!(workspace.window_theme(other), original);
        assert_eq!(workspace.chat_palette(), original_chat);
        assert!(workspace.settings.0.as_ref().unwrap().problem.is_some());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.appearance.design(),
            Design::Normal
        );
        assert_eq!(
            workspace.window_settings.appearance.chat_color_profile,
            None
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Appearance));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let design = Design::AtlantaFxPrimerLight;
        let _ = workspace.update_settings(Message::Design(id, design));
        let _ = workspace.update_settings(Message::DesignAnimations(id, false));
        let _ = workspace.update_settings(Message::ChatColorProfile(id, Profile::Paper));
        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let folder = std::env::temp_dir().join(format!(
            "kortty-appearance-{:016x}",
            u64::from_ne_bytes(random)
        ));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let restored: WindowSettings =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(restored.appearance.design(), design);
        assert!(!restored.appearance.animations());
        assert_eq!(restored.appearance.chat_color_profile, Some(Profile::Paper));
        assert_eq!(
            workspace.chat_palette(),
            Profile::Paper.palette(&restored.themes)
        );
        assert_eq!(workspace.window_settings, restored);
        let palette = design.palette().unwrap();
        for window in [owner, other] {
            let theme = workspace.window_theme(window).palette();
            assert_eq!(theme.background, palette.background.color());
            assert_eq!(theme.primary, palette.accent.color());
        }
        assert_eq!(workspace.window_settings.terminal_appearance(), terminal);
        assert_eq!(workspace.editor_content_theme(), editor);
    }

    #[test]
    fn ui_font_scale_settings_preserve_the_manual_draft_and_persist_only_on_save() {
        use crate::settings_search::test_input;
        use iced_runtime::{UserInterface, user_interface::Cache};

        let mut workspace = Workspace {
            ui_display_size: Some(Size::new(3840.0, 2160.0)),
            ..Workspace::default()
        };
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Appearance));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::Search(id, "UI font size".into()));
        let focus = workspace.update_settings(Message::SearchChoose(id));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let step = {
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(620.0, 450.0),
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, focus);
            let [step] = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::ArrowUp),
                None,
            )
            .try_into()
            .expect("the focused spinner should emit a single step");
            step
        };
        assert!(
            matches!(step, Desktop::Settings(Message::UiFontScaleStep(target, true)) if target == id)
        );
        let _ = workspace.update(step);
        let _ = workspace.update_settings(Message::UiFontScaleAuto(id, true));
        let _ = workspace.update_settings(Message::UiFontScaleStep(id, true));
        let preferences = workspace
            .settings
            .0
            .as_ref()
            .unwrap()
            .draft
            .preferences
            .appearance;
        assert_eq!(preferences.ui_font_scale_percent, Some(105));
        assert_eq!(
            super::super::ui_font_scale::effective(preferences, workspace.ui_display_size),
            125
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.appearance.ui_font_scale_percent,
            None
        );
        assert_eq!(
            workspace.window_settings.appearance.ui_font_scale_auto,
            None
        );

        let _ = workspace.open_settings(owner, Some(Section::Font));
        let id = workspace.settings.for_owner(owner).unwrap();
        for (query, setting) in [
            ("UI font size", Setting::UiFontScale),
            ("Match display resolution", Setting::UiFontScaleAuto),
        ] {
            let _ = workspace.update_settings(Message::Search(id, query.into()));
            let _ = workspace.update_settings(Message::SearchChoose(id));
            assert_eq!(
                workspace.settings.0.as_ref().unwrap().revealed,
                Some(setting)
            );
        }
        let _ = workspace.update_settings(Message::UiFontScaleStep(id, false));
        let _ = workspace.update_settings(Message::UiFontScaleAuto(id, true));
        let _ = workspace.save_settings_to(id, |settings| {
            let encoded = serde_json::to_vec(settings)?;
            let restored: WindowSettings = serde_json::from_slice(&encoded)?;
            assert_eq!(restored.appearance.ui_font_scale_percent, Some(95));
            assert_eq!(restored.appearance.ui_font_scale_auto, Some(true));
            Ok(())
        });
        assert_eq!(
            workspace.window_settings.appearance.ui_font_scale_percent,
            Some(95)
        );
        assert_eq!(
            workspace.window_settings.appearance.ui_font_scale_auto,
            Some(true)
        );
    }

    #[test]
    fn java_theme_import_is_reviewed_and_only_saved_through_settings() {
        use iced::futures::{StreamExt, executor::block_on};
        use iced_runtime::{Action, task};
        use theme_settings::{Edit, exchange};

        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("themes.xml");
        let settings_path = profile.0.join("window-settings.json");
        std::fs::write(
            &path,
            r#"<themes><theme id="test-appearance"><name>Portable colors</name></theme></themes>"#,
        )
        .unwrap();
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        for save in [false, true] {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Themes));
            let id = workspace.settings.for_owner(owner).unwrap();
            let send = |workspace: &mut Workspace, action| {
                workspace.update_settings(Message::Theme(id, Edit::Java(action)))
            };
            let _ = send(
                &mut workspace,
                exchange::Action::Open(exchange::Mode::Import),
            );
            let _ = send(
                &mut workspace,
                exchange::Action::Path(path.to_str().unwrap().to_owned()),
            );
            let work = send(&mut workspace, exchange::Action::Run);
            let mut events = task::into_stream(work).unwrap();
            let Some(Action::Output(Desktop::Settings(finished))) = block_on(events.next()) else {
                panic!("expected the import result");
            };
            let _ = workspace.update_settings(finished);
            let draft = &workspace.settings.0.as_ref().unwrap().draft.preferences;
            assert!(draft.themes.find_java("test-appearance").is_none());
            let _ = send(&mut workspace, exchange::Action::Apply);
            let draft = &workspace.settings.0.as_ref().unwrap().draft.preferences;
            assert_eq!(
                draft.themes.find_java("test-appearance").unwrap().name,
                "Portable colors"
            );
            assert!(
                workspace
                    .window_settings
                    .themes
                    .find_java("test-appearance")
                    .is_none()
            );
            if save {
                let _ =
                    workspace.save_settings_to(id, |preferences| preferences.save(&settings_path));
            } else {
                let _ = workspace.update_settings(Message::Cancel(id));
                assert!(!settings_path.exists());
            }
        }
        let saved: WindowSettings =
            serde_json::from_slice(&std::fs::read(settings_path).unwrap()).unwrap();
        assert_eq!(
            saved.themes.find_java("test-appearance").unwrap().name,
            "Portable colors"
        );
    }

    #[test]
    fn theme_editor_validates_drafts_and_save_updates_application_palette() {
        use crate::connection_window::color_picker::{Edit as PaletteEdit, Target, ThemeColor};
        use crate::connection_window::custom_color::{Change, Event};
        use crate::terminal_theme::{Rgb, Scheme};
        use theme_settings::{Edit as ThemeEdit, form_window::Action};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        assert_eq!(workspace.window_theme(owner), iced::Theme::Dark);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Themes));
        let id = workspace.settings.0.as_ref().unwrap().id;
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.update_settings(Message::Theme(id, ThemeEdit::New));
        let child = workspace.theme_form_for(id).unwrap();
        assert_eq!(workspace.placed_dialog_owner(child), Some(id));
        assert_eq!(workspace.settings.title(child), Some("New Theme"));
        let edit = |workspace: &mut Workspace, edit| {
            workspace.update_settings(Message::ThemeForm(child, Action::Edit(edit)))
        };
        let _ = edit(&mut workspace, ThemeEdit::Name("My theme".into()));
        let _ = edit(&mut workspace, ThemeEdit::FontSize("invalid".into()));
        let _ = edit(&mut workspace, ThemeEdit::Apply);
        let _ = workspace.save_settings_to(id, |_| panic!("an invalid theme reached persistence"));
        assert!(workspace.settings.title(child).is_some());
        assert!(workspace.window_settings.themes.appearance().is_none());
        let _ = edit(&mut workspace, ThemeEdit::FontSize("16".into()));
        let palette = |workspace: &mut Workspace, edit| {
            workspace.update_settings(Message::ThemeForm(child, Action::Palette(edit)))
        };
        let background = Target::Theme(ThemeColor::Background);
        for keep in [false, true] {
            let _ = palette(&mut workspace, PaletteEdit::Open(background, None));
            let _ = palette(&mut workspace, PaletteEdit::Custom);
            let custom = workspace.settings_color_for(child).unwrap();
            assert_eq!(workspace.placed_dialog_owner(custom), Some(child));
            let _ = workspace.update_settings(Message::CustomColor(
                custom,
                Event::Change(Change::Hex("#F5F6F7".into())),
            ));
            let _ = workspace.update_settings(Message::Cancel(child));
            assert_eq!(workspace.settings_color_for(child), Some(custom));
            let _ = workspace.update_settings(Message::CustomColor(
                custom,
                if keep {
                    Event::Apply { remember: true }
                } else {
                    Event::Cancel
                },
            ));
            let dialog = workspace.settings.0.as_ref().unwrap();
            assert_eq!(
                dialog.themes.form_color(ThemeColor::Background),
                Some(if keep {
                    Rgb::from_hex(0xF5F6F7)
                } else {
                    Scheme::default().background
                })
            );
            assert_eq!(workspace.settings_color_for(child), None);
        }
        for (channel, rgb) in [
            (ThemeColor::Text, 0x202122),
            (ThemeColor::AgentAccent, 0xAA88CC),
        ] {
            let _ = palette(
                &mut workspace,
                PaletteEdit::Open(Target::Theme(channel), None),
            );
            let _ = palette(
                &mut workspace,
                PaletteEdit::Select(Some(Rgb::from_hex(rgb))),
            );
        }
        let _ = palette(
            &mut workspace,
            PaletteEdit::Open(Target::Theme(ThemeColor::AgentAccent), None),
        );
        let _ = palette(&mut workspace, PaletteEdit::Select(None));
        let _ = edit(&mut workspace, ThemeEdit::Apply);
        assert!(workspace.settings.title(child).is_none());
        let _ = workspace.update_settings(Message::Theme(id, ThemeEdit::ApplyFont(true)));
        assert!(workspace.window_settings.themes.appearance().is_none());

        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let folder =
            std::env::temp_dir().join(format!("kortty-themes-{:016x}", u64::from_ne_bytes(random)));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let persisted: WindowSettings =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        let scheme = Scheme {
            foreground: Rgb::from_hex(0x202122),
            background: Rgb::from_hex(0xF5F6F7),
            font_size: 16,
            ..Scheme::default()
        };
        assert_eq!(persisted.themes.appearance(), Some(scheme));
        assert_eq!(
            persisted
                .themes
                .agent_panel_colors(persisted.themes.selected().unwrap())
                .unwrap_or_default()[4],
            None
        );
        assert!(persisted.themes.apply_font);
        let palette = workspace.window_theme(owner).palette();
        assert_eq!(palette.background, scheme.background.color());
        assert_eq!(palette.text, scheme.foreground.color());
        assert!(workspace.settings.title(id).is_none());

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Themes));
        let next = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Theme(next, ThemeEdit::Delete));
        let _ = workspace.update_settings(Message::Theme(next, ThemeEdit::ConfirmDelete));
        let _ = workspace.update_settings(Message::Cancel(next));
        assert_eq!(workspace.window_settings.themes, persisted.themes);
    }

    #[test]
    fn colors_validate_and_commit_profile_overrides_and_palette_in_one_save() {
        use crate::connection_window::color_picker::AnsiSlot;
        use crate::terminal_theme::{Id, Preset, Rgb};
        use color_settings::{Channel, Edit};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Colors));
        let id = workspace.settings.0.as_ref().unwrap().id;
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.update_settings(Message::Color(
            id,
            Edit::Rgb(Channel::Foreground, "invalid".into()),
        ));
        let _ = workspace.update_settings(Message::Section(id, Section::Editor));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid Colors reached persistence"));
        assert!(workspace.window_settings.colors.is_default());
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.problem.is_some());
        assert_eq!(dialog.revealed, Some(Setting::Colors));

        let profile = Id::BuiltIn(Preset::Dark);
        let bright_red = Channel::Ansi(AnsiSlot::new(9).unwrap());
        for edit in [
            Edit::Rgb(Channel::Foreground, "#102030".into()),
            Edit::Rgb(Channel::Selection, "#4080C0".into()),
            Edit::Rgb(bright_red, "#65AC32".into()),
            Edit::CursorBlink(false),
            Edit::Profile(Some(profile)),
            Edit::EnableSgr(false),
            Edit::Rgb(bright_red, "#123456".into()),
        ] {
            let _ = workspace.update_settings(Message::Color(id, edit));
        }
        let _ =
            workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write failure")));
        assert!(workspace.window_settings.colors.is_default());
        assert!(workspace.window_settings.themes.selected().is_none());

        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let folder =
            std::env::temp_dir().join(format!("kortty-colors-{:016x}", u64::from_ne_bytes(random)));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let mut restored: WindowSettings =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(restored, workspace.window_settings);
        assert_eq!(restored.themes.selected(), Some(profile));
        let selected = restored.terminal_appearance();
        assert_eq!(
            selected.foreground,
            restored.themes.appearance().unwrap().foreground
        );
        assert_eq!(selected.selection, Some(Rgb::from_hex(0x4080C0)));
        assert_eq!(selected.palette.rgb(9), [0x65, 0xAC, 0x32]);
        assert!(!selected.cursor_blink && !selected.sgr_enabled);
        restored.themes.select(None);
        assert_eq!(
            restored.terminal_appearance().foreground,
            Rgb::from_hex(0x102030)
        );
        assert!(!restored.terminal_appearance().cursor_blink);
    }

    #[test]
    fn search_requires_two_characters_and_matches_words_across_sections_and_labels() {
        assert_eq!(search_matches("o").count(), 0);
        assert_eq!(
            search_matches("WÍNDOW restORE").collect::<Vec<_>>(),
            [
                Setting::Restore,
                Setting::RestoreOutputLines,
                Setting::ImportedSessionRestore,
                Setting::RestoreOutput
            ]
        );
        assert_eq!(
            search_matches("osc 133").collect::<Vec<_>>(),
            [Setting::CommandMarks]
        );
        assert_eq!(
            search_matches("file paths in terminal text").collect::<Vec<_>>(),
            [Setting::TerminalLinkDetection]
        );
        assert_eq!(
            search_matches("sftp dock").collect::<Vec<_>>(),
            [Setting::RemoteSidebar]
        );
        assert_eq!(
            search_matches("window opacity").collect::<Vec<_>>(),
            [Setting::Transparency]
        );
        assert_eq!(
            search_matches("toolbar icon size").collect::<Vec<_>>(),
            [Setting::ToolbarIconSize]
        );
        assert_eq!(
            search_matches("tool windows as tabs").collect::<Vec<_>>(),
            [Setting::ToolWindowTabs]
        );
        assert_eq!(search_matches("window clipboard").count(), 0);
        assert_eq!(
            search_matches("connection color border").collect::<Vec<_>>(),
            [Setting::ConnectionColorBorder]
        );
        assert_eq!(
            search_matches("split pane focus ring").collect::<Vec<_>>(),
            [Setting::SplitPaneFocusRing]
        );
        assert_eq!(
            search_matches("font zoom").collect::<Vec<_>>(),
            [Setting::SnippetFontSize, Setting::FontSize]
        );
        assert_eq!(
            search_matches("font face").collect::<Vec<_>>(),
            [Setting::SnippetFontFamily, Setting::FontFamily]
        );
        assert_eq!(
            search_matches("terminal bracketed").collect::<Vec<_>>(),
            [Setting::PasteWarning]
        );
        assert_eq!(
            search_matches("scrollback compress").collect::<Vec<_>>(),
            [Setting::ScrollbackCompression]
        );
        assert_eq!(
            search_matches("paste threshold").collect::<Vec<_>>(),
            [Setting::LargePasteWarning]
        );
    }

    #[test]
    fn editor_cursor_settings_apply_only_after_valid_save() {
        use crate::editor_window::caret::{Preferences, Shape};
        use crate::terminal_theme::Rgb;
        use editor_settings::Edit;

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let inherited = workspace.window_settings.editor_appearance();
        assert_eq!(
            workspace.window_settings.editor_caret,
            Preferences::default()
        );

        let _ = workspace.update_settings(Message::Open(owner));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::Search(id, "editor cursor style".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().section,
            Section::Editor
        );
        let _ = workspace.update_settings(Message::EditorCaret(id, Edit::Color("bad".into())));
        let _ =
            workspace.save_settings_to(id, |_| panic!("invalid cursor color reached persistence"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::EditorCursorColor)
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.editor_caret,
            Preferences::default()
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Editor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::EditorCaret(id, Edit::Shape(Shape::Underscore)));
        let _ = workspace.update_settings(Message::EditorCaret(id, Edit::Color("#12A0BC".into())));
        assert_eq!(
            workspace.window_settings.editor_caret,
            Preferences::default()
        );
        let mut saved = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let restored: WindowSettings = serde_json::from_slice(&saved).unwrap();
        assert_eq!(workspace.window_settings, restored);
        assert_eq!(
            restored.editor_caret,
            Preferences {
                shape: Shape::Underscore,
                color: Rgb::from_hex(0x12a0bc),
            }
        );
        assert_eq!(restored.editor_appearance(), inherited);
        assert!(workspace.settings.for_owner(owner).is_none());
    }

    #[test]
    fn snippet_completion_shortcut_is_recorded_in_the_draft_and_persisted_on_save() {
        use iced::advanced::clipboard;
        use iced::keyboard::{self, Location, key};
        use iced::{Event, Font, Renderer, event, mouse};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::RecordSnippetCompletionShortcut(id));
        let _ = workspace.update_settings(Message::SnippetCompletionKey(
            id,
            Key::Named(Named::Shift),
            Modifiers::SHIFT,
        ));
        let _ = workspace.update_settings(Message::SnippetCompletionKey(
            id,
            Key::Named(Named::Escape),
            Modifiers::empty(),
        ));
        assert!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .snippet_completion_shortcut
                .is_none()
        );
        let _ = workspace.update_settings(Message::RecordSnippetCompletionShortcut(id));
        let key = Key::Character("k".into());
        let modifiers = Modifiers::COMMAND | Modifiers::ALT;
        let messages = {
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(800.0, 550.0),
                Cache::default(),
                &mut renderer,
            );
            let mut messages = Vec::new();
            let (_, statuses) = interface.update(
                &[Event::Keyboard(keyboard::Event::KeyPressed {
                    modified_key: key.clone(),
                    key: key.clone(),
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers,
                    text: None,
                    repeat: false,
                })],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            assert_eq!(statuses, [event::Status::Captured]);
            messages
        };
        assert!(
            matches!(messages.as_slice(), [Desktop::Settings(Message::SnippetCompletionKey(target, _, _))] if *target == id)
        );
        for message in messages {
            let _ = workspace.update(message);
        }
        assert!(
            workspace
                .window_settings
                .snippet_completion_shortcut
                .is_none()
        );
        let mut saved = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let restored = WindowSettings::decode(&saved).unwrap();
        assert_eq!(workspace.window_settings, restored);
        assert!(
            restored
                .snippet_completion_shortcut
                .unwrap()
                .matches(&key, modifiers)
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::ResetSnippetCompletionShortcut(id));
        let _ = workspace.save_settings_to(id, |_| Ok(()));
        assert_eq!(
            workspace.window_settings.snippet_completion_shortcut,
            Some(Default::default())
        );
    }

    #[test]
    fn snippet_editor_appearance_inherits_and_only_applies_after_valid_save() {
        use crate::terminal_theme::Rgb;
        use snippet_editor_settings::{Color, Edit};

        let mut workspace = Workspace::default();
        workspace.window_settings.terminal_font = 22;
        workspace.window_settings.colors.foreground = Some(Rgb::from_hex(0xbbccdd));
        workspace.window_settings.colors.background = Some(Rgb::from_hex(0x112233));
        let terminal = workspace.window_settings.terminal_appearance();
        let file_editor = workspace.window_settings.editor_appearance();
        let inherited = workspace.window_settings.snippet_editor_appearance();
        assert_eq!(file_editor, inherited);
        assert_eq!(inherited.size, 22);
        assert_eq!(inherited.foreground, terminal.foreground);
        assert_eq!(inherited.background, terminal.background);

        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::Open(owner));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::Search(id, "snippet foreground".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().section,
            Section::SnippetEditor
        );
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.update_settings(Message::SnippetAppearance(id, Edit::Size("73".into())));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid size reached persistence"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::SnippetFontSize)
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.snippet_editor_appearance(),
            inherited
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        for edit in [
            Edit::Family(Some(MONOSPACED.into())),
            Edit::Size("30".into()),
            Edit::LineNumbers(true),
            Edit::WordWrap(false),
            Edit::Color(Color::Foreground, "#AABBCC".into()),
            Edit::Color(Color::Background, "#223344".into()),
            Edit::Color(Color::Background, String::new()),
        ] {
            let _ = workspace.update_settings(Message::SnippetAppearance(id, edit));
        }
        let _ = workspace.update_settings(Message::SnippetAnalysisHistory(id, "8".into()));
        let _ = workspace.update_settings(Message::SnippetAnalysisContentLimit(id, "0".into()));
        assert_eq!(
            workspace.window_settings.snippet_analysis_history_limit,
            None
        );
        assert_eq!(
            workspace.window_settings.snippet_editor_appearance(),
            inherited
        );
        let mut saved = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let restored: WindowSettings = serde_json::from_slice(&saved).unwrap();
        assert_eq!(workspace.window_settings, restored);
        let actual = restored.snippet_editor_appearance();
        assert_eq!(
            restored.snippet_appearance.font_family.as_deref(),
            Some(MONOSPACED)
        );
        assert_eq!(actual.size, 30);
        assert_eq!(restored.snippet_appearance.line_numbers, Some(true));
        assert_eq!(restored.snippet_appearance.word_wrap, Some(false));
        assert_eq!(restored.snippet_analysis_history_limit, Some(8));
        assert_eq!(restored.snippet_analysis_content_limit, Some(0));
        assert_eq!(actual.foreground, Rgb::from_hex(0xaabbcc));
        assert_eq!(actual.background, terminal.background);
        assert_eq!(restored.editor_appearance(), file_editor);
        assert_eq!(restored.terminal_appearance(), terminal);
        assert_eq!(restored.terminal_font, 22);
        assert!(workspace.settings.for_owner(owner).is_none());
    }

    #[test]
    fn snippet_cursor_overrides_save_and_reset_independently() {
        use crate::editor_window::caret::{Preferences, Shape};
        use crate::terminal_theme::Rgb;
        use snippet_editor_settings::{Color, Edit};

        let mut workspace = Workspace {
            window_settings: serde_json::from_str(r#"{"snippet_appearance":{"font_size":20}}"#)
                .unwrap(),
            ..Workspace::default()
        };
        assert_eq!(workspace.window_settings.snippet_appearance.font_size, 20);
        let file_cursor = Preferences {
            shape: Shape::Underscore,
            color: Rgb::from_hex(0x123456),
        };
        workspace.window_settings.editor_caret = file_cursor;
        assert_eq!(
            workspace.window_settings.snippet_editor_caret(),
            file_cursor
        );

        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::Open(owner));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::Search(id, "snippet cursor style".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::SnippetCursorStyle)
        );
        let _ = workspace.update_settings(Message::SnippetAppearance(
            id,
            Edit::CursorStyle(Some(Shape::Line)),
        ));
        let _ = workspace.update_settings(Message::SnippetAppearance(
            id,
            Edit::Color(Color::Cursor, "invalid".into()),
        ));
        let _ =
            workspace.save_settings_to(id, |_| panic!("invalid cursor color reached persistence"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::SnippetCursorColor)
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.snippet_editor_caret(),
            file_cursor
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::SnippetAppearance(
            id,
            Edit::CursorStyle(Some(Shape::Line)),
        ));
        let mut saved = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let restored: WindowSettings = serde_json::from_slice(&saved).unwrap();
        assert_eq!(workspace.window_settings, restored);
        assert_eq!(restored.editor_caret, file_cursor);
        assert_eq!(
            restored.snippet_editor_caret(),
            Preferences {
                shape: Shape::Line,
                ..file_cursor
            }
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::SnippetEditor));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::SnippetAppearance(id, Edit::CursorStyle(None)));
        let _ = workspace.update_settings(Message::SnippetAppearance(
            id,
            Edit::Color(Color::Cursor, "#ABCDEF".into()),
        ));
        assert_eq!(workspace.window_settings, restored);
        let _ = workspace.save_settings_to(id, |settings| {
            saved = serde_json::to_vec(settings)?;
            Ok(())
        });
        let restored: WindowSettings = serde_json::from_slice(&saved).unwrap();
        assert_eq!(workspace.window_settings, restored);
        assert_eq!(restored.editor_caret, file_cursor);
        assert_eq!(
            restored.snippet_editor_caret(),
            Preferences {
                color: Rgb::from_hex(0xabcdef),
                ..file_cursor
            }
        );
    }

    #[test]
    fn settings_search_selects_the_active_result_and_clears_before_closing() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();

        let _ = workspace.update_settings(Message::Search(id, "quick select".into()));
        let _ = workspace.update_settings(Message::SearchStep(id, -1));
        assert_eq!(workspace.settings.0.as_ref().unwrap().search_selection, 0);
        let _ = workspace.update_settings(Message::SearchStep(id, 1));
        let _ = workspace.update_settings(Message::SearchStep(id, 1));
        assert_eq!(workspace.settings.0.as_ref().unwrap().search_selection, 1);
        let _ = workspace.update_settings(Message::SearchChoose(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Terminal);
        assert_eq!(dialog.revealed, Some(Setting::QuickSelectAlphabet));
        assert!(dialog.search.is_empty());

        let _ = workspace.update_settings(Message::Search(id, "z".into()));
        assert_eq!(workspace.settings.0.as_ref().unwrap().search_selection, 0);
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(workspace.settings.for_owner(owner), Some(id));
        let _ = workspace.update_settings(Message::Escape(id));
        assert!(workspace.settings.0.as_ref().unwrap().search.is_empty());
        let _ = workspace.update_settings(Message::Escape(id));
        assert!(workspace.settings.for_owner(owner).is_none());
    }

    #[test]
    fn settings_security_search_reveals_master_password_controls_and_respects_policy() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();

        let _ = workspace.update_settings(Message::Search(id, "change master password".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Security);
        assert_eq!(dialog.revealed, Some(Setting::ChangeMasterPassword));

        let _ = workspace.update_settings(Message::Search(
            id,
            "require master password at startup".into(),
        ));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::StartupMasterPassword)
        );

        let _ = workspace.update_settings(Message::Search(id, "automatic vault unlock".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::AutomaticVaultUnlock)
        );

        let edit = |enabled| Message::Startup(id, startup_settings::Edit::MasterPassword(enabled));
        let _ = workspace.update_settings(edit(true));
        assert!(!workspace.window_settings.startup.require_master_password);
        workspace.clipboard.policy.require_master_password = true;
        let _ = workspace.update_settings(edit(false));
        assert!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .startup
                .require_master_password
        );
        workspace.clipboard.policy.require_master_password = false;
        let _ = workspace.save_settings_to(id, |_| Ok(()));
        assert!(workspace.window_settings.startup.require_master_password);
    }

    #[test]
    fn temporary_ssh_key_preference_is_searchable_and_applies_on_save() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();

        assert!(
            !WindowSettings::decode(b"{}")
                .unwrap()
                .temporary_ssh_key_enabled
        );
        let _ = workspace.update_settings(Message::Search(id, "enable temporary ssh key".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Security);
        assert_eq!(dialog.revealed, Some(Setting::TemporarySshKey));

        let _ = workspace.update_settings(Message::TemporarySshKey(id, true));
        assert!(!workspace.window_settings.temporary_ssh_key_enabled);
        let mut snapshot = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            snapshot = serde_json::to_vec(settings)?;
            Ok(())
        });
        assert!(workspace.window_settings.temporary_ssh_key_enabled);
        assert!(
            WindowSettings::decode(&snapshot)
                .unwrap()
                .temporary_ssh_key_enabled
        );
    }

    #[test]
    fn default_isolation_is_searchable_saved_and_checked_against_current_policy() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();
        assert_eq!(
            WindowSettings::decode(b"{}")
                .unwrap()
                .default_session_isolation,
            None
        );

        let _ = workspace.update_settings(Message::Search(id, "default isolation".into()));
        let _ = workspace.update_settings(Message::SearchChoose(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Security);
        assert_eq!(dialog.revealed, Some(Setting::DefaultIsolation));

        let _ = workspace.update_settings(Message::DefaultIsolation(id, IsolationLevel::Process));
        assert_eq!(workspace.window_settings.default_session_isolation, None);
        let mut snapshot = Vec::new();
        let _ = workspace.save_settings_to(id, |settings| {
            snapshot = serde_json::to_vec(settings)?;
            Ok(())
        });
        assert_eq!(
            WindowSettings::decode(&snapshot)
                .unwrap()
                .default_session_isolation,
            Some(IsolationLevel::Process)
        );

        let _ = workspace.open_settings(owner, Some(Section::Security));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::DefaultIsolation(id, IsolationLevel::None));
        workspace.clipboard.policy.minimum_isolation = IsolationLevel::Process;
        let _ = workspace.save_settings_to(id, |_| Ok(()));
        assert_eq!(
            workspace.window_settings.default_session_isolation,
            Some(IsolationLevel::Process)
        );
    }

    #[test]
    fn sandbox_availability_reports_both_backends_to_its_settings_window() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Security));
        let id = workspace.settings.for_owner(owner).unwrap();
        let availability = probe_sandbox_availability();
        assert!(availability.starts_with("Local shell sandbox: "));
        assert!(availability.contains("\nSSH sandbox: "));
        let _ = workspace.update_settings(Message::SandboxAvailability(id, availability.clone()));
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .sandbox_availability
                .as_deref(),
            Some(availability.as_str())
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        let _ = workspace.open_settings(owner, Some(Section::Security));
        let _ = workspace.update_settings(Message::SandboxAvailability(id, availability));
        assert!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .sandbox_availability
                .is_none()
        );
    }

    #[test]
    fn java_security_preferences_remain_inactive_until_settings_are_saved() {
        let local = br#"{"default_session_isolation":"sandbox","temporary_ssh_key_enabled":true}"#;
        let imported = super::super::backup_data::portable_java_preferences(
            b"<globalSettings><connectionIsolationDefault>none</connectionIsolationDefault><temporarySshKeyEnabled>false</temporarySshKeyEnabled></globalSettings>",
            None,
        ).unwrap();
        assert_eq!(imported.security_proposals, 2);
        let merged = super::super::backup_data::merge_java_window_settings(
            Some(local),
            &imported.contents.unwrap(),
            &Default::default(),
        )
        .unwrap()
        .unwrap();
        let mut workspace = Workspace {
            window_settings: WindowSettings::decode(&merged).unwrap(),
            ..Workspace::default()
        };
        let proposed = workspace.window_settings.java_security;
        assert_eq!(proposed.default_isolation, Some(IsolationLevel::None));
        assert_eq!(proposed.temporary_ssh_keys, Some(false));

        workspace.clipboard.policy.minimum_isolation = IsolationLevel::Process;
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Security));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::DefaultIsolation(
            id,
            proposed.default_isolation.unwrap(),
        ));
        let _ = workspace.update_settings(Message::TemporarySshKey(
            id,
            proposed.temporary_ssh_keys.unwrap(),
        ));
        assert!(workspace.window_settings.temporary_ssh_key_enabled);
        assert_eq!(
            workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .default_session_isolation,
            Some(IsolationLevel::Sandbox)
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.temporary_ssh_key_enabled);

        workspace.clipboard.policy.minimum_isolation = IsolationLevel::None;
        let _ = workspace.open_settings(owner, Some(Section::Security));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ = workspace.update_settings(Message::DefaultIsolation(
            id,
            proposed.default_isolation.unwrap(),
        ));
        let _ = workspace.update_settings(Message::TemporarySshKey(
            id,
            proposed.temporary_ssh_keys.unwrap(),
        ));
        let _ = workspace.save_settings_to(id, |_| Ok(()));
        assert_eq!(
            workspace.window_settings.default_session_isolation,
            Some(IsolationLevel::None)
        );
        assert!(!workspace.window_settings.temporary_ssh_key_enabled);
    }

    #[test]
    fn settings_search_ranks_exact_page_and_opens_it_without_editing_the_draft() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();
        let preferences = workspace
            .settings
            .0
            .as_ref()
            .unwrap()
            .draft
            .preferences
            .clone();
        let _ = workspace.update_settings(Message::Search(id, "Fónt!".into()));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(
            dialog
                .search_results(false, &workspace.clipboard.policy)
                .next(),
            Some(SearchTarget::Page(Section::Font))
        );
        let _ = workspace.update_settings(Message::SearchChoose(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Font);
        assert_eq!(dialog.revealed, None);
        assert!(dialog.search.is_empty());
        assert_eq!(dialog.draft.preferences, preferences);
    }

    #[test]
    fn appearance_search_reveals_distinct_controls_without_editing_the_draft() {
        use iced::advanced::widget::Operation;
        use iced::{Font, Rectangle, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};

        struct FindHighlight<'a> {
            id: &'a widget::Id,
            bounds: Option<Rectangle>,
        }

        impl Operation for FindHighlight<'_> {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
                if id == Some(self.id) {
                    assert!(self.bounds.replace(bounds).is_none());
                }
            }
        }

        let measure = |query: &str, setting| {
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.open_settings(owner, Some(Section::Font));
            let id = workspace.settings.for_owner(owner).unwrap();
            let dialog = workspace.settings.0.as_ref().unwrap();
            assert_eq!(dialog.section, Section::Font);
            let appearance = dialog.draft.preferences.appearance;

            let _ = workspace.update_settings(Message::Search(id, query.into()));
            assert_eq!(
                workspace
                    .settings
                    .0
                    .as_ref()
                    .unwrap()
                    .search_results(false, &workspace.clipboard.policy)
                    .next(),
                Some(SearchTarget::Setting(setting)),
            );
            let _ = workspace.update_settings(Message::SearchChoose(id));

            let dialog = workspace.settings.0.as_ref().unwrap();
            assert_eq!(dialog.section, Section::Appearance);
            assert_eq!(dialog.revealed, Some(setting));
            assert!(dialog.search.is_empty());
            assert_eq!(dialog.draft.preferences.appearance, appearance);
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(620.0, 300.0),
                Cache::default(),
                &mut renderer,
            );
            let mut highlight = FindHighlight {
                id: &dialog.revealed_row,
                bounds: None,
            };
            interface.operate(&renderer, &mut highlight);
            highlight
                .bounds
                .expect("the selected control has a highlight")
        };

        let picker = measure("App Design", Setting::AppDesign);
        let previous = measure("previous app design", Setting::PreviousAppDesign);
        let next = measure("Next design", Setting::NextAppDesign);
        let animations = measure("reduced motion", Setting::DesignAnimations);
        let chat_color = measure("chat color profile", Setting::ChatColorProfile);
        assert!(picker.x + picker.width <= previous.x);
        assert!(previous.x + previous.width <= next.x);
        assert!(picker.y + picker.height < animations.y);
        assert!(animations.y + animations.height < chat_color.y);
    }

    #[test]
    fn settings_escape_cancels_focused_theme_and_parent_fields_separately() {
        use iced::advanced::{clipboard, widget::operation::focusable};
        use iced::keyboard::{self, Location, key};
        use iced::{Event, Font, Renderer, event, mouse};
        use iced_runtime::{UserInterface, user_interface::Cache};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Font));
        let id = workspace.settings.for_owner(owner).unwrap();
        let original_font_size = workspace.window_settings.terminal_font;
        let edited_font_size = if original_font_size == 24 { 25 } else { 24 };
        let _ = workspace.update_settings(Message::FontSize(id, edited_font_size));
        let _ = workspace.update_settings(Message::Section(id, Section::Themes));
        let _ = workspace.update_settings(Message::Theme(id, theme_settings::Edit::New));
        let theme = workspace.theme_form_for(id).unwrap();

        let type_and_escape = |workspace: &mut Workspace, window| {
            let dialog = workspace.settings.0.as_mut().unwrap();
            let target = if window == theme {
                dialog.theme_window.as_ref().unwrap().name.clone()
            } else {
                dialog.revealed = Some(Setting::FontSize);
                dialog.revealed_input.clone()
            };
            let key_press = |key: Key, text: Option<&str>| {
                Event::Keyboard(keyboard::Event::KeyPressed {
                    modified_key: key.clone(),
                    key,
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers: Modifiers::empty(),
                    text: text.map(Into::into),
                    repeat: false,
                })
            };
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let mut interface = UserInterface::build(
                workspace.settings_view(window).unwrap(),
                Size::new(800.0, 550.0),
                Cache::default(),
                &mut renderer,
            );
            interface.operate(&renderer, &mut focusable::focus(target));
            let mut messages = Vec::new();
            let (_, statuses) = interface.update(
                &[
                    key_press(Key::Character("x".into()), Some("x")),
                    key_press(Key::Named(Named::Escape), None),
                ],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            assert_eq!(statuses, [event::Status::Captured; 2]);
            messages
        };

        let messages = type_and_escape(&mut workspace, theme);
        assert!(matches!(messages.as_slice(),
                [Desktop::Settings(Message::ThemeForm(field, theme_settings::form_window::Action::Edit(theme_settings::Edit::Name(name)))),
                    Desktop::Settings(Message::ThemeForm(escape, theme_settings::form_window::Action::Edit(theme_settings::Edit::Cancel)))]
                if *field == theme && *escape == theme && name == "x"));
        for message in messages {
            let _ = workspace.update(message);
        }
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(!dialog.themes.editing());
        assert_eq!(dialog.draft.preferences.terminal_font, edited_font_size);

        let _ = workspace.update_settings(Message::Section(id, Section::Font));
        let messages = type_and_escape(&mut workspace, id);
        assert!(matches!(messages.as_slice(),
                [Desktop::Settings(Message::FontSizeInput(font, _)),
                    Desktop::Settings(Message::Escape(escape))]
                if *font == id && *escape == id));
        for message in messages {
            let _ = workspace.update(message);
        }
        assert!(workspace.settings.for_owner(owner).is_none());
        assert_eq!(workspace.window_settings.terminal_font, original_font_size);
    }

    #[test]
    fn settings_find_shortcut_replaces_query_from_search_and_setting_fields() {
        use iced::advanced::{clipboard, widget::operation::focusable};
        use iced::keyboard::{self, Location, key};
        use iced::{Event, Font, Renderer, event, mouse};
        use iced_runtime::{UserInterface, user_interface::Cache};

        use crate::settings_search::test_input;

        for from_setting in [false, true] {
            let mut workspace = Workspace::default();
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.open_settings(owner, Some(Section::Font));
            let id = workspace.settings.for_owner(owner).unwrap();
            let _ = workspace.update_settings(Message::Search(id, "terminal font size".into()));
            let focus = if from_setting {
                workspace.update_settings(Message::SearchChoose(id))
            } else {
                workspace.focus_settings_search(id).unwrap()
            };
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let bounds = Size::new(800.0, 600.0);
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                bounds,
                Cache::default(),
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, focus);
            if !from_setting {
                interface.operate(
                    &renderer,
                    &mut focusable::focus(
                        workspace.settings.0.as_ref().unwrap().search_input.clone(),
                    ),
                );
            }
            let mut messages = Vec::new();
            let (_, statuses) = interface.update(
                &[Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Character("f".into()),
                    modified_key: Key::Character("f".into()),
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers: Modifiers::COMMAND,
                    text: Some("f".into()),
                    repeat: false,
                })],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            assert_eq!(statuses, [event::Status::Captured]);
            assert!(matches!(messages.as_slice(),
                [Desktop::Settings(Message::SearchFocus(target))] if *target == id));
            let cache = interface.into_cache();
            let focus = workspace.update(messages.pop().unwrap());
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                bounds,
                cache,
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, focus);
            let messages = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Character("b".into()),
                Some("b"),
            );
            assert!(matches!(messages.as_slice(),
                [Desktop::Settings(Message::Search(target, query))] if *target == id && query == "b"));
        }
    }

    #[test]
    fn settings_search_enter_focuses_an_editable_result_and_keeps_search_for_disabled_fields() {
        use iced::advanced::widget::operation::focusable;
        use iced::{Font, Renderer};
        use iced_runtime::{UserInterface, user_interface::Cache};

        use crate::settings_search::test_input;

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.for_owner(owner).unwrap();
        let _ =
            workspace.update_settings(Message::Startup(id, startup_settings::Edit::Fixed(false)));
        let search = workspace.settings.0.as_ref().unwrap().search_input.clone();
        let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let bounds = Size::new(800.0, 360.0);

        for (query, setting) in [
            ("terminal font size", Setting::FontSize),
            ("fixed window width", Setting::FixedWidth),
        ] {
            let _ = workspace.update_settings(Message::Search(id, query.into()));
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                bounds,
                Cache::default(),
                &mut renderer,
            );
            interface.operate(&renderer, &mut focusable::focus(search.clone()));
            let messages = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Named(Named::Enter),
                None,
            );
            assert!(
                matches!(messages.as_slice(), [Desktop::Settings(Message::SearchChoose(target))] if *target == id)
            );
            let cache = interface.into_cache();
            let reveal = workspace.update(messages.into_iter().next().unwrap());
            assert_eq!(
                workspace.settings.0.as_ref().unwrap().revealed,
                Some(setting)
            );
            let mut interface = UserInterface::build(
                workspace.settings_view(id).unwrap(),
                bounds,
                cache,
                &mut renderer,
            );
            test_input::apply(&mut interface, &renderer, reveal);
            let messages = test_input::press(
                &mut interface,
                &mut renderer,
                Key::Character("2".into()),
                Some("2"),
            );
            if setting == Setting::FontSize {
                assert!(
                    matches!(messages.as_slice(), [Desktop::Settings(Message::FontSizeInput(target, value))] if *target == id && value.ends_with('2'))
                );
            } else {
                assert!(
                    matches!(messages.as_slice(), [Desktop::Settings(Message::Search(target, value))] if *target == id && value == "2")
                );
            }
        }
    }

    #[test]
    fn settings_search_scrolls_the_chosen_row_into_the_page_viewport() {
        use crate::settings_search::test_input;
        use iced::advanced::widget::{Operation, operation};
        use iced::{Font, Rectangle, Renderer, Vector};
        use iced_runtime::{UserInterface, user_interface::Cache};

        struct Measure {
            page: widget::Id,
            row: widget::Id,
            viewport: Rectangle,
            row_bounds: Rectangle,
            scroll: f32,
        }

        impl Operation for Measure {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
                if id == Some(&self.row) {
                    self.row_bounds = bounds;
                }
            }

            fn scrollable(
                &mut self,
                id: Option<&widget::Id>,
                bounds: Rectangle,
                _: Rectangle,
                translation: Vector,
                _: &mut dyn operation::Scrollable,
            ) {
                if id == Some(&self.page) {
                    self.viewport = bounds;
                    self.scroll = translation.y;
                }
            }
        }

        for (query, setting, height, font_percent, starts_visible) in [
            ("fixed geometry", Setting::FixedGeometry, 300.0, 100, false),
            (
                "editor cursor style",
                Setting::EditorCursorStyle,
                450.0,
                125,
                true,
            ),
            (
                "editor cursor color",
                Setting::EditorCursorColor,
                450.0,
                125,
                true,
            ),
        ] {
            let mut workspace = Workspace::default();
            workspace.window_settings.appearance.ui_font_scale_percent = Some(font_percent);
            if starts_visible {
                workspace.window_settings.appearance.design = Some(Design::AtlantaFxPrimerLight);
            }
            let (owner, _) = workspace.open_window(false);
            let _ = workspace.open_settings(owner, Some(Section::Font));
            let id = workspace.settings.for_owner(owner).unwrap();
            let _ = workspace.update_settings(Message::Search(id, query.into()));
            let reveal = workspace.update_settings(Message::SearchChoose(id));
            let dialog = workspace.settings.0.as_ref().unwrap();
            assert_eq!(dialog.revealed, Some(setting));
            let mut measure = Measure {
                page: dialog.page_scroll.clone(),
                row: dialog.revealed_row.clone(),
                viewport: Rectangle::default(),
                row_bounds: Rectangle::default(),
                scroll: 0.0,
            };
            let mut renderer = Renderer::new(Font::DEFAULT, 16.0.into());
            let view = super::super::ui_font_scale::scope(
                workspace.settings_view(id).unwrap(),
                f32::from(font_percent) / 100.0,
            );
            let mut interface = UserInterface::build(
                view,
                Size::new(620.0, height),
                Cache::default(),
                &mut renderer,
            );
            interface.operate(&renderer, &mut measure);
            let viewport_bottom = measure.viewport.y + measure.viewport.height;
            if starts_visible {
                assert!(measure.row_bounds.y >= measure.viewport.y, "{query}");
                assert!(
                    measure.row_bounds.y + measure.row_bounds.height <= viewport_bottom,
                    "{query}"
                );
            } else {
                assert!(measure.row_bounds.y >= viewport_bottom, "{query}");
            }

            test_input::apply(&mut interface, &renderer, reveal);
            interface.operate(&renderer, &mut measure);
            if starts_visible {
                assert_eq!(measure.scroll, 0.0, "{query}");
            } else {
                assert!(measure.scroll > 0.0, "{query}");
            }
            let visible_y = measure.row_bounds.y - measure.scroll;
            assert!(
                visible_y >= measure.viewport.y && visible_y < viewport_bottom,
                "{query}"
            );
        }
    }

    #[test]
    fn settings_search_results_scroll_without_displacing_the_section_or_footer() {
        use iced::advanced::{Layout, layout, widget::Tree};
        use iced::{Font, Renderer};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, Some(Section::Window));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let renderer = Renderer::new(Font::DEFAULT, 16.0.into());
        let compact = Size::new(620.0, 300.0);
        let measure = |workspace: &Workspace| {
            let mut view = workspace.settings_view(id).unwrap();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, compact),
            );
            let content = Layout::new(&node).children().next().unwrap();
            let pane = content.children().nth(1).unwrap();
            let mut pane = pane.children();
            let search = pane.next().unwrap().bounds();
            let body = pane.next().unwrap();
            let footer = pane.next().unwrap().bounds();
            let results = body.children().nth(1).map(|overlay| {
                let panel = overlay.children().next().unwrap();
                let viewport = panel.children().next().unwrap();
                let list = viewport.children().next().unwrap();
                (panel.bounds(), viewport.bounds(), list.bounds())
            });
            (search, body.bounds(), footer, results)
        };
        let (search, body, footer, results) = measure(&workspace);
        assert!(results.is_none());
        assert!(body.height > 0.0);
        assert!(footer.height > 0.0 && footer.y + footer.height <= compact.height);

        let query = "in";
        assert!(search_matches(query).count() > 10);
        let _ = workspace.update_settings(Message::Search(id, query.into()));
        let (with_search, with_body, with_footer, results) = measure(&workspace);
        assert_eq!(
            (with_search, with_body, with_footer),
            (search, body, footer)
        );
        let (panel, viewport, list) = results.unwrap();
        assert!(panel.height <= SEARCH_RESULTS_MAX_HEIGHT);
        assert!(panel.y >= body.y && panel.y + panel.height <= body.y + body.height);
        assert!(list.height > viewport.height && viewport.height > 0.0);
    }

    #[test]
    fn draft_applies_only_edited_preferences_and_cannot_override_policy() {
        let initial = Draft {
            preferences: WindowSettings::default(),
            restore: None,
            backup: BackupPreferences::default(),
        };
        let mut draft = initial.clone();
        draft.preferences.tab_title_from_shell_enabled = false;
        draft.preferences.clipboard_read_enabled = true;
        draft.preferences.clipboard_write_enabled = true;
        draft.preferences.paste_warning = WarningMode::Off;
        draft.preferences.terminal_font = 36;
        draft.preferences.paste_large_warning_kib = 1;
        draft.preferences.command_timestamps_enabled = true;
        draft.preferences.startup.require_master_password = true;
        let current = WindowSettings {
            terminal_transparency: 42,
            open_tool_windows_as_tabs: true,
            prompt_navigation_enabled: false,
            ..initial.preferences.clone()
        };
        let policy = ClipboardPolicy {
            read_allowed: false,
            minimum_paste_warning: WarningMode::Always,
            require_master_password: true,
            ..ClipboardPolicy::default()
        };
        let next = draft.merge_preferences(&initial, current.clone(), &policy);
        assert!(!next.tab_title_from_shell_enabled);
        assert!(next.open_tool_windows_as_tabs);
        assert!(!next.prompt_navigation_enabled);
        assert!(next.command_timestamps_enabled);
        assert_eq!(next.terminal_transparency, 42);
        assert!(!next.clipboard_read_enabled);
        assert!(next.clipboard_write_enabled);
        assert_eq!(next.paste_warning, WarningMode::Always);
        assert_eq!(next.terminal_font, 36);
        assert_eq!(next.paste_large_warning_kib, 1);
        assert!(!next.startup.require_master_password);
        let next = draft.merge_preferences(&initial, current, &ClipboardPolicy::default());
        assert!(next.startup.require_master_password);
    }

    #[test]
    fn imported_java_session_settings_require_adoption_and_save_under_current_policy() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let hints = super::super::backup_data::session_recovery::Preferences {
            mode: Some(RestoreMode::Auto),
            output: Some(true),
            lines: Some(1800),
        };
        workspace.window_settings.java_session_restore = hints;
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
            let dialog = workspace.settings.0.as_mut().unwrap();
            // Model an available native session writer without opening its device-local store.
            dialog.initial.restore = Some(RestoreMode::Ask);
            dialog.draft.restore = Some(RestoreMode::Ask);
            dialog.id
        };

        let id = open(&mut workspace);
        assert!(
            !workspace
                .settings
                .0
                .as_ref()
                .unwrap()
                .draft
                .preferences
                .restore_output
                .enabled
        );
        workspace.clipboard.policy.session_restore_mode = Some(RestoreMode::Off);
        workspace.clipboard.policy.session_restore_output = Some(false);
        let _ = workspace.update_settings(Message::UseJavaSessionRestore(id));
        let draft = &workspace.settings.0.as_ref().unwrap().draft;
        assert_eq!(draft.restore, Some(RestoreMode::Ask));
        assert_eq!(draft.preferences.restore_output, Default::default());

        workspace.clipboard.policy.session_restore_mode = None;
        workspace.clipboard.policy.session_restore_output = None;
        workspace.window_settings.java_session_restore.lines = Some(2100);
        let _ = workspace.update_settings(Message::UseJavaSessionRestore(id));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert!(dialog.problem.is_some());
        assert_eq!(dialog.draft.restore, Some(RestoreMode::Ask));
        assert!(!dialog.draft.preferences.restore_output.enabled);
        let _ = workspace.update_settings(Message::Cancel(id));

        workspace.window_settings.java_session_restore = hints;
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::UseJavaSessionRestore(id));
        let draft = &workspace.settings.0.as_ref().unwrap().draft;
        assert_eq!(draft.restore, Some(RestoreMode::Auto));
        assert!(draft.preferences.restore_output.enabled);
        assert_eq!(draft.preferences.restore_output.lines, 1800);
        assert!(!workspace.window_settings.restore_output.enabled);

        let _ = workspace.save_settings_to(id, |settings| {
            assert!(settings.restore_output.enabled);
            assert_eq!(settings.restore_output.lines, 1800);
            Ok(())
        });
        assert!(workspace.window_settings.restore_output.enabled);
        assert_eq!(workspace.window_settings.restore_output.lines, 1800);
    }

    #[test]
    fn connection_color_border_changes_only_after_settings_save() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::ConnectionColorBorder(id, false));
        // Test double for a failed preferences write.
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert!(workspace.window_settings.connection_color_border_enabled);
        assert!(workspace.settings.title(id).is_some());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.connection_color_border_enabled);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::ConnectionColorBorder(id, false));
        // Test double for successful persistence; the profile round-trip is covered separately.
        let _ = workspace.save_settings_to(id, |preferences| {
            assert!(!preferences.connection_color_border_enabled);
            Ok(())
        });
        assert!(!workspace.window_settings.connection_color_border_enabled);
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn split_pane_focus_ring_changes_only_after_settings_save() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::SplitPaneFocusRing(id, false));
        // Test double for a failed preferences write.
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert!(workspace.window_settings.split_pane_focus_ring_enabled);
        assert!(workspace.settings.title(id).is_some());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.split_pane_focus_ring_enabled);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::SplitPaneFocusRing(id, false));
        // Test double for successful persistence; the profile round-trip is covered separately.
        let _ = workspace.save_settings_to(id, |preferences| {
            assert!(!preferences.split_pane_focus_ring_enabled);
            Ok(())
        });
        assert!(!workspace.window_settings.split_pane_focus_ring_enabled);
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn tool_window_tabs_only_changes_after_successful_save() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
        let id = workspace.settings.0.as_ref().unwrap().id;
        assert!(!workspace.window_settings.open_tool_windows_as_tabs);
        let _ = workspace.update_settings(Message::ToolWindowTabs(id, true));
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert!(!workspace.window_settings.open_tool_windows_as_tabs);
        assert!(workspace.settings.title(id).is_some());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(!workspace.window_settings.open_tool_windows_as_tabs);

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::ToolWindowTabs(id, true));
        let _ = workspace.save_settings_to(id, |preferences| {
            assert!(preferences.open_tool_windows_as_tabs);
            Ok(())
        });
        assert!(workspace.window_settings.open_tool_windows_as_tabs);
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn ssh_connection_retries_apply_after_save_and_keep_other_startup_options() {
        use kortty_ssh::ConnectOptions;

        let options = ConnectOptions::new(25, 4)
            .unwrap()
            .with_keepalive(Some(KeepAlive::new(true, 90).unwrap()));
        let legacy = WindowSettings::decode(b"{}").unwrap();
        assert_eq!(legacy.interactive_dial_options(options), options);

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::SshConnectionRetries(id, false));
        assert_eq!(
            workspace.window_settings.interactive_dial_options(options),
            options
        );

        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let reloaded = WindowSettings::read(&path).unwrap();
        for settings in [&workspace.window_settings, &reloaded] {
            let effective = settings.interactive_dial_options(options);
            assert_eq!(effective.attempts(), 1);
            assert_eq!(effective.timeout(), options.timeout());
            assert_eq!(effective.keepalive(), options.keepalive());
        }
    }

    #[test]
    fn ssh_keepalive_settings_save_keeps_disabled_interval() {
        let legacy: WindowSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.ssh_keepalive(), KeepAlive::default());
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::SshKeepAliveInterval(id, "120".into()));
        let _ = workspace.update_settings(Message::SshKeepAliveInterval(id, "601".into()));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid interval must not be saved"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::SshKeepAliveInterval)
        );
        let _ = workspace.update_settings(Message::SshKeepAlive(id, false));
        assert_eq!(
            workspace.window_settings.ssh_keepalive(),
            KeepAlive::default()
        );
        let expected = KeepAlive::new(false, 120).unwrap();
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        assert_eq!(workspace.window_settings.ssh_keepalive(), expected);
        assert_eq!(
            WindowSettings::read(&path).unwrap().ssh_keepalive(),
            expected
        );
    }

    #[test]
    fn initial_terminal_size_settings_validate_save_and_clear_each_dimension() {
        let legacy: WindowSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(
            (legacy.terminal_columns, legacy.terminal_rows),
            (None, None)
        );
        assert_eq!(
            search_matches("initial columns").next(),
            Some(Setting::TerminalColumns)
        );
        assert_eq!(
            search_matches("initial rows").next(),
            Some(Setting::TerminalRows)
        );
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::TerminalColumns(id, "160".into()));
        let _ = workspace.update_settings(Message::TerminalRows(id, "9".into()));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid dimensions must not be saved"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::TerminalRows)
        );
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let _ = workspace.update_settings(Message::TerminalRows(id, "48".into()));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::TerminalColumns(id, String::new()));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let restored = WindowSettings::read(&path).unwrap();
        assert_eq!(
            (restored.terminal_columns, restored.terminal_rows),
            (None, Some(48))
        );
        assert_eq!(workspace.window_settings, restored);
        assert!(WindowSettings::validate_backup(br#"{"terminal_columns":501}"#).is_err());
    }

    #[test]
    fn paste_spinners_reveal_invalid_drafts_and_save_zero() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::LargePasteWarning(id, "65".into()));
        let _ = workspace.update_settings(Message::PasteLineDelay(id, "1001".into()));
        let _ = workspace.update_settings(Message::Section(id, Section::Messaging));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid threshold must not be saved"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::LargePasteWarning)
        );
        let _ = workspace.update_settings(Message::LargePasteWarning(id, "0".into()));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid delay must not be saved"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().revealed,
            Some(Setting::PasteLineDelay)
        );
        let _ = workspace.update_settings(Message::PasteLineDelay(id, "0".into()));
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let restored = WindowSettings::read(&path).unwrap();
        assert_eq!(
            (
                restored.paste_large_warning_kib,
                restored.paste_line_delay_ms
            ),
            (0, 0)
        );
        assert_eq!(workspace.window_settings, restored);
    }

    #[test]
    fn scrollback_settings_save_updates_open_and_new_streams() {
        use kortty_terminal::{ScrollbackConfig, TerminalProfile};

        let legacy: WindowSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.scrollback_config(), ScrollbackConfig::default());
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let start_stream = |workspace: &mut Workspace| {
            workspace
                .store_local_session(TerminalProfile::Xterm, None, None)
                .unwrap()
        };
        let requested = |workspace: &Workspace, id| {
            workspace.sessions[&id]
                .session
                .scrollback_config_requested()
        };
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let existing = start_stream(&mut workspace);
        assert_eq!(requested(&workspace, existing), ScrollbackConfig::default());
        let edit = |workspace: &mut Workspace, id| {
            let _ = workspace.update_settings(Message::ScrollbackLines(id, "125".into()));
            let _ = workspace.update_settings(Message::ScrollbackMemory(id, 2));
            let _ = workspace.update_settings(Message::ScrollbackCompression(id, false));
        };
        let configured = ScrollbackConfig {
            lines: 125,
            memory_mib: 2,
            compression: false,
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::ScrollbackLines(id, "99".into()));
        let _ = workspace.update_settings(Message::Section(id, Section::Font));
        let _ = workspace.save_settings_to(id, |_| panic!("invalid scrollback must not be saved"));
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.revealed, Some(Setting::ScrollbackLines));
        assert_eq!(
            dialog.draft.preferences.scrollback_config(),
            ScrollbackConfig::default()
        );
        edit(&mut workspace, id);
        // Test double for a failed preference write. The live request stays unchanged.
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert_eq!(requested(&workspace, existing), ScrollbackConfig::default());
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.scrollback_config(),
            ScrollbackConfig::default()
        );

        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let id = open(&mut workspace);
        edit(&mut workspace, id);
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let restored: WindowSettings =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(restored.scrollback_config(), configured);
        assert_eq!(requested(&workspace, existing), configured);
        let new = start_stream(&mut workspace);
        assert_eq!(requested(&workspace, new), configured);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::ScrollbackCompression(id, true));
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let compressed = ScrollbackConfig {
            compression: true,
            ..configured
        };
        assert_eq!(requested(&workspace, existing), compressed);
        assert_eq!(requested(&workspace, new), compressed);
        for pane in workspace.sessions.values() {
            let _ = pane.session.stop().recv_blocking();
        }
    }

    #[test]
    fn ssh_encoding_selection_saves_an_explicit_choice_without_changing_serial()
    -> std::io::Result<()> {
        use super::super::ssh_access::DefaultEncoding;

        let mut workspace = Workspace::default();
        workspace.window_settings.java_ssh_encoding_hint = Some(TextEncoding::Latin9);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let value = DefaultEncoding::Text(TextEncoding::Latin9);
        assert!(
            search_matches("ssh charset").any(|setting| setting == Setting::SshDefaultEncoding)
        );
        let _ = workspace.update_settings(Message::SshDefaultEncoding(id, value));
        assert_eq!(workspace.window_settings.ssh_default_encoding, None);
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let saved = WindowSettings::read(&path)?;
        assert_eq!(saved.ssh_default_encoding, Some(value));
        assert_eq!(workspace.window_settings.ssh_default_encoding, Some(value));
        assert_eq!(saved.serial_default_encoding, TextEncoding::Utf8);
        Ok(())
    }

    #[test]
    fn serial_default_encoding_is_searchable_and_commits_only_on_save() -> std::io::Result<()> {
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert_eq!(legacy.serial_default_encoding, TextEncoding::Utf8);
        assert!(
            search_matches("serial charset")
                .any(|setting| setting == Setting::SerialDefaultEncoding)
        );

        let mut workspace = Workspace::default();
        workspace.window_settings.save(&path)?;
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::SerialDefaultEncoding(id, TextEncoding::Latin1));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.serial_default_encoding,
            TextEncoding::Utf8
        );

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::SerialDefaultEncoding(id, TextEncoding::Latin9));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let saved: WindowSettings = serde_json::from_slice(&std::fs::read(path)?)?;
        assert_eq!(saved.serial_default_encoding, TextEncoding::Latin9);
        assert_eq!(
            workspace.window_settings.serial_default_encoding,
            TextEncoding::Latin9
        );
        Ok(())
    }

    #[test]
    fn coding_agent_detection_is_saved_and_updates_open_and_new_panes() -> std::io::Result<()> {
        use kortty_terminal::TerminalProfile;

        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert!(legacy.coding_agent_detection_enabled);
        assert!(
            search_matches("coding agents").any(|setting| setting == Setting::CodingAgentDetection)
        );
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let store = |workspace: &mut Workspace| {
            workspace.store_local_session(TerminalProfile::Xterm, None, None)
        };
        let requested = |workspace: &Workspace, session| {
            workspace.sessions[&session]
                .session
                .coding_agent_detection_requested()
        };
        let existing = store(&mut workspace)?;
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentDetection(id, false));
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert!(requested(&workspace, existing));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.coding_agent_detection_enabled);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentDetection(id, false));
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let saved: WindowSettings = serde_json::from_slice(&std::fs::read(path)?)?;
        assert!(!saved.coding_agent_detection_enabled);
        assert!(!requested(&workspace, existing));
        let new = store(&mut workspace)?;
        assert!(!requested(&workspace, new));
        for pane in workspace.sessions.values() {
            let _ = pane.session.stop().recv_blocking();
        }
        Ok(())
    }

    #[test]
    fn coding_agent_app_badge_defaults_on_and_saves_independently() -> std::io::Result<()> {
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert!(legacy.coding_agent_app_badge_enabled);
        assert!(
            search_matches("application badge")
                .any(|setting| setting == Setting::CodingAgentAppBadge)
        );
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentAppBadge(id, false));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.coding_agent_app_badge_enabled);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentAppBadge(id, false));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let saved: WindowSettings = serde_json::from_slice(&std::fs::read(path)?)?;
        assert!(!saved.coding_agent_app_badge_enabled);
        assert!(saved.coding_agent_detection_enabled);
        assert!(!workspace.window_settings.coding_agent_app_badge_enabled);
        Ok(())
    }

    #[test]
    fn coding_agent_notifications_save_independently_and_respect_managed_policy()
    -> std::io::Result<()> {
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert!(legacy.coding_agent_notifications_enabled);
        assert!(
            search_matches("coding agents desktop notifications")
                .any(|setting| setting == Setting::CodingAgentNotifications)
        );
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Messaging));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentNotifications(id, false));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.coding_agent_notifications_enabled);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentNotifications(id, false));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let saved: WindowSettings = serde_json::from_slice(&std::fs::read(&path)?)?;
        assert!(!saved.coding_agent_notifications_enabled);
        assert!(saved.coding_agent_detection_enabled && saved.coding_agent_app_badge_enabled);

        workspace.clipboard.policy.desktop_notifications_allowed = false;
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::CodingAgentNotifications(id, true));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        assert!(!workspace.window_settings.coding_agent_notifications_enabled);
        assert!(!workspace.coding_agent_notifications_enabled());
        Ok(())
    }

    #[test]
    fn terminal_copy_on_select_defaults_on_and_persists_only_after_save() -> std::io::Result<()> {
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert!(legacy.terminal_copy_on_select_enabled);
        let mut workspace = Workspace::default();
        workspace.window_settings.save(&path)?;
        let before = std::fs::read(&path)?;
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::TerminalCopyOnSelect(id, false));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert!(workspace.window_settings.terminal_copy_on_select_enabled);
        assert_eq!(std::fs::read(&path)?, before);

        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::TerminalCopyOnSelect(id, false));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let saved: WindowSettings = serde_json::from_slice(&std::fs::read(path)?)?;
        assert!(!saved.terminal_copy_on_select_enabled);
        assert!(!workspace.window_settings.terminal_copy_on_select_enabled);
        assert!(workspace.settings.title(id).is_none());
        Ok(())
    }

    #[test]
    fn bold_text_mode_settings_apply_only_after_a_successful_save() -> std::io::Result<()> {
        let scratch = crate::snippets::tests::Profile::new();
        let path = scratch.0.join("window-settings.json");
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert_eq!(
            legacy.terminal_appearance().bold_text_mode,
            BoldTextMode::BoldFont
        );
        let mut workspace = Workspace::default();
        workspace.window_settings.save(&path)?;
        let before = std::fs::read(&path)?;
        let (owner, _) = workspace.open_window(false);
        let open = |workspace: &mut Workspace| {
            let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
            workspace.settings.0.as_ref().unwrap().id
        };
        let id = open(&mut workspace);
        let _ = workspace.update_settings(Message::BoldTextMode(id, BoldTextMode::BrightColor));
        // Test double for a failed write. Neither live preferences nor the file can change.
        let _ = workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write error")));
        assert_eq!(
            workspace
                .window_settings
                .terminal_appearance()
                .bold_text_mode,
            BoldTextMode::BoldFont
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(std::fs::read(&path)?, before);

        let id = open(&mut workspace);
        let mode = BoldTextMode::BoldFontAndBrightColor;
        let _ = workspace.update_settings(Message::BoldTextMode(id, mode));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let bytes = std::fs::read(path)?;
        WindowSettings::validate_backup(&bytes)?;
        let saved: WindowSettings = serde_json::from_slice(&bytes)?;
        assert_eq!(saved.terminal_appearance().bold_text_mode, mode);
        assert_eq!(
            workspace
                .window_settings
                .terminal_appearance()
                .bold_text_mode,
            mode
        );
        assert!(workspace.settings.title(id).is_none());
        Ok(())
    }

    #[test]
    fn terminal_silence_threshold_is_bounded_and_saved_from_messaging() -> std::io::Result<()> {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert_eq!(legacy.terminal_silence_seconds, 30);
        workspace.window_settings.save(&path)?;
        let before = std::fs::read(&path)?;
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Messaging));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::SilenceSeconds(id, "3601".into()));
        let _ = workspace.update_settings(Message::Section(id, Section::Font));
        let _ = workspace.save_settings_to(id, |_| {
            panic!("out of range silence threshold reached persistence")
        });
        let dialog = workspace.settings.0.as_ref().unwrap();
        assert_eq!(dialog.section, Section::Messaging);
        assert_eq!(dialog.revealed, Some(Setting::SilenceThreshold));
        assert_eq!(std::fs::read(&path)?, before);
        assert_eq!(
            search_matches("silence threshold").collect::<Vec<_>>(),
            [Setting::SilenceThreshold]
        );

        let _ = workspace.update_settings(Message::SilenceSeconds(id, "5".into()));
        let _ = workspace.save_settings_to(id, |settings| settings.save(&path));
        let bytes = std::fs::read(path)?;
        WindowSettings::validate_backup(&bytes)?;
        let saved: WindowSettings = serde_json::from_slice(&bytes)?;
        assert_eq!(saved.terminal_silence_seconds, 5);
        assert_eq!(workspace.window_settings.terminal_silence_seconds, 5);
        assert!(workspace.settings.title(id).is_none());
        Ok(())
    }

    #[test]
    fn agent_design_in_settings_reaches_the_saved_global_preference() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, None);
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Section(id, Section::AgentDesign));
        let _ = workspace.update_settings(Message::AgentDesignCatalog(
            id,
            agent_design_settings::Edit::Default("classic".into()),
        ));
        assert_eq!(
            workspace.window_settings.ai_agent_design,
            AgentDesign::Standard
        );
        let _ = workspace.save_settings_to(id, |preferences| {
            let restored: WindowSettings =
                serde_json::from_value(serde_json::to_value(preferences).unwrap()).unwrap();
            assert_eq!(restored.ai_agent_design, AgentDesign::Classic);
            Ok(())
        });
        assert_eq!(
            workspace.window_settings.ai_agent_design,
            AgentDesign::Classic
        );
        let old_profile: WindowSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old_profile.ai_agent_design, AgentDesign::Standard);
    }

    #[test]
    fn custom_agent_design_is_edited_previewed_and_saved_through_settings() {
        use crate::terminal_agent::design::{Approval, Arrangement, Catalog, History, Status};
        use agent_design_name::{Action as NameAction, Operation as NameOperation};
        use agent_design_settings::{Edit, Module};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, None);
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Section(id, Section::AgentDesign));
        for (operation, suggested) in [
            (NameOperation::New, "My combination"),
            (
                NameOperation::Duplicate("standard".into()),
                "Standard (blocks + metro line) 2",
            ),
        ] {
            let _ = workspace
                .update_settings(Message::AgentDesignCatalog(id, Edit::PromptName(operation)));
            let child = workspace.agent_design_name_for(id).unwrap();
            assert_eq!(workspace.placed_dialog_owner(child), Some(id));
            let dialog = workspace.settings.0.as_ref().unwrap();
            assert_eq!(dialog.agent_design_name.as_ref().unwrap().name, suggested);
            assert_eq!(
                dialog.draft.preferences.ai_agent_designs,
                Catalog::default()
            );
            assert!(workspace.settings_view(child).is_some());
            let _ = workspace.update_settings(Message::AgentDesignName(
                child,
                NameAction::Input("Cancelled".into()),
            ));
            let _ = workspace.update_settings(Message::Escape(child));
            let _ = workspace.update_settings(Message::AgentDesignName(child, NameAction::Submit));
            assert!(workspace.settings.title(child).is_none());
            assert_eq!(
                workspace
                    .settings
                    .0
                    .as_ref()
                    .unwrap()
                    .draft
                    .preferences
                    .ai_agent_designs,
                Catalog::default(),
            );
        }
        let _ = workspace.update_settings(Message::AgentDesignCatalog(
            id,
            Edit::PromptName(NameOperation::Duplicate("floating".into())),
        ));
        let child = workspace.agent_design_name_for(id).unwrap();
        let _ = workspace.update_settings(Message::AgentDesignName(child, NameAction::Submit));
        let choice = workspace
            .settings
            .0
            .as_ref()
            .unwrap()
            .draft
            .preferences
            .ai_agent_designs
            .choices()
            .pop()
            .unwrap();
        assert_eq!(choice.name, "Floating 2");
        let _ = workspace.update_settings(Message::AgentDesignCatalog(
            id,
            Edit::PromptName(NameOperation::Rename(choice.id.clone())),
        ));
        let child = workspace.agent_design_name_for(id).unwrap();
        let _ = workspace.update_settings(Message::AgentDesignName(
            child,
            NameAction::Input(" ".into()),
        ));
        let _ = workspace.update_settings(Message::AgentDesignName(child, NameAction::Submit));
        assert_eq!(workspace.agent_design_name_for(id), Some(child));
        let _ = workspace.update_settings(Message::AgentDesignName(
            child,
            NameAction::Input("Review cards".into()),
        ));
        let _ = workspace.update_settings(Message::AgentDesignName(child, NameAction::Submit));
        assert!(workspace.settings.title(child).is_none());
        for edit in [
            Edit::Module(choice.id.clone(), Module::History(History::StepCards)),
            Edit::Module(choice.id.clone(), Module::Status(Status::Pill)),
            Edit::Module(choice.id.clone(), Module::Approval(Approval::AboveActivity)),
            Edit::Default(choice.id.clone()),
        ] {
            let _ = workspace.update_settings(Message::AgentDesignCatalog(id, edit));
        }
        assert!(workspace.settings_view(id).is_some());
        assert!(
            workspace
                .window_settings
                .ai_agent_designs
                .layout(&choice.id)
                .is_none()
        );
        let _ = workspace.save_settings_to(id, |preferences| {
            let restored: WindowSettings =
                serde_json::from_value(serde_json::to_value(preferences).unwrap()).unwrap();
            let catalog = restored.ai_agent_designs;
            assert_eq!(catalog.default_id(restored.ai_agent_design), choice.id);
            assert_eq!(catalog.choices().last().unwrap().name, "Review cards");
            let layout = catalog.layout(&choice.id).unwrap();
            assert_eq!(layout.history, History::StepCards);
            assert_eq!(layout.status, Status::Pill);
            assert_eq!(layout.approval, Approval::AboveActivity);
            assert_eq!(layout.arrangement, Arrangement::Floating);
            Ok(())
        });
        assert_eq!(
            workspace
                .window_settings
                .ai_agent_designs
                .default_id(AgentDesign::Standard),
            choice.id
        );
    }

    #[test]
    fn agent_design_display_options_are_saved_with_the_settings_draft() {
        use agent_design_settings::Edit;

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.open_settings(owner, None);
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::Section(id, Section::AgentDesign));
        for edit in [
            Edit::AutoHide(0),
            Edit::ReducedAnimations(true),
            Edit::AutoHide(61),
        ] {
            let _ = workspace.update_settings(Message::AgentDesignCatalog(id, edit));
        }
        assert_eq!(
            workspace.window_settings.agent_status_auto_hide_seconds(),
            6
        );
        assert!(workspace.window_settings.agent_animations());
        let _ = workspace.save_settings_to(id, |preferences| {
            let encoded = serde_json::to_vec(preferences)?;
            let reopened = WindowSettings::decode(&encoded)?;
            assert_eq!(reopened.agent_status_auto_hide_seconds(), 0);
            assert!(!reopened.agent_animations());
            Ok(())
        });
        assert_eq!(
            workspace.window_settings.agent_status_auto_hide_seconds(),
            0
        );
        assert!(!workspace.window_settings.agent_animations());
    }

    #[test]
    fn application_update_opt_in_and_interval_apply_only_after_settings_save() -> std::io::Result<()>
    {
        let profile = crate::snippets::tests::Profile::new();
        let path = profile.0.join("window-settings.json");
        let mut workspace = Workspace::default();
        let legacy: WindowSettings = serde_json::from_str("{}")?;
        assert!(!legacy.application_updates.enabled);
        assert_eq!(legacy.application_updates.interval_days, 1);
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Updates));
        let id = workspace.settings.0.as_ref().unwrap().id;
        assert!(workspace.settings_view(id).is_some());
        assert_eq!(Setting::ApplicationUpdates.section(), Section::Updates);
        let _ = workspace.update_settings(Message::ApplicationUpdates(id, true));
        let _ = workspace.update_settings(Message::ApplicationUpdateInterval(id, 12));
        let _ = workspace.update_settings(Message::ApplicationUpdateInterval(id, 31));
        assert!(!workspace.window_settings.application_updates.enabled);
        let _ = workspace.save_settings_to(id, |preferences| preferences.save(&path));
        let saved = WindowSettings::read(&path)?.application_updates;
        assert!(saved.enabled);
        assert_eq!(saved.interval_days, 12);
        assert_eq!(workspace.window_settings.application_updates, saved);
        Ok(())
    }

    #[test]
    fn remote_sidebar_setting_commits_only_on_save_and_preserves_a_newer_width() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.update_settings(Message::RemoteSidebar(id, RemoteSidebarPosition::Left));
        assert_eq!(
            workspace.window_settings.remote_sidebar_position,
            RemoteSidebarPosition::Hidden
        );
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.remote_sidebar_position,
            RemoteSidebarPosition::Hidden
        );

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Terminal));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::RemoteSidebar(id, RemoteSidebarPosition::Right));
        workspace.window_settings.remote_sidebar_width = 420;
        let _ = workspace.save_settings_to(id, |preferences| {
            assert_eq!(
                preferences.remote_sidebar_position,
                RemoteSidebarPosition::Right
            );
            assert_eq!(preferences.remote_sidebar_width, 420);
            Ok(())
        });
        assert_eq!(
            workspace.window_settings.remote_sidebar_position,
            RemoteSidebarPosition::Right
        );
        assert_eq!(workspace.window_settings.remote_sidebar_width, 420);
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn font_settings_preview_draft_validates_size_and_saves_the_selected_family() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let family = installed_families().get(1);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Font));
        let id = workspace.settings.0.as_ref().unwrap().id;
        if let Some(family) = family {
            let _ = workspace.update_settings(Message::FontFamily(id, family.clone()));
        }
        let _ = workspace.update_settings(Message::FontSizeInput(id, "21".into()));
        let _ = workspace.update_settings(Message::Cancel(id));
        assert_eq!(
            workspace.window_settings.terminal_font,
            super::super::DEFAULT_FONT
        );
        assert!(workspace.window_settings.terminal_font_family.is_none());

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Font));
        let id = workspace.settings.0.as_ref().unwrap().id;
        if let Some(family) = family {
            let _ = workspace.update_settings(Message::FontFamily(id, family.clone()));
        }
        let _ = workspace.update_settings(Message::FontSizeInput(id, "21".into()));
        let _ = workspace.update_settings(Message::FontSizeInput(id, "100".into()));
        assert!(workspace.settings_view(id).is_some());
        let _ = workspace.save_settings_to(id, |_| panic!("invalid font size reached persistence"));
        assert!(workspace.settings.title(id).is_some());

        let _ = workspace.update_settings(Message::Search(id, "Font Size".into()));
        let focus = workspace.update_settings(Message::Reveal(
            id,
            SearchTarget::Setting(Setting::FontSize),
        ));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
        let messages = {
            let mut ui = iced_runtime::UserInterface::build(
                workspace.settings_view(id).unwrap(),
                Size::new(620.0, 450.0),
                iced_runtime::user_interface::Cache::default(),
                &mut renderer,
            );
            crate::settings_search::test_input::apply(&mut ui, &renderer, focus);
            crate::settings_search::test_input::press(
                &mut ui,
                &mut renderer,
                Key::Named(Named::ArrowUp),
                None,
            )
        };
        let [step] = messages
            .try_into()
            .expect("arrow key should step from the last valid size");
        assert!(matches!(step, Desktop::Settings(Message::FontSize(target, 22)) if target == id));
        let _ = workspace.update(step);
        let _ = workspace.save_settings_to(id, |preferences| {
            let bytes = serde_json::to_vec(preferences).unwrap();
            let restored: WindowSettings = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(restored.terminal_font, 22);
            assert_eq!(restored.terminal_font_family.as_ref(), family);
            assert_eq!(
                restored.terminal_font_face(None),
                family
                    .and_then(|name| installed_font(name))
                    .unwrap_or(iced::Font::MONOSPACE)
            );
            Ok(())
        });
        assert!(workspace.settings.title(id).is_none());
    }

    #[test]
    fn saving_font_size_refreshes_inherited_panes_and_preserves_explicit_sizes() {
        use crate::session::{GridSize, IbmKind, Session};

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        // Offline sessions exercise the same font provenance as a connected pane.
        let offline = || Session::disconnected_ibm(IbmKind::Tn3270e);
        let inherited =
            workspace.store_connected_session(offline(), GridSize::default(), None, None);
        let explicit = workspace.store_connected_session(
            offline(),
            GridSize::default(),
            None,
            Some(workspace.window_settings.terminal_font),
        );
        let mut restored = Vec::new();
        workspace
            .restore_pane(
                &profile::PaneLayout::Ibm {
                    font: workspace.window_settings.terminal_font,
                    focused: false,
                    kind: IbmKind::Tn3270e,
                },
                &mut restored,
                &mut None,
                None,
            )
            .unwrap();
        let restored = restored[0];
        let previous_size = workspace.sessions[&explicit].font;
        let zoomed = previous_size + 2;
        workspace.sessions.get_mut(&inherited).unwrap().font = zoomed;

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Font));
        let id = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::FontSize(id, 26));
        let _ =
            workspace.save_settings_to(id, |_| Err(std::io::Error::other("test write failure")));
        assert_eq!(workspace.sessions[&inherited].font, zoomed);
        let _ = workspace.save_settings_to(id, |_| Ok(()));

        let pane = &workspace.sessions[&inherited];
        assert_eq!(
            (pane.font, pane.font_baseline, pane.font_size_override()),
            (26, 26, None)
        );
        for id in [explicit, restored] {
            let pane = &workspace.sessions[&id];
            assert_eq!(
                (pane.font, pane.font_baseline, pane.font_size_override()),
                (previous_size, previous_size, Some(previous_size))
            );
        }
        let reconnected = workspace.store_connected_session(
            offline(),
            GridSize::default(),
            Some(inherited),
            None,
        );
        assert_eq!(workspace.sessions[&reconnected].font_size_override(), None);
    }

    #[test]
    fn cancel_discards_settings_and_old_window_messages_cannot_apply_to_a_new_draft() {
        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Window));
        let old = workspace.settings.0.as_ref().unwrap().id;
        assert!(workspace.settings_view(old).is_some());
        let _ = workspace.update_settings(Message::ShellTitles(old, false));
        let _ = workspace.update_settings(Message::Section(old, Section::Font));
        let _ = workspace.update_settings(Message::FontSize(old, 255));
        let _ = workspace.update_settings(Message::Section(old, Section::Terminal));
        let _ =
            workspace.update_settings(Message::LargePasteWarning(old, MAX_PASTE_KIB.to_string()));
        let edited = &workspace.settings.0.as_ref().unwrap().draft.preferences;
        assert_eq!(edited.terminal_font, profile::MAX_TERMINAL_FONT);
        assert_eq!(edited.paste_large_warning_kib, MAX_PASTE_KIB);
        assert!(workspace.window_settings.tab_title_from_shell_enabled);
        let _ = workspace.update_settings(Message::Cancel(old));
        assert!(workspace.settings.title(old).is_none());

        let _ = workspace.update_settings(Message::Open(owner));
        let new = workspace.settings.0.as_ref().unwrap().id;
        assert_ne!(old, new);
        let _ = workspace.update_settings(Message::Save(old));
        let draft = workspace.settings.0.as_ref().unwrap();
        assert_eq!(draft.id, new);
        assert_eq!(draft.section, Section::Font);
        assert_eq!(
            draft.draft.preferences.terminal_font,
            super::super::DEFAULT_FONT
        );
        assert!(draft.draft.preferences.tab_title_from_shell_enabled);
        let (other, _) = workspace.open_window(false);
        assert_eq!(workspace.settings.owner_closed(other), None);
        assert_eq!(workspace.settings.owner_closed(owner), Some(new));
        assert!(workspace.settings.title(new).is_none());
    }

    #[test]
    fn managed_permissions_are_applied_when_loading_saved_clipboard_settings() {
        let mut workspace = Workspace::default();
        workspace.window_settings.clipboard_read_enabled = true;
        workspace.window_settings.clipboard_write_enabled = true;
        workspace.clipboard.policy.read_allowed = false;
        workspace.initialize_saved_clipboard_settings();
        assert!(!workspace.clipboard.read_allowed());
        assert!(workspace.clipboard.write_allowed());
    }

    #[test]
    fn keyboard_conflict_blocks_save_then_rebinds_actions_in_already_open_windows() {
        use super::super::chrome::Action;
        use iced::keyboard::{Location, key::Named};

        fn keyboard_event(
            workspace: &Workspace,
            settings: window::Id,
            recorder_focused: bool,
            key: Key,
            modifiers: Modifiers,
        ) -> (iced::event::Status, Vec<Desktop>) {
            use iced::advanced::widget::operation::focusable;
            use iced_runtime::{UserInterface, user_interface::Cache};

            let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, 16.0.into());
            let mut interface = UserInterface::build(
                workspace.settings_view(settings).unwrap(),
                Size::new(620.0, 450.0),
                Cache::default(),
                &mut renderer,
            );
            if recorder_focused {
                interface.operate(
                    &renderer,
                    &mut focusable::focus(widget::Id::new(KeyboardEditor::RECORDER_ID)),
                );
            }
            let mut messages = Vec::new();
            let (_, status) = interface.update(
                &[iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    modified_key: key.clone(),
                    key,
                    physical_key: iced::keyboard::key::Physical::Unidentified(
                        iced::keyboard::key::NativeCode::Unidentified,
                    ),
                    location: Location::Standard,
                    modifiers,
                    text: None,
                    repeat: false,
                })],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            (status[0], messages)
        }

        let mut workspace = Workspace::default();
        let (owner, _) = workspace.open_window(false);
        let (other, _) = workspace.open_window(false);
        // Test-only pane identifiers provide a split without starting PTYs.
        workspace.add_tab(owner, crate::session::SessionId(42));
        let tab = workspace.active_tab_mut(owner).unwrap();
        tab.grid
            .split(
                iced::widget::pane_grid::Axis::Vertical,
                tab.focused,
                crate::session::SessionId(43),
            )
            .unwrap();
        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Keyboard));
        let settings = workspace.settings.0.as_ref().unwrap().id;
        let edit = |edit| Message::KeyBinding(settings, edit);
        let (quick_connect_key, modifiers) = if cfg!(target_os = "macos") {
            (Key::Character("t".into()), Modifiers::COMMAND)
        } else {
            (Key::Named(Named::F2), Modifiers::COMMAND | Modifiers::SHIFT)
        };
        let _ = workspace.update_settings(edit(Edit::Select(Action::Broadcast)));
        for key in [Named::Tab, Named::Escape] {
            let (status, messages) = keyboard_event(
                &workspace,
                settings,
                true,
                Key::Named(key),
                Modifiers::empty(),
            );
            if key == Named::Tab {
                assert_eq!(status, iced::event::Status::Ignored);
                assert!(messages.is_empty());
            } else {
                assert_eq!(status, iced::event::Status::Captured);
                assert!(matches!(
                    messages.as_slice(),
                    [Desktop::Settings(Message::KeyBinding(_, Edit::FocusTable))]
                ));
            }
        }
        let (status, messages) = keyboard_event(
            &workspace,
            settings,
            false,
            Key::Named(Named::F8),
            Modifiers::empty(),
        );
        assert_eq!(status, iced::event::Status::Ignored);
        assert!(messages.is_empty());
        let (status, mut messages) = keyboard_event(
            &workspace,
            settings,
            true,
            quick_connect_key.clone(),
            modifiers,
        );
        assert_eq!(status, iced::event::Status::Captured);
        let Desktop::Settings(message) = messages.remove(0) else {
            panic!("shortcut field must deliver a Settings message");
        };
        let _ = workspace.update_settings(message);

        let _ = workspace.update_settings(Message::Section(settings, Section::Font));
        let _ = workspace.save_settings_to(settings, |_| panic!("conflict reached persistence"));
        assert_eq!(
            workspace.settings.0.as_ref().unwrap().section,
            Section::Keyboard
        );
        let _ = workspace.update_settings(edit(Edit::Select(Action::QuickConnect)));
        let f7 = Key::Named(Named::F7);
        let (_, mut messages) =
            keyboard_event(&workspace, settings, true, f7.clone(), Modifiers::empty());
        let Desktop::Settings(message) = messages.remove(0) else {
            panic!("shortcut field must deliver a Settings message");
        };
        let _ = workspace.update_settings(message);

        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let folder = std::env::temp_dir().join(format!(
            "kortty-keyboard-{:016x}",
            u64::from_ne_bytes(random)
        ));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("window-settings.json");
        let _ = workspace.save_settings_to(settings, |preferences| preferences.save(&path));
        let persisted: WindowSettings =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(persisted, workspace.window_settings);
        assert!(workspace.settings.title(settings).is_none());
        let _ = workspace.key(
            owner,
            quick_connect_key.clone(),
            Location::Standard,
            modifiers,
            None,
        );
        assert!(workspace.windows[&owner].tab().unwrap().broadcast);
        let _ = workspace.key(
            other,
            f7.clone(),
            Location::Standard,
            Modifiers::empty(),
            None,
        );
        let quick_connect = workspace.quick_connect_for_owner(other).unwrap();
        let _ = workspace.close_window(quick_connect);

        let _ = workspace.update_settings(Message::OpenAt(owner, Section::Keyboard));
        let settings = workspace.settings.0.as_ref().unwrap().id;
        let _ = workspace.update_settings(Message::KeyBinding(settings, Edit::ResetAll));
        let _ = workspace.save_settings_to(settings, |preferences| preferences.save(&path));
        let _ = workspace.key(other, f7, Location::Standard, Modifiers::empty(), None);
        assert!(workspace.quick_connect_for_owner(other).is_none());
        let _ = workspace.key(
            other,
            quick_connect_key,
            Location::Standard,
            modifiers,
            None,
        );
        assert!(workspace.quick_connect_for_owner(other).is_some());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
