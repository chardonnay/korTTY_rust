# AccessKit macOS adapter

This is the macOS adapter for [AccessKit](https://accesskit.dev/). It exposes an AccessKit accessibility tree through the Cocoa `NSAccessibility` protocol.

This copy comes from `accesskit_macos` 0.27.2 at AccessKit commit
`f3026222559c7f5f46d8f25cb7404de68eb149f0`. The local patch exposes native
outline rows in display order, separates the outline parent from each row's
disclosure parent, and handles native selection requests for multi-select
outlines. It dispatches only live row changes through existing application
actions.

An outline with one declared column can also expose real cells through
`AXCellForColumnAndRow`. The native column keeps a stable identity and returns
the current cells and the cells in the viewport for VoiceOver navigation.

## Known issues

- The selected state of ListBox items is not reported ([#520](https://github.com/AccessKit/accesskit/issues/520))
