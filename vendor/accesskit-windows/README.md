# AccessKit Windows adapter

This is the Windows adapter for [AccessKit](https://accesskit.dev/). It exposes an AccessKit accessibility tree through the UI Automation API.

This copy comes from `accesskit_windows` 0.35.2 at AccessKit commit
`f3026222559c7f5f46d8f25cb7404de68eb149f0`. The local patch exposes UI
Automation's `IsOffscreen` property for nodes with explicitly empty bounds.
