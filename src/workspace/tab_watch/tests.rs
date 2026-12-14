use super::*;

fn sample(at: Instant) -> OutputSample {
    OutputSample {
        first: Some(at),
        last: Some(at),
        mirrored: None,
    }
}

#[test]
fn tab_watch_activity_requires_quiet_and_rearms_after_being_seen() {
    let start = Instant::now();
    let watch = Watch {
        activity: true,
        silence: false,
    };
    let silence = Duration::from_secs(30);
    let time = |seconds| start + Duration::from_secs(seconds);
    let mut state = PaneWatch::new(watch, Some(start), start, silence);
    for second in (1..10).step_by(2) {
        assert!(
            state
                .poll(watch, OutputSample::default(), time(second), silence, false)
                .is_none()
        );
    }
    assert!(matches!(
        state.poll(watch, sample(time(10)), time(10), silence, false),
        Some(Attention::Activity)
    ));

    for second in [12, 15, 18] {
        assert!(
            state
                .poll(watch, OutputSample::default(), time(second), silence, false)
                .is_none()
        );
    }
    assert!(
        state
            .poll(watch, sample(time(20)), time(20), silence, false)
            .is_none()
    );
    assert!(
        state
            .poll(watch, OutputSample::default(), time(21), silence, true)
            .is_none()
    );
    for second in [24, 27] {
        assert!(
            state
                .poll(watch, OutputSample::default(), time(second), silence, false)
                .is_none()
        );
    }
    assert!(matches!(
        state.poll(watch, sample(time(30)), time(30), silence, false),
        Some(Attention::Activity)
    ));
}

#[test]
fn tab_watch_silence_counts_recent_output_once_and_mirrored_echo_does_not_arm() {
    let start = Instant::now();
    let watch = Watch {
        activity: true,
        silence: true,
    };
    let silence = Duration::from_secs(5);
    let time = |seconds| start + Duration::from_secs(seconds);
    let mut state = PaneWatch::new(watch, None, start, silence);
    let echo = OutputSample {
        mirrored: Some(time(1)),
        ..sample(time(1))
    };
    assert!(state.poll(watch, echo, time(2), silence, false).is_none());
    assert!(
        state
            .poll(watch, OutputSample::default(), time(6), silence, false)
            .is_none()
    );
    assert!(
        state
            .poll(watch, sample(time(7)), time(7), silence, false)
            .is_none()
    );
    assert!(matches!(
        state.poll(watch, OutputSample::default(), time(12), silence, false),
        Some(Attention::Silence(_))
    ));
    assert!(
        state
            .poll(watch, OutputSample::default(), time(14), silence, false)
            .is_none()
    );

    let mut state = PaneWatch::new(watch, Some(time(15)), time(17), silence);
    assert!(matches!(
        state.poll(watch, OutputSample::default(), time(20), silence, false),
        Some(Attention::Silence(_))
    ));
    assert!(
        state
            .poll(watch, sample(time(40)), time(40), silence, false)
            .is_none()
    );
}

#[test]
fn tab_watch_marks_inactivity_without_system_attention_for_private_or_managed_tabs() {
    use crate::session::{IbmKind, Session};

    let output = Instant::now();
    let silence = Duration::from_secs(5);
    for (incognito, desktop_notifications_allowed) in [(true, true), (false, false), (false, true)]
    {
        let mut workspace = Workspace::default();
        workspace.window_settings.terminal_silence_seconds = silence.as_secs() as u16;
        workspace.clipboard.policy.desktop_notifications_allowed = desktop_notifications_allowed;
        let (owner, _) = workspace.open_window(false);
        let session = workspace.store_session(
            Session::disconnected_ibm(IbmKind::Tn3270e),
            Default::default(),
            14,
        );
        workspace.add_tab_with_privacy(owner, session, incognito);
        let window = workspace.windows.get_mut(&owner).unwrap();
        window.focused = false;
        let watch = &mut window.tab_mut().unwrap().watch;
        watch.toggle(Kind::Silence);
        watch.panes.insert(
            session,
            PaneWatch::new(watch.enabled, Some(output), output, silence),
        );

        let attention = workspace.poll_tab_watches(output + silence);
        let watch = &workspace.windows[&owner].tab().unwrap().watch;
        assert_eq!(
            watch.attention_text().as_deref(),
            Some("No output in this tab for 5 seconds.")
        );
        assert_eq!(
            attention.units() > 0,
            !incognito && desktop_notifications_allowed
        );
    }
}
