# Remaining Java-to-Rust porting plan

Reviewed on 2026-12-04 against the PR #45 merge on `main` and the
recorded local ARM64 follow-ups. This plan tracks ARM64 candidate acceptance
separately from the broader release matrix.
The agreed scope is in
[HANDOFF.md](HANDOFF.md). The [parity record](PORTING-PARITY.md) identifies the
revisions, environments and results of completed checks. Raw logs and images
under `target/verification/` are local to the producing checkout. Older artifact
paths shown as code identify files to retrieve onto this desktop when needed.

## Current result and actionable backlog

**PR #45 is merged. Baseline native checks passed on all three ARM64
platforms. The release candidate has yet to be qualified.**
The December 4 remote check confirmed that `main` points to the December 3
merge `d0ed77e844c7`.
That commit and the locally tested PR head `de4f798ac07f` have the same
Git tree (`797d122be14d`).
The local workspace suites passed with zero failures on Apple Silicon
(5,561 tests), Fedora ARM64 (5,579) and Windows ARM64 (5,410).
Formatting, strict workspace Clippy and one documentation test passed on
each host. CodeQL and GitGuardian passed for the PR. The compact hosted
Editor close-review regression passed on all three hosts, including the
Windows ARM64 case that exposed the clipped outline hint.
[PR #45](https://github.com/chardonnay/korTTY_rust/pull/45) · [Native results and counting method](PORTING-PARITY.md#december-3-pr-45-local-native-merge-checkpoint)

Porting is paused before native verification of the Windows ARM64 ConPTY
fix. The next step is to check the patched package on the Windows desktop.
[ConPTY acceptance criteria](#windows-arm64-conpty-encoding)

The December 4 integration used a common 3,001-file local snapshot
including the AppKit ownership, Java restore preview and Wayland
event-order fixes. These fixes still need to reach `main`.
All three local hosts passed formatting, strict workspace Clippy, one
documentation test and their functional suites. Apple Silicon passed
5,561 tests, Fedora ARM64 passed 5,580 and Windows ARM64 passed 5,410.
Both opt-in SSH reconnect cases passed on each host using its existing
workspace test executable. The independent peer verified all three
password and keyboard-interactive reconnect sequences. Repeat the
workspace, live SSH and release checks on the final candidate.
[Integrated ARM64 results](PORTING-PARITY.md#december-4-integrated-arm64-follow-up-checks)

The December 4 release preflight built the integrated source once on each
local ARM64 host, in parallel. The retained portable and installer packages
match their SHA-256 sidecars. Reuse these applications for desktop checks whose
runtime paths match the manifest. The compact hosted Scheduler Journal
fix was built and verified separately on Windows ARM64. Portable startup,
upgrade, removal, profile preservation and a packaged sandboxed SSH
session passed on every host.
Fedora reused the same application on X11 and native Wayland. Windows
loaded the bundled ConPTY DLL and console host under a standard account.
Final qualification still uses a fixed commit.
[Release-package preflight](PORTING-PARITY.md#december-4-local-arm64-release-package-preflight)

### ARM64 completion checklist

| Work to close | Remaining action and exit evidence |
| --- | --- |
| **1. Land the verified fixes** | Integrate the verified post-merge fixes for AppKit ownership, Java restore preview, Fedora tab drag, Logfile Manager focus and wheel reports, compact Scheduler Journal and Snippet Manager, and their regressions. Use the existing packages for unaffected desktop checks. [Candidate changes](#changes-required-for-the-arm64-candidate) |
| **2. Finish workflow and terminal parity** | Complete normal and compact dialogs, owner focus and draft handling. Exercise the remaining protected SFTP receiver and imported Java Scheduler combinations. Verify configured AI and web provider consent and cancellation and configured Qdrant recovery. Close the remaining SithTermFX key, reply, character-set, mode and resize cases. [Platform acceptance](#remaining-arm64-acceptance-by-platform) · [Native gates V1–V5](#native-acceptance-and-release-gates) |
| **In parallel, prepare the release prerequisites** | Qualify the OpenPGP and `crypto-bigint` fixes and obtain independent SSH review. Arrange signing on each platform, notarization and a 5K display on macOS, access to the configured services, and publication of a compatible signed Windows ARM64 runtime. [Release prerequisites](#arm64-release-prerequisites) |
| **3. Qualify one fixed commit** | Run formatting, strict workspace Clippy, workspace and documentation suites, and both live SSH reconnect cases on the three local ARM64 hosts. Build the release application once per platform. Record desktop regressions, signed package hashes, install, upgrade, removal, profile preservation, installed SSH isolation and same-host Java/Rust performance. [Execution order](#order-for-reaching-arm64-release-acceptance) · [Native gates V6–V7](#native-acceptance-and-release-gates) |

The first three rows can proceed concurrently. Build the final packages
after the required fixes have landed and the candidate commit is fixed.

The terminal Alt escape mode has desktop evidence on all three hosts.
The earlier Apple Silicon run matched four PTY sequences. The integrated
Fedora archive matched 50 sequences each on X11 and native Wayland, and
the integrated Windows ZIP matched 50 with bundled ConPTY under a
standard account. Carry mode 1039 into the candidate regression set.
[Desktop Alt escape mode](PORTING-PARITY.md#december-4-native-desktop-alt-escape-mode)

All ten ANSI profiles passed the native device-attribute and mode-query
batch. Apple Silicon, Fedora X11, Fedora native Wayland and Windows ARM64
with bundled ConPTY each matched 170 expected replies or silent cases.
The same applications verified live window-size replies and host-driven
resize across all ten profiles. Apple Silicon and both Fedora desktops
matched all 37 DEC control cases. The pre-fix Windows package matched
14 of 37 with bundled ConPTY and all 37 over pinned SSH. The 23 local
differences involved eight-bit controls.
[Native ANSI replies](PORTING-PARITY.md#december-4-native-ansi-device-and-mode-replies-on-arm64) · [Window sizing and eight-bit controls](PORTING-PARITY.md#december-4-native-ansi-window-reports-and-eight-bit-controls-on-arm64)

The long Diagram flowchart now has native export and source-jump evidence
on Apple Silicon, Fedora X11 and native Wayland, and Windows ARM64.
Scrolling to the last node preserved complete 298 × 2,498 SVG and PNG
exports. The last node focused line 17. The Fedora and Windows checks
reused the locally built release applications.
[Native Diagram evidence](#native-diagram-zoom-source-links-and-full-scene-exports)

The December 4 packages verified the saved and manual Logfile Manager
folder lifecycle on all three platforms. Live SSH logging also verified
registration and discovery after restart with the saved connection removed.
On Fedora native Wayland, reopening a detached Manager or the same Viewer
now passes the originating window for Wayland activation. The focused run
confirmed that both existing windows accept keyboard input immediately
after re-entry.
[Folder lifecycle](PORTING-PARITY.md#december-4-native-logfile-manager-folder-registration-on-arm64) · [Live SSH logfile evidence](PORTING-PARITY.md#december-4-live-ssh-logfile-discovery-on-fedora-and-windows-arm64) · [Logfile keyboard and Wayland re-entry](#logfile-keyboard-and-wayland-re-entry)

The comparison targets remain
Java v2.26.0 (`b235d91f2035`) and SithTermFX v1.2.7 (`8b02de38b7c6`).

### Remaining ARM64 acceptance by platform

The platform rows identify unfinished desktop work and the package checks
to repeat from the signed candidate. Fedora uses one application across
X11, native Wayland and the applicable Xwayland cases. Windows acceptance
uses the standard interactive account.

| Platform | Open desktop acceptance | Open distribution and performance checks |
| --- | --- | --- |
| **Apple Silicon** | Finish layout, owner focus and draft handling in Settings, AI Manager, connection dialogs and Scheduler across display sizes and scale changes. Carry the compact Connection Editor validation, Save, Discard and restart checks into candidate acceptance. Finish Qdrant HTTPS identity and recovery using a macOS-trusted endpoint. [Dialog inventory](#gui-dialog-design-parity) · [Connection Editor](PORTING-PARITY.md#december-4-apple-silicon-compact-connection-editor-geometry) · [Qdrant evidence](#arm64-qdrant-index-recovery) | The integrated DMG passed read-only mounting, copy, private install, upgrade, removal and packaged App Sandbox SSH. Repeat on the Developer ID-signed, notarized candidate and verify the staple and Gatekeeper. Repeat startup, idle memory and p95 input latency against Java, including a maximized window at 5,120 × 2,880. [DMG preflight](PORTING-PARITY.md#december-4-apple-silicon-installed-disk-image-preflight) · [Mac benchmark](#november-30-apple-silicon-release-preflight) |
| **Fedora ARM64** | Finish dialog drafts and owner focus, notifications, terminal cases, and the remaining Java restore and Scheduler cases. Repeat the verified detached Logfile Manager and Viewer re-entry on the Wayland candidate. Keep X11, native Wayland and Xwayland results separate. [Logfile focus](#logfile-keyboard-and-wayland-re-entry) Repeat the compact Connection Editor and Journal checks, immediate and queued tab transfer, and both SFTP pane drop workflows on the candidate. [Connection Editor](PORTING-PARITY.md#december-4-fedora-arm64-compact-connection-editor-geometry) · [Tab transfer](PORTING-PARITY.md#december-4-fedora-arm64-packaged-live-tab-transfer) · [Server drops](PORTING-PARITY.md#december-4-fedora-arm64-nautilus-drops-into-sftp) · [Local drops](PORTING-PARITY.md#december-4-fedora-arm64-nautilus-drops-into-the-sftp-local-pane) · [Journal details](PORTING-PARITY.md#december-4-long-scheduler-journal-details-on-fedora-and-windows-arm64) | The integrated RPM passed installation, upgrade, removal and a packaged sandboxed SSH PTY on native Wayland in a private RPM root. Repeat on the signed candidate with normal system transaction hooks. Verify runtime dependencies and helper paths for the applicable distribution formats. Repeat the paired Java/Rust startup, idle memory and terminal input measurements recorded on Fedora X11. [Fedora X11 benchmark](PORTING-PARITY.md#december-4-fedora-arm64-packaged-startup-memory-and-terminal-latency) · [RPM preflight](PORTING-PARITY.md#december-4-fedora-arm64-installed-rpm-preflight) · [Installed SSH](PORTING-PARITY.md#december-4-fedora-and-windows-arm64-installed-ssh-isolation) |
| **Windows ARM64** | Verify UTF-8 controls and character widths with the patched local ConPTY package. Complete the remaining snippet and primary dialog cases under a standard account. Repeat the detached Journal detail and restart checks on the candidate. The compact Connection Editor passed geometry validation, draft handling and focus return at 125% display scaling. Verify a configured Qdrant deployment. Once the compatible signed runtime is available, repair it through AI Manager, return to the selected model and obtain its first reply. [ConPTY acceptance](#windows-arm64-conpty-encoding) · [Snippet Editor](PORTING-PARITY.md#december-4-windows-arm64-detached-snippet-drafts) · [Connection Editor](PORTING-PARITY.md#december-4-windows-arm64-compact-connection-editor-geometry) · [Journal details](PORTING-PARITY.md#december-4-long-scheduler-journal-details-on-fedora-and-windows-arm64) · [Qdrant evidence](#arm64-qdrant-index-recovery) · [Runtime evidence](PORTING-PARITY.md#windows-arm64-runtime-repair) | The integrated MSI passed installation, upgrade at the registered path, removal and a packaged sandboxed SSH PTY. The standard desktop reopened a local shell with bundled ConPTY. Repeat on the signed candidate and verify Authenticode. Repeat the paired startup, idle memory and terminal latency checks using the published emulated x64 Java package on the same ARM64 desktop. [Windows benchmark](PORTING-PARITY.md#december-4-windows-arm64-packaged-startup-memory-and-terminal-latency) · [MSI preflight](PORTING-PARITY.md#december-4-windows-arm64-installed-msi-preflight) · [Installed SSH](PORTING-PARITY.md#december-4-fedora-and-windows-arm64-installed-ssh-isolation) |

Keep the completed cases as focused candidate regressions. Apple Silicon
passed Settings font-scale Save, Cancel, focus return and restart in
normal and compact windows. Its integrated ZIP passed the nested AppKit
owner check at both sizes. The macOS status item created a terminal window
and quit the application with zero windows open. Escape in compact
Settings returned focus to the newly opened window. Fedora passed immediate
and queued native Wayland tab transfer, plus immediate transfer and Move Tab on X11 and
Mutter Xwayland. Native Wayland passed
Nautilus drops into both hosted and detached SFTP panes, including
scrolled folder rows. The Windows ZIP passed separate same-pane approvals,
renewed approval after SSH and model-worker contention, and Planning
through questions, options, report, save/reopen and cancellation.
[Mac Settings](PORTING-PARITY.md#december-4-apple-silicon-settings-font-scale-drafts) · [Mac AppKit package](PORTING-PARITY.md#december-4-local-arm64-release-package-preflight) · [Mac status item](PORTING-PARITY.md#december-4-apple-silicon-packaged-status-item) · [Fedora Xwayland transfer](PORTING-PARITY.md#december-4-fedora-arm64-xwayland-live-tab-transfer) · [Windows approvals](PORTING-PARITY.md#december-4-windows-arm64-packaged-same-pane-approvals) · [Windows Planning](PORTING-PARITY.md#december-4-windows-arm64-packaged-planning-replies-and-follow-up)

Quick Connect skill defaults passed normal and compact desktop checks on
all three platforms. Windows ARM64 now also has a compact visual result at
125% scaling. The filtered keyboard selection, Save as Default, Escape and
restart belong to the candidate regression set.
[Quick Connect workflows](PORTING-PARITY.md#december-4-quick-connect-skill-defaults-on-fedora-and-windows-arm64) · [Windows compact visual result](PORTING-PARITY.md#december-4-windows-arm64-compact-quick-connect-visual-check)

Across the three hosts, finish consent and cancellation with configured
AI and web providers. Finish protected SFTP and Java Scheduler adoption
for the remaining target and option combinations. Complete the terminal
key, reply, charset, mode and resize comparisons against SithTermFX.
Keep same-pane Run, Ask and Planning approvals and worker contention
in the candidate regression set. The tagged Java field dispositions
are recorded, and the remaining work is workflow verification and
fixing any gaps it exposes.
[Same-pane evidence](#run-ask-and-planning-on-one-ssh-pane) · [Java field audit](#remaining-field-and-identity-audit)

[Detailed native gates](#native-acceptance-and-release-gates) · [Dialog inventory](#gui-dialog-design-parity) · [Qdrant and restart](#arm64-qdrant-index-recovery) · [Windows banner lifecycle](PORTING-PARITY.md#december-3-windows-arm64-coding-agent-banner-activation) · [Windows runtime evidence](PORTING-PARITY.md#windows-arm64-runtime-repair)

### Changes required for the ARM64 candidate

- **Carry the integrated post-merge fixes into the candidate.** Nested
  AppKit dialog ownership, restore preview notes for 19 Java-only and
  device-local fields, and immediate Wayland tab drag passed the local
  checks. The Wayland event-order regression passed with the compiler
  idle and with queued input during compilation. Include the separately
  verified compact Scheduler Journal layout and ANSI mouse regression.
  Repeat their focused checks on the release candidate.
  [AppKit ownership](PORTING-PARITY.md#december-3-macos-nested-ai-manager-file-review) · [Java restore fields](#remaining-field-and-identity-audit) · [Wayland tab drag](PORTING-PARITY.md#december-4-fedora-arm64-wayland-tab-transfer-with-queued-input) · [Scheduler Journal](PORTING-PARITY.md#december-4-compact-hosted-scheduler-journal) · [ANSI mouse reports](#ansi-mouse-input-reports)
- **Carry the native Wayland Logfile Manager focus fix into the candidate.**
  The terminal shortcut activates the existing detached Manager and Find
  accepts input without a pointer click. The Manager reactivates a minimized
  Viewer with its previous search intact. The same Fedora build passed the
  X11 keyboard regression. Repeat both focus paths on the release candidate.
  [Keyboard and focus acceptance](#logfile-keyboard-and-wayland-re-entry)
- **Include the Fedora X11 wheel-event fix.** The integrated archive sent
  two SGR reports for a single legacy wheel detent. The X11 input adapter
  now converts the press into a scroll step and ignores its release. One
  local Fedora ARM64 build verified all four wheel directions on X11 and
  smooth scroll on native Wayland. Separate follow-ups verified all four
  legacy wheel directions on rootful Xwayland and in rootless Mutter
  Xwayland. The Mutter run also verified four discrete scroll directions.
  Repeat the wheel checks on the fixed release candidate.
  [Native wheel evidence](PORTING-PARITY.md#december-4-ansi-mouse-report-reference) · [Xwayland comparison](PORTING-PARITY.md#december-4-fedora-xwayland-terminal-wheel-reports)
- **Carry the compact Snippet Manager fix into the candidate.** The
  corrected layout keeps snippet rows visible in the 620 × 500 client
  and scrolls the wrapped action area. Apple Silicon, Fedora X11 and
  native Wayland, and Windows ARM64 passed row selection and scrolling
  to the lower action from one local build per platform. Repeat the
  compact layout and divider checks on the fixed candidate.
  [Native divider and compact layout](#native-snippet-manager-divider)
- **Finish the focused parity work.** Compare the remaining dialog layouts
  and keyboard bindings, Java Scheduler options and the terminal key,
  mode and resize cases against the tagged references. The implementation
  work includes remaining dialog grouping, spacing, keyboard bindings
  and footer reachability. Record the disposition of each Java option
  that maps to a native policy, requires explicit adoption or still
  needs an implementation. For Scheduler, continue with the remaining
  protected file actions and exact Teamwork routes.
  [Implementation and acceptance](#confirmed-implementation-work) · [Java field audit](#remaining-field-and-identity-audit) · [Terminal and desktop gates](#native-acceptance-and-release-gates)
- **Close release qualification on one commit.** Record the candidate
  commit and package hashes. Run the full native suites and both opt-in
  live SSH reconnect cases from that source. Record the platform-specific
  package results above and close the security and external prerequisites
  below before marking all three ARM64 platforms complete.
  [Local build workflow](#shorter-build-and-verification-cycles) · [Release gates](#native-acceptance-and-release-gates)

#### Windows ARM64 ConPTY encoding

The working-tree patch selects UTF-8 by default for local Windows DEC
sessions and encodes eight-bit control sequences for the ConPTY channel.
The Apple Silicon terminal suite passed with the new VT420 regression.
The Windows ARM64 build stopped at the pause, before the patched package
could be tested. The earlier three-platform results cover the pre-fix source.
[Windows control runs and pre-fix package](PORTING-PARITY.md#december-4-windows-arm64-conpty-encoding)

On resumption, run the terminal suite and build the release application
once on the Windows ARM64 VM. Use that package with bundled ConPTY and
a standard interactive account for the nine VT420 probes. Check seven-bit
and UTF-8 (`C2 9B`) device replies. A UTF-8 device query must leave the
cursor at row 1, column 1. Both forms of cursor movement must reach row 2,
column 9. `A` and `é` must each advance one cell and `界` two. For a lone
`9B`, expect only the follow-up cursor report. Carry the seven eight-bit
profiles and the raw SSH reply checks into final candidate verification.
[VT420 package verifier](target/verification/conpty-utf8-arm64-20261204/fixture/verify-desktop.py)

### ARM64 release prerequisites

| Work | What closes it |
| --- | --- |
| **Cryptography and independent SSH review** | Qualify compatible remediation for the affected `crypto-bigint` and OpenPGP RSA paths under the agreed cryptography constraints. Record native OpenPGP and SSH interoperability and obtain the independent SSH review. [Dependency evidence](PORTING-PARITY.md#december-3-cryptography-dependency-refresh) |
| **Configured services and published Windows runtime** | Use configured AI, web and Qdrant endpoints for the outstanding provider cases. The December 4 publisher recheck found Windows CPU and Vulkan assets for x86-64 in the latest stable release, `llama-b11727-kortty2`. The compatible Windows ARM64 `b11727-kortty3` package passed the native local API smoke test. Publish it with a trusted signed index, then verify repair, return to the selected model and the first model reply in AI Manager. [Publisher assets](https://github.com/chardonnay/kortty-llama-runtimes/releases/tag/llama-b11727-kortty2) · [Windows runtime evidence](PORTING-PARITY.md#windows-arm64-runtime-repair) |
| **Mac signing and 5K measurement** | Use a Developer ID signing and notarization environment and a Mac display offering 5,120 × 2,880. At 5,120 × 2,160 the integrated ZIP started sooner, used less idle memory and had lower local terminal p95 latency than Java v2.26.0. Repeat on the signed candidate and include the maximized 5K latency check. [Startup and memory](PORTING-PARITY.md#december-4-apple-silicon-packaged-startup-and-idle-memory) · [Terminal latency](PORTING-PARITY.md#december-4-apple-silicon-packaged-local-terminal-input-latency) · [Signing and display preflight](#november-30-apple-silicon-release-preflight) |
| **Fedora and Windows package qualification** | Prepare Fedora package signing and a normal system RPM transaction on the ARM64 guest. Prepare Windows Authenticode signing and verify the installed app under a standard interactive account. Record each candidate's signature verification, upgrade, removal and installed SSH isolation. [Fedora RPM preflight](PORTING-PARITY.md#december-4-fedora-arm64-installed-rpm-preflight) · [Windows MSI preflight](PORTING-PARITY.md#december-4-windows-arm64-installed-msi-preflight) |

The three-host acceptance batch covers ARM64. Track Intel macOS, Windows x64
and Linux x86-64 in the broader release matrix. Real IBM/HP and physical serial
checks remain deferred. Accessibility tests are excluded on all platforms.

### Post-merge evidence and candidate inputs

The first desktop batch used the merged source tree. Apple Silicon reused
the verified release executable. Fedora and Windows ARM64 each used one
native debug application for those desktop cases. On the Mac the fixture
loaded stored Java fallback geometry. Ordinary mouse input moved the
selected snippet to the Editor. The Manager opened at 1,120 pixels and
the Editor at 896 pixels before and after restart. Both app processes
quit normally. This fixture starts with stored geometry from the restore
format. Alternatives, Improve, Migrate and AI Review each used their own
stored geometry. The improvement flow sent one explicitly reviewed
request to a loopback fixture. Dismissing its diff preserved the saved
snippet library. A separate tagged archive import restored all six
snippet geometry records after restart and opened the two library and
editor windows with their independent widths.
Fedora verified independent Manager and Editor placement on X11 and
independent sizes on Wayland before and after restart. All four Fedora
processes in the restart runs quit normally. On Windows
ARM64, a standard account verified Cancel, staging the destination,
both PDF variants, the remembered folder after restart, and protection
of existing exports. The same Windows build then restored the tagged
encrypted Java archive in a fresh profile and displayed its default AI
Agent Design after restart. A separate 600 × 320 logical-pixel Editor
kept its draft and full outline hint visible during close review. Keep
editing restored the Find form, and Discard and close closed the editor.
The 520 × 280 logical-pixel hosted Editor also restored Find, discarded
the draft, and left the peer tab and both source files intact. All six
Windows processes in these successful runs quit normally.
[Apple Silicon placement results](PORTING-PARITY.md#december-3-apple-silicon-detached-snippet-editor-placement)
· [Fedora X11 and Wayland placement results](PORTING-PARITY.md#december-3-fedora-detached-snippet-editor-placement)
· [Windows native PDF workflow](PORTING-PARITY.md#december-3-native-snippet-report-destination)
· [Agent Design restore](PORTING-PARITY.md#december-3-java-agent-design-archive-identities)
· [Windows compact Editor](PORTING-PARITY.md#december-3-windows-arm64-compact-editor-close-review)

Apple Silicon, Fedora ARM64 on X11 and Wayland, and Windows ARM64
verified the tagged archive preview and restart for the
[19 Java-only and device-local fields](#remaining-field-and-identity-audit).
Both VMs also imported the tagged snippet geometry archive and opened
the Manager and detached Editor at their independent sizes. The two
archive cases reused one local native build per VM, taking 9m 47s on
Fedora and 10m 53s on Windows. These runs verified the follow-up restore
preview patch. The nested AI Manager review required a separate AppKit
owner-chain fix and passed its focused native checks on Apple Silicon.
Include both local patches in the frozen release candidate and carry
forward their targeted regressions. The tagged restore dispositions are
recorded. The open migration work is the workflow evidence for the
remaining settings, scheduling options and target combinations.
[Native VM archive results](PORTING-PARITY.md#december-3-fedora-and-windows-tagged-java-archive-desktop-checks) · [AppKit fix and regression](PORTING-PARITY.md#december-3-macos-nested-ai-manager-file-review) · [Restore dispositions](#remaining-field-and-identity-audit)

#### Logfile keyboard and Wayland re-entry

Using the December 4 packages, Apple Silicon and Windows ARM64 verified
six-row keyboard selection, single-row Viewer opening, the line-17 jump
and Find at line 237. Closing the Viewer preserved the Manager selection.
Find filtered the Manager, and Escape from Delete review preserved the
filtered selection and all six file hashes. Both applications quit normally.
The Fedora baseline reached the same Viewer search on X11 and Wayland.
[Mac and Windows acceptance](PORTING-PARITY.md#december-4-native-logfile-manager-selection-search-and-cancellation-on-arm64)

The native Wayland baseline kept its selected row after Manager re-entry
while the filter stayed empty. With the local correction, the terminal
shortcut activated the existing Manager. The compositor transferred
keyboard focus, Find filtered the catalogue, and Escape from Delete
review preserved the filtered selection and all file hashes. Selecting the
same logfile also reactivated its minimized Viewer. Its previous search
stayed visible and the next keyboard search reached line 17. Fedora used
one application for Wayland and X11, including keyboard Badge Apply,
Export cancellation and byte-identical export. Windows ARM64 passed the
same Badge and Export cases using the existing release package. Carry
these focused cases into candidate acceptance.
[Wayland baseline](target/verification/logfile-keyboard-arm64-20261204/fedora/wayland/manager-find-filter.png) · [Fedora correction and X11 regression](PORTING-PARITY.md#december-4-fedora-arm64-logfile-manager-re-entry-and-x11-regression) · [Combined verification](target/verification/logfile-keyboard-arm64-20261204/verified.json) · [Activation change](src/workspace/logfile_access.rs)

### Order for reaching ARM64 release acceptance

1. Reuse the existing local builds for the open desktop cases where the
   source matches. Group dialog, Java Scheduler, protected SFTP and
   terminal checks by desktop. Run routine Fedora compositor checks with
   the compiler idle and keep the Wayland contention test separate.
   Fix reproducible gaps by subsystem. Group changes before rebuilding
   on affected hosts, then reuse one build per host for the related
   cases. Use the existing package for unaffected runtime paths. Record
   the source revision, platform, setup and result for each check.
   [AI Manager cases](#remaining-ai-manager-native-cases) · [File operations](#file-operation-contracts-to-preserve) · [Native gates V1–V5](#native-acceptance-and-release-gates)
2. In parallel, qualify fixes for the affected `crypto-bigint` and
   OpenPGP RSA dependency paths and arrange the independent SSH review.
   Prepare the [external release prerequisites](#arm64-release-prerequisites)
   and run configured service checks as access becomes available.
3. Freeze one candidate commit after the required fixes. Build and verify
   locally on the three ARM64 hosts in parallel. Reuse the native workspace
   test executable for both opt-in live SSH reconnect cases. Build the
   release application once per host and reuse it across the candidate
   desktop checks and distribution formats. Use the same Fedora application
   for native Wayland, X11 and the applicable Xwayland cases. Run the
   desktop checks with the compiler idle and keep one Cargo target directory
   per working tree.
   Run formatting, strict workspace Clippy and the functional and
   documentation suites. Measure Java and Rust startup, idle memory and
   p95 input latency on the same host for each platform. Retain the package
   checksums and keep the acceptance evidence tied to the candidate commit.
   Close each platform row when its required desktop, installation, upgrade,
   removal, isolation, signature and performance checks pass on the candidate.
   Use GitHub-hosted native build jobs only on explicit request.
   [Local build workflow](#shorter-build-and-verification-cycles) · [Release gates V6–V7](#native-acceptance-and-release-gates)

The next targeted migration batch added the Java UI font scale stamp to
imported dialog bounds. Apple Silicon and Fedora ARM64 passed 181 focused
tests each, and Windows ARM64 passed 175. Formatting and strict application
Clippy passed on all three platforms. Apple Silicon, Fedora X11 and
Wayland, and Windows ARM64 verified an encrypted Java backup import,
restart, and Quick Connect and AI Manager sizes at matching and different
font scales. Apple Silicon, X11 and Windows also verified restored positions.
[Java dialog geometry check](PORTING-PARITY.md#december-3-java-dialog-geometry-at-different-font-scales)

Fedora ARM64 verified two lost OpenSSH replies during recurring protected
folder publication. The helper restored the original before publication
and kept the replacement after publication. Both outcomes required a fresh
approval after a full desktop restart on X11 and Wayland. Both desktops
passed with the same native build.
[Recurring protected folder check](PORTING-PARITY.md#december-3-recurring-protected-folder-publication-recovery) · [Desktop restart](PORTING-PARITY.md#december-3-desktop-restart-after-protected-folder-reply-loss)

The renamed local Scheduler group case passed review, cancellation and
restore after restart on Apple Silicon, Fedora X11 and native Wayland, and
Windows ARM64. The exact two-route match was offered and the incomplete and
wrong-route groups were absent. Cancel left the saved catalogue unchanged.
Merge on Restart kept the Java order, used the selected saved group and
restored the job disabled. Other imported Scheduler action and target
combinations remain in the field audit.
[Renamed group results](PORTING-PARITY.md#december-4-java-scheduler-group-reassignment-on-arm64)

The direct Scheduler target case passed on the same desktops. Review
offered both matching saved identities and excluded candidates whose
main or jump port differed. Changing the private connection catalogue
after selection invalidated that review. A new review restored the
selected identity and both endpoints after restart with the job disabled.
[Direct route results](PORTING-PARITY.md#december-4-java-scheduler-direct-route-reassignment-on-arm64)

The startup case also passed on all four ARM64 desktops. Changing the
selected profile's jump port after queueing left the restore pending and
blocked startup before any job was written. Back preserved the pending
record. Confirmed discard led to a new review and successful restore
against the other matching profile, with the edited route retained and
the job disabled. These cases cover saved local routes.
[Startup recovery results](PORTING-PARITY.md#december-4-java-scheduler-startup-rejects-a-changed-route-on-arm64)

A mixed local and Teamwork group from a tagged Java backup was also
verified on the four ARM64 desktops using a registered SSH key and a
pinned host key. Adding a group member after queueing blocked startup
before job publication. After the original membership returned, a fresh
review restored the job disabled with its original target order and
source. A same-named group from a different source was omitted. All four
desktops also restored the group with a host- and user-scoped Vault password
and omitted it when the credential was scoped to another host. After manual
start, each app executed the fixed command on the two pinned SSH endpoints
in archive order and recorded one successful run. Additional imported
actions still need native checks.
[Registered-key restore](PORTING-PARITY.md#december-4-java-scheduler-teamwork-group-restore-on-arm64) · [Vault-password restore and firing](PORTING-PARITY.md#december-4-java-scheduler-teamwork-vault-password-restore-and-firing-on-arm64)

Apple Silicon, Fedora X11 and native Wayland, and Windows ARM64 also adopted
and ran a protected ZIP job imported from Java. Cancel preserved the saved
draft. A new review saved the passwordless sudo approval and the local path
chosen on that device. After restart, the manual run used a pinned OpenSSH
route and the installed korTTY helper. Each server ZIP was root-owned with
mode `0600`. The local copy matched its SHA-256 digest and retained the Java
member paths and exclusion.
[Protected ZIP adoption and firing](PORTING-PARITY.md#december-4-java-scheduler-protected-zip-adoption-and-firing-on-arm64)

The same four desktops also adopted an imported AES-256 ZIP job with a new
Vault archive password and a separate sudo password scoped to the exact SSH
host, port and account. After restart, the locked Vault blocked the first
manual run. After unlocking, the job ran through the installed V2 helper.
The local ZIP matched the server digest and decrypted with the selected
password. The original Java archive password was refused. All four desktops
also passed the passwordless sudo variant with a Vault containing only the
archive password. The locked attempt published no output. After Vault unlock,
the installed V1 helper created the archive and the local copy matched it.
[Password ZIP with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-vault-sudo-on-arm64) · [Password ZIP with passwordless sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-passwordless-sudo-on-arm64)

The same desktop builds and installed V1 helper passed TAR and TAR.BZ2
adoption. Cancel preserved each imported draft. After renewed approval and
restart, the manual runs published new archives with the complete Java
member paths and exclusion. TAR.BZ2 retained bzip2 level 3. All local copies
matched their server digests.
[TAR and TAR.BZ2 results](PORTING-PARITY.md#december-4-java-scheduler-tar-and-tarbz2-adoption-on-arm64)

Apple Silicon, Fedora X11 and Wayland, and Windows ARM64 verified checked
reuse of the server ZIP and its local copy with passwordless sudo. Three
manual firings per desktop created the archive and replaced it twice. ZIP
retained a member removed from the current source. Both displaced versions
had matching digests in local and server recovery. Fedora X11 also verified
refusal of a server receiver changed to mode `0640`.
[Checked ZIP reuse](PORTING-PARITY.md#december-4-java-scheduler-checked-zip-reuse-on-arm64)

The same native desktop builds verified checked TAR reuse at two successive
calendar deadlines. The imported one-minute interval survived adoption and
restart while the job stayed disabled. After explicit enable and Save, the
first deadline published the server archive and local copy. The second
rebuilt the TAR from the changed source. Both recovery copies matched the
first archive, and the job was disabled again.
[Scheduled TAR reuse](PORTING-PARITY.md#december-4-java-scheduler-calendar-tar-reuse-on-arm64)

All four desktop sessions also verified checked TAR.BZ2 reuse after importing
a Chain successor and its predecessor. A predecessor failure left both
paths vacant. Two subsequent successful predecessor runs created and
replaced the archive through dependency dispatch. The second publication
rebuilt the member list from the current source, retained bzip2 level 3 and
preserved the first archive in local and server recovery.
[Chain TAR.BZ2 reuse](PORTING-PARITY.md#december-4-java-scheduler-chain-tarbz2-reuse-on-arm64)

The four sessions also reused an imported AES-256 ZIP path with Vault-backed
sudo. After the first publication and a restart, the locked Vault blocked
replacement and preserved both copies. Unlocking allowed the replacement to
publish. The current report was updated, the unmatched ZIP member stayed in
the archive, and both recovery copies matched the previous archive. The
operator's native archive password decrypted each version.
[Password ZIP reuse with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-reuse-with-vault-sudo-on-arm64)

All four desktop sessions restored an imported symbolic permission change
as a disabled draft with its exact Teamwork SSH route and host-key pin.
Cancel preserved the draft and renewed review saved the passwordless sudo
approval. After restart, a changed catalog port blocked execution. Restoring
the original route allowed the approved `u+x,g+r` change from `0600` to
`0740` with the same file contents, inode and ownership. Continue with the
other protected file operations and recurring or grouped route cases.
[Teamwork permissions and route verification](PORTING-PARITY.md#december-4-java-scheduler-teamwork-permissions-on-arm64)

### Next milestones in priority order

| Work to close | Next action | Completion evidence |
| --- | --- | --- |
| **1. Primary dialogs and sign-in** | Compare the remaining Settings, AI Manager, Connection Manager, Connection Editor, Quick Connect and Scheduler screens with tagged Java. Windows ARM64 passed 249 local AI tests, including seven repair navigation cases. The compatible CPU candidate passed native build and API checks. Schedule the operator's repair workflow when its signed package is hosted. | Record normal and compact layouts, ownership, visible focus, Save, Cancel and restart. For the Windows repair, install through AI Manager, return to the selected model and obtain its first reply. [Windows runtime results](PORTING-PARITY.md#windows-arm64-runtime-repair) · [Dialog inventory](#gui-dialog-design-parity) · [Signed runtime release](https://github.com/chardonnay/kortty-llama-runtimes/releases/tag/llama-b11727-kortty2) |
| **2. Java restore, Scheduler and file transfers** | Fedora ARM64 verified route adoption and cancellation before helper startup for an imported manual job. The recurring protected upload also passed interruption during publication, full desktop restart and renewed approval on X11 and Wayland. Trace the remaining Java fields on fresh and populated profiles. | Record adopted, preserved and omitted values, the resulting file and journal, and repeat restore. Use the updated field triage to prioritize migration, including any device-local choice that needs explicit adoption. [Imported transfer](PORTING-PARITY.md#december-3-imported-scheduler-protected-folder-recovery) · [Desktop restart](PORTING-PARITY.md#december-3-desktop-restart-after-protected-folder-reply-loss) · [Field and identity audit](#remaining-field-and-identity-audit) · [Transfer contracts](#file-operation-contracts-to-preserve) |
| **3. Remaining desktop and terminal behavior** | Group window, split, notification, journal and recording cases by desktop session. Return and Backspace now match the ten ANSI profiles' newline and Alt modes. Xterm, VT420 and VT520 also support the documented Backarrow Key Mode. The packaged Windows ARM64 desktop also passed all 60 local Xterm and VT520 checks with the verified bundled console. Continue the remaining key, reply, mode, character set and resize comparisons by family. | Close the applicable V1–V4 rows across all 21 emulations and the native desktops. Record Fedora Wayland and X11 separately. Real IBM/HP and physical serial checks retain their agreed deferred status. [ANSI Return and Backspace](#ansi-return-and-backspace) · [Backarrow Key Mode](#ansi-backarrow-key-mode) · [Native acceptance matrix](#native-acceptance-and-release-gates) |
| **4. AI, agents and editor** | Exercise configured model and web providers, signed runtime selection and fallback, and the remaining Qdrant HTTPS cases. Apple Silicon, Fedora X11 and Wayland, and Windows ARM64 verified loopback recovery and replacement. Fedora native Wayland and Windows ARM64 verified HTTPS certificate rejection and recovery. Apple Silicon verified rejection of an untrusted HTTPS endpoint. Apple Silicon, Fedora native Wayland and Windows verified Vault selection, locked refusal and renewed search after unlock. Reuse an editing session to check source jumps after edits, retained analysis across restart and diagram/PDF exports. | Record the outstanding provider, approval, storage and export cases on the applicable desktops. [AI Manager cases](#remaining-ai-manager-native-cases) · [Qdrant recovery](#arm64-qdrant-index-recovery) · [Editor, snippets and diagrams](#editor-snippets-and-diagrams) |
| **5. One release candidate** | Close the residual work-package, policy, distribution and help audits. Freeze one commit for full functional suites, release packages and the applicable V1–V7 checks. | Record package hashes, installation, upgrade, removal, isolation, signatures, macOS notarization and the same-host Java/Rust startup, idle memory and p95 input-latency measurements, including 5K macOS. Close the independent SSH review and dependency findings. [Work packages](#work-package-references) · [Distribution and help](#distribution-help-and-residual-product-audits) · [Release gates](#native-acceptance-and-release-gates) |

**SSH sign-in verified.** Apple Silicon, Fedora ARM64 and Windows ARM64
passed both live cases after a real TCP cut. A password from the unlocked
Vault restored the original pane automatically. A fresh keyboard-interactive
challenge stopped the automatic attempt before sending an answer.
Explicit Reconnect presented a fresh prompt and restored the original
pane after the operator answered. The peer verified the attempt and answer
sequence on all three hosts. The separate two-hop, Vault key-passphrase
and Teamwork catalog cases also have native evidence on all three.
[Live password checks](PORTING-PARITY.md#december-2-live-ssh-password-reconnect-and-windows-runtime-repair) · [Verification record](target/verification/porting-native-auth-runtime/verified.json) · [Earlier credential cases](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks)

The follow-up started the two reconnect tests on all three hosts within
the same UTC second. The SSH peer confirmed the expected attempts and
answers for each host. The full suites also passed all seven AI Manager
runtime repair navigation cases on each platform.
[Follow-up evidence](PORTING-PARITY.md#december-3-native-arm64-workspace-and-live-ssh-follow-up)

The December 3 check and its integration recheck verified the publisher's
detached llama.cpp index signature against the Rust trust key. Both fetched
the same index digest. The current index lists Windows x86-64 packages.
The Windows ARM64 repair test still needs a compatible Windows aarch64
entry and its published package. A fresh check confirmed the current
published signature and found only Windows x86-64 entries.
[Latest publisher check](target/verification/java-vault-startup/publisher-runtime-index-recheck.json) · [Signed index recheck](target/verification/three-arm64-common-20261203/runtime-index/publisher-runtime-index.json)

GitHub reports `llama-b11727-kortty2` as immutable. Its Windows assets
cover x86-64 CPU and Vulkan. The producer patch also applies to Java
revision `d41c94d05373`. That revision built the `b12865` CPU candidate
natively on Apple Silicon, Fedora ARM64 and Windows ARM64. Each archive
passed model discovery, HTTP 401 before authentication, streamed chat
and embedding requests with the Rust client's launch parameters.

The `b12865` producer records minimum application version `2.26.2`
under API contract 1. The current Rust client enforces compatibility
version `2.26.0` for catalog selection and installed-package receipts.
The earlier native Windows ARM64 `b11727-kortty3` candidate records
minimum version `2.21.0` under the same API contract. It is the prepared
candidate for a release compatible with the current Rust client. Publish
a compatible Windows ARM64 package with a trusted signed index, then
verify AI Manager repair, return to the selected model and the first
reply on the Windows desktop.
[Public release](https://github.com/chardonnay/kortty-llama-runtimes/releases/tag/llama-b11727-kortty2) · [Native candidate verification](PORTING-PARITY.md#december-3-b12865-runtime-cpu-candidates-on-arm64) · [Rust version check](src/local_ai/runtime_package.rs#L40)

### Shorter build and verification cycles

Compile on the designated local Mac, Fedora ARM64 VM and Windows ARM64
desktop. Keep one Cargo target per worktree and reuse each test executable
and desktop build within its batch. Run the required desktop cases with
ordinary keyboard and pointer input. Skip accessibility checks on every
platform. The PR #45 runs used this local build arrangement.
[Repository instructions](AGENTS.md) · [Local merge checkpoint](PORTING-PARITY.md#december-3-pr-45-local-native-merge-checkpoint)

1. **Share each build within a batch.** On each platform, build the test binaries and any required worker once for the selected source and configuration. Run related filters and live fixtures against those binaries. Keep one Cargo target per working tree, isolate test profiles and clean after the last check in the series. In the last credential run, Fedora's first test build took 28 min 12 s and the five live tests took 21.29 s. Windows' test build took 12 min 05 s and the two live tests took 16.64 s. The later Cargo invocations reused the test builds in 0.72 s and 0.70 s respectively. [Fedora timings](target/verification/ssh-reconnect-auth/fedora.log) · [Windows timings](target/verification/ssh-reconnect-auth/windows-final.log) · [Artifact rules](AGENTS.md)
2. **Run the three native hosts in parallel.** Use this Mac, the Fedora ARM64 VM and the Windows ARM64 desktop under a standard account. Reuse the Fedora build for both display backends. If the VMs compete with the Mac for memory, stagger cold builds and overlap the test runs. Run interactions that need the same desktop focus in sequence and reserve quiet hosts for performance measurements. Skip accessibility tests on every platform. [Test availability](#current-test-availability)
3. **Use the shared controller at integration.** During edits, run the affected tests first. For cross-cutting changes and the fixed release candidate, distribute one frozen manifest and collect formatting, strict workspace Clippy, functional and documentation results on each host. Reuse each platform's workspace executable for both live SSH cases. Record timings, source hashes and stage exit codes together. Check the stage output when a VM task expires so a successful test set can be credited and a missing stage can be repeated. [Recorded integration](PORTING-PARITY.md#december-3-native-arm64-workspace-and-live-ssh-follow-up) · [Unix scratch runner](scripts/with-scratch.sh) · [Windows test runner](scripts/test-windows.ps1)

The December 3 integration used one controller to hash and distribute a
common source snapshot, then collect the native results. The parallel
batch reached the last initial Clippy result in 18m 51s. The individual
workspace, documentation and Clippy stages totaled 49m 16s. Windows spent
the longest in its cold test build, at 10m 45s.
[Measured integration stages](PORTING-PARITY.md#december-3-integration-on-a-common-native-arm64-snapshot)

The follow-up used the same parallel arrangement and one cold test
build per host. The batch took 19m 31s from the first formatting check
to the final Clippy result. The individual workspace, documentation and
Clippy stages totaled 50m 05s. The Windows cold test build remained the
longest at 11m 05s.
[Follow-up timings](PORTING-PARITY.md#december-3-native-arm64-workspace-and-live-ssh-follow-up)

The Apple Silicon backup-encryption batch took 8m 17s to compile the
application test binary and 7.39s to execute 13 focused tests. Reusing the
application test executable across related restore cases saves a separate
compile for each case.
[Backup test timings](target/verification/java-backup-encryption-mode/apple-silicon-tests.log)

In the SSH password batch, the 16 GiB Fedora guest exhausted its 8 GiB
swap during GNU linking. After more than 16 minutes, the run reused the
same object files and completed the LLD link in 16 seconds. Use the
verified LLD configuration for the next comparable Fedora run and record
link time and peak memory. Start cold VM builds in stages when the host
shows memory pressure and run the resulting test programs in parallel. On
Fedora, run compositor timing checks after the test harness finishes
compiling. The December 4 harness compiler used over 13 GiB of resident
memory on the 15 GiB guest and overlapped intermittent Wayland failures.
[Fedora link recovery](PORTING-PARITY.md#december-2-live-ssh-password-reconnect-and-windows-runtime-repair)

**Start external work in parallel.** Refresh the recorded `crypto-bigint`
and OpenPGP RSA findings and arrange independent SSH review. Establish access
to the configured providers, native Intel macOS and Windows x64 desktops,
Linux x86-64 package testing, Developer ID signing and notarization, and
a 5,120 × 2,880 Mac display. Record the owner and missing prerequisite for
each outstanding gate and continue the ready workflows while access is pending.
[Security and release gates](#native-acceptance-and-release-gates) · [Mac benchmark prerequisites](#november-30-apple-silicon-release-preflight)

**Optional scope decision.** The owner can settle full Monaco features,
third-party terminal effects and optional telemetry together. The proposed
first release keeps the agreed native editor navigation and the eleven
built-in effects. Moving any additional item to a later release requires an
explicit product decision. [Recorded scope](#scope-and-recorded-decisions)

### Verification history by revision

| Source and platform | Verification |
| --- | --- |
| December 4, integrated post-merge fixes, 3,001-file snapshot | Apple Silicon passed 5,561 functional tests, Fedora ARM64 passed 5,580 and Windows ARM64 passed 5,410. All three passed formatting, strict workspace Clippy, one documentation test and both opt-in live SSH reconnect cases. [Integrated checkpoint](PORTING-PARITY.md#december-4-integrated-arm64-follow-up-checks) |
| December 3, merged PR #45, tree `797d122be14d` | Local builds passed 5,561 Apple Silicon, 5,579 Fedora ARM64 and 5,410 Windows ARM64 functional tests with zero failures. Formatting, strict workspace Clippy and one documentation test passed on each host. The Apple Silicon release ZIP was verified against the same source. [Merged checkpoint](PORTING-PARITY.md#december-3-pr-45-local-native-merge-checkpoint) |
| November 30, Apple Silicon, 2,911-file snapshot | 5,472 workspace tests passed, zero failed, 247 ignored. Formatting, documentation tests and strict workspace Clippy passed. [macOS workspace run](#ansi-home-and-end-keypad-modes) |
| December 1, Windows ARM64, 2,947-file snapshot | 5,346 workspace tests passed under a standard account, zero failed, 105 ignored. All eleven earlier failures passed, including both SFTP cases. Formatting, documentation tests, strict workspace Clippy, release build and portable ZIP verification passed. [Windows workspace run](#december-1-windows-arm64-ai-manager-and-editor-recheck) |
| December 1, later Scheduler changes, Apple Silicon and Windows ARM64 | The Scheduler suite passed 325 tests on Mac and 326 on Windows. The six shared web tests passed on each. Both desktops exercised per-start lookup, model tools and later Swarm rounds in detached and hosted layouts with private provider fixtures. Four Windows Swarm runs used twelve real pinned SSH sessions. [Scheduler runtime results](#scheduler-web-review-during-a-run) |
| December 1, PR preparation, Apple Silicon, product commit `e04871e52505` | 380 tests passed across the terminal (299), jobs (45) and diagram (36) crates, with zero failures or ignores. Workspace formatting and strict Clippy for all targets in those three crates passed. [Commands and results](PORTING-PARITY.md#december-1-porting-checkpoint) |
| December 1, shared Settings frame, Apple Silicon and Fedora ARM64 | Each platform passed 155 Settings tests. The compact Font workflow passed on Apple Silicon, X11 and Wayland, including keyboard navigation, Save, restart and Cancel. Apple Silicon also passed formatting and strict application Clippy. [Settings frame results](PORTING-PARITY.md#december-1-settings-frame-and-font-controls) |
| December 1, Appearance and automatic scale, Apple Silicon and Fedora ARM64 | Each platform passed 155 Settings tests. The Mac compared three designs with Java and exercised the 160% compact form. Fedora verified automatic scale after restart on X11 and Wayland and the compact SFTP parallel transfer field on both backends. [Appearance results](PORTING-PARITY.md#december-1-appearance-settings) · [Fedora SFTP settings](PORTING-PARITY.md#december-1-fedora-sftp-settings) |
| December 1, SFTP presentation and validation, Apple Silicon and Fedora ARM64 | Each platform passed 155 Settings tests. Paired Java captures covered Normal and Primer Light on Apple Silicon and Fedora X11. The compact error and recovery flows passed on Apple Silicon, X11 and Wayland. [SFTP presentation and validation](PORTING-PARITY.md#december-1-sftp-settings-presentation-and-validation) |
| December 1, Window settings, Apple Silicon and Fedora ARM64 | Each platform passed 155 Settings tests. Paired Java captures covered Normal and Primer Light. The compact client passed encrypted output stepping, range validation, Save, restart and Cancel on Apple Silicon, Fedora X11 and Fedora Wayland. [Window settings](PORTING-PARITY.md#december-1-window-settings) |
| December 1, Security and Keyboard settings, Apple Silicon and Fedora ARM64 | Each platform passed 155 Settings tests. The compact clients verified Java security adoption, focus-scoped shortcut recording, conflict handling and activation after restart on Apple Silicon, Fedora X11 and Wayland. [Security and Keyboard settings](PORTING-PARITY.md#december-1-security-and-keyboard-settings) |
| December 1, AI Manager model controls, Apple Silicon and Fedora ARM64 | The compact clients verified model discovery, keyboard Save and restart on Apple Silicon, X11 and Wayland. The Mac passed 589 AI Manager tests on the profile-focus revision, then all 12 focused tests and strict application Clippy with the final wizard search change. Fedora passed 588 AI Manager tests with that final change. [Model controls and focus](PORTING-PARITY.md#december-1-ai-manager-model-controls-and-profile-keyboard-focus) |
| December 2, AI Manager connection-test results, Apple Silicon and Fedora ARM64 | Native loopback checks verified progress, success, failure and cancellation on the Mac, X11 and Wayland. The Mac passed 590 AI Manager tests, formatting and strict application Clippy. Fedora passed 589 AI Manager tests with the test binary linked by LLD. [Connection-test results and runtime comparison](PORTING-PARITY.md#december-2-ai-manager-connection-test-results-and-runtime-comparison) |
| December 2, AI Manager runtime inventory and repair, Apple Silicon and Fedora ARM64 | The final source passed 624 focused tests on the Mac and 625 on Fedora, with zero failures. Formatting and strict application Clippy passed on the Mac. Apple Silicon verified signed MLX and llama.cpp imports, CPU rejection for a Metal repair, return to the original model and its first successful reply. Fedora verified signed CPU installation, removal cancellation and explicit removal on X11, plus pending-state retention and Escape cancellation on Wayland. [Runtime inventory and repair](PORTING-PARITY.md#december-2-ai-manager-runtime-inventory-and-repair) |
| December 2, Quick Connect saved search and SSH key selection, Apple Silicon and Fedora ARM64 | Each platform passed 35 focused functional tests with zero failures. The live search and explicit profile selection passed on Mac, X11 and Wayland. Mac and X11 verified registered-key selection and persistence after an editor restart. The Mac also verified file-chooser cancellation and draft discard. [Saved search and key selection](PORTING-PARITY.md#december-2-quick-connect-search-and-ssh-key-selection) |
| December 2, Quick Connect group keyboard navigation, Apple Silicon, Fedora ARM64 and Windows ARM64 | The focused suite passed 24 tests on Apple Silicon, 24 on Fedora and 20 on Windows, with zero failures and one ignored per platform. The native runs on Mac, X11, Wayland and Windows confirmed explicit startup of the selected group. [Group keyboard navigation](PORTING-PARITY.md#december-2-quick-connect-group-keyboard-navigation) |
| December 2, Quick Connect recent connection details, Apple Silicon, Fedora ARM64 and Windows ARM64 | The focused suite passed 107 tests on Apple Silicon, 107 on Fedora and 103 on Windows, with zero failures and two ignored per platform. Mac, X11, Wayland and Windows verified hover details and a single recorded use from an explicit shortcut click. The Mac also verified persistence after restart. [Recent connection details](PORTING-PARITY.md#december-2-quick-connect-recent-connection-details) |
| December 2, Jump Server method controls, Apple Silicon, Fedora ARM64 and Windows ARM64 | All three platforms passed 28 focused tests. The Mac, X11, Wayland and Windows verified both method rows, a retained draft and the saved key path. Apple Silicon also verified the restored Browse focus and a discarded edit. [Jump Server method controls](PORTING-PARITY.md#december-2-jump-server-method-controls) |
| December 2, Scheduler target confirmation, Apple Silicon, Fedora ARM64 and Windows ARM64 | All three platforms passed five focused tests. The Mac verified search, selection, confirmation and cancel through native input in detached and hosted layouts. [Scheduler target confirmation](PORTING-PARITY.md#december-2-scheduler-target-confirmation) |
| December 2, Quick Connect recent button labels, Apple Silicon, Fedora ARM64 and Windows ARM64 | Mac and Fedora passed 26 focused tests each, and Windows passed 22. The native runs verified centered labels and ellipses on Mac, X11, Wayland and Windows. [Recent button labels](PORTING-PARITY.md#december-2-quick-connect-recent-button-labels) |
| December 2, Scheduler local path selection, Apple Silicon, Fedora ARM64 and Windows ARM64 | All three platforms passed four focused tests. Apple Silicon and Fedora X11 and Wayland verified native file, folder and destination selection. The hosted cancel and reopen flow passed on Apple Silicon and Wayland. Windows verified detached native file selection and keyboard reopening. [Scheduler local path selection](PORTING-PARITY.md#december-2-scheduler-local-path-selection) |
| December 2, Scheduler web settings and direct model tools, Fedora ARM64 | Detached X11 and hosted Wayland saved and reopened the automatic web settings. Both verified separate decisions for the request and its excerpts for search and webpage tools. [Fedora Scheduler web checks](PORTING-PARITY.md#december-2-scheduler-automatic-web-settings-and-direct-model-tools) |
| December 2, Scheduler later-round Swarm reviews, Fedora ARM64 | Detached X11 and hosted Wayland each verified separately approved requests, excerpts and SSH commands. Two successful Journal runs recorded eight closed, pinned SSH sessions. [Fedora Swarm results](PORTING-PARITY.md#december-2-scheduler-later-round-swarm-reviews-on-fedora) |
| December 2, Windows ARM64, `0e0a75c5a263` | Native formatting, strict workspace Clippy, 5,315 functional tests and one documentation test passed with a standard token. The suites reported zero failures, 105 ignored cases and 38 accessibility cases filtered out. [Windows ARM64 workspace recheck](PORTING-PARITY.md#windows-arm64-workspace-recheck) |
| December 2, automation journal controls, Apple Silicon, Fedora ARM64 and Windows ARM64 | Each platform passed two focused tests. Apple Silicon also passed two policy and transfer tests. The detached Mac Scheduler saved and reopened the edited journal settings, and compact detached and hosted layouts revealed the focused controls during keyboard traversal. [Automation journal verification](PORTING-PARITY.md#december-2-automation-journal-keyboard-controls) |
| December 2, disabled Scheduler journal preferences, `66af2c002f80` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed four focused tests. The Mac passed another five import, retention and capture-policy tests and verified disabling, saving, reopening and re-enabling in the detached Scheduler. [Disabled journal verification](PORTING-PARITY.md#december-2-scheduler-disabled-journal-preferences) |
| December 2, imported and protected Scheduler transfer controls, `718716b15e04` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed seven focused tests. The compact hosted Mac verified keyboard adoption, a separate transfer review, cancellation and restart with the saved disabled job. [Transfer form verification](PORTING-PARITY.md#december-2-scheduler-imported-and-protected-transfer-controls) |
| December 2, Scheduler transfer review decisions, `4a398b05d1e2` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed eleven focused tests. The detached Mac verified keyboard cancellation, restored focus, a local replacement preview, a saved upload approval and import adoption. The hosted Mac reopened and canceled a fresh review while preserving the saved approval. [Transfer review verification](PORTING-PARITY.md#december-2-scheduler-transfer-review-decisions) |
| December 2, protected Scheduler folders over pinned OpenSSH | The detached Mac verified a one-use protected merge and two recurring Chain firings. Fedora ARM64 passed live creation, merge and changed-receiver refusal for both directions and sudo modes, plus the one-use merges and the local receiver receipt test. Windows ARM64 passed 27 targeted tests. [Protected folder verification](PORTING-PARITY.md#december-2-protected-scheduler-folder-transfers-over-openssh) |
| December 2, Windows ARM64, `b81bc48c9eb8` | The native functional workspace run passed 5,319 tests and one documentation test with zero failures, 105 ignored tests and 38 accessibility cases filtered out. The 27 targeted tests and the isolated Journal CLI recheck also passed. [Windows ARM64 verification](PORTING-PARITY.md#windows-arm64-verification) |
| December 2, native Scheduler Calendar and Vault | Apple Silicon ran a Vault-backed upload and a passwordless download at three real calendar times over pinned OpenSSH to Fedora ARM64. Both created absent receivers, merged into the same directories with recoverable originals and blocked replaced receivers. The locked Vault prevented upload review before SSH authentication. [Calendar and Vault verification](PORTING-PARITY.md#december-2-live-protected-folder-calendar-and-vault) |
| December 2, imported Scheduler ownership by name, `ffbdeb1bf987` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed 46 focused tests. The detached Mac resolved the names on pinned Fedora OpenSSH and saved the disabled job. A separately enabled run changed only the test file group with file transfers and Scheduler sudo denied. [Ownership import verification](PORTING-PARITY.md#december-2-imported-scheduler-ownership-by-name) |
| December 2, hosted ownership and Windows ARM64 workspace, `49d071cff3b8` | The hosted Mac verified Cancel, fresh lookup, Save, reopening the disabled job and one successful SFTP change on pinned Fedora OpenSSH. Windows ARM64 passed 5,352 functional tests and one documentation test with zero failures, 105 ignored cases and 38 accessibility cases filtered. [Hosted ownership](PORTING-PARITY.md#hosted-macos-ownership-review) · [Windows workspace](PORTING-PARITY.md#windows-arm64-workspace-after-named-ownership) |
| December 2, compact Scheduler Journal columns, `7d3dfe0df21d` | The hosted Mac displayed the full status and ownership summary. Both compact Mac layouts let the operator read the full retained summary and sort the rows. macOS and Windows ARM64 passed ten focused tests each with no failures. [Journal layout and tests](PORTING-PARITY.md#compact-scheduler-journal-columns-and-retained-details) |
| December 2, ANSI Alt escape mode, `d4424f7b12b5` | The Rust core matched 1,000 key results across ten pinned ANSI profiles and five mode states. Apple Silicon, Fedora ARM64 and Windows ARM64 passed 300 terminal tests each and strict terminal Clippy. The Mac delivered four exact key receipts to a local PTY. [Alt escape mode](#ansi-alt-escape-mode) |
| December 2, ANSI host grid resize, `321899a7f1d0` | Ten ANSI profiles matched 110 pinned streams at three chunk sizes. The Mac verified grid and pixel reports over pinned Fedora OpenSSH. Mac and Fedora passed the native PTY and pointer tests. Windows ARM64 passed 5,355 functional tests and one documentation test with a standard token. [Host grid resize](#ansi-host-grid-resize) |
| December 2, Fedora native resize and workspace recheck, `423364af5a6d` | Fedora X11 and Wayland verified ANSI host and native window resize and retained all 24 PETSCII rows through height and width changes. Fedora passed 5,523 functional tests and one documentation test after two Unix PTY fixture corrections. The Mac passed both corrected cases. [Native terminal evidence](PORTING-PARITY.md#december-2-native-ansi-and-petscii-resize) · [Workspace recheck](PORTING-PARITY.md#december-2-three-platform-workspace-recheck) |
| December 2, visible Windows ANSI resize, `1602474bb8e9` | A standard-user, interactive ARM64 window verified the host resize, native viewport recalculation and the new pane cap in one SSH session. The rendered smaller grid and the peer's text-grid and pixel measurements were retained. [Visible Windows verification](PORTING-PARITY.md#december-2-windows-visible-ansi-resize) |
| December 2, Fedora ARM64 portable release, `1602474bb8e9` | The native release build, archive contents, checksum, CLI protocol and dynamic dependency checks passed. The extracted app started on X11 and Wayland and passed the terminal bell sequence on both. [Fedora release verification](PORTING-PARITY.md#december-2-fedora-arm64-portable-package-and-terminal-bell) |
| December 2, Keyboard Settings table | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed all 155 Settings tests and strict application Clippy. The Mac compared the Normal and Primer Light table layouts with the tagged Java captures. Fedora X11, Wayland and Windows verified compact selection, recording and Save. Windows reopened Quick Connect with F7 after a fresh application launch. [Keyboard table verification](PORTING-PARITY.md#december-2-keyboard-settings-table) |
| December 2, Keyboard Settings at 160% scale | Apple Silicon and Windows ARM64 retained rows under the fixed header in the 620 × 450 client and saved a shortcut removal from the scrollable editor. The Windows comparison identified clipped long cells at this size. [Apple Silicon](PORTING-PARITY.md#december-2-compact-keyboard-settings-at-160-scale) · [Windows ARM64](PORTING-PARITY.md#december-2-windows-arm64-compact-keyboard-settings-at-160-scale) |
| December 2, full Keyboard Settings columns | Columns size to their text and the table can scroll horizontally. Apple Silicon, Windows ARM64, Fedora X11 and Fedora Wayland verified horizontal movement, a fixed vertical header and Save from a scrolled selection at 160% scale. [Keyboard table verification](PORTING-PARITY.md#december-2-keyboard-settings-column-widths) |
| December 2, Windows ARM64 compact SFTP Settings | The 620 × 450 client rejected invalid parallel-transfer and ZIP compression values. Corrected settings survived a fresh app launch, and Cancel retained the saved values. [Windows SFTP verification](PORTING-PARITY.md#december-2-windows-arm64-compact-sftp-settings) |
| December 2, HP 700/92 ANSI parameter limit | The ANSI parser executes the first 16 parameters and consumes the remainder, matching the pinned Java core. Apple Silicon, Fedora ARM64 and Windows ARM64 each passed all 303 terminal tests and strict terminal Clippy. [HP ANSI parameter verification](PORTING-PARITY.md#december-2-hp-70092-ansi-parameters) |
| December 2, HP 700/92 ANSI parsing and status replies | The parser accepts question marks throughout the parameter list and uses them only for private mode changes. It defaults parameters above the signed 32-bit range to zero. Apple Silicon, Fedora ARM64 and Windows ARM64 each passed 304 terminal tests and strict terminal Clippy. [HP ANSI parser verification](PORTING-PARITY.md#december-2-hp-70092-ansi-parser-and-status-replies) |
| December 2, Java Workflow Script language preference | Restore fills an unset single-language choice and preserves an existing native value. Apple Silicon, Fedora ARM64 and Windows ARM64 each passed 54 backup-data tests, five Workflow Script tests and strict application Clippy. [Workflow Script import verification](PORTING-PARITY.md#december-2-java-workflow-script-language-preference) |
| December 2, global SSH connection retries, `1a765b7` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed 156 Settings tests, six Java terminal-default restore tests, two TCP tests and strict application Clippy. The Mac verified search, Save, restart and Cancel in the native Settings window. [SSH retry verification](PORTING-PARITY.md#december-2-global-ssh-connection-retries) |
| December 2, SSH terminal transport loss, `9572cf5` | All three platforms passed SSH library tests, 32 worker-runtime tests and strict application Clippy. Apple Silicon and Fedora ARM64 also passed three OpenSSH tests covering socket loss, liveness timeout, local cancellation and normal exit. [SSH transport loss verification](PORTING-PARITY.md#december-2-ssh-terminal-transport-loss) |
| December 2, automatic SSH reconnect, `4b166aa` | All three platforms passed 198 focused tests and strict application Clippy. The live OpenSSH test on Apple Silicon and Fedora ARM64 preserved the original tab, pane and focus. Fedora and Windows ARM64 also passed seven and four existing reconnect tests, respectively. [Automatic reconnect verification](PORTING-PARITY.md#december-2-automatic-ssh-reconnect) |
| December 2, Quick Connect and Teamwork SSH reconnect, `7033163` | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed 123 focused tests and strict application Clippy. Three live OpenSSH cases on Apple Silicon and Fedora ARM64 preserved the original tab, pane and focus. The Java XML reader now preserves the legacy retry and timeout defaults. [SSH route verification](PORTING-PARITY.md#december-2-quick-connect-and-teamwork-ssh-reconnect) |
| December 2, forwarded SSH transport loss, `6eadef3` | Windows ARM64, Fedora ARM64 and Apple Silicon each restored saved, Quick Connect and Teamwork sessions after a real TCP cut on a two-hop OpenSSH route. Each case kept the original tab, pane and focus. [Forwarded loss verification](PORTING-PARITY.md#december-2-forwarded-ssh-transport-loss) |
| December 2, SSH reconnect credential and catalog checks, `199af24` and `a684a31` | Apple Silicon, Fedora ARM64 and Windows ARM64 verified two separately encrypted keys with Vault-backed passphrases, the locked-Vault stop, explicit sign-in with one-off passphrases and rejection of an authenticated Teamwork replacement after catalog removal. [Credential and catalog verification](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks) |
| December 3, Java SFTP approvals and backup device settings | Apple Silicon, Fedora ARM64 and Windows ARM64 each passed all 42 archive and importer tests. The encrypted fixture confirmed omission reporting, local retention and repeat restore. Development targets and staging profiles were cleaned. [Archive verification](PORTING-PARITY.md#december-3-java-sftp-approvals-and-backup-device-settings) |

The common runtime code at `321899a7f1d0` passed functional workspace
checks on Apple Silicon, Windows ARM64 and Fedora ARM64. The Fedora
recheck used the Unix fixture corrections in `423364af5a6d`. The Mac
repeated both corrected cases. The remaining release gates still need
acceptance.
[December 2 workspace record](PORTING-PARITY.md#december-2-three-platform-workspace-recheck)

The AI Manager now shows the planned backend and verified runtime states.
The selected row owns the package actions, and a successful repair returns
to the original model for a separate Start or Test. The remaining runtime
checks include signed version selection, withdrawal and fallback on the
native desktops, Linux Vulkan and x64 packages, and the Windows ARM64
runtime inventory and repair workflow.
[Runtime inventory and repair](PORTING-PARITY.md#december-2-ai-manager-runtime-inventory-and-repair)

Quick Connect now shows live saved-connection matches and lets the user
choose a registered SSH identity from the private-key form. The Connection
Editor distinguishes an unselected registered key from an explicit key file.
[Saved-connection search and SSH key selection](PORTING-PARITY.md#december-2-quick-connect-search-and-ssh-key-selection)

Quick Connect now has a searchable AI skill list and explicit All, Clear
and Save as Default actions. The saved defaults apply to new ad hoc
connections. Selecting a saved connection loads its own assignments.
Apple Silicon passed 35 focused tests with the layout follow-up, including
the three skill picker regressions.
The normal Apple Silicon dialog saved and reopened both defaults. The compact
Primer Light dialog verified keyboard search and draft discard. The December 4
release applications on Fedora X11, native Wayland and Windows ARM64 also
verified wildcard filtering, keyboard selection, All across the filtered
catalogue, Save as Default, clearing a draft, Escape and reopening the saved
defaults after Quit. The compact Primer Light case also passed on both
Fedora backends and on Windows. The visible Windows client at 125 percent
scaling confirmed the search, focused row and reachable form actions.
Search and the measured actions align with Fedora X11 within 1.25 logical
pixels. Repeat these focused workflows on the release candidate. Java archives
serialize defaults as
`defaultConnectionAiSkillIds/skillId`. Restore now retains those references
for review in Quick Connect. The review can add unique bundled-skill matches
to the draft, and the user can choose local equivalents for other references.
Save as Default finishes the review. Apple Silicon, Fedora X11 and native
Wayland, and Windows ARM64 verified encrypted restore, draft discard, Save as
Default and repeated import with an existing local default. The fixture is
an AES-256 archive produced by the released Java client. Both Fedora sessions
used the same native application. The Windows checks used a standard account.
Apple Silicon and isolated Fedora passed 49 focused archive tests on matching
changed-source hashes. Windows passed 45 focused archive tests and 31 focused
layout tests. Carry the confirmed import sequence into candidate acceptance.
[AI skill picker](PORTING-PARITY.md#december-3-quick-connect-ai-skill-selection) · [Fedora and Windows picker results](PORTING-PARITY.md#december-4-quick-connect-skill-defaults-on-fedora-and-windows-arm64) · [Windows compact visual result](PORTING-PARITY.md#december-4-windows-arm64-compact-quick-connect-visual-check) · [Java skill defaults](PORTING-PARITY.md#december-3-java-quick-connect-skill-defaults)

The Open Group list now has one keyboard focus stop. Up, Down, Home and End
select and reveal a nonempty group. Tab reaches the footer with the selected
row still visible. Only an explicit Open Group action starts its members.
[Group keyboard navigation](PORTING-PARITY.md#december-2-quick-connect-group-keyboard-navigation)

The remaining Scheduler forms need compact-window checks for separate
nested decisions, retained drafts and field focus.
Quick Connect now shows the
endpoint, tag, recorded use count and last-used time on hover. Successful
starts update the local count. Java backups can supply usage data for newly
adopted profiles. Ordinary connection imports strip these fields. Recent
buttons now center their labels and add an ellipsis when the scaled text
exceeds the button width. The tooltip keeps the full name.
The Jump Server editor now keeps the password and key file rows in
fixed positions. The selected authentication method enables its own input
and the matching auxiliary options. The compact macOS comparison verified
method changes, retained drafts, Save, reopening the saved profile and
discarding an edit.
[Recent-connection evidence](PORTING-PARITY.md#december-2-quick-connect-recent-connection-details) · [Jump Server evidence](PORTING-PARITY.md#december-2-jump-server-method-controls)
[Recent button labels](PORTING-PARITY.md#december-2-quick-connect-recent-button-labels)

The Scheduler target dialog now keeps the selected targets when Down
moves focus out of search. Space toggles a target against the current
selection. Row confirmation checks that the row is still visible and
applies the reviewed batch to the draft. Transfer forms now offer native
file, folder and destination selection for local paths. A selection
updates the active draft field, and Save and transfer review remain
separate. The remaining Scheduler desktop acceptance is listed below.
[Scheduler target confirmation](PORTING-PARITY.md#december-2-scheduler-target-confirmation)
[Scheduler local path selection](PORTING-PARITY.md#december-2-scheduler-local-path-selection)

Scheduler outcome switches now update individual settings. Webhook edits
address the saved credential and check the current vault options. Both
groups support ordinary keyboard input in the Action form. The four
focused regressions passed on Apple Silicon, Fedora ARM64 and Windows
ARM64. The Mac, Windows, Fedora X11 and Fedora Wayland desktop forms
passed Save and application restart. The Fedora X11 and Wayland Scheduler
each delivered a failed run to a private HTTPS receiver and a FreeDesktop
notification service and recorded the delivery in the journal.
[Scheduler outcome notifications and webhook destinations](PORTING-PARITY.md#december-2-scheduler-outcome-notifications-and-webhook-destinations)

[Dialog acceptance](#gui-dialog-design-parity)

<a id="confirmed-implementation-work"></a>

### Remaining implementation and focused acceptance

These source comparisons supply cases for the [active milestones](#next-milestones-in-priority-order).

| Area | What the source comparison establishes | Next deliverable |
| --- | --- | --- |
| Settings and primary dialogs | Java registers 21 Settings sections and Rust registers 18. Resources, Privacy, Language and Translation are separate Java tabs. Rust includes Agent Design. The port keeps its English UI, maps JVM resources to native controls and treats telemetry as a product decision. | Compare the deeper Settings pages and conditional AI Manager controls at matching sizes. Fix the remaining grouping, spacing, keyboard bindings and footer reachability. Continue with the Connection Manager and its editor, Quick Connect and Scheduler. Check visible focus, Save, Cancel and restart in hosted and detached layouts. [Rust Settings sections](src/workspace/settings_window.rs) · [Java comparison and section dispositions](#gui-dialog-design-parity) |
| Java backup and Scheduler migration | The Rust importer recognizes all 15 action types in Java v2.26.0. Execution options, target identities and imported job adoption still limit which combinations can run. Rust reports an omission for a job that disables host-key verification. | Compare the remaining option combinations using tagged backups on fresh and populated profiles. Record which settings can be adopted, which need a native implementation and which are deliberately omitted. Exercise approved protected transfers with the deployed helper. [Java action types](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/jobscheduler/JobActionType.java) · [Rust importer](src/profile_backup/java_scheduler.rs) · [Field and identity audit](#remaining-field-and-identity-audit) |
| Scheduler Action and Journal | Windows ARM64 and Fedora on X11 and Wayland have verified automatic lookup settings, direct model tools and later-round Swarm approvals for requests, excerpts and SSH commands. Protected transfers, imported actions, automation journals and webhooks have distinct forms and execution paths. | Finish the desktop comparison of the remaining Action forms. Qualify an actual configured web provider. [Action controls](#scheduler-action-source-and-execution-controls) · [Automatic web settings](#scheduler-action-automatic-web-lookup-accessibility) · [Runtime reviews](#scheduler-web-review-during-a-run) |

Clean Quit now retains eligible file tabs in the final session snapshot.
The macOS and Windows ARM64 desktops verified the reopened Editor, tab
order and active terminal after regular Quit, Save and close, and Discard
and close. Canceling Quit preserved the draft and the running shells.
[macOS session restore](#macos-close-cancellation-and-restart-after-transfer) · [Windows ARM64 session restore](#windows-arm64-close-decisions-and-restart-after-transfer)

Closing the last Windows ARM64 window with Alt+F4 now also preserves the
Editor tab through automatic restart. The desktop verified the save,
discard and cancellation decisions on this exit path.
[Final-window checks](#windows-arm64-restart-after-closing-the-final-window)

The SSH Tunnel Editor accepts both IPv6 loopback spellings, shows a bounded
orange warning for exposed listeners and applies Tab focus before the next
event. The tunnel list and editor now expose their state and draft actions to
the macOS Accessibility API. [Tunnel Editor results](#tunnel-editor-bind-warning-and-rapid-keyboard-input)

Chat renders the tagged Java Mermaid architecture fixture and opens the
same source in the Diagram window for SVG export.
[Mermaid architecture results](#mermaid-architecture-groups-in-chat)

The macOS Scheduler desktop restored and ran both a two-target Java PTY job
and a group job. A second restore preserved both completed runs, their
recordings and their Session Journals. [Scheduler desktop results](#scheduler-multi-target-recordings)

### Implemented workflows with open acceptance

| Area | What remains to establish |
| --- | --- |
| AI, knowledge stores and the editor | Exercise configured providers, outstanding signed-runtime and Qdrant recovery cases, and larger corpora. Extend outline source jumps to uncovered language fixtures. Carry verified Diagram zoom, source jumps and whole-scene export into the release candidate, along with combined PDF destination, contents and restart. [AI Manager cases](#remaining-ai-manager-native-cases) · [Native outline jumps](#native-outline-jumps-after-edits) · [Diagram exports](#native-diagram-zoom-source-links-and-full-scene-exports) · [Combined PDF](#native-combined-analysis-pdf-export) |
| Migration, SFTP and Scheduler | Mixed Java backups already restore and replay on fresh and colliding profiles. The installed Fedora helper passed cancellation for the imported manual job and recovery from lost publication replies for a recurring protected upload, including a full Fedora desktop restart. Check receivers that require ownership, permissions or extended ACLs outside the supported upload rules. [Imported transfer](PORTING-PARITY.md#december-3-imported-scheduler-protected-folder-recovery) · [Desktop restart](PORTING-PARITY.md#december-3-desktop-restart-after-protected-folder-reply-loss) · [Field and identity audit](#remaining-field-and-identity-audit) · [Transfer contracts](#file-operation-contracts-to-preserve) |
| Terminal and desktop integration | All 21 emulations exist. Complete the remaining per-profile SithTermFX comparisons for keys, replies, character sets, modes and resize/reflow. Mac and Windows verified selected tab transfers, blocked broadcast, notification targeting and restart. Complete the remaining desktop cases, journal and recording playback, and native Wayland and X11 separately. [Native acceptance gates V1–V5](#native-acceptance-and-release-gates) |
| Release | Resolve the recorded `crypto-bigint` and OpenPGP RSA findings, complete independent SSH review and verify packaged isolation on macOS Intel and Windows x64. Qualify one revision across the target desktops, including install, upgrade, removal, macOS signing and notarization. Measure startup, idle memory and p95 input latency against Java on the same host, including the 5K Mac case. [Release gates V6–V7](#native-acceptance-and-release-gates) |

Remaining UI comparisons also cover main menus and toolbars, window ownership,
hosted and detached tools, and focus after reopening. Full Monaco editing
features, third-party terminal effects and optional telemetry still require a
product decision. [GUI comparison criteria](#gui-dialog-design-parity) · [Scope decisions](#scope-and-recorded-decisions)

**Verified on this Mac.** Run, Ask and Planning shared one authenticated SSH pane.
Two probes and three model requests had separate approvals. Planning stayed
pending when either worker became free and continued only after fresh approval.
The latest live SSH regression also rejected stale approvals. The native GUI run
used a loopback model. Configured-provider qualification remains open.
[Native same-pane evidence](PORTING-PARITY.md#november-29-requested-same-pane-run-ask-and-planning-verification) · [Latest live regression](target/verification/20261129-connection-editor-batched-focus/live-concurrent-run-ask-planning.log)

The Windows AI Manager and Editor recheck covers the four corrected test
assumptions, the five layout and focus cases, and both SFTP cases. The
interactive desktop run also exercised runtime actions and Editor focus.
[Windows recheck](#december-1-windows-arm64-ai-manager-and-editor-recheck) · [Desktop follow-up](#windows-arm64-fixture-and-layout-follow-up)
Tests on real IBM/HP systems and physical serial equipment remain deferred.
Both Mosh modes remain outside scope. [Scope and recorded decisions](#scope-and-recorded-decisions)

<details>
<summary>Recent macOS implementation and test history</summary>

Knowledge inventory search now reveals an existing store before focusing its
action. Two new regressions and native Normal/compact Primer Light acceptance
verify first visit, preserved store/source selection and separate activation.
The separate live same-pane Run/Ask/Planning approval regression also passes.
The Logfile Manager now has scoped keyboard navigation and a bottom inset that
keeps the final row clear of the horizontal scrollbar. Four new regressions,
native Normal/compact Primer Light windows and a hosted Light tab verify the
recorded controls and saved/manual/logger folder discovery. Forgetting a manual
folder preserves its files. Badges, export and Viewer controls now have scoped
keyboard actions, including RGB sliders and dirty-close decisions. Six new
regressions cover those controls and Command-F from focused inputs. Native
Normal, compact Primer Light and hosted Light checks verify the recorded
drafts, approvals, exports and search focus. The Connection Manager now has
keyboard tree navigation, scoped parent actions and initial search focus. Six
new regressions and native Normal/minimum Primer Light checks verify selection,
folder navigation, draft/child Find guards, explicit Cancel and footer wraparound.
The preceding navigation check left both private connection documents byte-identical.
Inline folder, color, isolation, tag, deletion, Teamwork hide and dirty-close
prompts now have separate keyboard scopes and fresh confirmation identities.
Nine further regressions and native Normal/minimum Primer Light checks verify
explicit Save/Cancel, retained input focus, safe confirmation defaults and saved
values after full app restarts. Other stored profile fields and shared XML remain
unchanged in those disposable fixtures.
The owned SSH Tunnel Editor now wraps keyboard focus and reveals focused fields
without moving the viewport for footer actions. Three new widget regressions and
native Normal/minimum Primer Light checks cover Local, Remote and Dynamic,
invalid ports, Cancel, separate child/parent saves and full app restarts.
The connection editor now wraps and reveals keyboard focus, consumes Find while
editing and routes its existing app-quit review through fresh, owner-scoped
decisions. Four new regressions and native Normal/minimum Primer Light checks
verify retained SSH/local/serial drafts, child-dialog quit deferral, safe renewed
reviews, explicit saves and unchanged discarded values after full restarts.
Fresh native comparisons with the original released Java v2.26.0 dialog now
cover Connection/authentication and Terminal Settings in Normal and compact
Primer Light. Inactive serial and inherited appearance field labels now use
muted text; selecting Serial or Own settings restores active contrast. Quick
Connect verifies the shared serial labels in both designs as well. A further
comparison through the real released Java Manager confirms Enter-to-Save from
Name. Rust now matches that action while yielding to focused controls and
popovers; invalid/conflicting/busy/review states keep Save ineligible. Three new
widget regressions and native Normal/compact Light checks verify Save, selector
and color-child precedence, footer Discard, invalid Name and persisted values
after full app restarts. Inactive checkbox text/icons and color swatches are muted,
including shared serial options in Quick Connect. Other control skins, initial
focus and conditional forms remain open across the other dialog sizes and platforms.
The Window Geometry page now uses the reference label sizes and grid alignment
and mutes its disabled maximize checkbox. Fresh Java and Rust Normal/compact
Light checks cover source switching, forward keyboard traversal, invalid width,
Save/Discard/restart and own/maximized/global new-window launches. Twelve disk
checkpoints preserve unrelated profile fields, empty approvals and global bounds.
Two new deterministic event-batch regressions reproduce stale focus causing an
unintended Discard or Save. Connection Editor Tab now moves focus immediately
before another key in the same batch. Native Normal and minimum Light checks
verify reverse-Tab/Space, separate Discard/Save and retained values after full
restarts; eight disk checkpoints preserve unrelated fields and empty approvals.
Exact control styling, Light vertical spacing and absolute window placement remain open.
[Latest immediate keyboard focus and workspace checks](PORTING-PARITY.md#november-29-connection-editor-immediate-keyboard-focus)
[Latest geometry and window-launch checks](PORTING-PARITY.md#november-29-connection-editor-geometry-and-native-window-launch)
[Latest default Enter, inactive controls and workspace checks](PORTING-PARITY.md#november-29-connection-editor-default-enter-and-inactive-controls)
[Latest tagged Java comparison and label checks](PORTING-PARITY.md#november-29-tagged-java-connection-editor-comparison-and-inactive-labels)
[Latest Connection Editor and workspace checks](PORTING-PARITY.md#november-29-connection-editor-focus-and-owned-quit-review)
[Latest Tunnel Editor and workspace checks](PORTING-PARITY.md#november-29-ssh-tunnel-editor-focus-and-native-staged-saves)
[Latest inline Manager prompts and workspace checks](PORTING-PARITY.md#november-29-connection-manager-inline-prompt-keyboard-and-confirmation-scopes)
[Latest Connection Manager and workspace checks](PORTING-PARITY.md#november-29-connection-manager-tree-and-parent-keyboard-navigation)
[Latest Logfile child controls and workspace checks](PORTING-PARITY.md#november-29-logfile-badges-export-and-viewer-keyboard-controls)
[Latest Logfile Manager and workspace checks](PORTING-PARITY.md#november-29-logfile-manager-keyboard-and-native-folder-discovery)
[Latest search navigation and workspace checks](PORTING-PARITY.md#november-29-knowledge-inventory-search-reveals-its-store)
Native SSH/SFTP global-default and knowledge byte-boundary acceptance retain
their preceding, separately recorded source basis.
[Knowledge byte-boundary acceptance](PORTING-PARITY.md#november-29-native-knowledge-source-byte-boundaries)
[Latest default-isolation acceptance](PORTING-PARITY.md#november-29-fresh-global-isolation-defaults-for-ssh-and-sftp)
The preceding two-hop jump-policy and folder-membership acceptance retains its
recorded source basis.
[Earlier native two-hop acceptance](PORTING-PARITY.md#november-29-native-jump-policy-changes-and-folder-moves)
This verifies the recorded worktree,
not a release candidate. The most recent revision with complete macOS, Windows
and Fedora workspace results is `ab5b101e` (PR #35).
[Latest full macOS workspace results and counting method](PORTING-PARITY.md#november-29-connection-editor-immediate-keyboard-focus) · [November 28 workspace basis](PORTING-PARITY.md#november-28-in-flight-ssh-folder-and-route-review) · [Earlier November 26 macOS results](PORTING-PARITY.md#november-26-native-metro-rail-on-macos) · [Three-platform workspace results](PORTING-PARITY.md#november-23-full-native-workspace-tests)
This full run includes the compact Editor Find/Replace, hosted minimum-size
review, Save shortcut/focus, Lua completion, Hub viewport, combined model-count,
Codex sign-in routing, saved CLI fixed-test, new-store source-dialog and runtime
shutdown, pointer-to-keyboard selector-focus, compact Journal viewport and Manual
Ask keyboard navigation, transformed text damage and focused Manual search zoom
and installed screenshot-policy admission and Editor AI-access focus increments.
It also includes the three new SSH/SFTP isolation-review regressions: fresh installed minimums, queued pre-TCP admission and stale review events.
The latest run also includes four new SSH isolation keyboard/focus regressions, including visibility after a policy notice.
It now also includes three SSH authentication/emulation/key-selector and switch regressions.
The inline SSH logging controls now also have two dynamic-focus and eligibility regressions.
Five new temporary-key action, per-login paste, stale-response, preference and retry regressions are also included.
An additional idle-expiry regression covers pasted target/jump keys without Vault in main and standalone SFTP drafts.
Three further regressions cover saved SSH/SFTP draft re-enablement, saved target/jump choice revocation and the final jump-only preference check before Connect.
An additional completed-result SSH/SFTP regression covers changed installed minimums, malformed-policy recovery and stale approvals. Its separate opt-in OpenSSH test and the live same-pane Agent concurrency test also pass.
Three further ordinary regressions cover fresh installed target/jump server rules at form dispatch and result adoption, plus renewed review when a queued policy denial arrives after policy restoration. The completed-transport opt-in test now covers six SSH/SFTP connections. Both native designs also verify direct server-deny changes after TCP acceptance and cleared status after successful SFTP recovery. Three additional ordinary regressions cover completed saved dials after inherited folder escalation, changed target/jump endpoint identity, deletion or unreadable storage, plus unchanged routes and explicit isolation overrides. A new opt-in test discards six real completed SSH/SFTP connections after folder, target-port or malformed-profile changes. Both native designs verify inherited folder escalation and a changed direct SFTP target port after TCP acceptance, followed by renewed selection and explicit Connect. Their separate native coverage retains its recorded scope. Four further ordinary regressions now cover freshly saved global defaults before dispatch and result adoption, malformed-default refusal, explicit connection/folder precedence and the stronger Teamwork floor. The completed saved-transport opt-in case now covers ten real SSH/SFTP connections. Both native designs discard results after a concurrent global Process-to-Sandbox change following target TCP admission; restoration stays idle and requires Cancel, fresh selection and explicit Connect.
[Compact Find/Replace verification](PORTING-PARITY.md#november-27-compact-editor-find-and-replace)
· [Hosted review at the main minimum](PORTING-PARITY.md#november-27-hosted-editor-close-review-at-the-main-window-minimum)

</details>

### Current test availability

Use this Apple Silicon desktop for macOS checks, including new GUI designs.
The reinstalled Windows ARM64 desktop is available for native checks.
The Fedora 44 ARM64 VM accepts SSH with the configured public key and is
the Linux host for separate Wayland and X11 checks.
The current test scope excludes accessibility tests on every platform.
The native GUI comparisons cover visible layout, ordinary keyboard and
pointer input, focus, draft retention and execution. Earlier screen-reader
results are historical. [Repository test instructions](AGENTS.md)
Earlier Windows comparisons retain their original scope and revision.
The November 27 quit-ordering verification also recorded a default-thread
serial-journal reconnect failure and three passing unchanged isolated retries.
The possible masking-deadline intermittency remains open; use the recorded
thread count when comparing the final workspace results.
Track native Wayland and X11 separately. Real IBM/HP systems and physical serial
equipment remain user-deferred.

#### Windows ARM64 checks on the merged November 29 tree

The native Windows run used the exact PR #43 merge commit `6bc071cd05fa`,
Windows build 26300, Rust 1.100.1 on `aarch64-pc-windows-msvc`, and four test
threads. The checks ran through SSH on the reinstalled desktop.

| Check | Result |
| --- | --- |
| Workspace formatting | Passed. |
| Strict workspace Clippy, all targets | Failed with two unused imports and one unused test method on Windows. |
| Workspace tests, all targets | 5,279 passed, 11 failed, and 104 ignored across 75 harness summaries. All test targets ran despite the reported failures. |
| Workspace documentation tests | 1 passed, 0 failed, and 0 ignored across 15 harness summaries. |
| Native release and portable ZIP | The static-CRT release and ZIP staging passed. The package checksum, three ARM64 executables, application license, and packaged CLI startup passed on the verification retry. The CLI reported `kortty-cli 0.1.0 (protocol 1)`. |

The release ZIP is 43,204,946 bytes. Its SHA-256 is
`b96c17226599bb4454194b0894b5c166aba2ac652a0f745004637015d00d291d`.
The follow-up below supersedes this ZIP and sidecar.
The full test names, exit codes, and package details are in the local
[verification record](target/verification/20261129-windows-arm64-6bc071c/verified-results.json).
[Raw Windows log](target/verification/20261129-windows-arm64-6bc071c/windows.log)

- The two Terminal Agent diagnostics imports and the saved temporary-key
  test helper now use their callers' Unix gate.
  [Diagnostics imports](src/workspace/terminal_agent/flow/tests/diagnostics.rs#L2) · [Test helper](src/workspace/profile_tools/connection_manager_tests.rs#L237)
- The Scheduler key and SSH logging fixtures formerly used Unix-style paths.
  Both now use native absolute paths so the Windows checks reach the intended
  controls.
  [Scheduler fixture](src/scheduler_window/view/layout_tests.rs#L86) · [SSH fixture](src/ssh_dialog/keyboard_tests.rs#L238)
- Both SFTP draft-replacement tests pass in the standard-user repeat. The
  elevated SSH token gave fixture files the Administrators SID as owner,
  and the reviewed-tree ownership check rejected them.
  [Ownership probe](target/verification/20261129-windows-arm64-6bc071c/owner-probe.json) · [Standard-user repeat](#november-30-standard-user-repeat)
- The seven AI Manager and Editor failures were resolved by correcting Hub
  scroll and CLI Discovery fixture assumptions, making runtime actions and
  the Editor close review reachable, and fixing the setup for three Editor
  focus regressions.
  [Fixture and layout follow-up](#windows-arm64-fixture-and-layout-follow-up)

Broader interactive GUI acceptance, packaged SSH isolation, clean MSI
installation, upgrade and removal remain open.
[Native acceptance and release gates](#native-acceptance-and-release-gates)

#### Windows ARM64 Clippy and test follow-up

The follow-up used `6bc071cd05fa` with two `#[cfg(unix)]` additions in test
code. Windows ARM64 ran Rust 1.100.1 with four test threads for the full suite.
Formatting, strict workspace Clippy and documentation tests passed. The
elevated SSH workspace run reported 5,279 passed, 11 failed and 104 ignored
across 75 harness summaries. Its failed test names match the baseline.

The native release build passed. The ZIP check verified its checksum,
the ARM64 machine type and build hashes of all three packaged executables,
the application license, and the extracted CLI reporting protocol 1.
That ZIP was 43,204,949 bytes. Its SHA-256 was
`2d0c4572acd6a27df194ef154aa08c398a71e12b8947d855c19bbdc70d6e2dad`.
The fixture and layout follow-up below supersedes that package.

| Failures from the elevated run | Diagnosis at the time |
| --- | --- |
| Scheduler key and SSH logging keyboard fixtures (2) | A native Rust probe confirmed that both Unix-style fixture paths fail `Path::is_absolute()` on Windows. Use absolute paths under the test scratch directory and repeat the keyboard flows. [Native path probe](target/verification/20261129-windows-arm64-clippy-recheck/path-probe.log) |
| CLI Discovery keyboard test (1) | The fixture name `native-lms-fixture` lacks the `.exe` suffix required by Windows native path validation when preparing a reviewed load. Use the platform executable suffix in the fixture and repeat the picker and Back/Load checks. [Fixture](src/ai_manager/profiles/cli_profile/discovery/keyboard_tests.rs#L56) · [Windows path validation](src/private_files/executable.rs#L14) |
| Hugging Face Hub scroll test (1) | It requires a nonzero horizontal offset in both viewports, including 1,120 pixels. Windows omits the MLX Format column, leaving a 1,089-pixel table. Exercise horizontal retention in a viewport narrower than the Windows table and test the wide viewport separately. [Table widths](src/ai_manager/local/huggingface/browser.rs#L132) · [Scroll assertion](src/ai_manager/local/huggingface/browser/scroll_tests.rs#L180) |
| AI Manager runtime actions and Editor widgets (5) | The compact runtime action reached below its clip rectangle. The Editor draft was 45.1 pixels high against the 54-pixel minimum. Three other Editor tests could not observe the expected completion item or AI controls. Repeat these layouts on the interactive Windows desktop and compare the visible controls, focus and clipping with the widget harness. |
| SFTP draft replacement (2) | Both tests passed in a native rebuild from the same source archive using a disposable standard account and one test thread. The standard token owned its fixture files. The elevated run used the Administrators owner and was rejected by the reviewed-tree check. Use a standard token for the Windows acceptance run and keep the existing ownership guard. [Standard-user SFTP log](target/verification/20261129-windows-arm64-clippy-recheck/standard-sftp.log) |

[Verification record](target/verification/20261129-windows-arm64-clippy-recheck/verified-results.json) · [Windows workspace and Clippy log](target/verification/20261129-windows-arm64-clippy-recheck/windows.log)

#### Windows ARM64 fixture and layout follow-up

The baseline failures covered four cross-platform test assumptions, five
AI Manager and Editor regressions, and two SFTP ownership cases. The
four fixture corrections make the tests reach the same controls on Windows
and macOS.

##### Cross-platform test assumptions

| Case | Correction and regression behavior |
| --- | --- |
| Scheduler key fixture | The keyboard test uses a native absolute key path under its scratch directory. [Fixture](src/scheduler_window/view/layout_tests.rs) |
| SSH logging fixture | The keyboard test uses a native absolute log directory and still checks the separate Connect action. [Fixture](src/ssh_dialog/keyboard_tests.rs) |
| CLI Discovery fixture | The executable name uses the platform suffix so keyboard navigation reaches the reviewed Load action on Windows. [Fixture](src/ai_manager/profiles/cli_profile/discovery/keyboard_tests.rs) |
| Hugging Face Hub viewport fixture | The narrow viewport checks horizontal scroll retention, the wide viewport checks a zero horizontal offset, and both check continued vertical scrolling. [Fixture](src/ai_manager/local/huggingface/browser/scroll_tests.rs) |

##### AI Manager and Editor layout and focus

Two regressions exposed clipped controls or content at compact sizes. The
three Editor focus tests use the saved-project path conversion to open a
valid Windows drive path before exercising the focus behavior.

| Case | Correction and regression behavior |
| --- | --- |
| AI Manager runtime review | The description, policy and progress scroll above a fixed action row. The compact regression checks action visibility and Tab traversal when ready, denied by policy, busy or read-only. [Implementation](src/ai_manager/local/online.rs) · [Regression](src/ai_manager/local/child_navigation_tests.rs) |
| Editor AI access and focus | Changing AI access keeps the current document or Find field focused. The fixture verifies that the document opened. [Regression](src/workspace/project_access/local_files/save_focus_tests.rs#L68) |
| Editor Lua completion and focus | The fixture opens a valid native document path. Dismissing completion returns focus to the document and preserves a later focus choice in Find. [Regression](src/workspace/project_access/local_files/save_focus_tests.rs#L237) |
| Editor focus after Save | The fixture opens a valid native document path. Asynchronous Save preserves document focus and respects a later Tab choice. [Regression](src/workspace/project_access/local_files/save_focus_tests.rs#L356) |
| Hosted Editor close review | The compact heading and path label leave room for the draft, decision buttons and status. The layout regression checks four viewport sizes, both Normal and Primer Light, and the failed-save state. [Implementation](src/editor_window.rs) · [Regression](src/workspace/project_access/local_files.rs) |

##### SFTP draft replacement under a standard account

Both tests require the running user to own the fixture files. The elevated
November 29 run assigned the local Administrators group as owner. The
standard-account run verifies user ownership before executing the SFTP
protocol and late-conflict tests with the existing ownership guard.
[Elevated run diagnosis](#windows-arm64-clippy-and-test-follow-up) · [Standard-account SFTP rerun](target/verification/20261129-windows-arm64-clippy-recheck/standard-sftp.log)

The nine targeted regressions passed on Windows ARM64 and Apple Silicon.
The Mac also passed 21 tests from adjacent AI Manager and Editor modules.
[macOS focused log](target/verification/20261129-windows-arm64-editor-followup/macos-focused.log) · [macOS adjacent tests](target/verification/20261129-windows-arm64-editor-followup/macos-neighboring.log)

On November 30 the native Windows desktop repeated the layout checks with the
portable ARM64 executable from the accessibility snapshot below. The runtime
review at 420 × 188 client pixels kept all three actions visible. Tab reached
Cancel and the review closed without starting an installation. The hosted Lua
Editor showed the completion and returned focus to the document on dismissal.
Ctrl+S wrote the fixture and the next input reached the same document. At
520 × 280 client pixels the close review retained the draft and all three
decisions. A separate writer changed the fixture and Save and close reported
the conflict without closing. The full error remained visible. Discard and
close preserved the separate writer's exact bytes. Both private desktop
processes exited and their task and scratch files were removed.
[Runtime focus](target/verification/20261130-windows-arm64-layout-desktop/desktop-13.png) · [Editor focus after Save](target/verification/20261130-windows-arm64-layout-desktop/editor/desktop-14.png) · [Minimum Editor conflict](target/verification/20261130-windows-arm64-layout-desktop/editor/desktop-21.png) · [Save receipt](target/verification/20261130-windows-arm64-layout-desktop/editor/writer-receipt.json) · [Discard and cleanup receipt](target/verification/20261130-windows-arm64-layout-desktop/cleanup.json)

The November 29 Windows run used base `6bc071cd05fa` with Rust patch SHA-256
`ce22d9d1b9dab6390e872772b2485615be6dbf943631d48b17d7515362078992`.
It ran native Rust 1.100.1 on Windows build 26300 and verified the disposable
standard account's ownership of its fixture files. Development tests and
Clippy used Rust's `rust-lld`. The release used the default MSVC linker.
Formatting and strict workspace Clippy passed. Across 75 workspace test
harnesses, **5,288 passed, 2 failed and 104 were ignored** with four test
threads. All 11 tests that failed in the elevated run passed, including both
SFTP draft replacement cases. The documentation tests reported one pass
and zero failures across 15 harnesses.

The two new failures occurred in Terminal Agent. The short side log missed
the End-key action. The shortcut test timed out waiting for the shell prompt
after forwarding a literal command. Both tests passed three isolated repeats
from the same executable with one test thread. The conditions behind the
parallel failures remain unverified. Repeating the entire `kortty` test
binary with one thread passed both Terminal Agent cases and reported
4,611 passed, 1 failed and 98 ignored. The saved-shell journal test observed
input capture disabled after attachment when the fixture expected it enabled.
That case passed in the four-thread run and in three isolated repeats. The
terminal actor could acknowledge attachment before publishing the input-capture
state read by the UI and keyboard path. It now publishes that state before
acknowledging either attachment or detachment. Both Terminal Agent cases
passed in the November 30 parallel repeat. Their earlier failure conditions
remain unverified.
[Windows workspace log](target/verification/20261129-windows-arm64-editor-followup/windows.log) · [Isolated repeats](target/verification/20261129-windows-arm64-editor-followup/terminal-agent-replay.log)
[Single-thread replay](target/verification/20261129-windows-arm64-editor-followup/workspace-bin-replay.log) · [Journal repeats](target/verification/20261129-windows-arm64-editor-followup/windows-journal-replay.log)

On November 30 Apple Silicon passed all 15 focused cases on the updated
source. The 15 include the nine requested regressions, both Terminal Agent
cases, the saved-shell journal integration test and three journal actor tests.
The saved-shell journal and short side log also passed ten additional
paired runs.
[Focused log](target/verification/20261130-windows-arm64-standard-86b0cc063/macos-focused.log) · [Repeat log](target/verification/20261130-windows-arm64-standard-86b0cc063/macos-repeats.log)

The November 29 native release build and portable ZIP passed. The ZIP contains
the three ARM64 executables with the same hashes as the build, and the extracted
CLI reports setup protocol 1. The license and archive checksum also match.
The ZIP measured 43,222,633 bytes with SHA-256
`50af46df5aa877b83d32b118687e56629b40bf8bf0fe8b7ddc5f6613ac490be3`.
[Verification record](target/verification/20261129-windows-arm64-editor-followup/verified-results.json)

##### November 30 standard-user repeat

The updated working tree used base `6bc071cd05fa`, tracked-source patch SHA-256
`783a6aa27ba2a1785f6ed6384731b79ff95774bf5dbf0a24f730050415a34f67`
and the three additional sources listed in the snapshot record. The native
compiler was Rust 1.100.1 for `aarch64-pc-windows-msvc` on Windows 11 Pro build
26300. The runner verified that the temporary account had a standard token
and owned its test directory. Formatting and strict workspace Clippy passed.
The four-thread workspace suite reported **5,294 passed, 0 failed and 104
ignored** across 75 harnesses. All nine targeted regressions, both SFTP draft
replacement tests and all three earlier intermittent cases passed in that
run. The documentation tests recorded one pass and zero failures across 15
harnesses.
[Tested source snapshot](target/verification/20261130-windows-arm64-standard-86b0cc063/source.json) · [Verification record](target/verification/20261130-windows-arm64-standard-86b0cc063/verified-results.json) · [Windows log](target/verification/20261130-windows-arm64-standard-86b0cc063/windows.log)

The native release build used the default MSVC linker. The portable ZIP
contains three ARM64 executables whose hashes match the build, plus the
project license. The extracted CLI returned protocol 1. The archive is
44,260,499 bytes with SHA-256
`cab105fc6182c93324a2e3c8b88dc837bc0c95901eb8b7fb05b85cfe9f182271`.
The current-worktree package below supersedes this archive.

The runner removed the copied source, build caches, test directory, task and
account. Windows still holds the profile from this run and one previous
test profile open. Both accounts are absent. Profile removal remains pending
because the Windows desktop has an active console session.
[Run cleanup](target/verification/20261130-windows-arm64-standard-86b0cc063/cleanup.json) · [Profile cleanup results](target/verification/20261130-windows-arm64-standard-86b0cc063/profiles.json)

##### November 30 current worktree repeat

The first run of the current worktree found that a Windows-only rsync
Calendar test still used the previous Scheduler batch function signature.
The fixture now passes `None` for the optional recording directory, as do the
other transfer tests. The runner restarted with a new source snapshot and
reused the same development build directory.
[Fixture](src/job_executor/rsync/native/windows_tests.rs#L977) · [First attempt](target/verification/20261130-windows-arm64-current-f9944423c/first-attempt-windows.log) · [Corrected source snapshot](target/verification/20261130-windows-arm64-current-f9944423c/source.json)

The corrected snapshot passed formatting, strict workspace Clippy and the
documentation tests. LLVM ran out of memory while generating the `kortty`
test binary. A stalled PowerShell monitoring request held about 25 GiB of
private memory. It was terminated during the retry. The retry uses the same
snapshot and target directory with two Cargo jobs, 128 code-generation units
and debug information disabled for the `kortty` package in the development
profile.
[Default-profile results](target/verification/20261130-windows-arm64-current-f9944423c/default-profile-results.json) · [Compiler log](target/verification/20261130-windows-arm64-current-f9944423c/default-profile-windows.log) · [Monitoring process cleanup](target/verification/20261130-windows-arm64-current-f9944423c/monitor-cleanup.json)

On Windows 11 Pro build 26300 with native Rust 1.100.1, the corrected
snapshot passed formatting and strict workspace Clippy. The four-thread
suite under a standard account reported **5,298 passed, 0 failed and 105
ignored** across 75 harnesses. All four corrected test assumptions, all five
AI Manager and Editor cases, both SFTP draft replacement cases and all three
previously intermittent cases passed. Documentation tests recorded one pass
and zero failures across 15 harnesses.
[Verification record](target/verification/20261130-windows-arm64-current-f9944423c/verified-results.json) · [Windows test and build log](target/verification/20261130-windows-arm64-current-f9944423c/windows.log)

The native release used the default MSVC linker and static CRT. The
44,243,994-byte portable ZIP passed checksum verification after transfer.
Its three ARM64 executables matched the build hashes, its license matched
the source, and its extracted CLI reported protocol 1. The ZIP SHA-256 is
`6f5f0849d4f7d694adbcdae3716fa287db02c8dc7abfb29ac0acf98a9162b99e`.
The newer [accessibility snapshot](#november-30-accessibility-snapshot)
supersedes this archive.

The run directory, copied source and toolchain, build caches, scheduled
task and disposable account were removed. Windows still has the test user
profile loaded. Profile removal returned a sharing violation after account
removal and no processes were listed under the test account.
[Run cleanup](target/verification/20261130-windows-arm64-current-f9944423c/cleanup.json) · [Profile cleanup](target/verification/20261130-windows-arm64-current-f9944423c/profile-cleanup.json)

##### November 30 accessibility snapshot

The next native Windows ARM64 run used base `6bc071cd05fa` with
source archive SHA-256 `1c5a05c954b3d65f166a8ad8f2b996af99b80f5e6b50b59cfd2a5ee63ae173ad`.
The snapshot includes the Connection Editor accessibility changes through
AI profile and skill assignments. The runner uses the same
standard-user account checks and the two-job development profile as the
earlier run. Formatting and strict workspace Clippy passed. The workspace
suite recorded **5,307 passed, 0 failed and 105 ignored** across 75 harnesses.
The new geometry and skill accessibility regressions passed, along with
the earlier SFTP draft replacement cases. Documentation tests recorded one
pass and zero failures across 15 harnesses. The later change to how VoiceOver
receives spinner values is specific to macOS.
[Source snapshot](target/verification/20261130-windows-arm64-accessibility-c4e17f96/source.json) · [Verification record](target/verification/20261130-windows-arm64-accessibility-c4e17f96/verified-results.json) · [Windows log](target/verification/20261130-windows-arm64-accessibility-c4e17f96/windows.log)

The native MSVC release build produced a 43,984,170-byte portable ZIP.
Windows launched the extracted CLI and reported protocol 1. The archive
passed an independent checksum, license and ARM64 PE header check after
transfer. The checksum is
`eedce6a5a4ce30eea44cbe378da1a4a93a79f6c66bb120d347a8e71696f7cdf9`.
The layout and focus repeat below supersedes this archive.
[Package verification](target/verification/20261130-windows-arm64-accessibility-c4e17f96/verified-package.json)

The copied sources, caches, scheduled task and disposable account were
removed. Windows still has this run's test profile loaded. Profile removal
reported a sharing violation and the registry refused to unload its hive.
[Run cleanup](target/verification/20261130-windows-arm64-accessibility-c4e17f96/cleanup.json) · [Profile cleanup](target/verification/20261130-windows-arm64-accessibility-c4e17f96/profile-cleanup.json)

##### November 30 layout and focus verification repeat

The layout and focus verification used native Rust 1.100.1 for
`aarch64-pc-windows-msvc` on Windows build 26300. The source archive SHA-256 was
`9ea99f9acffb2c171b8ee2e487054f22965b51e5762d29f02ce0716c2318d263`.
It includes the layout and focus fixes, the Windows accessibility adapter,
and Quick Connect accessibility. The runner verified a standard user token
and ownership of its fixture directory. The four-thread workspace run
recorded **5,309 passed, 0 failed and 105 ignored** across 75 harnesses.
All nine requested regressions and both SFTP draft-replacement cases passed.
Formatting and strict workspace Clippy passed. The documentation tests recorded
one pass and zero failures across 15 harnesses. Apple Silicon also passed the
nine requested regressions on this source. This verification applies to the
recorded snapshot. Later worktree changes still need the fixed-revision
release checks in [V7](#native-acceptance-and-release-gates).
[Source snapshot](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/source.json) · [Windows test summary](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/workspace-summary.log) · [Apple Silicon regressions](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/macos-layout-focus.log)

The native static-CRT release and portable ZIP passed. The archive contains
three ARM64 executables matching the build, the project license and the three
AccessKit Windows notices. The extracted CLI reported setup protocol 1.
The 43,978,713-byte ZIP has SHA-256
`ac59eb6df2fa33c4bf6699af18177347832770725dfa3b6a0b4a3bb614f5dd1c`.
The December 1 repeat supersedes the archive.
[Verification record](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/verified-results.json) · [Windows log](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/windows.log) · [Package verification](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/verified-package.json)

The copied source, toolchain, run directory, scheduled task and disposable
test account were removed. Two attempts to delete the still-loaded profile
returned sharing violations. After a VM restart, Windows confirmed removal
of the profiles and directories for the four most recent verification
accounts (SIDs ending in 1014 through 1017). The cleanup inventory also
identified an older disposable profile ending in 1013.
[Run cleanup](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/cleanup.json) · [Profile cleanup retry](target/verification/20261130-windows-arm64-layout-focus-repeat-ace17123/profile-cleanup-retry.json)
[Post-restart cleanup](target/verification/20261130-windows-arm64-current-source/reboot-and-profile-cleanup.json)

##### November 30 Windows ARM64 current-source repeat

The native run on Windows build 26300 used Rust 1.100.1 for
`aarch64-pc-windows-msvc` and a disposable standard account. The runner
verified the account's ownership of its fixture directory. The transferred
2,910-file snapshot on base `6bc071cd05fa` had archive SHA-256
`0727d38bf9382e6665d828bbdd78fe23e0ce3c3abb800c32dee3bfcd9afd56df`.
The worktree comparison verified that only this plan changed after capture.
[Source snapshot](target/verification/20261130-windows-arm64-current-source/source.json) · [Source recheck](target/verification/20261130-windows-arm64-current-source/source-recheck.json)

Formatting and strict workspace Clippy passed. With four threads, the full
workspace suite reported **5,315 passed, 0 failed and 105 ignored** across
75 harnesses. All four corrected test assumptions, all five AI Manager and
Editor cases, and both SFTP draft-replacement cases passed. The two Terminal
Agent cases and the saved-shell journal case that had failed intermittently
also passed. The documentation suite reported one pass, no failures and no
ignored tests across 15 harnesses.
[Workspace and documentation summary](target/verification/20261130-windows-arm64-current-source/workspace-summary.json)

The native static-CRT release build and portable ZIP checks passed. The
archive contains the three ARM64 executables with matching build hashes, the
project license and the AccessKit Windows notices. The extracted CLI reported
protocol 1. The Mac independently checked the ZIP, the PE architecture and
the executable hashes after transfer. The 44,941,620-byte archive has
SHA-256 `f33d702cb27f3720c3fdfe144436d233d97b8a1d7860f76a7fe553032474e869`.
[Full verification record](target/verification/20261130-windows-arm64-current-source/verified-results.json) · [Windows log](target/verification/20261130-windows-arm64-current-source/windows.log)

The development and release outputs were cleaned. The task, disposable
account, run directory, source copy and copied toolchain were removed. The
temporary batch logon right was revoked after the runner acquired its token.
Windows still holds the new test profile (SID ending in 1018) loaded. No
process owned by the disposable account remained, and both profile deletion
and hive unload still failed.
[Cleanup receipt](target/verification/20261130-windows-arm64-current-source/cleanup.json) · [Batch logon right revocation](target/verification/20261130-windows-arm64-current-source/batch-logon-revoked.json) · [Profile retry](target/verification/20261130-windows-arm64-current-source/profile-cleanup-retry.json) · [Hive status](target/verification/20261130-windows-arm64-current-source/profile-hives.json)

##### November 30 Windows ARM64 layout and focus recheck

Native Rust 1.100.1 on Windows build 26300 verified the later 2,919-file
worktree snapshot on base `6bc071cd05fa`. The runner used four test threads
and a disposable standard account that owned its fixture files. The source
archive SHA-256 was `6585ed8651df31812cc2cdbc64814868237c23f085a39ef92fda069410c00ae5`.
The worktree recheck verified that only this plan changed after capture.
[Source snapshot](target/verification/20261130-windows-arm64-c28c0428/source.json) · [Source recheck](target/verification/20261130-windows-arm64-c28c0428/source-recheck.json) · [Run directory ownership](target/verification/20261130-windows-arm64-c28c0428/private-run-acl.log)

Formatting and strict workspace Clippy passed. The workspace suite reported
**5,332 passed, 0 failed and 105 ignored** across 75 harnesses. All four
cross-platform fixture corrections, the five AI Manager and Editor cases,
both reviewed SFTP replacement cases and the three previously intermittent
Terminal Agent and Journal cases passed. The documentation suite reported
one pass and zero failures across 15 harnesses. Apple Silicon also passed
the nine targeted regressions on the same source.
[Windows test results](target/verification/20261130-windows-arm64-c28c0428/workspace-summary.json) · [Apple Silicon regressions](target/verification/20261130-windows-arm64-c28c0428/macos-follow-up.log)

The native static-CRT release build and portable ZIP staging passed. The
smoke check passed after its lookup was corrected for the nested output
directory and the packaged project license name, `license.txt`. The three
ARM64 executables matched the original build hashes. The project license
and the three AccessKit Windows notices matched the source files. The
extracted CLI reported setup protocol 1. Apple Silicon independently checked
the archive and executable hashes and the ARM64 PE headers. The
44,942,602-byte ZIP has SHA-256
`41890df4f300294692409c6e8039329a64d8e486b38488e9a9dfe5c4b9f467b9`.
The December 1 repeat supersedes the archive.
[Verification record](target/verification/20261130-windows-arm64-c28c0428/verified-results.json) · [Windows log](target/verification/20261130-windows-arm64-c28c0428/windows.log) · [Smoke retry](target/verification/20261130-windows-arm64-c28c0428/package-smoke-retry.json)

The development and release outputs, temporary source and toolchain copies,
scheduled task and disposable account were removed. The runner's temporary
batch logon right was revoked. Windows still has the disposable profile
with SID ending in 1019 loaded. The account owned no remaining processes.
Profile deletion and hive unload failed because the profile was in use.
[Cleanup receipt](target/verification/20261130-windows-arm64-c28c0428/cleanup.json) · [Batch logon revocation](target/verification/20261130-windows-arm64-c28c0428/batch-logon-revoked.json) · [Profile retry](target/verification/20261130-windows-arm64-c28c0428/profile-cleanup-retry.json)

##### December 1 Windows ARM64 full worktree repeat

The native Windows 11 build 26300 run used Rust 1.100.1 for
`aarch64-pc-windows-msvc` and the 2,924-file snapshot on base
`6bc071cd05fa`. The transferred source archive matched SHA-256
`b39ebcfa786092979247a21681e6f71f59b20515151834f070a3d374c41088ed`.
The runner verified that its temporary standard account owned the fixture
directory and a test file. It used the repository's default development
profile, the native MSVC linker, three Cargo jobs and four test threads.
The worktree recheck found this plan was the only file changed after capture.
[Source snapshot](target/verification/20261130-windows-arm64-final-worktree/source.json) · [Source recheck](target/verification/20261130-windows-arm64-final-worktree/source-recheck.json)

Formatting and strict workspace Clippy passed. All-target workspace testing
reported **5,341 passed, 0 failed and 105 ignored** across 75 harnesses.
All four fixture corrections, the five AI Manager and Editor cases, both
SFTP draft-replacement cases, and the Scheduler target tree accessibility
regression passed. The two previously intermittent Terminal Agent cases and
the saved-shell journal case also passed. Documentation tests reported one
pass and zero failures across 15 harnesses.
[Test summary](target/verification/20261130-windows-arm64-final-worktree/workspace-summary.json) · [Windows log](target/verification/20261130-windows-arm64-final-worktree/windows.log)

The static-CRT release build, ZIP staging and extracted CLI smoke check
passed. The three ARM64 executables matched their build hashes. The archive
included the project license and the three AccessKit Windows notices.
The extracted CLI reported setup protocol 1. Apple Silicon independently
verified the archive checksum, PE headers, executable hashes and notices.
The 44,891,093-byte ZIP has SHA-256
`051f65371efe854fb460e70f1961ccded5e3fbc154bdb4bc25f3a00cb1a09003`.
The fixture and layout repeat below supersedes this archive.
[Verification record](target/verification/20261130-windows-arm64-final-worktree/verified-results.json)

The development and release outputs, temporary files, scheduled task and
disposable account were removed. The runner revoked the temporary batch
logon right. Windows kept the final run's profile and the stopped runner
calibration profile loaded even after both accounts were removed. Profile
deletion retries returned sharing violations for SIDs ending in 1020 and 1021.
[Run cleanup](target/verification/20261130-windows-arm64-final-worktree/cleanup.json) · [Batch logon revocation](target/verification/20261130-windows-arm64-final-worktree/batch-right-revoked.json) · [Final profile retry](target/verification/20261130-windows-arm64-final-worktree/profile-cleanup-retry.json) · [Calibration profile retry](target/verification/20261130-windows-arm64-runner-calibration/profile-cleanup-retry.json)

##### December 1 Windows ARM64 fixture and layout repeat

The native run used Windows 11 build 26300, Rust 1.100.1 for
`aarch64-pc-windows-msvc` and a temporary standard account that owned its
fixture files. The 2,944-file snapshot on base `6bc071cd05fa` includes the
four fixture corrections and the five AI Manager and Editor cases listed
above. It uses the previously verified Scheduler confirmation checkpoint
for two files with ongoing compact Journal work. The snapshot was assembled
outside the working tree and has archive SHA-256
`06f162dfeaa1a33c8a678272d65f21ab097e893d34d3cfbaec47b89338f47e12`.
[Source snapshot](target/verification/20261201-windows-arm64-fixture-layout-repeat/source.json) · [Scheduler checkpoint patch](target/verification/20261201-windows-arm64-fixture-layout-repeat/scheduler-checkpoint.patch)

Workspace formatting and strict Clippy for all targets passed. The full
workspace suite used four test threads and passed **5,342 tests**, with
**0 failures and 105 ignored** across 75 harnesses. The documentation suite
passed one test across 15 harnesses. All eleven cases that failed in the
elevated November 29 run passed, including both SFTP draft-replacement
tests under the standard token.
[Suite totals](target/verification/20261201-windows-arm64-fixture-layout-repeat/workspace-summary.json) · [Eleven original failures](target/verification/20261201-windows-arm64-fixture-layout-repeat/original-failures-recheck.json) · [Windows log](target/verification/20261201-windows-arm64-fixture-layout-repeat/windows.log)

The native static-CRT release, portable ZIP and extracted CLI smoke check
passed. The CLI reported protocol 1. The Mac independently checked the ZIP
checksum, all three ARM64 PE headers, the executable hashes and the bundled
licenses and notices. The 43,469,862-byte ZIP has SHA-256
`23319e68c1954aeed4cbceccf20f9baf8f5c0c255eaf1a327e18e2ac078fe915`.
At the end of the run, the source recheck confirmed that only this plan had
changed after capture and that the two Scheduler files accounted for the
difference from the working tree at that point. The current-source repeat
supersedes the archive.
[Full verification record](target/verification/20261201-windows-arm64-fixture-layout-repeat/verified-results.json) · [Source recheck](target/verification/20261201-windows-arm64-fixture-layout-repeat/source-recheck.json)

The development and release outputs, temporary files, scheduled task and
disposable account were removed. The runner revoked the temporary batch
logon right. Windows kept the disposable test profile ending in SID 1022
loaded after account removal. Profile deletion returned a sharing violation
on retry. No processes owned by the account remained.
[Run cleanup](target/verification/20261201-windows-arm64-fixture-layout-repeat/cleanup.json) · [Batch logon revocation](target/verification/20261201-windows-arm64-fixture-layout-repeat/batch-right-revoked.json) · [Profile cleanup retry](target/verification/20261201-windows-arm64-fixture-layout-repeat/profile-cleanup-retry.json)

##### December 1 Windows ARM64 current-source layout and focus verification

The native repeat used Windows 11 build 26300, Rust 1.100.1 for
`aarch64-pc-windows-msvc`, the native MSVC linker and the complete 2,945-file
worktree snapshot on base `6bc071cd05fa`. The snapshot includes the linked
Scheduler Journal changes. The source
archive SHA-256 is
`0a7c9b94093d418a66e8a35474590664f6f4ef52db01cc148c66aabe27b01e79`.
The runner confirmed a standard account and verified that it owned the
fixture directory. Apple Silicon repeated all four fixture cases and all
five AI Manager and Editor regressions on the same worktree.
[Source snapshot](target/verification/20261201-windows-arm64-current-layout/source.json) · [Apple Silicon regressions](target/verification/20261201-windows-arm64-current-layout/macos-focused.log)

Formatting and strict workspace Clippy for all targets passed. The full
workspace suite used four threads and passed **5,345 tests, with 0 failures
and 105 ignored** across 75 harnesses. All eleven original Windows failures
passed, including both SFTP cases under the standard token. The documentation
suite passed one test across 15 harnesses.
[Suite totals](target/verification/20261201-windows-arm64-current-layout/workspace-summary.json) · [Eleven original failures](target/verification/20261201-windows-arm64-current-layout/original-failures-recheck.json) · [Windows log](target/verification/20261201-windows-arm64-current-layout/windows.log)

The native static-CRT release, portable ZIP and extracted CLI smoke check
passed. The CLI reported protocol 1. Apple Silicon independently verified
the ZIP checksum, three ARM64 PE headers, executable hashes and bundled
licenses and notices. Only this plan changed during the run. The
44,895,737-byte package has SHA-256
`65eaa14d2efe104223d087ec5873562aa3222134b7b20232e41f42aed89677a1`.
The AI Manager and Editor recheck below supersedes that archive.
[Verification record](target/verification/20261201-windows-arm64-current-layout/verified-results.json) · [Source recheck](target/verification/20261201-windows-arm64-current-layout/source-recheck.json)

The Windows development and release outputs, scratch directory, scheduled task
and disposable account were removed. The runner revoked the temporary batch
logon right. Windows kept the disposable test profile ending in SID 1023
loaded after account removal. Profile deletion and registry hive unload failed
on retry. No processes owned by the account remained.
[Run cleanup](target/verification/20261201-windows-arm64-current-layout/cleanup.json) · [Batch logon revocation](target/verification/20261201-windows-arm64-current-layout/batch-right-revoked.json) · [Profile cleanup retry](target/verification/20261201-windows-arm64-current-layout/profile-cleanup-retry.json)

##### December 1 Windows ARM64 AI Manager and Editor recheck

The repeat covers the full 2,947-file worktree on base `6bc071cd05fa`.
The source archive has SHA-256
`069f015f6ea58d8e76fa4d43f54a55594e7c5c426fe2998935d0f1f9c6ccc487`.
Windows 11 build 26300 ran Rust 1.100.1 for `aarch64-pc-windows-msvc`
with the native MSVC linker, three Cargo jobs and four test threads. The
runner confirmed the standard token and checked ownership of the fixture
directory and a test file. The source recheck found that only this plan
changed after capture.
[Source snapshot](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/source.json) · [Source recheck](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/source-recheck.json)

Workspace formatting and strict Clippy for all targets passed. The
four-thread workspace suite reported **5,346 passed, 0 failed and 105
ignored** across 75 harnesses. The documentation suite reported one pass
across 15 harnesses. All eleven cases that failed in the elevated November
29 run passed, including both SFTP cases under the standard token. Apple
Silicon passed all four fixture cases and all five AI Manager and Editor
cases on the same source.
[Eleven original failures and suite totals](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/original-failures-recheck.json) · [Windows workspace log](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/windows.log) · [Apple Silicon regressions](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/macos-focused.log)

The native static-CRT release, portable ZIP and extracted CLI smoke check
passed. The CLI reported protocol 1. Apple Silicon independently verified
the ZIP checksum, three ARM64 PE headers, executable hashes and bundled
licenses and notices. The 44,340,627-byte ZIP has SHA-256
`f32a4806b45f42db627c5a902470ec606c39d3580873677b5c859e6907cd0251`.
[Verification record](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/verified-results.json) · [Portable ZIP](target/dist/windows-arm64-294e0ffb94c3/kortty-0.1.0-aarch64-pc-windows-msvc.zip) · [Checksum](target/dist/windows-arm64-294e0ffb94c3/kortty-0.1.0-aarch64-pc-windows-msvc.zip.sha256)

The runner revoked the temporary batch logon right and removed the source
and toolchain copies, development and release outputs, scratch directory,
scheduled task and disposable account. Windows kept the temporary profile
ending in SID 1024 loaded. Profile deletion returned a sharing violation
on retry. The account owned no remaining processes.
[Windows cleanup](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/cleanup.json) · [Profile deletion retry](target/verification/20261201-windows-arm64-ai-manager-editor-recheck/profile-cleanup-retry.json)

The SFTP external-editor and rsync executable workflow reached its earlier
milestone on macOS and Windows ARM64. The Mac verified writeback, exact
transfer contents and fresh review after an executable changed.
[macOS live transfers](PORTING-PARITY.md#november-24-native-macos-sftp-executable-live-use-acceptance) · [Windows dialog comparison](PORTING-PARITY.md#windows-arm64-comparison-continuation)

<a id="next-verification-on-this-mac"></a>

### Desktop verification record

The following entries record the source and scope of each run. Current work
is listed in the [active milestones](#next-milestones-in-priority-order).

#### Scheduler target picker accessibility

The owned 500 × 372 target picker exposes a named search field, a
multi-select outline and named confirmation controls on macOS. Initial focus
lands in search. Moving accessibility focus to a row below the viewport
scrolls it into view without changing its selection. The left and right
arrow keys collapse and expand the group.

On November 30 the macOS accessibility API selected two targets through
separate filters, kept both selected through an empty result, and toggled a
group independently. With VoiceOver active, the physical Space key performed
the same multi-selection and VoiceOver named the rows. A separate VO-Space
probe intermittently replaced the existing selection. Confirming updated the
open job draft. Clearing the picker and cancelling preserved that draft.
The connection file remained byte-identical and the changes stayed in memory.
All 225 focused Scheduler tests passed on Apple Silicon.
[Native results](target/verification/20261130-scheduler-target-picker-accessibility/verified-native.json) · [Rust tests](target/verification/20261130-scheduler-target-picker-accessibility/tests.log)

On December 1 the native close event restored keyboard focus to the visible
trigger in the originating Scheduler. The standalone window and hosted tab
passed Select, Cancel, Escape and the native close button in Normal and
Primer Light. VoiceOver also drove Select and Cancel in the hosted Normal
tab. After each route, Enter opened exactly one new picker and focused its
search field. The two selected targets remained in the job draft after
Cancel, Escape and native close. The focused run reported 317 passed,
zero failed and 16 ignored. The owner lifecycle regression checks that
Enter reopens the picker after a close and that parent removal schedules
no widget focus. Repeat ordinary keyboard focus restoration on the other native desktops.
[Focus restoration results](target/verification/20261201-scheduler-target-picker-focus/verified-native.json) · [Rust tests](target/verification/20261201-scheduler-target-picker-focus/tests.log)

The December 1 outline comparison found that the macOS adapter reported
only the two top-level rows and exposed a read-only selected-row list.
The pinned AccessKit adapter now reports all 27 expanded rows in display
order. It follows AppKit's outline parent, disclosure parent, level and
index conventions. The native selection setter changes only selectable
rows in the current outline. Selection of filtered or collapsed targets
stays in the job draft. The desktop verified adding, removing and clearing
visible selections, rejecting stale and foreign row requests, and retaining
the confirmed targets after Cancel. The nine adapter integration tests
and sixteen packaging tests passed.
[Native API comparison and proof](target/verification/20261201-scheduler-voiceover-row/verified-native.json) · [AppKit reference](target/verification/20261201-scheduler-voiceover-row/appkit-reference.json) · [Adapter source](vendor/accesskit-macos/src/node.rs)

With the VoiceOver cursor confirmed on Beta, two VO-Command-Return commands
removed and re-added Beta while the filter hid Alpha. Clearing the filter
showed both targets selected. The trial used the macOS accessibility API
to place keyboard focus and actual VoiceOver commands to change selection.
Physical Space still toggled the focused row with VoiceOver active. VO-Space
removed Beta while retaining Alpha in that trial.
[Native VoiceOver result](target/verification/20261201-scheduler-voiceover-row/voiceover-toggle/desktop-result.json) · [Space key repeat](target/verification/20261201-scheduler-voiceover-row/voiceover-physical-space-recheck/desktop-result.json) · [Apple VoiceOver selection commands](https://support.apple.com/guide/voiceover/control-your-mac-with-keyboard-commands-vo2681/mac)

The December 1 cell follow-up found that VoiceOver entered the outline and
looked for cells to navigate. The macOS picker now supplies named cells
and a native column, matching the AppKit reference model for the same
nesting. The API enumerated 27 cells and six in the compact viewport.
Starting in the search field, VoiceOver navigated through Fleet and
Primary to Alpha and Beta with its own commands. In the filtered repeat,
two VO-Space commands removed and re-added Beta while the hidden Alpha
remained selected. Clearing the filter showed both targets. The standalone
Normal window and the hosted Primer Light tab both passed. The selection
changes stayed within the picker and its job draft.
[AppKit column and cell reference](target/verification/20261201-scheduler-voiceover-cells/appkit-grid.json) · [Native API result](target/verification/20261201-scheduler-voiceover-cells/native/desktop-result.json) · [Normal VoiceOver result](target/verification/20261201-scheduler-voiceover-cells/voiceover/desktop-result.json) · [Hosted Primer Light VoiceOver result](target/verification/20261201-scheduler-voiceover-cells/voiceover-hosted-primer-light-space/desktop-result.json)

With Beta already selected, the first VO-Command-Return entered VoiceOver's
multiple-selection mode and kept the visible selection in both the picker
and the AppKit reference. The second removed Beta. The third re-added it
in the picker, and Alpha stayed selected throughout the filter. All nine
adapter tests and 317 selected Scheduler tests passed, with 16 ignored and
zero failures.
[Picker shortcut repeat](target/verification/20261201-scheduler-voiceover-cells/voiceover-command-return-sequence/desktop-result.json) · [AppKit shortcut reference](target/verification/20261201-scheduler-voiceover-cells/appkit-voiceover/desktop-result.json) · [Verification summary](target/verification/20261201-scheduler-voiceover-cells/verified-native.json)

#### Scheduler selection of overlapping Teamwork groups

The December 1 macOS desktop runs opened an existing manual command job in
the standalone Normal Scheduler and the hosted Primer Light tab with a
500 × 372 picker. The tree showed a local Fleet group beside two Teamwork
Fleet groups. Both Teamwork sources contained a connection with the same
XML entry ID under Fleet/Nested.
Five selections combined an explicit route, its parent and child groups,
the second source's group and the local group. Select changed the draft.
Save stored four routes in the reviewed order, with the two source identities
distinct and the overlapping route present once. Cancel and a clean process
restart preserved the saved action and reopened the same five selections.

Adding a member to a saved group or replacing a reviewed host-key pin
blocked the manual firing before any of the four loopback OpenSSH listeners
received a connection. With the original catalog and pin restored, an
explicit Run now opened one authenticated command session per saved route.
The journal reported four successes, and the fixture recorded one command
receipt per route. The parent Save and Run now controls were activated by
pointer in this run. The later parent accessibility check repeated the
same actions through macOS accessibility. The expanded Rust regression
and 316 other Scheduler tests passed on Apple Silicon, with 16 ignored
and zero failures.
[Native verification](target/verification/20261201-scheduler-teamwork-overlap/verified-native.json) · [Selection and persistence regression](src/scheduler_window/tests.rs) · [Rust test log](target/verification/20261201-scheduler-teamwork-overlap/scheduler-tests.log)

#### Scheduler parent accessibility

The Scheduler exposes the job list and its selected job, named toolbar
actions, the Job, Action and Journal tabs with selection state, the job
name and Enabled fields, the menu-bar status checkbox, and Close. The
toolbar retains keyboard focus and reveals the focused control within its
scroll area. Save and run feedback is available as live status text.

The December 1 macOS tests used the standalone Normal window and the
hosted Primer Light tab. Both selected a different job and switched
through all three pages via the native accessibility API. The hosted
toolbar scrolled Save and Dependency diagram fully into view on native
focus. Editing the name and selecting overlapping Teamwork groups
changed the draft. The named Save action published the job, and restart
reopened the saved name and targets. The named Run now action rejected
changed membership and a changed host-key pin before opening SSH.
After both were restored, it ran one command on each of four pinned
routes. With an empty job list, Run now, Run with successors and Delete
were disabled and produced no action when invoked through the native API.
[Standalone desktop result](target/verification/20261201-scheduler-parent-accessibility/normal/desktop-result.json) · [Hosted desktop result](target/verification/20261201-scheduler-parent-accessibility/hosted-primer-light/desktop-result.json)

With the native keyboard focus placed on each control, the VoiceOver
cursor moved to that focus using VO-Shift-Fn-F4. VoiceOver announced
the Action and Job tabs and Save. VO-Space switched the pages and wrote
the renamed job. The app exposed the Job saved status, and the fixture
opened no SSH connections during this screen-reader run.
[VoiceOver result](target/verification/20261201-scheduler-parent-accessibility/voiceover/desktop-result.json) · [Apple VoiceOver cursor commands](https://support.apple.com/en-euro/guide/voiceover/cpvokys04/mac)

The Rust regression verifies native selection and activation, keyboard
focus routing, and refusal to dispatch Run now while execution is
disabled by policy. The focused Scheduler suite passed 317 tests, with
16 ignored and zero failures.
[Combined verification](target/verification/20261201-scheduler-parent-accessibility/verified-native.json) · [Scheduler test log](target/verification/20261201-scheduler-parent-accessibility/scheduler-tests.log)

#### Scheduler confirmation accessibility

The Scheduler now shows its close, blocked-run, cascade, chain and
deletion decisions in a dedicated view inside the existing window or
tab. Warnings and dependency details have native text nodes. The
decision buttons stay below the scrollable details, and focus starts
on Cancel or Keep editing. Tab traverses the two actions and Escape
dismisses the decision. An answer carries the identity of the review
that presented it. A refreshed SFTP cascade requires a new answer.

The macOS focus trace showed that the correct toolbar widget initially
held focus after cancellation. Iced then discarded that widget's
state during the first pane-grid diff. The pane grid now initializes
its child identities when it constructs the widget tree. The Scheduler
regression rebuilds the parent again to verify that the restored focus
survives that transition.
[Pane grid state](vendor/iced-widget/src/pane_grid.rs) · [Focus trace](target/verification/20261201-scheduler-confirmations/pane-grid-focus-trace.txt) · [Focus regression](src/scheduler_window/view/layout_tests.rs)

The standalone Normal window and hosted Primer Light tab on macOS
verified a safe initial focus, keyboard cycling, cancel and return to
the originating action. Enter from the restored Delete button reopened
the review. Both runs enabled and disabled a chain, confirmed one
manual firing through pinned loopback OpenSSH, and preserved the
draft on Keep editing. Confirmed discard restored the saved name on
restart. Deleting the selected journal entry moved focus to the
Journal tab when the delete action became unavailable.

The hosted Journal pane showed only its header at 960 × 652. The test
enlarged the window to 1000 × 850 and selected the journal row by
pointer before using the native confirmation controls. The compact
Journal follow-up below repeats row selection at the original size.
[Standalone desktop result](target/verification/20261201-scheduler-confirmations/normal/desktop-result.json) · [Hosted desktop result](target/verification/20261201-scheduler-confirmations/hosted-primer-light/desktop-result.json)

A separate VoiceOver run moved its cursor to the native Cancel focus
and activated the button with VO-Space. The job store stayed
byte-identical and keyboard focus returned to Delete.
[VoiceOver result](target/verification/20261201-scheduler-confirmations/voiceover/desktop-result.json) · [Combined verification](target/verification/20261201-scheduler-confirmations/verified-native.json)

All 318 selected Scheduler tests passed on Apple Silicon, with 16
ignored. The suite exercised focus through the next rebuild and
refused an answer for an earlier SFTP cascade review after its
folder-copy receipt changed.
[Final Scheduler suite](target/verification/20261201-scheduler-confirmations/scheduler-tests-final.log)

#### Compact Scheduler Journal and native run selection

The Journal's search and retention controls and its footer can scroll
independently of the run list. When the two panes have less than 168 logical
pixels, the compact split reserves most of that space for the list. At
larger sizes the saved draggable divider applies again. Both splits retain
the list's widget identity and keyboard focus.

The list has one keyboard focus stop. Up, Down, Home and End select and
reveal the current run. Space toggles its deletion mark. The native
accessibility tree exposes a named list, selectable run rows, separate
mark checkboxes, search and sort actions. Browsing changes the details
selection while preserving existing marks. Filtering drops marks for runs
outside the result set.

The Mac repeated the compact case in a hosted Primer Light tab at
960 × 652 and a detached Normal window at 920 × 550. Both runs loaded 24
saved entries, measured a complete row at the original size, and brought
the last entry into view from the keyboard. Both verified native row
activation, independent marking, sorting, focus across enlargement and
filtering. The saved journal remained byte-identical.
[Hosted desktop result](target/verification/20261201-scheduler-compact-journal/hosted-primer-light/desktop-result.json) · [Detached desktop result](target/verification/20261201-scheduler-compact-journal/normal/desktop-result.json)

VoiceOver announced the list and the first visible run in the hosted
compact window. VO-Space selected that run and left its deletion
checkbox clear. The saved journal remained byte-identical.
[VoiceOver result](target/verification/20261201-scheduler-compact-journal/voiceover/desktop-result.json) · [Run announcement](target/verification/20261201-scheduler-compact-journal/voiceover/visible-run.png)

Apple Silicon passed 319 Scheduler tests with 16 ignored and zero
failures. The regression checks compact row bounds, focus through
enlargement, independent marks and the native selection action. The
linked-journal tests cover both direct row selection and keyboard
browsing through the asynchronous lookup. Strict application Clippy
and formatting passed.
[Scheduler tests](target/verification/20261201-scheduler-compact-journal/scheduler-tests-final.log) · [Clippy](target/verification/20261201-scheduler-compact-journal/clippy.log) · [Combined desktop evidence](target/verification/20261201-scheduler-compact-journal/verified-native.json)

#### Scheduler Journal filters and retention accessibility

The Journal's search mode picker and column disclosure now support Tab
and native activation. The column selector exposes individual named
checkboxes with their current states. The macOS adapter publishes
AppKit's expanded state for the disclosure. Reopening the search mode
menu uses a separate range for its option identities so that it can
publish both options while the retention controls remain available.

The retention field exposes its draft value and validation message.
Apply remains a separate action and restores focus to the field after
a successful save. The Java interchange exposes its file input, review,
validation and buttons. Opening an exchange focuses the file field.
Cancel returns to the opener and Use Reviewed Value stages the draft.
An asynchronous result can restore vacant focus in the same Scheduler
without taking focus from a different control.

The hosted Primer Light trial at 960 × 652 and detached Normal trial
at 920 × 550 verified keyboard opening, Escape, reopening and selection
in the mode menu. Both used the native column checkbox to exclude and
restore the matching run. The invalid retention draft kept Apply
disabled. Both trials saved seven days, reviewed and canceled a Java
import, then staged fourteen days and applied the value separately.
Export and app restart reported the same fourteen days and all 24
recent runs reopened.
[Hosted desktop result](target/verification/20261201-scheduler-Journal-controls/hosted-primer-light/desktop-result.json) · [Detached desktop result](target/verification/20261201-scheduler-Journal-controls/normal/desktop-result.json)

VoiceOver announced the search mode and the checked Job column in the
compact hosted tab. VO-Space toggled that checkbox. Shift-Tab reached the
retention field and VoiceOver announced its name and draft value.
[VoiceOver result](target/verification/20261201-scheduler-Journal-controls/voiceover-keyboard/desktop-result.json) · [Retention announcement](target/verification/20261201-scheduler-Journal-controls/voiceover-keyboard/retention-days.png)

The nine macOS adapter integration tests passed, including nested
outline selection. Apple Silicon also passed 320 Scheduler tests with
zero failures and 16 ignored. The Journal control regression opens
the mode menu three times and verifies both options, then exercises
the separate column toggle and Apply action. Formatting and strict
application Clippy passed.
[macOS disclosure adapter](vendor/accesskit-macos/src/node.rs) · [Adapter tests](target/verification/20261201-scheduler-Journal-controls/adapter-tests.log)
[Scheduler tests](target/verification/20261201-scheduler-Journal-controls/scheduler-tests-final.log) · [Clippy](target/verification/20261201-scheduler-Journal-controls/clippy.log) · [Combined desktop evidence](target/verification/20261201-scheduler-Journal-controls/verified-native.json)

#### Linked Scheduler Journal results

The Journal footer and its detail pane expose keyboard and native
actions for linked Session Journals, single and per-target recordings,
and saved Swarm conversations. Individual journal actions identify
the target by its position and title. Tab and native focus reveal the
focused action inside the compact details and footer. The bulk action
retains the eight-journal limit. The run list leaves a one-pixel
margin when revealing a row so the rounded scroll offset keeps the
last row fully visible.

The actions carry identities specific to the selected run and its
linked artifacts. Changing the selection or Session Journal directory
retires the previous native action identities. The open handlers also
check the current selection and refuse activation while a Scheduler
confirmation is visible. Dismissing the confirmation refreshes the
selected run's journal lookup.

The hosted Primer Light trial at 960 × 652 and detached Normal trial at
920 × 550 verified full-height replay and individual journal controls.
Keyboard activation opened both per-target recordings and the earlier
single-recording format, with distinct fixture text in each replay.
The individual action opened the second target's journal and the bulk
action opened both target journals. The next run opened its own saved
Swarm conversation. A run with nine journal references opened one
available journal through its individual control while bulk opening
stayed disabled.
[Hosted desktop result](target/verification/20261201-scheduler-linked-results/hosted-primer-light/desktop-result.json) · [Detached desktop result](target/verification/20261201-scheduler-linked-results/normal/desktop-result.json)

VoiceOver announced the individual action and its target name in the
compact hosted tab. VO-Space opened the announced journal.
[VoiceOver result](target/verification/20261201-scheduler-linked-results/voiceover/desktop-result.json) · [Action announcement](target/verification/20261201-scheduler-linked-results/voiceover/beta-link.png)

Apple Silicon passed 321 Scheduler tests with zero failures and 16
ignored. Workspace formatting and strict application Clippy passed.
The regressions discard a native action queued for the
previous selection, keep the last compact row fully visible and
resume a linked journal lookup after a confirmation closes.
[Scheduler tests](target/verification/20261201-scheduler-linked-results/scheduler-tests-final.log) · [Strict application Clippy](target/verification/20261201-scheduler-linked-results/clippy.log) · [Combined desktop evidence](target/verification/20261201-scheduler-linked-results/verified-native.json)

Repeat the compact run list, search, retention and linked result checks on
Windows and Linux.

#### Scheduler Journal proposal review accessibility

The Journal's Review and Details buttons support keyboard and native
activation. Enter on the selected active row moves focus to the run heading,
with Tab advancing to the available decisions. A single details scroll area
reveals the focused action within the compact split. When a proposal is
selected in a short view, the details receive more height. The smallest review
temporarily hides search and retention tools. The retained-result footer stays
available when it has marked runs to delete. Compact hosted Scheduler tabs use
the existing Commands strip with stable content placement across window
resizes. The accessibility tree
groups the exact command and SSH invocation with the named target, run,
review expiry and Swarm round where applicable.

Approve and Reject carry the current proposal ticket. Native action
identities change when the selected run or target ticket changes. The
decision still requires a visible, selected run and a current review.
Closing confirmation blocks pending decisions.

The Apple Silicon desktop verified a hosted Primer Light tab at 960 × 652
and a detached Normal window at 920 × 550. Both revealed full-height
decision controls and displayed the exact first target's command and SSH
invocation. A deterministic loopback model generated separate proposals.
Space approved the first target and its pinned OpenSSH peer wrote the
expected receipt. The second target remained pending and rejection settled
the run without connecting to that peer. VoiceOver announced the second
target's rejection and VO-Space activated it in the hosted tab. Both app
processes and their private test servers exited cleanly. The detached
repeat also verified Enter directly from the selected run in the table.
The hosted tab retained focus on the review heading after shrinking to
560 × 360. Its decision labels remained visible, and the same approval
and rejection produced one SSH connection and one receipt.
[Combined desktop evidence](target/verification/20261201-scheduler-proposal-accessibility/verified-native.json) · [Hosted desktop result](target/verification/20261201-scheduler-proposal-accessibility/hosted-primer-light/desktop-result.json) · [Detached desktop result](target/verification/20261201-scheduler-proposal-accessibility/normal-list-key/desktop-result.json) · [Short hosted review](target/verification/20261201-scheduler-proposal-accessibility/tiny-hosted/desktop-result.json) · [VoiceOver announcement](target/verification/20261201-scheduler-proposal-accessibility/hosted-primer-light/voiceover-beta-rejection.png)

Apple Silicon passed 321 Scheduler tests with zero failures and 16 ignored.
The regression checks full decision-button height at 560 × 320, focus after
opening a review and rejection of an old native action ID after selecting
another run with the same name. Two additional pinned OpenSSH tests passed
for target isolation and Swarm round tickets. Four hosted Editor checks
passed after the shared chrome change. Workspace formatting and strict
application Clippy passed.
[Scheduler tests](target/verification/20261201-scheduler-proposal-accessibility/scheduler-tests-short-review.log) · [Hosted Editor checks](target/verification/20261201-scheduler-proposal-accessibility/hosted-editor.log) · [OpenSSH targets](target/verification/20261201-scheduler-proposal-accessibility/openssh-targets.log) · [OpenSSH rounds](target/verification/20261201-scheduler-proposal-accessibility/openssh-rounds.log) · [Strict application Clippy](target/verification/20261201-scheduler-proposal-accessibility/clippy-short-review.log)

Native Windows and Linux repeats stay open.

#### Scheduler Action source and execution controls

The Action form exposes named native pickers for Action type, language,
linked snippet, AI profile, workflow, target parallelism, execution account
and Journal output. Pickers support keyboard navigation and Escape dismissal.
Command, script, arguments and question expose their multiline values and
keyboard focus. Virtual terminal controls expose the checked state and frame
settings. The disabled Journal output picker states why its selection is
unavailable. The Action form scrolls a keyboard or native focus target into
view, including the Review AI workflow button.

The Apple Silicon desktop verified a hosted Primer Light tab at 760 × 500
and a detached Normal window at 920 × 550. Both dismissed the Action type
list with Escape, selected Script with the keyboard and retained the command.
Native editing changed the virtual terminal width from 120 to 100. Both
selected the fixture AI profile and iterative Swarm workflow, typed a
question and revealed the Review button with Tab. Enter in the detached
window and VoiceOver in the hosted tab reached saved-target validation.
The isolated jobs file retained its original contents after quitting.
[Combined desktop evidence](target/verification/20261201-scheduler-action-controls/verified-native.json) · [Hosted desktop result](target/verification/20261201-scheduler-action-controls/hosted-primer-light/desktop-result.json) · [Detached desktop result](target/verification/20261201-scheduler-action-controls/normal/desktop-result.json) · [VoiceOver announcement](target/verification/20261201-scheduler-action-controls/hosted-primer-light/voiceover-review-trigger.png)

Apple Silicon passed 322 Scheduler tests with zero failures and 16 ignored.
The regression covers dismissal of the source list, rejection of a delivered
option action from the closed list, retained command text, virtual terminal
dependencies and reveal of the review trigger from keyboard focus. Workspace
formatting and strict application Clippy passed.
[Scheduler tests](target/verification/20261201-scheduler-action-controls/scheduler-tests-final.log) · [Strict application Clippy](target/verification/20261201-scheduler-action-controls/clippy-final.log)

The shared automation journal form labels its outcome, closing summary,
profile and retention controls. The pickers support Tab traversal, keyboard
selection and Escape dismissal, and the journal switches support Space.
Java v2.26.0 retains the configured retention and summary options while
capture is disabled. Rust now retains those options across Save and
reopening. Capture and usage estimates still require an enabled journal.
[Journal form comparison](PORTING-PARITY.md#december-2-automation-journal-keyboard-controls) · [Disabled journal preferences](PORTING-PARITY.md#december-2-scheduler-disabled-journal-preferences)

#### Scheduler Action AI review accessibility

Opening an Action review focuses its heading. The review exposes the model
and destination, SSH targets and pins, masked model inputs, exact configured
CLI payloads and reviewed command invocations. The Action viewport reveals
the decision as keyboard or native focus moves through the review. Discard
and approval restore focus to the review trigger.

An Action decision is bound to the displayed review instance. Model-request
and one-use command decisions also carry their current request ticket.
Reopening the review invalidates earlier native button actions. Approval
updates the job draft, and Save persists it.

On the Apple Silicon desktop, a detached Normal window at 920 × 550
and a hosted Primer Light tab at 760 × 500 opened a standing Agent review
for one pinned SSH target. Both showed the reviewed profile, target and
exact request. Tab reached Discard, optional skill classification and
Approve in the detached window. VoiceOver announced and activated the
approval in the hosted tab. Both restored focus after Discard and approval.
The isolated jobs file changed only after Save, retained the approval after
restart and recorded no run. Neither loopback endpoint received a connection.
[Desktop results](target/verification/20261201-scheduler-ai-decisions/verified-native.json) · [Keyboard focus](target/verification/20261201-scheduler-ai-decisions/normal/approval-focus.png) · [VoiceOver announcement](target/verification/20261201-scheduler-ai-decisions/hosted-primer-light/voiceover-model-request-approval.png)

Apple Silicon passed 322 Scheduler tests with zero failures and 16 ignored.
The regression checks the focused heading, masked request, keyboard
decisions, stale native actions and the exact submitted request ticket.
Two separately run OpenSSH tests passed per-target Agent review and
separate Swarm round approvals. Workspace formatting and strict Clippy for
all application targets passed.
[Scheduler regressions](target/verification/20261201-scheduler-ai-decisions/scheduler-tests-final.log) · [OpenSSH regressions](target/verification/20261201-scheduler-ai-decisions/openssh-final.log) · [Strict Clippy](target/verification/20261201-scheduler-ai-decisions/clippy-final.log)

The hosted and detached Mac Scheduler verified keyboard adoption of an
imported staged upload and opened the separate transfer review. File and
folder review decisions now belong to the displayed review and restore
focus to the Action form. The detached Mac verified local replacement
preview and cancellation, and saved an explicit new-file upload
approval. It also compared and merged an existing protected server
folder using an installed helper over pinned OpenSSH. Cancel and
approval in the draft left the server unchanged. Save persisted the
one-use receipt, and Run Now preserved the target directory and the
original version of the replaced file. The Mac also saved a separate
recurring upload approval and ran the Chain twice, creating the absent
root and then merging into that exact receiver. Continue native desktop
checks on Fedora and Windows, including protected server-file replacement
and imported archive and rsync actions. Webhook destinations and outcome
notices have separate desktop and delivery records.
[Imported and protected transfer controls](PORTING-PARITY.md#december-2-scheduler-imported-and-protected-transfer-controls) · [Transfer review decisions](PORTING-PARITY.md#december-2-scheduler-transfer-review-decisions) · [Live protected folder transfers](PORTING-PARITY.md#december-2-protected-scheduler-folder-transfers-over-openssh) · [Notification and webhook results](PORTING-PARITY.md#december-2-scheduler-outcome-notifications-and-webhook-destinations) · [Scheduler web review during a run](#scheduler-web-review-during-a-run)

#### Scheduler Action Swarm comparison accessibility

The optional comparison focuses its own heading and exposes the reviewed
model, destination, quota forecast, exact masked template and CLI payload
to the native accessibility tree. Tab and native focus reveal Back and
Approve in the Action viewport. Escape returns focus to the comparison
trigger. Approval returns focus to Remove comparison approval and leaves
the primary Swarm request pending. The workspace retains both decisions
only after the primary approval and an explicit Save.

Apple Silicon verified the two-target read-only Swarm review in a detached
Normal window at 920 × 550 and a hosted Primer Light tab at 760 × 500.
The detached test used Tab and Enter. VoiceOver announced and activated
the comparison approval in the hosted tab. Both tests checked Escape,
reopening, the exact two-target template, separate approval, Save and
restart. The detached run also used Back, removed the comparison approval
and approved a fresh comparison. The three loopback listeners recorded
zero connections, and the jobs file recorded zero runs.
[Desktop results](target/verification/20261201-scheduler-swarm-comparison/verified-native.json) · [Keyboard focus](target/verification/20261201-scheduler-swarm-comparison/normal/approval-focus.png) · [VoiceOver announcement](target/verification/20261201-scheduler-swarm-comparison/hosted-primer-light/voiceover-comparison-approval.png)

Apple Silicon passed 322 Scheduler tests with zero failures and 16 ignored.
The read-only Swarm integration checks masked template text, disabled
approval while the quota forecast is pending, focus restoration, rejection
of an earlier native action and approval of the active ticket. It also
executes and cancels reviewed comparisons through a controlled model fixture.
Workspace formatting and strict Clippy for all application targets passed.
Verify the configured CLI comparison and repeat the native review on
Windows and Linux.
[Scheduler regressions](target/verification/20261201-scheduler-swarm-comparison/scheduler-tests-final.log) · [Strict Clippy](target/verification/20261201-scheduler-swarm-comparison/clippy.log)

#### Scheduler Action knowledge review accessibility

The knowledge store picker exposes its current selection and works with
keyboard and native focus. Selecting a store keeps focus on the picker
and exposes the embedding destination, optional Qdrant destination and
exact masked retrieval query. The Action viewport reveals the focused
control. Starting retrieval moves focus to Cancel. Cancel returns focus to
Retrieve, and a successful result focuses the retrieved excerpts heading.

The retrieval buttons are bound to the current review and retrieval state.
The excerpts are visible alongside the full model request. The model
request requires its own approval, and an explicit Save persists the
reviewed excerpts with the job. The existing source and vault checks
continue to require a fresh review after the approved inputs change.

The Apple Silicon desktop verified a detached Normal window at 920 × 550
and a hosted Primer Light tab at 760 × 500. Both used a private pre-indexed
text source and a loopback embedding service. They selected the store
from the keyboard, cancelled a pending retrieval and focused the exact
returned excerpt after a fresh retrieval. VoiceOver announced and
activated Retrieve in the hosted tab. Separate model approval and Save
retained the excerpt after restart. The SSH and model listeners recorded
zero connections, and the jobs file recorded zero runs. The detached run
also cleared the selection, verified that its excerpts disappeared and
retrieved fresh excerpts after reselecting the store.
[Desktop results](target/verification/20261201-scheduler-knowledge/verified-native.json) · [Retrieved excerpts](target/verification/20261201-scheduler-knowledge/normal/retrieved-excerpts.png) · [VoiceOver announcement](target/verification/20261201-scheduler-knowledge/hosted-primer-light/voiceover-retrieve.png)

Apple Silicon passed 323 Scheduler tests with zero failures and 16 ignored.
The knowledge regression exercises the exact masked embedding request,
keyboard cancellation, rejection of a stale Cancel during a later
retrieval, focus on the returned excerpts, and separate model approval and
Save. Four additional tests passed shared knowledge review, autonomous
source authority and the scheduled Qdrant authority fixture. Workspace
formatting and strict Clippy for all application targets passed.
Verify the native Qdrant destination and repeat the knowledge flow on
Windows and Linux.
[Scheduler regressions](target/verification/20261201-scheduler-knowledge/scheduler-tests.log) · [Knowledge authority regressions](target/verification/20261201-scheduler-knowledge/knowledge-authority.log) · [Strict Clippy](target/verification/20261201-scheduler-knowledge/clippy.log)

#### Scheduler Action web review accessibility

The manual web panel exposes the query and URL fields, reviewed destination,
exact masked query or sanitized page URL, and returned sources and excerpts.
The Action viewport reveals the focused control without a nested result
viewport. Focus moves from the draft field to the request heading, to
Cancel during a request, and to the excerpt heading when results arrive.
Escape and Cancel return to Web search. Including excerpts focuses their
removal control and leaves the separate model approval pending.

The query or page review, dispatch, and inclusion use the current web panel
revision. Editing a reviewed request or reopening the panel invalidates
earlier actions. The provider and mask checks still apply before dispatch.
An explicit model approval and Save persist the reviewed evidence.

Apple Silicon verified a detached Normal window at 920 × 550 and a hosted
Primer Light tab at 760 × 500. Both inspected a sanitized page URL and
returned with Escape before sending it. A loopback LM Studio fixture
received the exact search query and the allowed Tavily tool. Both windows
canceled the first request, reviewed the result of a fresh request and
included it separately from model approval. VoiceOver announced and
activated inclusion in the hosted tab. The detached run also removed
the excerpts and added fresh results. Separate model approval and Save
retained the evidence after restart. The SSH listener recorded zero
connections, and the jobs file recorded zero runs.
[Desktop results](target/verification/20261201-scheduler-web/verified-native.json) · [Keyboard focus](target/verification/20261201-scheduler-web/normal/excerpt-review.png) · [VoiceOver announcement](target/verification/20261201-scheduler-web/hosted-primer-light/voiceover-include-excerpts.png)

Apple Silicon passed 323 Scheduler tests with zero failures and 16 ignored.
The Scheduler integration verifies the masked query and excerpts, separate
dispatch and inclusion, the focus sequence, and rejection of Send from an
earlier request review. The persisted job reuses the saved evidence without
another search. Six shared web tests passed route selection, URL cleanup,
credential revocation and evidence validation. Workspace formatting and
strict Clippy for all application targets passed.
Verify native page delivery with a configured provider and repeat the
manual review flows on Windows and Linux.
[Scheduler regressions](target/verification/20261201-scheduler-web/scheduler-tests-final.log) · [Shared web regressions](target/verification/20261201-scheduler-web/shared-web-tests-final.log) · [Strict Clippy](target/verification/20261201-scheduler-web/clippy-final.log)

#### Scheduler Action automatic web lookup accessibility

The Action review exposes the current state of the per-start review switch,
follow-up lookups, and the available target, round, webpage and model-tool
options. The public topic field, exact provider destination and approved
scope are available to the native accessibility tree. A checkbox keeps
focus when its changed scope produces a new review ticket. Keyboard and
native focus reveal the controls in the Action viewport.

Review research topic focuses the approved topic and scope. Validation
errors return focus to the topic field. Removing the automatic lookup
clears its draft and returns focus to the topic field when the provider is
available. Model approval remains a separate action. The Action view
exposes the saved topic or per-start requirement after reopening the job.

Apple Silicon verified a detached Normal window at 920 × 550 and a hosted
Primer Light tab at 760 × 500. Both switched the per-start review on and
off, typed a topic, enabled follow-ups and approved the scope separately
from the model requests. VoiceOver announced and activated the topic
review in the hosted tab. The detached run also removed the scope,
restored focus to the empty topic field and reviewed it again. A separate
iterative Swarm run verified the target, command-round and page options
and their exact approved scope. Save retained the approvals and exposed
their summaries after restart. The SSH and model listeners recorded zero
connections in these configuration checks.
[Desktop results](target/verification/20261201-scheduler-unattended-web/verified-native.json) · [Keyboard focus](target/verification/20261201-scheduler-unattended-web/normal/topic-review.png) · [VoiceOver announcement](target/verification/20261201-scheduler-unattended-web/hosted-primer-light/voiceover-review-topic.png) · [Iterative Swarm](target/verification/20261201-scheduler-unattended-web/iterative-normal/desktop-result.json)

Apple Silicon passed 323 Scheduler tests with zero failures and 16 ignored.
The tests cover keyboard toggles for fresh lookup, follow-ups, target
research, command-round searches and webpage requests. They verify focus
after a renewed ticket, rejection of an earlier action, correction of an
invalid topic and separate approval and persistence of a public topic.
The existing runtime fixtures also exercise the reviewed calls during a
firing, including page requests guarded by their separate approvals.
Workspace formatting and strict Clippy for all application targets passed.
The [native runtime checks](#scheduler-web-review-during-a-run) cover
the per-start and direct model-tool settings on Apple Silicon, Windows
ARM64 and Fedora ARM64. The detached Windows ARM64 Scheduler, detached Fedora X11
Scheduler and hosted Fedora Wayland Scheduler saved and reopened the
iterative Swarm topic with follow-up lookups, per-target research and
both later-round options. The private listeners recorded zero requests
while the settings were reviewed and saved.
[Scheduler regressions](target/verification/20261201-scheduler-unattended-web/scheduler-tests.log) · [Strict Clippy](target/verification/20261201-scheduler-unattended-web/clippy.log)
[Windows automatic lookup](PORTING-PARITY.md#december-2-scheduler-web-configuration-and-per-start-review) · [Fedora automatic lookup](PORTING-PARITY.md#fedora-arm64-automatic-web-lookup)

#### Scheduler web review during a run

The per-start lookup, later Swarm rounds and model-tool requests use
native fields, headings and buttons for the current review. They expose
the exact sanitized URL or masked query, provider and returned excerpts.
The panel scrolls independently while the Journal stays reachable in
compact windows. Keyboard and accessibility focus reveal controls in
the panel. Results take focus when the review had focus. A late reply
preserves focus in the Journal when the user has moved there.

The run and, where applicable, the current target and round remain
visible above the scrolling review. The per-start panel offers
cancellation and reopening.
Swarm rounds can skip the lookup, and model-tool requests can be declined
or return the reviewed excerpts to the model. Actions are tied to the
current run or target ticket and review revision. A cancelled request
cannot deliver evidence to a reopened review. Including the excerpts
cannot approve the proposed SSH commands.

Apple Silicon verified the per-start flow in a detached Normal window at
920 × 550 and a hosted Primer Light tab at 760 × 500. The run label stayed
visible while reviewing excerpts. Both layouts sent the exact query to a
loopback LM Studio fixture, cancelled the first request and approved only
the second response. VoiceOver announced and activated excerpt inclusion
in the hosted tab. The detached run also reviewed a sanitized page URL
before returning to search. In both layouts the model received only the
included excerpt and the proposed command waited for separate approval
in the Journal. Cancelling there recorded a cancelled run and the SSH
listener recorded zero connections.
[Desktop results](target/verification/20261201-scheduler-running-web/verified-native.json) · [Keyboard review](target/verification/20261201-scheduler-running-web/normal/running-excerpts.png) · [VoiceOver announcement](target/verification/20261201-scheduler-running-web/hosted-primer-light/voiceover-running-excerpts.png)

Apple Silicon passed 325 Scheduler tests with zero failures and 16 ignored
with `dialog-preview` enabled, plus six shared web tests. The regressions
cover exact search and page requests in later Swarm rounds, skipping a
lookup, model-tool search and page requests, authority checks, expiry,
stale excerpt actions and focus after a late response. The model-tool
tests use the feature's local provider fixture. Workspace formatting and
strict Clippy for all application targets passed.
[Scheduler regressions](target/verification/20261201-scheduler-running-web/scheduler-tests-verified.log) · [Shared web regressions](target/verification/20261201-scheduler-running-web/shared-web-tests-verified.log) · [Strict Clippy](target/verification/20261201-scheduler-running-web/clippy-verified.log)

Apple Silicon also verified the direct model-tool setting and its runtime
reviews in the same detached and hosted sizes. The desktop declined the
first search, edited and approved a second search, and reviewed a webpage
URL with its query string and fragment removed. A loopback
OpenAI-compatible model received the refusal and only the approved
inputs and excerpts, with one result per tool call. VoiceOver returned
the page excerpts to the model in the hosted tab. Both jobs completed
successfully with zero SSH connections. The build used the
`dialog-preview` provider fixture for Tavily results.
[Model-tool desktop results](target/verification/20261201-scheduler-model-web-desktop/verified-native.json) · [Keyboard review](target/verification/20261201-scheduler-model-web-desktop/normal/model-tool-excerpts.png) · [VoiceOver announcement](target/verification/20261201-scheduler-model-web-desktop/hosted-primer-light/voiceover-model-tool-excerpts.png)

The same Apple Silicon layouts verified iterative Swarm research with a
pinned OpenSSH fixture and a loopback LM Studio endpoint configured for
the Tavily search route. Each run executed the saved probe and two exact
commands after their individual Journal approvals. Round two waited for
query dispatch and excerpt inclusion as separate actions. VoiceOver
included the excerpts in the hosted tab. Round three resumed without
the earlier round's excerpts after the user skipped its lookup. The
fixtures recorded two provider requests per run, three successful
OpenSSH sessions and one successful Journal entry.
[Swarm round desktop results](target/verification/20261201-scheduler-swarm-web-desktop/verified-native.json) · [Keyboard review](target/verification/20261201-scheduler-swarm-web-desktop/normal/swarm-round-excerpts.png) · [VoiceOver announcement](target/verification/20261201-scheduler-swarm-web-desktop/hosted-primer-light/voiceover-swarm-round-excerpts.png)

Both Apple Silicon layouts also verified later-round webpage delivery
through a separately configured loopback SearxNG MCP reader and pinned
OpenSSH. The reader received no traffic before the page request was
approved. It received one `web_url_read` call with the sanitized URL
`https://docs.example.com/release-notes` and the 4,000-character limit.
The model waited for excerpt inclusion. VoiceOver performed that action
in the hosted tab. Both runs completed after separate Journal command
approvals and skipping the third-round lookup.
[Swarm webpage desktop results](target/verification/20261201-scheduler-swarm-page-desktop/verified-native.json) · [Keyboard review](target/verification/20261201-scheduler-swarm-page-desktop/normal/swarm-page-excerpts.png) · [VoiceOver announcement](target/verification/20261201-scheduler-swarm-page-desktop/hosted-primer-light/voiceover-swarm-page-excerpts.png)

Windows ARM64 verified per-start and direct model-tool runtime reviews
using UI Automation and keyboard input in a detached 920 × 550 Normal
window and a hosted 760 × 500 Primer Light tab. Both per-start runs
cancelled the first lookup and included only the second response from
the loopback LM Studio fixture. The command stayed pending until the
user cancelled the run in the Journal. Both model-tool runs declined
the first call, approved the edited query and exact sanitized webpage,
and completed with three ordered tool results. The model-tool runs used
the local `dialog-preview` provider fixture. None of the four runs
contacted its SSH listener. The ARM64 executable and all source files
were checked against the Windows build receipt.
[Windows per-start desktop results](target/verification/20261201-windows-arm64-scheduler-running-web/desktop-verified.json) · [Windows model-tool desktop results](target/verification/20261201-windows-arm64-scheduler-running-web/model-web-verified.json)

The same Windows ARM64 executable passed the later-round search and
webpage flows in both layouts. It used the loopback LM Studio and SearxNG
MCP fixtures and pinned the Apple Silicon OpenSSH host. Each of the four
runs executed the reviewed probe and two explicitly approved command
batches. The second round waited for separate request and excerpt
approval. The third round skipped the lookup. The server recorded
twelve successful SSH sessions and the Journal recorded four
successful runs. The webpage reader received one exact URL per run
after its separate approval.
[Windows Swarm desktop results](target/verification/20261201-windows-arm64-scheduler-running-web/swarm-web-and-page-verified.json)

The Windows ARM64 snapshot passed formatting, native compilation and
strict Clippy for all application targets. The focused run with
`dialog-preview` enabled passed 326 Scheduler tests and six shared web
tests with zero failures and three ignored Scheduler tests. The
development build and GUI checks all used the interactive standard token.
The source recheck found only subsequent changes to this plan.
[Windows verification record](target/verification/20261201-windows-arm64-scheduler-running-web/verified-results.json) · [Scheduler regressions](target/verification/20261201-windows-arm64-scheduler-running-web/scheduler-tests.log) · [Shared web regressions](target/verification/20261201-windows-arm64-scheduler-running-web/shared-web-tests.log) · [Strict Clippy](target/verification/20261201-windows-arm64-scheduler-running-web/clippy.log)

Cleanup removed the development artifacts, private run directory, test
profiles and all five scheduled test tasks. The tests used the existing
interactive account with isolated application data.
[Windows cleanup](target/verification/20261201-windows-arm64-scheduler-running-web/cleanup.json)

Fedora ARM64 passed the per-start flow in a detached X11 window and a
hosted Wayland tab. Both cancelled the first request, reviewed the second
search and gave the model only the second excerpt after explicit inclusion.
Both proposed commands remained in the Journal until the run was cancelled.
Both Fedora layouts also declined a direct model-tool request, reviewed
an edited search and a sanitized webpage URL, and separately approved the
two requests and their returned excerpts. Each job ended successfully
after the model received three ordered tool results.
[Fedora per-start results](PORTING-PARITY.md#fedora-arm64-per-start-web-review) · [Fedora model-tool results](PORTING-PARITY.md#fedora-arm64-direct-model-tools)

Both Fedora layouts also completed a four-round Swarm run. They approved
one search in round two, one sanitized webpage request in round three,
and each result set before returning it to the model. The Journal
required separate approval for three command batches. Both layouts skipped
the fourth-round lookup and recorded success after four pinned SSH sessions
each. The desktop runs used private provider fixtures. Qualification of
configured external provider services remains open.
[Fedora later-round results](PORTING-PARITY.md#december-2-scheduler-later-round-swarm-reviews-on-fedora)

#### Tunnel Editor bind warning and rapid keyboard input

On November 30 the packaged Java v2.26.0 controls showed the warning for
`0.0.0.0`, hid it for `[::1]` and wrapped at 320 logical pixels in Local,
Remote and Dynamic. Rust shares one numeric listener parser between Save
and the warning. Both IPv6 loopback spellings resolve to `::1`, and an
exposed IPv6 address keeps the warning. The warning uses the Java orange
in Normal and a darker orange in light designs for contrast.
[Java reference measurements](target/verification/20261130-tunnel-editor-parity/java-reference.log) · [Rust editor](src/connection_window/tunnels/editor.rs)

The first widget run reproduced the stale focus. Tab then Enter from Save
emitted a deferred traversal and Save. The child now performs scoped focus
and reveal during Tab. The fixed tests cover Tab then Enter from Save,
Shift+Tab then Enter from Cancel, Tab then Space from Cancel and an invalid
port removing Save from traversal. Picker Escape and footer scroll position
also pass.
[Baseline failure](target/verification/20261130-tunnel-editor-parity/baseline.log) · [Focused test log](target/verification/20261130-tunnel-editor-parity/macos-focused.log)

The actual macOS dialog showed the warning in all three modes at 405 × 530
content pixels in Normal and 395 × 410 in Primer Light. The Remote warning
wrapped above the fixed footer. Fast native key sequences cancelled the
child edit, wrapped to Enabled and staged Save in each design. Saving the
child left the connection file unchanged. Explicit parent Save persisted
`[::1]:18080` without changing the other tunnels or creating an execution
approval.
[Normal warning](target/verification/20261130-tunnel-editor-parity/normal-rust-remote.png) · [Minimum Primer Light warning](target/verification/20261130-tunnel-editor-parity/atlantafx-primer-light-rust-remote.png) · [Normal save receipt](target/verification/20261130-tunnel-editor-parity/normal-persistence.json) · [Primer Light save receipt](target/verification/20261130-tunnel-editor-parity/atlantafx-primer-light-persistence.json)

An independent desktop replay discarded a staged parent draft in each
design and verified byte-for-byte preservation of the connection file.
The next launch explicitly saved the IPv6 address in the parent. A third
launch reopened the saved tunnel as `::1` with the warning hidden.
[Normal after restart](target/verification/20261130-tunnel-editor-parity/normal-restart-reopened-loopback.png) · [Primer Light after restart](target/verification/20261130-tunnel-editor-parity/atlantafx-primer-light-restart-reopened-loopback.png)

On Apple Silicon, 82 selected tests passed and six opt-in OpenSSH or packaged
worker cases were ignored. Formatting and strict application Clippy for all
targets passed. Native Windows and Linux desktop acceptance use their own
platform gates.
[Verification record](target/verification/20261130-tunnel-editor-parity/verified-results.json) · [Focused checks](target/verification/20261130-tunnel-editor-parity/macos-focused.log) · [Strict Clippy](target/verification/20261130-tunnel-editor-parity/clippy.log)

The tunnel tab now exposes configured rows, selection, the aggregate
enable switch and Add, Edit and Remove. The child exposes its enabled
state, mode, host and port values, description, warnings, validation and
footer actions. The mode can be set through the native value or by
keyboard. The opened type menu exposes its three options as separate
accessible menu items.

The macOS Accessibility API exercised the Normal editor at 405 × 562 and
395 × 442 window pixels. It changed Local to Remote and Dynamic, rejected
port 65536 and a disabled Remote edit, and preserved the Remote values
when returning from Dynamic. The exposed-address warning and invalid-bind
error were available as native text. The invalid bind disabled Save. Native
focus scrolled to Description in the compact editor. While the child was
open, the parent's accessible actions were withdrawn.

Child Save staged one Remote rule. Child Cancel discarded a later
description edit. Parent Save wrote the rule with `[::1]:2223` as the
listener and `127.0.0.1:5432` as the service. The selected row and the
aggregate checkbox responded to native actions. Reopening the rule showed
the saved values, and staging a removal then discarding the parent draft
preserved the connection file byte for byte. No execution approval was
created.
[Native verification](target/verification/20261130-tunnel-accessibility/verified-native.json) · [Compact description focus](target/verification/20261130-tunnel-accessibility/description-reveal.png) · [Source and cleanup record](target/verification/20261130-tunnel-accessibility/source.json)

Apple Silicon passed 130 focused Connection Editor and Connection Manager
tests and 14 workspace ownership tests. One opt-in test was ignored. The
native-action regression covers mode changes, port bounds, disabled fields
and valid and invalid draft actions. Formatting and strict application
Clippy for all targets passed.
[Focused tests](target/verification/20261130-tunnel-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-tunnel-accessibility/macos-ownership.log) · [Clippy](target/verification/20261130-tunnel-accessibility/clippy.log)

The tunnel's type picker now publishes a popup with the Local, Remote and
Dynamic items only while open. An assistive focus request highlights the
requested item. Native item activation uses the existing menu selection
callback and closes the popup. The opt-in picker support is enabled for
this control.

The macOS Accessibility API verified the three item roles, current
selection and focus at 405 × 562 and 395 × 442 window pixels in the Normal
design. Each mode was selected through its item. Physical Escape dismissed
the menu and preserved the current mode. A retained native item handle was
invalid after dismissal. The child draft was cancelled without saving a
connection. The [VoiceOver trial](#macos-voiceover-journal-and-tunnel-editor)
opened the compact tunnel-type menu and verified its three option labels.
[Native verification](target/verification/20261130-tunnel-menu-accessibility/verified-native.json) · [Compact popup](target/verification/20261130-tunnel-menu-accessibility/compact-open.png) · [Source and cleanup record](target/verification/20261130-tunnel-menu-accessibility/source.json)

The focused macOS suite passed 131 tests and the workspace ownership suite
passed 14. One opt-in test was ignored. The popup regression checks the
transient accessibility tree, focus and rejection of closed-option actions.
Formatting and strict application Clippy for all targets passed.
[Focused tests](target/verification/20261130-tunnel-menu-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-tunnel-menu-accessibility/macos-ownership.log) · [Clippy](target/verification/20261130-tunnel-menu-accessibility/clippy.log)

#### macOS VoiceOver Journal and Tunnel Editor

On Apple Silicon macOS 27.2.1 (26B131), VoiceOver announced the journal
checkboxes and the summary interval stepper in the 694 × 462 Connection
Editor. Control-Option-Space enabled journaling and typed command capture
and toggled AI summaries. Turning summaries off disabled the interval.
The physical Up key changed the interval from 0 to 1 after summaries were
turned back on. Editing the draft did not write the connection store. A
later replay timed out while waiting for typed command capture to become
enabled after VoiceOver activation.

VoiceOver opened Add SSH Tunnel and announced the current Local value
and pop-up role at 395 × 442. Control-Option-Space opened the menu. A
timed native trace recorded Local, Remote and Dynamic together and still
available at the end of observation. Down Arrow and native focus reached
Remote. The recorded caption at that point contained the generic menu
help. The Remote selection, child cancellation and Journal restart
checks remain open in this trial. Initial control focus used the macOS
Accessibility API. The fixture exited and VoiceOver returned to its
previous inactive state.
[Verified results](target/verification/20261130-editor-journal-tunnel-voiceover/verified-results.json) · [Desktop record](target/verification/20261130-editor-journal-tunnel-voiceover/speech-probe.json) · [Later replay](target/verification/20261130-editor-journal-tunnel-voiceover/desktop-result.json) · [Tunnel menu trace](target/verification/20261130-editor-journal-tunnel-voiceover/voiceover-key-trace.json) · [Journal interval caption](target/verification/20261130-editor-journal-tunnel-voiceover/journal-interval.png) · [Tunnel selector caption](target/verification/20261130-editor-journal-tunnel-voiceover/tunnel-type.png) · [Executable checksum](target/verification/20261130-editor-journal-tunnel-voiceover/executable.sha256)

A follow-up on the same executable toggled all three Journal controls and
activated Save through VoiceOver. The saved connection enabled recording,
typed command capture and AI summaries at a one-minute interval. A new
application process reopened the same values and the stored bytes matched.
VoiceOver also selected Remote in the owned tunnel dialog and activated
Cancel. The exposed-bind warning was available in the native tree. The
parent draft and connection file received no tunnel or approval.
The caption panel on that build omitted the Remote option name during
the attempts to describe the VoiceOver cursor and keyboard focus.
[Journal and tunnel results](target/verification/20261130-editor-voiceover-persistence/verified-results.json) · [Desktop replay](target/verification/20261130-editor-voiceover-persistence/desktop-result.json) · [Earlier Remote speech probe](target/verification/20261130-editor-voiceover-persistence/focus-fix/remote-speech/desktop-result.json)

The focus baseline replay kept the returned Connection Editor as the main
window in all twelve samples over 2.6 seconds after tunnel cancellation.
Its native tree reported no focused control in those samples.
[Focus baseline](target/verification/20261130-editor-voiceover-persistence/focus-baseline/focus-after-cancel.json)

The tunnel editor now restores focus after the owned child closes. The
opener is the Add button, the Edit button or the selected tunnel row, as
appropriate. The compact macOS replay reported Add focused in all twelve
samples after VoiceOver Cancel and again after saving a child draft.
VoiceOver Cancel returned focus to Edit when that button opened the child.
Enter on the selected row followed by Escape returned focus to the same
row. The connection store stayed unchanged during these child actions.
[Native focus results](target/verification/20261130-editor-voiceover-persistence/focus-fix/verified-native.json) · [Patched focus trace](target/verification/20261130-editor-voiceover-persistence/focus-fix/focus-after-cancel.json) · [Focus routing](src/workspace/profile_tools/tunnel_editor.rs)

On Apple Silicon, the focused Tunnel, Connection Editor and profile-tool
suites passed 21, 144 and 24 tests respectively. Seven opt-in cases were
ignored across the three runs. The new regression covers the three opener
controls, the list fallback at the tunnel limit and a different editor
page. Formatting passed.
[Tunnel tests](target/verification/20261130-editor-voiceover-persistence/focus-fix/tests.log) · [Connection Editor tests](target/verification/20261130-editor-voiceover-persistence/focus-fix/connection-editor-tests.log) · [Profile tools tests](target/verification/20261130-editor-voiceover-persistence/focus-fix/profile-tools-tests.log)

An AppKit pop-up on the same Mac exposed its option names as AXTitle and
its selected state as AXSelected. The shared pop-up and OS symbol menu
now use the menu item role on macOS, where the adapter publishes the
label as the title. The other platforms use the combo-box option
role. The compact macOS trial matched the native titles and selection
state and captured VoiceOver announcing Local, Remote and Dynamic. It
selected Remote, canceled the child and returned focus to Add.

The OS symbol menu exposed titles for all 25 fixture choices and
reported No symbol as selected. VoiceOver announced Ubuntu and selected
it in the draft. The connection store stayed unchanged while editing.
A second replay saved the Ubuntu badge through VoiceOver. A new process
reopened the connection, exposed Ubuntu as selected in the menu and
preserved the saved bytes. The tests used the Accessibility API for
initial focus and physical VoiceOver shortcuts for opening and selection.
[AppKit reference](target/verification/20261130-macos-menu-item-names/appkit-native-reference.json) · [Verified macOS results](target/verification/20261130-macos-menu-item-names/verified-native.json) · [Remote caption](target/verification/20261130-macos-menu-item-names/tunnel-remote.png) · [Ubuntu caption](target/verification/20261130-macos-menu-item-names/os-symbol-ubuntu.png) · [Ubuntu restart](target/verification/20261130-macos-menu-item-names/badge-persistence/desktop-result.json)

The Apple Silicon Connection Editor suite passed 144 tests and ignored
one opt-in case. The tunnel regression verifies the three option names,
platform role, selected state and rejection of actions from a closed
menu. Formatting passed.
[Connection Editor tests](target/verification/20261130-macos-menu-item-names/editor-tests.log)

#### Connection Editor form controls and native accessibility

The tested Normal and Primer Light controls now distinguish selected,
available and disabled states. The spinner segments share the input's
outline and the compact Primer Light geometry grid starts lower, closer
to the tagged Java form. The existing numeric limits and separate Save
remain in effect.
[Java compact reference](target/verification/20261129-connection-window-geometry/08-java-light-global.jpg) · [Rust compact capture](target/verification/20261130-connection-control-parity/atlantafx-primer-light-geometry-global.png) · [Rust Normal capture](target/verification/20261130-connection-control-parity/normal-geometry-global.png)

The integrated packages have compact desktop evidence for Window Geometry
validation, explicit Save, restart, Discard and keyboard focus returning
to the Connection Manager. Apple Silicon and Fedora used 125% UI font
scale. Fedora tested both X11 and native Wayland with one application
executable. Windows ARM64 used 125% Windows display scaling under a
standard account. Repeat the focused cases on the release candidate.
[Apple Silicon](PORTING-PARITY.md#december-4-apple-silicon-compact-connection-editor-geometry) · [Fedora X11 and native Wayland](PORTING-PARITY.md#december-4-fedora-arm64-compact-connection-editor-geometry) · [Windows ARM64](PORTING-PARITY.md#december-4-windows-arm64-compact-connection-editor-geometry)

An AccessKit adapter publishes named controls from the live Iced tree and
links their keyboard focus to the native accessibility focus. The tested
scope includes the Terminal Settings radio choices, the two Window Geometry
checkboxes, all four geometry spinners, the visible tabs and the footer
actions. AccessKit actions use the same draft messages and bounds as the
ordinary controls. A native child that owns input withdraws the parent's
accessible controls until it closes.
[Runtime semantics](vendor/iced-runtime/src/accessibility.rs) · [Native adapter](vendor/iced-winit/src/accessibility.rs) · [Geometry controls](src/connection_window/form/geometry.rs)

Native macOS Accessibility API checks passed in Normal at 860 × 690 and
Primer Light at 694 × 430 content pixels. Both radios report their
selection, and switching the selected radio preserves focus. The disabled
spinners report their values and become editable only after enabling
custom geometry. Width rejects 399 and follows assistive focus and
physical keyboard steps through 920, 921 and 920. The accepted values
remain staged until the accessible Save action writes 920 × 580 at
140,160 with maximize enabled.
[Normal accessibility log](target/verification/20261130-connection-control-parity/normal-ax.log) · [Primer Light accessibility log](target/verification/20261130-connection-control-parity/atlantafx-primer-light-ax.log) · [Primer Light persistence](target/verification/20261130-connection-control-parity/atlantafx-primer-light-desktop.json)

In a direct VoiceOver check on macOS, the compact Window Geometry page
announced and activated both the custom geometry and maximized checkboxes.
The original Width stepper announced 22.2 percent for 1200 pixels. macOS
now receives an exact text value alongside the numeric range and actions.
The corrected check announced 1200 at focus and 1201 after Up Arrow.
VoiceOver activated Save and reopening confirmed the width and maximized
state. The fixture profile was removed and VoiceOver returned to its prior
off state. The Windows Narrator geometry check appears below.
[Initial VoiceOver announcement](target/verification/20261130-geometry-voiceover/geometry-width-initial.png) · [Corrected announcement](target/verification/20261130-geometry-voiceover/corrected/geometry-width-initial.png) · [Native results](target/verification/20261130-geometry-voiceover/verified-native.json)

The focused Apple Silicon suites completed with 185 distinct passes and
three ignored tests. The first logging run reported one skipped line that
could not be safely masked. The case passed three isolated repeats and the
full logging-suite repeat. Formatting and strict application Clippy passed.
[Test summary](target/verification/20261130-geometry-voiceover/test-summary.json) · [Initial logging failure](target/verification/20261130-geometry-voiceover/macos-logging.log) · [Strict Clippy](target/verification/20261130-geometry-voiceover/clippy.log)

The verified Windows ARM64 portable build ran on the interactive Windows
desktop with a private application profile. In the 720 × 500 Connection
Editor, Windows UI Automation reported Width as a disabled spinner before
custom geometry was enabled. The enabled range was 400 through 4000. The
automation set Width to 1201 and enabled maximization. It expanded the AI
profile combo box, selected the second fixture profile and toggled the skill
checkbox after filtering. Save persisted those values with an empty approval
store. After restarting the portable application, the editor showed the
same profile, skill and geometry. Discarding a draft width of 1300 left the
saved file byte-for-byte identical. The Connection Manager toolbar opened
the editor. Both test processes exited and the task, extracted application
and fixture data were removed.
[Windows desktop results](target/verification/20261130-windows-desktop-uia/verified-uia.json) · [Geometry screenshot](target/verification/20261130-windows-desktop-uia/geometry.png) · [AI menu accessibility tree](target/verification/20261130-windows-desktop-uia/ai-open-profile-tree.json)

Direct Windows Narrator acceptance also passed for Window Geometry in the
720 × 500 Connection Editor on Windows ARM64 build 26300. The test used
the checksum-verified portable ZIP from the layout and focus run. The
speech recap recorded the custom-geometry checkbox, Width as a spin button
at 1200 with its 400–4000 range, the maximized checkbox and Save. Narrator's
primary action changed both checkboxes and activated Save. Keyboard input
set Width to 1201. The saved fixture had maximization enabled and zero SSH
approvals. Reopening verified both values. The harness stopped its own
processes after it could not foreground the workspace for its final quit
sequence. Windows Narrator returned to its initial inactive state.
[Narrator speech recap](target/verification/20261130-windows-arm64-narrator/narrator-speech-recap.png) · [Stored geometry and trial details](target/verification/20261130-windows-arm64-narrator/second-result.json) · [Reopened geometry](target/verification/20261130-windows-arm64-narrator/geometry-reopened.json) · [Process cleanup](target/verification/20261130-windows-arm64-narrator/second-process-cleanup.json)

On the same package, Narrator opened the AI profile combo box and selected
the second fixture profile. After the test filtered the skill list, Narrator
announced the remaining skill as unchecked, checked it with its primary
action and activated Save. The speech recap identifies the selected profile,
skill and Save control. Reopening confirmed profile ID 9 and skill ID 618
with zero approvals. UI Automation set the starting focus and filter. The
test stopped its own Narrator instance and workspace, removed the private
profiles and extracted package, and unregistered the scheduled task.
[AI speech recap](target/verification/20261130-windows-arm64-narrator/narrator-ai-speech-recap.png) · [AI test result](target/verification/20261130-windows-arm64-narrator/ai-result.json) · [Run cleanup](target/verification/20261130-windows-arm64-narrator/cleanup.json)

The Connection Manager now exposes the search, result rows, toolbar, scope
filters and footer actions to native assistive technology. Result nodes keep
their identities across filtering. Focus reveals the result in the scroll
area and follows the same navigation state as the keyboard. Selection uses
the ordinary result handler. Browse actions report their disabled state
while an inline review is active.
[Manager navigation](src/connection_window/navigation.rs) · [Native result controls](src/connection_window/navigation/accessibility.rs)

On the 1050 × 565 macOS Connection Manager, native focus scrolled to the
last of 23 fixture connections while keeping the first selected. The native
search narrowed the list to one connection. Selecting that row enabled Edit
and opened its saved name and host. The editor owned its input. Discard and
Cancel preserved the original profile file byte for byte, and the native
New action opened a blank draft. The temporary profile was removed.
[Native results](target/verification/20261130-connection-manager-accessibility/verified-native.json) · [Last row revealed](target/verification/20261130-connection-manager-accessibility/manager-last-row.png)

Apple Silicon passed 137 Connection Editor and Manager tests and 14 workspace
ownership tests, with one ignored. The new regression exercises search,
focus without selection, stale actions on filtered rows and disabled parent
actions after opening the editor. Formatting and strict application Clippy
for all targets passed.
[Connection tests](target/verification/20261130-connection-manager-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-connection-manager-accessibility/macos-ownership.log) · [Clippy](target/verification/20261130-connection-manager-accessibility/clippy.log)

The matching native Windows ARM64 development build passed the Connection
Manager workflow through UI Automation on the interactive desktop. The
focused last result was visible at the bottom of the list while the first
result still owned the inspector. Search and SelectionItem chose the last
connection, and Invoke on Edit opened its saved name and host. The native
New action opened a blank draft. Discard and Cancel preserved the store
byte for byte. Windows reported the last result as on-screen before the
focus request, so the receipt records the indicator separately from the
observed layout. The development build, test tasks and fixture were removed.
[Windows result](target/verification/20261130-connection-manager-windows/verified-uia.json) · [Focused row](target/verification/20261130-connection-manager-windows/manager-focused.png) · [Build record](target/verification/20261130-connection-manager-windows/build-result.json)

The locked AccessKit Windows adapter omitted the UI Automation `IsOffscreen`
property. The local adapter now reports explicit empty bounds as off-screen.
Iced keeps fully clipped result nodes in the tree with empty bounds, while
visible portions keep their clipped geometry. The result identity and its
focus and scroll actions survive the change in visibility. The vendored
adapter uses the same upstream version and includes its license notices.
[Viewport snapshot](vendor/iced-runtime/src/accessibility.rs) · [Windows adapter](vendor/accesskit-windows/src/node.rs)

The native Windows ARM64 check reported the last row as off-screen with an
empty rectangle before focus. Focusing it made the last row visible and the
first row off-screen. `ScrollItem` returned the first row to view and restored
the last row's off-screen state. Focus preserved the existing selection.
Filtering, selecting and opening the last connection still worked. The
Windows ZIP fixture also verified all three adapter notices byte for byte.
[Windows verification](target/verification/20261130-uia-offscreen/verified-uia.json) · [Before focus](target/verification/20261130-uia-offscreen/manager-before-focus.png) · [After focus](target/verification/20261130-uia-offscreen/manager-focused.png) · [Packaging test](target/verification/20261130-uia-offscreen/packaging-fixture.log)

Apple Silicon passed 172 Connection Editor, Manager, Quick Connect and
ownership tests, with two ignored. The viewport test checks the same node
before and after reveal. The password test checks explicit empty bounds
before reveal and continues to verify that the native tree hides the secret.
Formatting and strict application Clippy passed.
[Connection tests](target/verification/20261130-uia-offscreen/macos-focused.log) · [Ownership tests](target/verification/20261130-uia-offscreen/macos-ownership.log) · [Quick Connect tests](target/verification/20261130-uia-offscreen/macos-quick-connect.log) · [Clippy](target/verification/20261130-uia-offscreen/clippy.log)

Apple Silicon passed 142 selected tests with one opt-in test ignored.
Formatting and strict application Clippy for all targets passed. The exact
source snapshot also passed native Windows ARM64 `cargo check --locked -p
kortty --all-targets`. The check compiled the application and test targets.
[Verification record](target/verification/20261130-connection-control-parity/verified-results.json) · [macOS test log](target/verification/20261130-connection-control-parity/macos-focused.log) · [Windows ARM64 compiler log](target/verification/20261130-connection-control-parity/windows-arm64-final.log)

The SSH editor now publishes the connection name, target and jump host
addresses, usernames and bounded ports, plus the target authentication
choices, private-key path and Browse action, and keyboard-interactive
checkboxes. Native actions stage the same edits as the keyboard and mouse.
Password and passphrase fields publish a secure input role and keyboard focus
without publishing a credential value.

The macOS Accessibility API check used the Normal design at 862 × 722 and
694 × 462 window pixels. It set the target fields, rejected port 65536,
selected SSH key authentication, and exposed the enabled key-file controls.
The disabled jump host rejected an edit. After enabling it, a physical Up key
advanced its native-focused port from 2200 to 2201. Disabling and re-enabling
preserved the staged values. Physical input appeared masked in the password
field and its native value stayed empty. Explicit native Save persisted the
profile, and reopening showed the same target and jump identities with no
credentials or execution approvals created.
[Native verification](target/verification/20261130-connection-login-accessibility/verified-native.json) · [Password mask](target/verification/20261130-connection-login-accessibility/password-mask.png) · [Reopened jump host](target/verification/20261130-connection-login-accessibility/reopened-jump.png)

On Apple Silicon, 129 Connection Editor and Connection Manager tests passed
and one opt-in test was ignored. The new regression exercises draft actions,
disabled controls, focus and the exclusion of credential values from the
widget tree. Formatting and strict application Clippy for all targets passed.
[Source and cleanup record](target/verification/20261130-connection-login-accessibility/source.json) · [Tests](target/verification/20261130-connection-login-accessibility/macos-focused.log) · [Clippy](target/verification/20261130-connection-login-accessibility/clippy.log)

The next macOS check verified automatic scrolling after a native focus
request. The application uses the same scoped reveal operation as physical
Tab navigation. In the Normal design at 860 × 722 and 694 × 462 window
pixels, the Accessibility API focused the password field below the viewport
and immediately returned its visible frame. A disabled passphrase request
and focus on the footer preserved the scroll position. Focusing Host
revealed the upper field again. Physical input reached the focused password
field and stayed masked on screen and absent from the native value. The
draft was discarded.
[Native verification](target/verification/20261130-accessible-focus-reveal/verified-native.json) · [Compact before focus](target/verification/20261130-accessible-focus-reveal/compact-before.png) · [Compact after focus and typing](target/verification/20261130-accessible-focus-reveal/compact-typed.png)

The focused macOS suite passed 129 tests with one opt-in test ignored. The
native focus regression checks viewport movement, visible bounds, focus on
the footer and the disabled field, and draft isolation. Formatting and
strict application Clippy for all targets passed.
[Tests](target/verification/20261130-accessible-focus-reveal/macos-focused.log) · [Clippy](target/verification/20261130-accessible-focus-reveal/clippy.log) · [Source and cleanup record](target/verification/20261130-accessible-focus-reveal/source.json)

The editor now exposes protocol, terminal emulation, character encoding and
the SSH credential selectors as native pop-up buttons. Open menus publish
their options individually. Empty lists report their placeholder and disabled
state. When an open credential list changes, the editor closes it and drops
the option identities from that menu, including when a new credential reuses
an old display name.
[Editor controls](src/connection_window/form.rs) · [Pop-up implementation](vendor/iced-widget/src/pick_list.rs)

The macOS Accessibility API exercised the Normal design at 860 × 722 and
694 × 462 window pixels. Switching to Local shell disabled the three target
credential selectors. Switching back to SSH preserved the staged host.
Native menu actions selected DEC VT220 and Windows-1252. Escape closed the
target credential menu. In the compact editor, the jump server authentication
list switched to registered key and vault password. Both empty credential
lists reported disabled and stayed closed. A second desktop check unlocked a
temporary vault and selected a target password, a target key passphrase and
a jump server password by reference. The native trees exposed the labels and
kept the secret values private. Both drafts were discarded and both private
profiles were removed.
[Native results](target/verification/20261130-connection-picker-accessibility/verified-native.json) · [Compact Jump Server menu](target/verification/20261130-connection-picker-accessibility/compact-jump-menu.png) · [Populated vault results](target/verification/20261130-connection-picker-accessibility/populated-vault/verified-native.json) · [Source and cleanup record](target/verification/20261130-connection-picker-accessibility/source.json)

On Apple Silicon, 132 Connection Editor and Connection Manager tests passed,
along with 14 workspace ownership tests. One opt-in test was ignored. The
credential regression replaces an option with a different reference that has
the same label. The old native action cannot select the replacement, and a
new menu action selects the intended reference. Formatting and strict
application Clippy for all targets passed.
[Focused tests](target/verification/20261130-connection-picker-accessibility/macos-focused-final.log) · [Ownership tests](target/verification/20261130-connection-picker-accessibility/macos-ownership.log) · [Clippy](target/verification/20261130-connection-picker-accessibility/clippy.log)

The temporary SSH key section now exposes its status, lifetime in minutes,
automatic selection, Paste, Remove and Open Credential Vault actions. These
controls use the existing draft actions and report the same availability as
the ordinary form. A disabled imported Jump Server lifetime remains readable.
The native tree contains the status message and lifetime.
[Authentication controls](src/connection_window/form/authentication.rs)

In the 694 × 462 macOS editor, Normal and Primer Light both exposed the
saved 60-minute lifetime while the vault was locked and refused edits.
The native Vault action opened the private test vault. After it was
unlocked, the editor reported that the saved key was available and kept
its lifetime read-only. Native Remove staged the removal. Native focus
revealed the lifetime field and set it to 75 minutes. A separate Normal
run verified that 0 and 1441 minutes disabled Save. Restoring 75 minutes
enabled it again. Activating automatic selection changed only the draft.
Discard preserved the store byte for byte, and reopening showed the
original saved reference and lifetime. The private profiles were removed.
[Normal verification](target/verification/20261130-editor-temporary-key-accessibility/desktop-vault/verified-native.json) · [Lifetime bounds](target/verification/20261130-editor-temporary-key-accessibility/desktop-lifetime-bounds/verified-native.json) · [Primer Light verification](target/verification/20261130-editor-temporary-key-accessibility/desktop-primer-light/verified-native.json) · [Revealed lifetime field](target/verification/20261130-editor-temporary-key-accessibility/desktop-primer-light/lifetime-focused.png) · [Desktop cleanup](target/verification/20261130-editor-temporary-key-accessibility/desktop-cleanup.json)

In the 694 × 462 editor on macOS 27.2.1, VoiceOver reached the locked
lifetime by navigating to the previous item in Normal and Primer Light.
It announced 60 minutes as dimmed edit text and reported that the automatic
selection, Remove and Paste controls offered no action while the vault
was locked. The combined Primer Light run navigated forward to the Vault
button and activated it. Both designs passed VoiceOver activation of the
Vault, Remove, automatic selection and Discard draft. VoiceOver announced
the editable lifetime and keyboard input set it to 75 minutes. Reopening
showed the original 60-minute value and saved key association. The stored
file remained byte-identical. The caption panel recorded the announcements,
and VoiceOver returned to its previous inactive state.
[Locked lifetime announcement](target/verification/20261130-temporary-key-voiceover/normal-locked-navigation/locked-previous-4.png) · [Normal action results](target/verification/20261130-temporary-key-voiceover/normal-cleared-flags/verified-native.json) · [Primer Light captions](target/verification/20261130-temporary-key-voiceover/primer-light-combined/captions.json) · [VoiceOver verification and cleanup](target/verification/20261130-temporary-key-voiceover/verified-voiceover.json) · [Apple caption panel documentation](https://support.apple.com/guide/voiceover/use-the-braille-and-caption-panel-unac078/mac)

The unlocked-vault trial used an isolated internal clipboard and generated
OpenSSH Ed25519 keys. In the compact Normal and Primer Light editor,
VoiceOver activated Paste and Save. Pasting and discarding left both
the profile file and encrypted vault byte-identical. In Primer Light,
VoiceOver also read the staged-key confirmation. The baseline displayed
the invalid-key Save rejection in the footer and omitted it from the native
accessibility tree. The editor now publishes its notices as polite live
text. Both designs announced the rejection automatically and preserved
both files on the rejected Save.

Saving the valid replacement persisted 75 minutes, automatic selection
and the new vault reference. The reopened editor showed those values.
An independent check after the application exited decrypted the test vault,
matched the generated key byte for byte, verified the host, port and user
binding, and confirmed removal of the unreferenced original key. The native
tree and persisted files excluded the plaintext key, and the system
clipboard change count and empty approval store stayed unchanged.
[Baseline rejection](target/verification/20261130-temporary-key-voiceover-paste/baseline.json) · [Native announcement](target/verification/20261130-temporary-key-voiceover-paste/normal-patched/invalid-save-spoken-after-action.png) · [Staged-key confirmation](target/verification/20261130-temporary-key-voiceover-paste/primer-light-patched/paste-confirmation-previous-2.png) · [Paste and vault verification](target/verification/20261130-temporary-key-voiceover-paste/verified-voiceover-paste.json)

In the 694 × 462 Normal editor on Windows ARM64, UI Automation exposed the
locked 60-minute lifetime as a disabled field and reported Paste, Remove and
automatic selection as unavailable. Narrator opened the test vault and
activated Paste, Discard draft, automatic selection and Save. Its speech
recap showed the invalid-key rejection before the driver navigated to the
error. The rejected Save and discarded valid draft preserved the connection
file and encrypted vault byte for byte.

Reopening after the successful Save showed the new 75-minute lifetime
and automatic selection. An independent check of the encrypted vault
matched the replacement key byte for byte, confirmed the host, port and
account binding, and verified removal of the original reference. The
plaintext key stayed out of the native tree and the connection file.
The private SSH terminal supplied disposable data to the internal
clipboard while the Windows clipboard sequence number stayed the same.
Both desktops removed their test files and processes.
[Native desktop and vault results](target/verification/20261130-windows-temporary-key-narrator/verified-desktop.json) · [Narrator speech recap](target/verification/20261130-windows-temporary-key-narrator/invalid-save-speech.png) · [ARM64 build](target/verification/20261130-windows-temporary-key-narrator/windows-result.json) · [Windows cleanup](target/verification/20261130-windows-temporary-key-narrator/windows-cleanup.json) · [macOS fixture cleanup](target/verification/20261130-windows-temporary-key-narrator/macos-peer-cleanup.json)

The Windows ARM64 repeat in the 694 × 462 Primer Light editor also passed.
UI Automation exposed the disabled 60-minute field and the unavailable
draft actions while the vault was locked. Narrator opened the vault and
activated the draft actions. The speech recap recorded the automatic
invalid-key rejection. The rejected Save and discarded valid draft
preserved both files byte for byte. The successful Save and reopen retained
the 75-minute lifetime and automatic selection. The offline vault check
confirmed the exact replacement bytes, the host, port and account binding,
and removal of the prior reference. The system clipboard was unchanged.
The test profiles and processes were removed.
[Primer Light verification](target/verification/20261130-windows-temporary-key-narrator-primer-light/verified-desktop.json) · [Automatic rejection in Narrator](target/verification/20261130-windows-temporary-key-narrator-primer-light/invalid-save-speech.png) · [Native build](target/verification/20261130-windows-temporary-key-narrator-primer-light/windows-result.json)

Apple Silicon passed 143 focused Connection Editor and Manager tests, with one
opt-in test ignored. The temporary-key regression verifies locked, unlocked,
saved, replacement and policy-disabled states. It checks that the native
tree excludes the pending key bytes and the credential reference. The editor
notice regression checks the text and polite announcement priority.
Formatting and strict application Clippy for all targets passed.
[Focused tests](target/verification/20261130-temporary-key-voiceover-paste/macos-focused.log) · [Clippy](target/verification/20261130-temporary-key-voiceover-paste/macos-clippy.log) · [Source and executable hashes](target/verification/20261130-temporary-key-voiceover-paste/source.json)

The Connection Editor also exposes the Folder pop-up, Tag field, SSH timeout
and attempt spinners, keepalive mode and interval. Native actions use the
existing draft validation. Timeout and attempt spinners retain their staged
values and reject native edits while a non-SSH protocol is selected.
[Folder and Tag controls](src/connection_window/form.rs) · [SSH startup controls](src/ssh_dialog.rs)

In the 694 × 462 macOS editor, native actions selected a nested folder, set the
tag and revealed the timeout field. A request for 301 seconds kept the previous
value. A physical Up key then stepped the focused field from 28 to 29 seconds.
The attempt count reached five. After switching to Local shell and back, the
SSH draft retained those values and the enabled 75-second keepalive interval.
The test profile remained unchanged until explicit Save. Reopening showed the
same settings and no execution approvals were saved. The test application
exited normally and its temporary profile was removed.
[Native results](target/verification/20261130-connection-identity-startup-accessibility/verified-native.json) · [Focused timeout in the compact editor](target/verification/20261130-connection-identity-startup-accessibility/compact-timeout-focus.png) · [Source record](target/verification/20261130-connection-identity-startup-accessibility/source.json)

Apple Silicon passed 132 Connection Editor and Manager tests, 14 workspace
ownership tests and 21 SSH dialog tests. One opt-in test was ignored.
Formatting and strict application Clippy for all targets passed.
[Connection tests](target/verification/20261130-connection-identity-startup-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-connection-identity-startup-accessibility/macos-ownership.log) · [SSH dialog tests](target/verification/20261130-connection-identity-startup-accessibility/macos-ssh-dialog.log) · [Clippy](target/verification/20261130-connection-identity-startup-accessibility/clippy.log)

The Connection Editor OS symbol picker exposes the current value and an open
list of built-in and available custom symbols. Keyboard and native actions
share the highlighted option. Focus scrolls through the nested editor and
symbol list. Escape closes the list and returns focus to its trigger. Each
opening uses new accessibility option IDs. The editor closes the list when
the catalog changes, invalidating its pending option actions.
[OS symbol picker](src/connection_window/os_badge.rs) · [Accessible widget wrapper](vendor/iced-runtime/src/accessibility.rs)

The macOS Accessibility API reported 26 options in the 694 × 462 editor with
fresh profile settings. The fixture included an available custom image and
a catalog entry whose image was missing. Arrow Down moved focus to Windows XP while No
symbol remained selected. Escape left the editor open. A native focus request
revealed the custom option at the end of the nested lists. Selecting it only
changed the draft. Save persisted its exact reference and reopening selected
the same option. Clearing with Home and Enter and discarding the draft kept
the saved symbol. In a second 694 × 462 run with Primer Light, End revealed
the final custom symbol and Home, Arrow Down and Enter staged Windows XP.
Both private test profiles were removed.
[Native results](target/verification/20261130-os-symbol-accessibility/verified-native.json) · [Compact focused custom option](target/verification/20261130-os-symbol-accessibility/compact-custom-focus.png) · [Primer Light results](target/verification/20261130-os-symbol-accessibility/primer-light/verified-native.json) · [Primer Light compact capture](target/verification/20261130-os-symbol-accessibility/primer-light/compact-end.png) · [Source record](target/verification/20261130-os-symbol-accessibility/source.json)

On Apple Silicon, 133 Connection Editor and Manager tests passed along with
14 workspace ownership tests. One opt-in test was ignored. The picker
regression verifies keyboard focus, nested options and rejected actions from
closed or replaced lists. Formatting and strict application Clippy for all
targets passed.
[Connection tests](target/verification/20261130-os-symbol-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-os-symbol-accessibility/macos-ownership.log) · [Clippy](target/verification/20261130-os-symbol-accessibility/clippy.log)

The Connection Editor exposes the Local Shell picker, program, arguments,
working directory and shell integration. Adding an argument focuses its
field. Removing an argument focuses the surviving field and preserves its
identity. The Serial controls publish the typed device, detected ports and
refresh action, baud rate, frame, flow control, line ending and line options.
The inactive protocol's controls report disabled and retain their values.
[Local Shell controls](src/connection_window/local.rs) · [Serial controls](src/serial_dialog.rs)

In a 694 × 462 macOS editor, native actions staged `/bin/zsh --login`, a
private starting directory and shell integration. Refresh populated the
detected-port menu. A synthetic device path saved with 115200 baud, seven
data bits, even parity, two stop bits, RTS/CTS, CR LF and local echo. Selecting
RTS/CTS disabled the manual RTS action. Switching protocols preserved both
drafts. Explicit Save persisted one active Serial profile and the retained
Local Shell configuration with the same ID. Reopening verified both. The
test left the serial transport unopened and removed its temporary profile.
[Native results](target/verification/20261130-local-serial-accessibility/verified-native.json) · [Local Shell capture](target/verification/20261130-local-serial-accessibility/compact-local.png) · [Serial capture](target/verification/20261130-local-serial-accessibility/compact-serial.png) · [Source record](target/verification/20261130-local-serial-accessibility/source.json)

Quick Connect uses the same Serial fields. A separate macOS run selected Serial
by keyboard, edited the device and baud through native actions, and verified
that DSR/DTR disables manual DTR while leaving RTS available. Escape cancelled
the connection without saving a profile. The temporary profile was removed.
[Quick Connect results](target/verification/20261130-local-serial-accessibility/quick-connect/verified-native.json)

Apple Silicon passed 134 Connection Editor and Manager tests, 14 workspace
ownership tests, one Serial Dialog test and 21 Quick Connect tests. Two opt-in
tests were ignored. The new regression checks inactive controls, stable
argument identity after removal and flow control ownership of RTS.
Formatting and strict application Clippy for all targets passed.
[Connection tests](target/verification/20261130-local-serial-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-local-serial-accessibility/macos-ownership.log) · [Serial tests](target/verification/20261130-local-serial-accessibility/macos-serial-dialog.log) · [Quick Connect tests](target/verification/20261130-local-serial-accessibility/macos-quick-connect.log) · [Clippy](target/verification/20261130-local-serial-accessibility/clippy.log)

Terminal Logging exposes the logging switch, directory and Browse action,
format, size and retention bounds, username and directory options, rotation
and compression. The native tree includes the changing filename preview and
the Java import review and actions. Policy-controlled values report their
effective settings and unavailable controls retain their draft values.
[Logging controls](src/terminal_logging/editor.rs)

The 694 × 462 macOS editor adopted a suggested directory and 75 MiB limit
without enabling logging. After enabling it explicitly, the native folder
chooser restored focus to Browse on cancellation and on selection. The
filename preview tracked compressed JSON, 1001 MiB was rejected and zero
retention was accepted. Disabling and re-enabling restored the staged values.
Save persisted the selected directory, JSON, 76 MiB, 42 days, username and
relative directory, with rotation and compression disabled. Reopening showed
the same values. No session was launched and the private profile was removed.
[Native results](target/verification/20261130-terminal-logging-accessibility/verified-native.json) · [Compact editor](target/verification/20261130-terminal-logging-accessibility/compact-logging.png) · [Source record](target/verification/20261130-terminal-logging-accessibility/source.json)

Quick Connect uses the same controls for the compact Logging section. The
macOS check enabled logging through its native checkbox, cancelled Browse and
verified that focus returned to the Browse button. Cancelling Quick Connect
preserved the fixture store byte for byte.
[Quick Connect results](target/verification/20261130-terminal-logging-accessibility/quick-connect/verified-native.json)

The Apple Silicon Logging, Connection Editor and Quick Connect suites passed
183 tests, with four ignored. The logging regression also checks managed
values and the unavailable state used by incognito profiles. Formatting and
strict application Clippy for all targets passed.
[Test summary](target/verification/20261130-terminal-logging-accessibility/test-summary.json) · [Logging tests](target/verification/20261130-terminal-logging-accessibility/macos-focused.log) · [Connection tests](target/verification/20261130-terminal-logging-accessibility/macos-connection-editor.log) · [Quick Connect tests](target/verification/20261130-terminal-logging-accessibility/macos-quick-connect.log) · [Clippy](target/verification/20261130-terminal-logging-accessibility/clippy.log)

Quick Connect now exposes both tabs, saved-connection search and choices,
the protocol and emulation menus, identity and SSH authentication fields,
group and recent-connection rows, section toggles, and footer actions.
Native focus reveals an offscreen field within the current form. In the
720 × 450 macOS window, the Accessibility API narrowed the picker to one
saved route, staged that route, incremented the port and revealed a masked
password field with an empty native value. Local Shell disabled the SSH
fields, and returning to SSH preserved the host and port. Native group
selection enabled Open Group. Cancel left the saved connection file
byte-identical.
[Native Quick Connect results](target/verification/20261130-quick-connect-accessibility/verified-native.json) · [View](src/workspace/quick_connect/view.rs) · [SSH controls](src/ssh_dialog/quick_connect.rs)

The Apple Silicon Quick Connect, SSH Dialog and Connection Editor suites
passed 180 tests, with two ignored. The new widget regression verifies
protocol-dependent enabled state and confirms that the password node offers
focus without exposing a value or a direct value-setting action. Formatting
and strict application Clippy passed.
[Quick Connect tests](target/verification/20261130-quick-connect-accessibility/macos-focused.log) · [SSH tests](target/verification/20261130-quick-connect-accessibility/macos-ssh-dialog.log) · [Connection Editor tests](target/verification/20261130-quick-connect-accessibility/macos-connection-window.log) · [Clippy](target/verification/20261130-quick-connect-accessibility/clippy.log)

The Windows ARM64 portable snapshot exposed the selected state on a button
role that offered neither Invoke nor SelectionItem. Quick Connect now
publishes its group rows as choices in a connection group list. The new
widget regression verifies list membership, stable row identity, selection
state and the Open Group footer. Native Windows UI Automation and macOS
Accessibility both verified that focusing a row leaves it unselected and
that an explicit native selection enables the footer. Cancel preserved
the saved connection file byte for byte on both desktops.
[Original Windows failure](target/verification/20261130-quick-connect-windows-uia/desktop-result.json) · [Windows group tree](target/verification/20261130-quick-connect-windows-uia/patched/selected-group-tree.json) · [macOS native result](target/verification/20261130-quick-connect-windows-uia/patched/verified-macos.json)

The patched native ARM64 development build also passed the compact 736 × 489
window check for saved-route filtering and selection, native port editing,
offscreen password focus, draft naming and SSH-to-Local-Shell state changes.
The secure password field reported neither a UI Automation Value pattern nor
a Text pattern after keyboard input. The Apple Silicon Quick Connect, SSH
Dialog and Connection Editor suites passed 181 tests, with two ignored.
Formatting and strict application Clippy passed.
[Windows desktop result](target/verification/20261130-quick-connect-windows-uia/patched/desktop-result.json) · [Windows build record](target/verification/20261130-quick-connect-windows-uia/patched/build-result.json) · [Windows password focus](target/verification/20261130-quick-connect-windows-uia/patched/password-focus.png) · [Mac Quick Connect tests](target/verification/20261130-quick-connect-windows-uia/patched/macos-tests.log) · [Clippy](target/verification/20261130-quick-connect-windows-uia/patched/macos-clippy.log)

The Journal page exposes the capture and summary switches, summary interval,
part size and rotation count. Its native tree includes the policy explanations
and the capture notes. The effective journal switch is off when policy denies
journaling. Required capture and disabled AI summaries report their locked
states, and the rotation control exposes the policy's active maximum.
[Journal controls](src/connection_window/journal_settings.rs)

In the 694 × 462 macOS editor, the recording switch enabled the capture
options. Turning off summaries locked the interval. A physical Up key moved
the focused interval from 16 to 17 minutes. Native requests for 1001 MiB and
501 parts left the staged values at 64 MiB and 29 parts. Disabling and
re-enabling journaling preserved the draft values. Save persisted the settings,
and reopening and discarding a second change preserved the saved profile. The
approval store stayed empty. In Primer Light, Tab skipped the inactive options
and the disabled summary interval. Physical arrow keys changed the part size
to 26 MiB and the rotation count to 19. Both temporary profiles were removed.
[Native results](target/verification/20261130-journal-settings-accessibility/verified-native.json) · [Compact editor](target/verification/20261130-journal-settings-accessibility/compact-journal.png) · [Source record](target/verification/20261130-journal-settings-accessibility/source.json)
[Primer Light results](target/verification/20261130-journal-settings-accessibility/primer-light/verified-native.json) · [Primer Light compact editor](target/verification/20261130-journal-settings-accessibility/primer-light/compact-disabled-interval.png)

The Apple Silicon checks passed 135 Connection Editor and Manager tests, 14
workspace ownership tests and two journal configuration tests. One test was
ignored. A managed-policy fixture locked the required capture switch and the
summary controls, exposed a 30-part cap, rejected 31 and accepted a decrease
to 29. The deny policy locked capture and preserved the stored draft.
Formatting and strict application Clippy for all targets passed.
[Connection tests](target/verification/20261130-journal-settings-accessibility/macos-focused.log) · [Ownership tests](target/verification/20261130-journal-settings-accessibility/macos-ownership.log) · [Journal configuration tests](target/verification/20261130-journal-settings-accessibility/macos-journal-config.log) · [Clippy](target/verification/20261130-journal-settings-accessibility/clippy.log)

The AI tab exposes the profile and design menus, the agent execution switch,
connection memory, the imported Java profile actions, and the skill search and
assignments. The design reports its current choice while agent execution is
disabled. The skill list keeps each row's accessibility identity across
filtering. Native focus reveals its row in both scroll areas and links it to
the keyboard selection. The editor exposes an empty result as text.
[AI tab](src/connection_window/terminal_overrides.rs) · [Skill controls](src/connection_window/terminal_overrides/skills.rs)

The first macOS run found a widget-state panic when the search went from a
populated list to zero rows. The keyed column now checks the child widget type
before reusing its state. The regression exercises both directions of the
empty-result transition through the same widget cache and checks stale row
actions.
[Initial failure](target/verification/20261130-connection-ai-accessibility/native-crash.log) · [Widget-state fix](vendor/iced-widget/src/keyed/column.rs)

In the 694 × 462 macOS editor, the native menus selected the fixture chat
profile and Floating design. Disabling agent execution locked the design and
kept the chat profile active. Native focus revealed the eighteenth skill, and
physical Space and a native click assigned two distinct skills. The corrected
search recovered from zero matches. Explicit Save persisted both assignments
and reopening showed them. Connection memory became available after Save, and
its window opened and closed from the editor. The fixture profile was removed.
[Native results](target/verification/20261130-connection-ai-accessibility/verified-native.json) · [Compact editor](target/verification/20261130-connection-ai-accessibility/compact-skill-focus.png) · [Source record](target/verification/20261130-connection-ai-accessibility/source.json)

On Apple Silicon, 136 Connection Editor and Manager tests, 14 workspace
ownership tests and 21 Quick Connect tests passed. Two tests were ignored.
Formatting and strict application Clippy for all targets passed.
[Test summary](target/verification/20261130-connection-ai-accessibility/test-summary.json) · [Clippy](target/verification/20261130-connection-ai-accessibility/clippy.log)

The native Java profile check imported an encrypted Java-format fixture from
File → Import Backup and applied it on restart. The 694 × 462 editor showed
the matched profile as a suggestion with a disabled adoption button until
the loopback endpoint was reviewed and saved in AI Manager. Space staged the
assignment, and Discard draft restored the original suggestion. Native Press
staged the same assignment again, and Save persisted it. On the second
connection, the missing profile was identified and could be dismissed with
Enter. Both saved decisions survived an application restart. The approval
store stayed empty and the loopback server received zero requests.
[Import review](target/verification/20261130-java-profile-accessibility/review-java.png) · [Pending adoption](target/verification/20261130-java-profile-accessibility/pending-adoption.png) · [Native results](target/verification/20261130-java-profile-accessibility/verified-native.json)

On macOS 27.2.1, VoiceOver announced the current value and pop-up role of
the AI profile in the 694 × 462 editor. An Accessibility API focus request
placed the cursor on the profile. VoiceOver opened its menu, Down Arrow
moved to Fixture Chat B and VoiceOver activated it. On the skill list,
VoiceOver announced the name, unchecked state and position of row 18.
After activation it announced the checked state. VoiceOver's previous-item
command moved to row 17 and the same action checked that row. VoiceOver
activated Save and reopening confirmed both assignments and the profile.
The caption panel recorded the announcements. VoiceOver was returned to
its prior off state and the temporary profile was removed.
[Profile announcement](target/verification/20261130-connection-voiceover/voiceover-profile-focus.png) · [Skill position](target/verification/20261130-connection-voiceover/previous-skill-voiceover.png) · [VoiceOver results](target/verification/20261130-connection-voiceover/verified-voiceover.json)

The compact tab overflow menu now has the native name Editor tabs and
publishes all eight tab choices. Terminal Settings publishes the keyword
highlighting, multi-line paste warning and session isolation selectors with
their current values and open choices. Each choice uses the existing draft
action. The highlighting options retain identity by their stored IDs.
[Editor tabs](src/connection_window/form/tabs.rs) · [Terminal selectors](src/connection_window/form/terminal_settings.rs)

At 694 × 462 pixels on Apple Silicon, an Accessibility API action opened
the hidden Window Geometry tab. A second selection opened Terminal Settings.
Native actions staged no keyword highlighting, Always warn about multi-line
pastes and Own process isolation. Focusing isolation revealed the control in
the scrolled view. The original store remained byte-identical until explicit
Save. Reopening at 860 × 722 showed the saved values and all eight direct
tabs. A local shell draft exposed the separate Global Settings isolation
choice. Discarding that draft preserved the saved SSH profile byte for byte.
[Compact terminal behavior](target/verification/20261130-editor-accessible-terminal-pickers/compact-isolation.png) · [Local shell isolation](target/verification/20261130-editor-accessible-terminal-pickers/local-isolation.png) · [Native verification](target/verification/20261130-editor-accessible-terminal-pickers/verified-native.json)

On Apple Silicon, 138 focused tests passed and one opt-in test was ignored.
The regression opens the menus through native widget actions, verifies the
SSH and local shell draft values, rejects actions for options from a closed
menu and checks that the saved store remains unchanged without Save.
Formatting and strict application Clippy for all targets passed.
[Focused tests](target/verification/20261130-editor-accessible-terminal-pickers/macos-focused.log) · [Clippy](target/verification/20261130-editor-accessible-terminal-pickers/clippy.log)

Terminal behavior now also exposes the tab-color, own paste pause and
incognito checkboxes, the bounded paste-delay input, the strict terminal mode
picker and the additional settings button. Assistive technology and the
keyboard use the existing draft actions and the same 10 ms paste-delay step.
The incognito control stays visible and disabled under managed policy.
[Terminal behavior controls](src/connection_window/form/terminal_settings.rs) · [Paste delay and strict mode](src/connection_window/terminal_overrides.rs)

At 694 × 462 pixels on Apple Silicon, the inherited delay was read-only at
0 ms. Enabling the override exposed a native incrementor. Native increment
advanced 120 to 130 ms. An explicit 1001 ms value left 995 ms unchanged,
and incrementing from 995 stopped at 1000. The physical Down key reached
990. Disabling the override restored 0 ms and re-enabling brought back
990 ms. Native actions opened and closed the additional settings. The
private profile remained unchanged until explicit Save. Reopening at
860 × 722 showed the saved delay, tab-color flag, strict mode and incognito.
The final build repeated the additional settings and the 990 to 1000 ms step
through native actions with the saved profile unchanged.
[Compact terminal behavior](target/verification/20261130-editor-accessible-terminal-behavior/compact-behavior.png) · [Native verification](target/verification/20261130-editor-accessible-terminal-behavior/verified-native.json) · [Final build replay](target/verification/20261130-editor-accessible-terminal-behavior/replay/verified.json)

The 163 focused Connection Editor and Terminal Logging tests passed with two
opt-in tests ignored. The widget test exercises separate expand and collapse
actions and verifies that the managed incognito control refuses focus and
activation. Formatting and strict application Clippy for all targets passed.
[Focused tests](target/verification/20261130-editor-accessible-terminal-behavior/macos-focused.log) · [Clippy](target/verification/20261130-editor-accessible-terminal-behavior/clippy.log)

The tab, text and background color selectors publish their effective value and
availability. An open palette groups named swatches and exposes selection,
Custom Color, and Inherit for text and background. Each opening creates new
swatch identities so actions from a previous palette cannot select a color.
The custom dialog exposes its HSB and RGB channels, Hex field, opacity slider,
previews, and Save, Use and Cancel actions. Invalid fields disable both apply
actions.
[Palette implementation](src/connection_window/color_picker.rs) · [Custom dialog](src/connection_window/custom_color.rs)

At 694 × 462 pixels on Apple Silicon, the disabled tab-color selector refused
to open. Once enabled, its palette exposed 127 swatches. Selecting cyan
and dismissing the reopened palette with Escape kept the draft and restored
focus to the selector. In the owned dialog the Accessibility API changed the
HSB hue, RGB red channel and opacity. Invalid Hex left Save and Use disabled.
Cancel restored the selector focus and preserved cyan. Use staged an exact
new color. Save staged a different color and added it to the draft palette.
The text selector applied a preset and returned to Inherit, and the
background selector staged a separate preset. The store remained
byte-identical until the Connection Editor's Save. Reopening at 860 × 722
confirmed the two saved overrides and the inherited text color.
[Palette](target/verification/20261130-editor-accessible-colors/palette-open.png) · [Invalid Hex](target/verification/20261130-editor-accessible-colors/custom-invalid-crop.png) · [Native verification](target/verification/20261130-editor-accessible-colors/verified-native.json)

The 164 focused Connection Manager and profile workflow tests passed, with
one opt-in test ignored. The palette regression verifies ownership of its
options and rejects an action from a previous opening. The custom dialog
regression checks mode-specific controls and invalid apply actions. Formatting
and strict application Clippy for all targets passed.
[Focused tests](target/verification/20261130-editor-accessible-colors/macos-focused.log) · [Clippy](target/verification/20261130-editor-accessible-colors/clippy.log)

The Connection Editor now exposes the theme, font, cursor shape and bold text
selectors, plus the optional start size and scrollback quantities. The cursor,
selection and all sixteen ANSI color inputs have distinct native names. Style
switches expose their effective states and a named reset when an override is
present. Inherited style fields remain read-only. Initial columns and rows
remain independently editable. Native quantity edits follow the existing
limits and can clear an optional override.
[Terminal style controls](src/connection_window/terminal_overrides/ssh_style.rs)

At 694 × 462 pixels on Apple Silicon, native actions chose Nord, Monaco,
a steady vertical cursor and bright colors for bold text. Font size rejected
200, accepted clearing and then accepted 22. Native focus revealed the ANSI
Black input. The tested cursor, selection and ANSI colors, start size,
scrollback limits and compression state all saved. Resetting command
timestamps removed its local override.
[Style inputs](target/verification/20261130-editor-accessible-style-effects/style-inputs.png)

The saved Poltergeist effect was disabled in the fixture preferences. Its name
and explanation remained available, and both speed controls refused edits.
After selecting Digital Rain, the native slider accepted 8 and rejected 11.
The exact multiplier accepted 42.5. Selecting None disabled both controls and
returning to Digital Rain restored the multiplier. An out-of-range multiplier
showed a named validation message. The store stayed byte-identical until
explicit Save. Reopening at 860 × 722 confirmed the saved effect, multiplier
and style values.
[Effect speed](target/verification/20261130-editor-accessible-style-effects/effect-speed.png) · [Native verification](target/verification/20261130-editor-accessible-style-effects/verified-native.json)

The 145 focused Connection Editor and terminal effect tests passed, with one
opt-in test ignored. The regressions cover read-only inherited style,
clearing optional numeric values and the slider and multiplier ranges when
an effect is available or disabled. Formatting and strict application Clippy
for all targets passed.
[Focused tests](target/verification/20261130-editor-accessible-style-effects/macos-focused.log) · [Clippy](target/verification/20261130-editor-accessible-style-effects/clippy.log)

At 694 × 462 pixels on Apple Silicon, VoiceOver announced the Editor tabs
popup with its current tab. Control-Option-Space opened the menu and
activated the selected Window Geometry and Terminal Settings entries after
arrow-key navigation. VoiceOver activated the tab-color checkbox and opened
its palette. The VoiceOver previous-item command moved from Custom Color to
a named swatch. VoiceOver activated the cyan swatch and the Custom Color
dialog. Web and the Hex field were announced. Typing invalid Hex disabled Use.
VoiceOver Cancel preserved cyan and returned focus to the tab-color selector.
[Editor tabs announcement](target/verification/20261130-editor-terminal-voiceover/tabs-spoken.png) · [Palette traversal](target/verification/20261130-editor-terminal-voiceover/palette-previous-control.png) · [Hex announcement](target/verification/20261130-editor-terminal-voiceover/custom-hex-spoken.png)

VoiceOver next moved from the global-style radio to the own-style radio and
activated it. VoiceOver announced font size as a stepper, and Up changed 14
to 15. VoiceOver activated Digital Rain and announced the exact speed field.
Keyboard entry set 42.5. VoiceOver enabled the paste-pause override and the
stepper accepted 10 ms. It also selected strict mode On and opened the
additional settings, where Initial columns was announced and edited to 132.
VoiceOver activated Save. The connection reopened at 860 × 722 with all six
settings intact and an empty approval store. The fixture closed normally,
VoiceOver returned to its prior inactive state and the private profile was
removed.
[Font size announcement](target/verification/20261130-editor-terminal-voiceover/font-before.png) · [Effect speed announcement](target/verification/20261130-editor-terminal-voiceover/effect-speed-spoken.png) · [Save announcement](target/verification/20261130-editor-terminal-voiceover/save-spoken.png) · [VoiceOver verification](target/verification/20261130-editor-terminal-voiceover/verified-voiceover.json)

The targeted trial used the Accessibility API for initial focus and physical
key events for VoiceOver navigation, activation and editing.

The native Windows ARM64 UI Automation trial used the extended terminal
settings snapshot in a 694 × 462 Connection Editor. It selected Window
Geometry and Terminal Settings through the overflow menu and confirmed the
read-only inherited style. It selected cyan, rejected invalid Hex and
restored focus and cyan on Cancel. Font size rejected 200, accepted clearing
and saved 22. Digital Rain accepted 8 on the slider and 42.5 in the multiplier.
Initial columns, the cursor shape and ANSI Black also persisted after Save
and reopen. The private store was byte-identical before Save and the approval
map remained empty.
[Windows diagnostic results](target/verification/20261130-windows-arm64-terminal-editor-uia/desktop-diagnostic-result.json)

The baseline showed an unnamed UI Automation text element for the disabled
saved Poltergeist notice. Its speed controls were disabled. The shared
accessibility helper now supplies static text as a value as well as a label.
The regression asserts the value of that notice and its removal when the
effect is available.
[Baseline UI Automation tree](target/verification/20261130-windows-arm64-terminal-editor-uia/failure-tree-Edit-connection.json) · [Static text helper](src/workspace/dialog_design/accessibility.rs) · [Effect tests](src/terminal_effects/editor.rs)

The checksum-verified source update passed native ARM64 formatting and build
with a limited token. The repeated desktop run found the named Poltergeist
notice, confirmed that both speed controls remained disabled and passed the
same color, focus, speed, Save and reopen checks. The Connection Manager
closed through its own UI Automation button. The harness stopped its own
workspace process after the normal exit timeout. The private profiles,
copied source, development artifacts and both tasks were removed.
[Windows source update](target/verification/20261130-windows-arm64-terminal-editor-uia/updated-source.json) · [Native build](target/verification/20261130-windows-arm64-terminal-editor-uia/build-result.json) · [Corrected UI Automation tree](target/verification/20261130-windows-arm64-terminal-editor-uia/terminal-inherited.json) · [Final desktop results](target/verification/20261130-windows-arm64-terminal-editor-uia/desktop-result.json) · [Cleanup](target/verification/20261130-windows-arm64-terminal-editor-uia/cleanup.json)

On Apple Silicon, all 148 selected Connection Editor, terminal effect and
terminal logging tests passed, with one opt-in test ignored. Formatting
passed and the development artifacts were removed.
[Connection Editor tests](target/verification/20261130-windows-arm64-terminal-editor-uia/macos-connection-tests.log) · [Terminal effect tests](target/verification/20261130-windows-arm64-terminal-editor-uia/macos-effect-tests.log) · [Terminal logging tests](target/verification/20261130-windows-arm64-terminal-editor-uia/macos-logging-tests.log)

In a fresh Windows ARM64 build of the extended settings, Narrator opened
the compact Editor tabs menu and selected Window Geometry and Terminal
Settings. Its speech recap named the saved Poltergeist effect, the disabled
speed controls and the explanatory notice. The first pass periodically
reported that the primary command was unavailable. UI Automation completed
those actions and verified the draft and its persisted values.
[Source snapshot](target/verification/20261130-windows-arm64-terminal-narrator/source.json) · [Native build](target/verification/20261130-windows-arm64-terminal-narrator/build-result.json) · [Tabs speech](target/verification/20261130-windows-arm64-terminal-narrator/narrator-tabs.png) · [Disabled effect speech](target/verification/20261130-windows-arm64-terminal-narrator/narrator-disabled-effect.png) · [Initial trial](target/verification/20261130-windows-arm64-terminal-narrator/first-desktop-result.json)

The replay used Narrator's move-to-system-focus command before each targeted
activation and captured the speech recap at the end. All 24 Narrator actions
succeeded with no substitute activation, including the cyan swatch, Web
color tab, Cancel, own-style radio, theme, font, paste pause toggle, strict
mode, effect, advanced settings and Save. The draft rejected invalid Hex,
retained cyan and restored the selector focus. Keyboard input set numeric
and ANSI values. The saved profile contained Nord, Consolas 22, 12 ms paste
pause, strict mode On, Digital Rain at 42.5, 122 initial columns, a steady
vertical cursor and ANSI Black `#111213`. The store stayed byte-identical
before Save, contained zero approvals and reopened at 860 × 722 with the
checked values. The test processes and their private data were removed.
Narrator returned to its initial inactive state.
[Replay result](target/verification/20261130-windows-arm64-terminal-narrator/desktop-result.json) · [Speech recap](target/verification/20261130-windows-arm64-terminal-narrator/narrator-keyboard-replay.png) · [Reopened terminal settings](target/verification/20261130-windows-arm64-terminal-narrator/reopened-terminal.json) · [Cleanup](target/verification/20261130-windows-arm64-terminal-narrator/cleanup.json)

The November 30 Linux cross-check passed strict workspace Clippy for all
targets on both `aarch64-unknown-linux-gnu` and `x86_64-unknown-linux-gnu`.
Both runs checked the application's Linux adapter, `accesskit_unix 0.24.1`
and the AT-SPI dependencies. The initial build stopped at OpenSSL discovery.
The passing runs used temporary archive-verified Debian trixie sysroots
containing OpenSSL 3.5.9 and target libc headers. The temporary sysroots,
Rust target components and development metadata were removed. Functional
desktop acceptance on native Wayland and X11 remains open for the current source.
[Source digests](target/verification/20261130-linux-accessibility-cross-check/source.json) · [Debian OpenSSL development package](https://packages.debian.org/trixie/libssl-dev) · [Sysroot package checksums](target/verification/20261130-linux-accessibility-cross-check/sysroots.json) · [ARM64 Clippy](target/verification/20261130-linux-accessibility-cross-check/clippy-sysroot-aarch64-unknown-linux-gnu.log) · [x86-64 Clippy](target/verification/20261130-linux-accessibility-cross-check/clippy-sysroot-x86_64-unknown-linux-gnu.log) · [Cleanup](target/verification/20261130-linux-accessibility-cross-check/cleanup.log)

#### Run, Ask and Planning on one SSH pane

**Separate approvals passed.** The November 29 native Normal window opened all
three tools from one pinned OpenSSH pane. With all three reviews open, the
fixture recorded zero probes and zero model requests. Explicit approvals
produced two SSH probes and one model request per mode. Run and Ask retained
their own answers. [Native approval checkpoints](PORTING-PARITY.md#independent-reviews-and-responses)

**Renewed approval passed.** Planning returned to review while the SSH worker
was busy and again when both model workers were occupied. Releasing either
resource left the request pending. Fresh approval dispatched it once.
Cancelling a follow-up produced no fourth model request. The separate live
SSH regression on the latest full-suite source also rejected stale shell and
model approvals. [Native worker-release checkpoints](PORTING-PARITY.md#renewed-approval-after-worker-contention) · [Latest live regression](target/verification/20261129-connection-editor-batched-focus/live-concurrent-run-ask-planning.log)

The December 4 Windows ARM64 release ZIP repeated independent reviews and
both contention cases in one SSH pane under a standard account. Planning
needed a new approval after each worker release. Run and Ask completed
separately. Planning's approved request was cancelled with its reply
pending.
[Packaged Windows approval evidence](PORTING-PARITY.md#december-4-windows-arm64-packaged-same-pane-approvals)

The Windows follow-up replayed the same packaged Planning route with
completed model replies. The question, options and report each had a
separate review. Saving and reopening preserved the report for the same
destination. Cancelling the staged options request and the separate Agent
implementation review left the model wire and saved plan unchanged.
[Packaged Windows Planning evidence](PORTING-PARITY.md#december-4-windows-arm64-packaged-planning-replies-and-follow-up)

Keep these as regression checks. The native run used a deterministic loopback
model. An earlier check also covered contention with a simulated sudo endpoint.
Configured providers and real remote sudo have separate acceptance cases.
[Earlier command and sudo check](PORTING-PARITY.md#november-26-concurrent-ssh-agent-modes-and-renewed-approvals-on-macos)

<details>
<summary>Earlier same-pane regression runs and their source revisions</summary>

The targeted live-SSH regression passed again on November 27 after the current
Swarm follow-up, modal/delayed-child quit, Quick Connect contrast, close-dialog
keyboard, native submenu routing, compact Find and hosted Editor review layout changes.
The native same-pane check was repeated on November 27 with the current
source. It again recorded exactly two approved SSH probes and three model
requests, one per mode. Planning stayed unsent after each worker release until
renewed approval; cancelling its follow-up sent no fourth request.
[Current native recheck](PORTING-PARITY.md#november-27-concurrent-ssh-agent-modes-recheck).

The same-pane regression also passed after the compact hosted Editor,
focused-document Save shortcut, asynchronous Save focus, Lua dismissal and Hub
viewport and combined model-count changes.
[Current regression log](target/verification/20261128-real-managed-embeddings-exit/ssh-concurrent-modes.log)

The native same-pane acceptance was repeated on November 28 after those changes.
Run, Ask and Planning kept independent reviews. Releasing either the SSH worker
or a model worker did not dispatch Planning; renewed approval was required.
Run completed while Ask continued, Planning then received its own questions,
and cancelling its separately reviewed follow-up sent no fourth model request.
[November 28 native acceptance](PORTING-PARITY.md#november-28-concurrent-ssh-agent-modes-and-renewed-approvals)

A further native check against the current source again passed both worker
contention paths, independent completion, and cancellation of the separately
reviewed Planning follow-up. The wire recorded exactly two SSH probes and one
model request per mode.
[Earlier requested recheck](PORTING-PARITY.md#november-28-latest-requested-same-pane-ssh-recheck)

An additional requested native replay after the installed screenshot-policy
changes again passed both contention paths, independent responses, renewed
approvals and an unsent cancelled follow-up. Eight checkpoints recorded two
SSH probes and three model requests. The separately enabled live-SSH regression
also passed, including rejection of stale approvals after worker release.
[Earlier requested native verification](PORTING-PARITY.md#november-28-renewed-requested-ssh-concurrency-verification)
The opt-in live-SSH regression passed again after the compact Journal viewport
change, with separate reviews and renewed shell/model approvals after worker
release. It passed again after the Manual Ask keyboard navigation change and
the renderer correction for reinserted recording-consent labels, and the Manual
zoom fix for a focused search field, and installed screenshot-policy admission
checks. It passed again after the Editor AI-access visibility and responsive
Find-focus correction, with unchanged SSH and approval logic.
[Current regression log](target/verification/20261128-native-sftp-editor-disconnect/ssh-concurrent-modes.log)

The opt-in live-SSH regression passed again after the fresh SSH isolation-review
correction, with separate mode approvals and rejection of stale shell/model
approvals after worker release.
[Earlier regression log](target/verification/20261128-native-ssh-isolation-keyboard/ssh-concurrent-modes.log)
It passed again after the SSH authentication/emulation/key-selector and switch
keyboard changes.
[Earlier regression log](target/verification/20261128-native-ssh-auth-keyboard/ssh-concurrent-modes.log)
It passed again after the inline SSH logging keyboard change.
[Earlier regression log](target/verification/20261128-native-ssh-logging-keyboard/ssh-concurrent-modes.log)
It passed again after the temporary-key per-login actions and retry correction.
[Earlier regression log](target/verification/20261128-native-ssh-temporary-key-actions/ssh-concurrent-modes.log)
It passed again after the idle temporary-key expiry clock correction.
[Earlier regression log](target/verification/20261128-native-temporary-key-expiry-clock/ssh-concurrent-modes.log)
It passed again after the saved-draft and jump-key preference-revocation correction.
[Earlier regression log](target/verification/20261128-native-jump-key-preference/ssh-concurrent-modes.log)
It passed again after aligning native menu enabled state with the inline connection-form guard.
[Latest regression log](target/verification/20261128-native-inline-menu-gates/ssh-concurrent-modes.log)

The native GUI sequence also passed on the November 28 menu-gate source basis with
Own process SSH isolation. Run, Ask and Planning retain independent reviews
and responses through SSH and model contention. Releasing a worker sends
nothing automatically; renewed Planning approval is required. Its separately
reviewed follow-up is cancelled without a fourth request. The successful repeat
records one authentication, one unchanged SSH worker, two probes and one model
request per mode. An earlier over-held Ask request is retained as an incomplete
timeout attempt; the identical binary passes after earlier fixture release.
[Native Own process acceptance](PORTING-PARITY.md#november-28-native-same-pane-agent-concurrency-with-own-process-isolation)

The opt-in live-SSH same-pane regression passes again after the in-flight inherited-folder
and saved-route corrections, including independent reviews and stale-approval
refusal after worker contention. The native same-pane record above retains its
original source basis.
[Preceding regression log](target/verification/20261128-ssh-inflight-folder-route-review/live-concurrent-run-ask-planning.log) · [Preceding tested source](target/verification/20261128-ssh-inflight-folder-route-review/tested-source.json)

The same-pane live-SSH regression passes again after the fresh saved global-default
correction. Independent reviews, renewed shell/model approval and stale-approval
rejection remain verified. Earlier native three-mode GUI replays retain their
recorded source scope.
[Latest regression log](target/verification/20261129-ssh-inflight-default-isolation/live-concurrent-run-ask-planning.log) · [Current tested source](target/verification/20261129-ssh-inflight-default-isolation/tested-source.json)

The requested native three-mode workflow also passed on November 29 on its
recorded source basis, including the then in-progress Logfile navigation draft.
All three hosted tools share one Own process SSH pane. One unchanged SSH worker
handles two separately approved probes; Run, Ask and Planning send exactly one
model request each. Planning remains unsent after either SSH or model worker
release until a renewed review and explicit approval. Run and Ask retain their
own answers, and cancelling the Planning follow-up sends no fourth request.
The separate live-SSH regression also rejects stale shell and model approvals.
This focused run does not replace the earlier full workspace source basis or
qualify the unfinished Logfile Manager GUI work. Windows same-pane desktop
acceptance remains open.
[November 29 requested native verification](PORTING-PARITY.md#november-29-requested-same-pane-run-ask-and-planning-verification)

The live-SSH same-pane approval regression passes again on the completed Logfile
navigation source basis together with the latest full Mac workspace suite and
strict Clippy. The earlier native three-mode GUI replay keeps its recorded source
scope. [Current regression and source basis](PORTING-PARITY.md#november-29-logfile-badges-export-and-viewer-keyboard-controls)

It also passes after the Connection Manager inline-prompt changes, including
rejection of stale shell and model approvals after worker release. The current
full workspace and strict Clippy results cover that source basis; the native
three-mode GUI replay above retains its own recorded source and environment.
[Preceding same-pane regression](target/verification/20261129-connection-manager-prompts/live-concurrent-run-ask-planning.log) · [Preceding tested source](target/verification/20261129-connection-manager-prompts/tested-source.json)
It passes again on the Tunnel Editor focus source basis, together with the full
workspace suite and strict Clippy. The earlier native GUI replay retains its own
scope. [Tunnel Editor regression](target/verification/20261129-tunnel-editor-keyboard/live-concurrent-run-ask-planning.log) · [Tunnel Editor tested source](target/verification/20261129-tunnel-editor-keyboard/tested-source.json)

</details>

#### Saved Teamwork Swarm follow-ups and app exit

This Mac reopened a saved Teamwork Swarm conversation, reviewed its current
target and bastion pins, blocked Start after the entry moved to another group,
and completed a freshly reviewed follow-up through pinned OpenSSH. The probe,
both model requests and generated command kept separate approvals. The appended
turn and shared route survived closing and reopening. Local group selection
excludes identically named shared groups.
[Saved follow-up acceptance](PORTING-PARITY.md#november-27-saved-teamwork-swarm-follow-ups)

The quit review was rendered but covered by maximized modeless Saved Chats.
The native owner now temporarily places its modeless children below the terminal
review and restores their order after an answer. On this Mac, Cmd-Q from a saved
Swarm showed the review; repeated Cmd-Q kept it visible, Cancel retained the
tools and conversation, and a fresh review followed by Continue exited normally
and reaped the private shell. A subsequent native check passed two independent
owner reviews, cancellation in the second owner and fresh approvals for both.
At 640 × 400 with AtlantaFX Primer Light, a third window opened during review
also required its own approval; all three shells stayed live until the last
approval. Subsequent native checks now cover Quick Connect and application-wide
About precedence, delayed Saved Chats mapping under the current review, and
mapping after Cancel without restarting quit. The current review also takes
priority when the late child belongs to an already approved owner. Native saved
SSH replacement after an owner's approval now also passes Normal and compact
Primer Light: the second owner's review stays intact, then the replaced first
owner requires a renewed review. Other transport and modal variants remain open.
[Reconnect during native quit review](PORTING-PARITY.md#november-27-native-ssh-reconnect-during-quit-review)
The Quick Connect label-contrast gap is corrected, with a 17-design numerical
regression and five native design checks, including compact light layouts.
[Quick Connect contrast acceptance](PORTING-PARITY.md#november-27-quick-connect-theme-contrast)
[Modal and delayed-child quit acceptance](PORTING-PARITY.md#november-27-modal-and-delayed-child-quit-ordering)
[Two- and three-owner native quit acceptance](PORTING-PARITY.md#november-27-native-multiwindow-quit-approvals)
[Native quit ordering and clean exit](PORTING-PARITY.md#november-27-native-quit-review-above-modeless-tools)

The terminal quit review now has scoped Tab/Shift-Tab navigation and explicit
Enter/Space actions. Renewed requests and other owners do not inherit approval
focus. Native Normal and compact Primer Light checks passed keyboard Cancel,
fresh approvals, two independent owner reviews and clean exit with all private
shells stopped.
[Terminal-close keyboard acceptance](PORTING-PARITY.md#november-27-terminal-close-review-keyboard-navigation)

Normal now also passes native Window, busy local Tab, busy local Pane and Close
Other Tabs cancellation followed by fresh keyboard approval. Process checks
confirm that only the approved sessions and their controlled jobs stop. Close
All Tabs passes Normal and compact Primer Light checks at its 410 × 205 minimum,
with scoped Cancel/OK navigation, retained default Enter, fresh reviews and
reopening the closed group as new sessions. Native submenus now select their
contents by branch identity; the Pane menu previously showed File Browser
actions. A macOS regression covers all eleven submenu branches independently of
catalog order.
[Native close workflows and submenu fix](PORTING-PARITY.md#november-27-close-workflows-and-native-submenu-routing)

The next unchanged-source native run now also passes Normal Close Tabs to the
Right with a busy right tab, preserving the anchor and left SSH/local tabs.
Pinned loopback OpenSSH passes idle Tab, split Pane and Window close cancellation
and fresh approval. A dirty local Editor cancels Quit without losing its draft;
explicit discard is followed by a separate terminal review. Compact Primer Light
passes SSH window cancellation, Quit cancellation and renewed explicit approval.
Hosted/remote editor guards, serial sessions, compact right-tab/editor variants
and other designs/platforms remain separate gates.
[Native OpenSSH close and Editor safeguards](PORTING-PARITY.md#november-27-native-openssh-close-and-editor-safeguards)

A real saved SSH reconnect now also passes the approval-replacement case in
Normal and compact Primer Light. The new connection is prepared before Quit;
its actual history-completion callback is held until the first owner has
approved and a second owner is under review. Releasing it replaces only the
SSH session. Approval of the second owner then returns to a fresh first-owner
review. Unfocused Enter does not approve; Cancel retains both sessions, and a
later Quit requires fresh approvals for both owners before clean exit. The
temporary timing gate and read-only observer are removed from production source.
[Native reconnect and renewed owner approval](PORTING-PARITY.md#november-27-native-ssh-reconnect-during-quit-review)

Local Editor close reviews now have scoped keyboard navigation, current-request
actions and Escape cancellation. Normal and minimum-size Primer Light native
checks pass loaded-file and untitled Save/Cancel, separate path entry and Save,
and global Quit cancellation. A controlled file conflict preserved the other
writer and the draft, reset approval focus and required a fresh Save choice.
Compact Discard skips disabled Save and leaves existing files unchanged.
The minimum-size close review now hides inactive tools and Find controls while
retaining their state. Native checks show the complete stale-outline hint and
draft, including after a real save conflict; Keep editing restores the Find query.
Compact Find/Replace now reserves room for the document and places the Find form
first in a scrollable controls area. Native minimum-size checks cover search,
replacement, scrolling and restoring the query with Command-F. Local project-hosted
Editor tabs now pass independent Save/Cancel/close, global Quit cancellation,
conflict recovery with a fresh Save choice and peer-preserving Discard in Normal
and Primer Light at the restored 800 × 600 project size. Hosted close reviews
also pass at the actual 520 × 280 main-window minimum: inactive owner chrome
and metadata are hidden, all decisions/draft/hint/error remain visible, and
Cancel restores the prior controls. Ordinary hosted editing and Find/Replace now
also pass at 520 × 280 in both designs: compact main commands and scrollable
Editor controls retain the draft, query, replacement, Save, line endings and
caret metadata. Native saves changed only the intended file; the peer tab stayed
unchanged. Larger owners retain full main chrome. Primary Save from the focused
document now also passes locally and over pinned SFTP in Normal and minimum-size
Primer Light. The separate close review ignores the shortcut. Normal additionally
passes changed-remote-file rejection, draft retention after Cancel, explicit
Discard and fresh reopening/editing before a successful Save. Remote mode and
CRLF bytes are preserved. Hosted Editor focus now survives asynchronous local and
SFTP Save completion in Normal and minimum-size Primer Light, including a rejected
remote conflict. Choosing another Editor tab during Save retains that newer focus.
Native Lua completion selection and Dismiss now return to the document in both
designs, including the minimum hosted layout. Dismiss previously lost focus.
Saving with an open Lua list now passes locally and over SFTP, including remote
conflicts. Standalone local Editors also pass Save success/conflict at 1050 × 660
Normal and 600 × 320 Primer Light; a newer focus in the main window is preserved.
Real-widget regressions cover eight dismissal and 32 Save combinations. Standalone
SFTP Editors now also pass Save with an open Lua list, focus continuation after
real Save success and conflict, peer-preserving close cancellation/discard,
newer native SFTP-browser focus and fresh remote reopening in Normal and
600 × 320 Primer Light. CRLF is explicitly selected; mode 0640 and peer bytes
are preserved. The browser remains at 1140 × 710.
[Standalone SFTP Save and focus](PORTING-PARITY.md#november-28-native-standalone-sftp-editor-save-and-focus)
Standalone SFTP Editors now also pass a disconnect completed before Save,
draft continuation, rejected Save-and-close, explicit reconnect, fresh Save
and old-worker refusal in both sizes. Hiding AI access previously dropped
document focus; retaining the zero-height child fixes that widget-tree change.
A real-widget regression also covers the current Find focus when AI access
is hidden and restored, in standalone and hosted Editors.
[Disconnect and focus correction](PORTING-PARITY.md#november-28-sftp-editor-disconnect-and-ai-access-focus)
Other tool/completion layouts, changed routes/policies, and mid-write or
uncertain remote saves stay open.
Native logical Command-Z and Shift-Command-Z after Replace All now pass in
Normal and minimum Primer Light. Event traces resolved the earlier observation:
the automation's named Z delivered logical Y on this desktop. Logical Z retained
Editor focus and performed Undo; shifted logical Z performed Redo. Production
bindings are unchanged. Other keyboard layouts remain separate native coverage.
[Editor close-review keyboard acceptance](PORTING-PARITY.md#november-27-editor-close-review-keyboard-actions)
· [Minimum review layout](PORTING-PARITY.md#november-27-editor-review-layout-at-minimum-size)
· [Compact Find/Replace](PORTING-PARITY.md#november-27-compact-editor-find-and-replace)
· [Native Undo/Redo key mapping](PORTING-PARITY.md#november-27-native-editor-undo-and-redo-key-mapping)
· [Project-hosted local Editor acceptance](PORTING-PARITY.md#november-27-project-hosted-local-editor-save-cancel-and-close)
· [Hosted minimum review acceptance](PORTING-PARITY.md#november-27-hosted-editor-close-review-at-the-main-window-minimum)
· [Hosted minimum editing and Find](PORTING-PARITY.md#november-27-hosted-editor-editing-and-find-at-the-main-window-minimum)
· [Focused Save shortcut and native SFTP Editor](PORTING-PARITY.md#november-27-editor-save-shortcut-and-native-sftp-conflict-recovery)
· [Focus across asynchronous saves](PORTING-PARITY.md#november-27-editor-focus-across-asynchronous-saves)
· [Native Lua completion and standalone Save focus](PORTING-PARITY.md#november-27-native-lua-completion-and-standalone-editor-save-focus)

#### Remaining AI Manager native cases

The first GGUF and MLX inventory search now transfers focus after its matching
read completes, without selecting a model. Newer focus, page or request intent,
cancellation and worker contention prevent stale transfers. Native compact and
normal checks passed, including registry contention and explicit retry after
release. The stable runtime review also passed at **420 × 188** after fixing
dialog geometry validation; its saved size survived restart.
[Inventory focus and runtime minimum](PORTING-PARITY.md#november-27-initial-model-inventory-focus-and-native-dialog-minimum)

Local Models Refresh and parent Local Models/Local AI Tab cycles have passed.
Selected native child forms have scoped Tab/Shift-Tab navigation, keyboard
actions and scrolling. Compact/normal GGUF/MLX Save, Cancel and restart passed.
[Child navigation and first-open search fix](PORTING-PARITY.md#november-27-native-ai-manager-child-navigation)

Knowledge-store configuration and the initial source-type step now have
scoped keyboard cycles. Native compact/normal checks verified role toggles,
backend menus, scrolling, Cancel and explicit Save/restart. Store Save changes
only the manager draft until its separate Save is approved.
[Knowledge-store keyboard acceptance](PORTING-PARITY.md#november-27-native-knowledge-store-keyboard-navigation)

The local OpenAI-compatible profile wizard passed native compact/normal
keyboard navigation, scan-result adoption, Back/Next/Cancel, explicit test and
request cancellation, Finish, separate Save and restart. A scan-state layout
change now preserves the current focus without overriding a newer focus.
[Profile wizard keyboard acceptance](PORTING-PARITY.md#november-27-native-profile-wizard-keyboard-navigation)

Runtime repair passed native compact/normal keyboard navigation, failed-import
recovery, signed Metal package selection/install and separate return to the
model. The runtime passed its version probe and restart detection. A subsequent
native check imported the same signed package and a pinned real GGUF, confirmed first
launch, performed managed-model inference and stopped both model processes. This
is a small technical fixture; model quality and performance remain unqualified.
[Runtime repair and signed Metal installation](PORTING-PARITY.md#november-27-native-runtime-repair-and-signed-metal-installation)

The configured-CLI wizard passed compact/normal native checks with a private
native test executable and the loaded-model template: separate program/list/test
approvals, renewed approval after a path change, Cancel, Finish, separate Save
and restart. Status/discovery layout changes now retain argument focus. This
fixture does not establish real CLI-vendor or provider acceptance.
[CLI wizard keyboard and approval acceptance](PORTING-PARITY.md#november-27-native-cli-profile-wizard-and-separate-approvals)

Codex CLI 0.172.0 now also passes native tests with an existing ChatGPT sign-in:
separate program approval and fixed Test, Finish, separate Save, restart, and
an explicit second Test in compact Primer Light. The preset no longer forces
the API endpoint for a ChatGPT login. The saved-profile retest now compares
matching transport identities. Older saved arguments require explicit preset
reselection and renewed program approval. This run used a signature- and
hash-verified private copy because the installed Homebrew Caskroom ancestor is
group-writable and remains refused by the existing path policy. API-key sign-in,
other CLI vendors, coding tools, quality and performance remain separate gates.
[Real Codex CLI and saved-profile retests](PORTING-PARITY.md#november-28-real-codex-cli-and-saved-profile-retests)

The managed GGUF wizard passed compact/normal native model selection, Back,
Cancel, an explicit real-model test, Finish, separate Save and restart. The
signed Metal runtime now has a successful native first-launch receipt. A
synthetic 270% RAM warning first passed explicit Cancel without starting a model.
[Managed wizard and real Metal acceptance](PORTING-PARITY.md#november-27-managed-gguf-wizard-and-real-metal-first-launch)

The managed MLX wizard now also has native acceptance on this Mac with the signed
MLX 0.31.3 runtime and a pinned Qwen3-0.6B-4bit model. Compact selection, Back and
Cancel start nothing. Normal Test performs real inference; Finish changes only
the draft until separate Save. Compact restart retains the MLX binding and None
reasoning setting; an explicitly requested second test and Stop pass. The shared
inventory footer now counts the combined GGUF and MLX rows after refresh, including
cached MLX rows retained through a reported read failure. Native Normal and
minimum-size Light checks cover counts 0, 1, 4, 5 with a warning, 6 after recovery,
and 0 after removal. Managed vision now has the bounded GGUF wizard continuation
below. Native image-analysis workflows, other reasoning modes, quality and
performance remain separate.
[Combined inventory count](PORTING-PARITY.md#november-28-combined-local-model-inventory-count)
[Native managed MLX lifecycle](PORTING-PARITY.md#november-28-native-managed-mlx-wizard-and-inference)

The RAM-warning approval path now also passes compact/normal native checks:
keyboard Cancel starts nothing, a changed registration rejects the old Start
approval, and fresh review/approval starts the verified small GGUF to READY.
Explicit Stop and two restarts preserve the registration without automatic
model startup. Only the warning's RAM input is simulated; actual large-model
loading and resource/performance qualification remain open.
[RAM-warning Start approval](PORTING-PARITY.md#november-27-native-ram-warning-start-approval)

Knowledge-source child windows now have scoped keyboard cycles. Native compact
and normal checks covered file-limit editing, file sync, removal, file selection,
source-update pages and folder-option inspection. Cancel, separate source
approval, separate parent Save and restart preserved their boundaries; no
embedding request was sent without consent.
[Knowledge-source child acceptance](PORTING-PARITY.md#november-27-native-knowledge-source-child-navigation-and-separate-approvals)

Knowledge-store and source tables now have single Tab stops, arrow/Home/End
selection and explicit Enter actions. Source ranges and Command-A preserve
separate review and approval. Native compact/normal checks covered 32 stores,
130 sources, cancelled removal, single-source draft changes, separate Save and
two restarts. Focused actions and the compact PDF option scroll fully into view;
no embedding request was sent.
[Knowledge parent tables and full workspace results](PORTING-PARITY.md#november-27-knowledge-store-and-source-table-keyboard-navigation)

Native compact/normal folder checks now cover changed recursive rules,
Automatic folder review, separate destination approval and Save, and restart.
A deterministic local embedding fixture verified permitted discovery, a pause
after `.gitignore` changed, renewed folder approval, retained indexes through
HTTP failure and a missing folder, recovery and independently approved search.
This establishes the local lifecycle. The real managed-model continuation below
now covers permitted discovery, renewed folder approval, unavailable weights and
an unavailable/restored folder. Configured external-provider and actual HTTP
failure recovery remain open.
[Folder approval and recovery acceptance](PORTING-PARITY.md#november-27-native-folder-approvals-automatic-sync-and-recovery)

Replacing the approved folder with a different directory at the same path now
also passes native Normal and minimum-size Primer Light acceptance. With the
same `.gitignore` bytes, the changed directory identity pauses Automatic sync
and retains the saved manifest and index without sending new text. Restoring
the original directory resumes checking without another embedding request.
Fresh folder approval stays in the draft until separate Save. Compact restart,
discarding a later replacement approval, fresh review/Save and independently
consented search preserve those boundaries. This uses synthetic loopback
embeddings; this replacement sequence with real embeddings and configured
external-provider acceptance remain open.
[Native folder-root replacement](PORTING-PARITY.md#november-28-native-knowledge-folder-root-replacement)

The folder file-count boundary now also passes native acceptance. An older
Automatic approval remains limited to its original scope after discovery grows.
Review rejects 5,001 files and accepts exactly 5,000 across 40 pages. Discard
retains the saved approval and index; fresh approval followed by separate Save
publishes exactly 5,000 files/passages. Compact Primer Light restart, paginated
review cancellation, a later 5,001st-file pause, independently consented search
of the retained index and recovery without re-embedding also pass. This is a
195,000-byte synthetic corpus with loopback vectors; indexed corpus byte limits,
formats, model quality and performance remain separate.
[Native 5,000-file reviews and recovery](PORTING-PARITY.md#november-28-native-knowledge-folder-file-capacity)

Native file review now passes the exact default 50 MiB boundary and refusal one
byte above it. Normal and minimum Primer Light also verify explicit larger file
limits, mixed invalid inputs, file growth after review, fresh review, separate
Save and restart. Two real 250 MiB UTF-8 files pass the exact 500 MiB aggregate
scan; adding one byte rejects the batch. Removing that file remains idle until
explicit selection and a new review. Both aggregate reviews are cancelled.
No embedding request or index is created. The subsequently observed search gap
is now fixed: inventory actions reveal the first existing store when selection
is absent or invalid, preserving an explicit store and source selection. Normal
and compact Primer Light verify separate file/folder picker activation, Cancel
and compact two-file review without adoption or Save. Both profiles remain
byte-for-byte unchanged and send no embedding request. Native picker Command-A
now has independent controls: the same single-selection result occurs in
unmodified Apple TextEdit's Open panel, while Command-A selects all text in its
normal document window. Native menu Select All and Shift range selection work.
The exact system-panel keyboard path and physical-keyboard acceptance remain
open; a kortty-specific dispatch defect is not established.
[Independent system-dialog controls](PORTING-PARITY.md#november-29-native-system-dialog-command-a-controls)
[Native byte scans](PORTING-PARITY.md#november-29-native-knowledge-source-byte-boundaries)
· [Search navigation correction](PORTING-PARITY.md#november-29-knowledge-inventory-search-reveals-its-store)

Actual managed embeddings now pass a bounded native check with the signed Metal
runtime and pinned Nomic Embed Text v1.5 Q8 model. Normal creates a store through
the corrected source-review child, keeps source approval, model consent and Save
separate, and publishes three real 768-dimensional vectors. Compact Primer Light
reopens that exact index without inference, cancels new folder/file drafts and
searches saved passages after fresh consent. Explicit Stop, an explicitly started
new query and native Quit all reap their resident model processes. The shutdown
fix waits for runtime cleanup before acknowledging native Quit. The fixture
explicitly supplies Nomic task prefixes; this does not close automatic prefixing,
other models/providers, installation-wizard, quality or performance gates.
[Real managed embeddings and native cleanup](PORTING-PARITY.md#november-28-native-managed-embeddings-and-new-store-source-flow)

The same signed Metal runtime and pinned Nomic model now also pass native
Automatic source recovery. Separate folder/model approvals and Save gate the
initial index. Permitted changes update it; changed ignore rules pause until
renewed review and Save. Temporarily unavailable private model weights retain the
published index, and restoration embeds only the changed text. A missing folder
retains its index and Unavailable outcome across compact restart. Search still
requires verifiable current source bytes and correctly sends nothing while the
folder is missing. Restoring that same directory returns Checked without
re-embedding; an explicit query then succeeds with unchanged index bytes. This
is bounded recovery coverage, with no production source change or offline-search
claim. The corresponding Windows desktop recovery check remains open.
[Real managed source and model recovery](PORTING-PARITY.md#november-28-real-managed-embedding-source-and-model-recovery)

Native PDF source review now also passes with that real model. Mixed selection
accepts one text PDF and one UTF-8 file, rejects protected, image-only, malformed
and over-128-page PDFs, and requires a fresh scan after a PDF changes before
approval. Separate consent, indexing and Save publish three real passages with
line/page locations. Normal and compact Primer Light searches rank the SSH
passage with its page 2 citation first. Compact rejected-file review has reachable
keyboard Cancel and disabled adoption. A later PDF edit blocks search before
inference; restoring the exact saved bytes permits only a newly explicit query.
All 20 observed native PDF workers and both model processes are reaped. This
bounded fixture does not qualify OCR, arbitrary encodings or large-PDF memory.
[Real-model PDF review and source integrity](PORTING-PARITY.md#november-28-native-pdf-source-review-and-real-managed-page-citations)

The managed GGUF wizard now also has bounded native vision coverage with a real
SmolVLM Q8 weight/projector pair and signed Metal runtime. Its conditional Vision
selector, Back/Next retention, explicit text Test, Finish, separate Save, compact
restart, new-wizard cancellation, saved-profile retest and native Stop pass.
Separate production API calls in a fresh private registration of the same pinned
assets refuse Disabled image input and identify generated red/blue PNGs with
Enabled. These API probes do not establish native screenshot-analysis acceptance.
The subsequent focus fix now passes immediate keyboard reopening after a
pointer-open Vision menu and Escape, transfer to Search and another selector,
Back/Next retention and Cancel in native Normal and compact Primer Light.
That focused acceptance uses synthetic registration metadata without model
assets or inference; the preceding real-model coverage retains its own scope.
[Pointer focus follow-up](PORTING-PARITY.md#november-28-pointer-focus-and-immediate-keyboard-reopening)
[Managed-vision wizard and separate image transport](PORTING-PARITY.md#november-28-native-managed-vision-wizard-and-separate-image-transport)

Manual native Session Journal screenshot analysis now also passes with that
real model/projector pair. Recording, saved-image preview and dismissed menus
send nothing. Explicit mouse and compact keyboard Analyze actions each send
the exact captured PNG once, publish the description/tags/model to the reviewed
entry, and retain the analysis across restart without starting a model. Native
Quit reaps both observed model processes. This is bounded manual capture and
analysis coverage; the following increment also verifies automatic recording
consent and edited images.
[Native journal screenshot analysis](PORTING-PARITY.md#november-28-native-journal-screenshot-analysis-with-a-managed-vision-model)

Automatic recording consent now also passes in Normal: opt-out sends nothing,
re-enabling does not analyze prior images, a new authorized capture sends once,
and a second recording has its own opt-out. Compact Primer Light reopens the
saved analysis without starting a model. Native Box annotation Cancel preserves
the image; Save keeps an original backup and the existing analysis as Java does.
Explicit reanalysis sends the visible annotated PNG, not its backup. A discovered
compact Journal layout defect is fixed: the page uses the height remaining after
wrapped tools/notices, retains the timeline and scrolls to screenshot actions.
Native checks cover both Save and the subsequent result notice. Other capture
origins and annotation tools remain open.
[Automatic consent, edited-image and layout acceptance](PORTING-PARITY.md#november-28-native-automatic-screenshot-consent-and-edited-images)

Per-recording consent revocation during a held image request now also passes
native Normal and compact Primer Light acceptance. Disabling cancels the old
ticket; re-enabling does not replay it. A fresh capture publishes only its own
result. Replacing the recording before a held response returns also rejects the
old result and usage, while the new recording publishes its own image. Eight
controlled requests produced four saved analyses and four usage calls. A ninth
request interrupted by the UI transport exceeded its deadline and is explicitly
excluded from the late-response acceptance; its bounded retry passed. This uses
a deterministic loopback model. Global automatic-screenshot settings and saved
model-identifier changes are covered by the following increment; other global,
profile and managed-policy changes remain separate cases.
[Native per-recording consent races](PORTING-PARITY.md#november-28-native-screenshot-consent-revocation-and-recording-replacement)

Global automatic-screenshot off/Save and saved default-profile model-identifier
Save now also revoke held replies in native Normal and compact Primer Light.
Global draft Cancel and profile Close/Discard preserve the existing request.
Re-enabling sends no prior image; a fresh capture uses only the saved current
model. The baseline recorded ten requests, six analyses and four rejected
replies. A discovered clipped consent label is fixed in renderer damage
transformation handling. A pixel regression reproduces the defect before the
fix; all seven renderer unit tests and both corrected native off/on checks pass.
The corrected native recheck rejected two old replies and saved two fresh
analyses without replay.
[Global settings, saved profile and drawing acceptance](PORTING-PARITY.md#november-28-native-global-screenshot-settings-and-saved-profile-revocation)

AI Manager master-function and saved profile Vision Enabled/Disabled changes now
also pass native Normal and compact Primer Light acceptance during held image
replies. Normal Close/Discard preserves the existing request; Save revokes it.
Disabled captures remain local. Re-enabling sends no old image; only a new
capture is analyzed. Ten controlled requests produced six analyses and four
rejected replies, while four additional disabled captures were never sent.
All production sources are unchanged from the latest full-suite basis.
[AI Manager capability revocation acceptance](PORTING-PARITY.md#november-28-native-ai-master-and-vision-capability-revocation)

Installed global AI denial and the dedicated screenshot-analysis prohibition now
also pass native Normal and compact Primer Light acceptance while a model reply
is held. A stale startup-policy defect is fixed: request admission, image
dispatch and result admission recheck the installed policy. Four held replies
were rejected, four denied captures remained local, and only four new captures
after restoring permission published analysis. Both AI Managers also showed the
installed global denial with disabled Save and reachable Close. This checks the
policy present at those gates; general policy hot projection, unobserved
deny/allow intervals and later publication phases remain separate cases.
[Installed-policy acceptance](PORTING-PARITY.md#november-28-native-installed-screenshot-policy-revocation)

Installed-model and Hub result sort headers now have explicit keyboard actions.
Compact/normal native checks verified Tab traversal, numeric sort direction,
horizontal focus scrolling and retained selection. Pointer-then-Enter continues
sorting and does not open repository review; no model action was approved.
A broader regression check also caught and fixed slider keys following the
pointer instead of focus. Native Settings checks verified both focus directions
and Cancel/reopen without saving the edited values.
[Sort-header navigation acceptance](PORTING-PARITY.md#november-27-native-model-sort-header-navigation)

Continue other in-flight global/profile fields and managed-policy changes, other
annotation tools and capture origins, other CLI and provider wizard native fixtures,
other conditional knowledge-source scans/recovery, permission and scan races,
indexed corpus byte limits, larger real-source/format workflows, the remaining
system-dialog keyboard acceptance after independent Apple controls, and other
conditional D4/V2/V5 contexts. Read-only and busy
sort-header activation now passes native Normal and minimum-size Primer Light
checks with finite model metadata. Disabled clicks/keys are not replayed after
inventory completion; fresh actions retain selection. A cancellation request
followed by a newer manager search also preserves that focus through late
completion. The Hub now retains both scroll axes when controls become busy and
when the inventory result arrives, including newer manual scrolling while busy.
Native Normal and minimum-size Primer Light checks passed; disabled focus is
cleared and is not restored by completion. Native CPU-to-Metal backend reviews now
also pass Normal and minimum-size Primer Light checks, using a real signed CPU
activation and a separately approved Metal installation. Declining, cancellation,
wrong-backend rejection and restart preserve their boundaries. Other backend and
platform variants remain separate acceptance work.
[Native backend review and repair](PORTING-PARITY.md#november-27-native-cpu-to-metal-backend-review-and-repair)
[Read-only and busy sorting](PORTING-PARITY.md#november-27-ai-manager-read-only-and-busy-sorting)
· [Hub viewport stability](PORTING-PARITY.md#november-27-hub-viewport-stability-during-inventory-reads)
The RAM-warning Start fixture verifies the approval boundary with a small real
model; it does not qualify actual large-model loading or available-memory estimates.
Configured providers, resumable/MLX transfers and healthy administrator-provisioned
policy-model acceptance remain open. The Windows AI Manager desktop
checks also remain open.

#### Compact Setup and remaining dialog checks

This Mac verified Agent Setup at 1100 × 760, 800 × 500 and 640 × 400.
At the smallest size, the probe review and finished run kept their actions
visible while the content scrolled. At 800 × 500, Pause/Resume preserved
the draft, exact query and loaded excerpts through their respective reviews.
The loopback model received the approved content with the original tool-call
order. [Setup and Pause/Resume](PORTING-PARITY.md#november-25-agent-setup-pause-and-resume-on-macos) · [Rebased worktree](target/verification/20261125-agent-setup-rebase/results.json) · [Minimum-size and paused-review retest](PORTING-PARITY.md#november-26-minimum-agent-layout-and-paused-tool-decline)

1. **Verify reviewed Agent web tools with configured providers.** Native
   standalone Ask, Run, Plan Questions/Options/Report, Run triage and
   interactive Swarm member requests have reviewed tool rounds. Guided
   Scheduler Agent, iterative Swarm and guided read-only Swarm have an
   explicit saved opt-in. The read-only Swarm journal identifies policy
   and mask revocation per target. The saved always-offer preference now
   reaches all eligible routes with the same separate approvals. The guided
   Agent, iterative Swarm and read-only Swarm passed macOS checks for
   Internet-policy and masking revocation while web reviews were open.
   The compact guided Agent and full-size iterative Swarm setup retain
   keyboard focus when the Scheduler research topic becomes empty or nonempty.
   Continue configured-provider checks and acceptance on the outstanding platforms.
   [Planning and triage desktop checks](PORTING-PARITY.md#november-25-reviewed-web-tools-in-native-planning-and-triage) · [Swarm desktop checks](PORTING-PARITY.md#november-25-reviewed-web-tools-for-interactive-swarm) · [Scheduler approvals](PORTING-PARITY.md#november-25-direct-model-web-tool-approval-in-jobscheduler) · [Read-only Swarm approvals](PORTING-PARITY.md#november-25-reviewed-web-tools-for-scheduled-read-only-swarm) · [Agent web-tool contract](PORTING-AGENT-WEB-TOOLS.md)
   [Guided Agent and iterative Swarm revocation](PORTING-PARITY.md#november-26-guided-agent-and-iterative-swarm-web-revocation)
   [Scheduler research topic keyboard check](PORTING-PARITY.md#november-26-scheduler-research-topic-keyboard-focus)
2. **Continue the unverified dialog cases.**
   Quick Connect now follows the application surface and enforces readable text
   contrast for its labels and enabled neutral controls. Five designs passed
   native checks, including Nord Light and Cupertino Light at 700 × 400.
   Its modal quit behavior has also passed functional checks; complete Java
   visual parity and the remaining dialog cases stay open.
   [Quick Connect contrast acceptance](PORTING-PARITY.md#november-27-quick-connect-theme-contrast)
   Connection Manager folder moves now also pass native Normal and minimum-size
   Primer Light checks across list, sidebar and map. Three successive Undo steps
   cross both views, forbidden local-shell/Teamwork sources and Teamwork targets
   preserve the store, and saved membership survives full process restart. The
   minimum map sequence was repeated after an unexplained initial window-size
   change; thirteen geometry receipts bind the corrected minimum-size run. The
   size transition retains a separate V2 investigation. Three instrumented
   minimum-size replays did not reproduce it; native zoom and application
   fullscreen controls calibrated the traces.
   [Geometry replay](PORTING-PARITY.md#november-28-instrumented-connection-manager-geometry-replay)
   [Native folder moves and Undo](PORTING-PARITY.md#november-28-native-connection-folder-moves-and-successive-undo)
   Native Normal and minimum Primer Light now also refuse stale folder moves
   and Undo after controlled external store changes, preserving the peer file.
   Reload retains earlier valid Undo entries; fresh actions and full process
   restart preserve the peer tag and membership. Mid-write lock collisions and
   crash recovery are outside this bounded check.
   [Native conflict recovery](PORTING-PARITY.md#november-28-native-connection-manager-conflict-recovery)
   All 30 Java AI Manager General controls now have native counterparts.
   The three provider credentials and their Clear controls passed encrypted
   save, discard, restart and clearing on this Mac. Tavily and Bright Data
   passed reviewed requests to a loopback LM Studio fixture.
   On this Mac, a Java v2.26.0 backup filled two empty provider slots
   after explicit review and restart and preserved the existing third slot.
   Configured services remain open.
   [Provider credential acceptance](PORTING-PARITY.md#november-26-global-web-provider-credentials) · [Java credential migration](PORTING-PARITY.md#november-26-java-global-web-credential-migration)
   Native live runs now cover Standard, Classic, Floating and the compact
   Log Table in the activity window. The docked Log Table passed focus
   transitions and reviewed execution below and to the right of the terminal.
   At the short right dock size, End reveals the last selected row above
   the horizontal scrollbar and Enter opens the approval. The compact
   Settings preview also opens the keyboard-selected answer. The terminal
   tab tooltip keeps isolation details separate from the shell status.
   The native Log Table reopened two finished runs on the original terminal,
   copied the selected masked output, opened the selected command as a draft,
   and exported selected runs. An export opened during the second run kept
   its original selection through completion. The second terminal had its
   own history scope. [Retained runs and activity exports](PORTING-PARITY.md#november-26-native-agent-history-and-activity-exports)
   Copy output preserved both streams and long Unicode lines in the
   original and reopened Activity windows. Copy selected preserved the
   read-only compact preview after a typing attempt.
   [Native clipboard evidence](PORTING-PARITY.md#november-26-full-and-selected-agent-output-on-macos)
   Live Log Table checks on this Mac found that unrelated redraws could
   advance the reduced-animation timer in tenths of a second. The timer,
   duration sort, and keyboard navigation now share a whole-second value
   for running steps in this mode. The native retest verified the steady
   marker, the one-second updates, and exact completed durations.
   [Reduced-animation evidence](PORTING-PARITY.md#november-26-reduced-animation-log-table-timing-on-macos)
   Native captures at 800 × 500 verified the entry flash for Approval,
   Command and Answer rows and the steady background with reduced motion.
   [Native row flash](PORTING-PARITY.md#november-26-native-log-table-entry-flash-on-macos)
   The 640 × 400 Activity window now reveals the selected row in its own
   table and leaves space above the horizontal scrollbar at 18 points.
   This Mac verified keyboard approval details, separate result review and
   exact copying from the completed command.
   [Minimum Log Table](PORTING-PARITY.md#november-26-minimum-macos-log-table-keyboard-navigation)
   Spotlight on this Mac focused the prompt on open, recalled two entries,
   and restored the typed draft. Keyboard and pointer profile selection
   kept the draft, and Escape returned input to the terminal. The chosen
   profile survived compact Setup and the paused request review. Only the
   selected fixture endpoint received the explicitly released request.
   [Spotlight desktop evidence](PORTING-PARITY.md#november-26-native-spotlight-focus-and-profile-selection)
   Plan and Execution accepted a numbered decision after the terminal
   dock was expanded. Its detached history accepted the same decision
   with both motion settings. The detached window kept its identity and
   folded size through a second run and its dismissal. Native compositor
   captures showed intermediate bar and check-mark frames with animations
   enabled. With reduced motion, the first completion frame showed the
   final bar and full check mark.
   [Native d06 decisions and d19 handoff](PORTING-PARITY.md#november-26-plan-and-execution-decisions-and-detached-history)
   [Native d06 motion frames](PORTING-PARITY.md#november-26-native-plan-and-execution-motion-frames)
   The d14 cursor review passed native numeric decisions and Tab takeover
   in local and pinned loopback SSH Zsh sessions. An early digit revealed
   the full command and a fresh digit approved it. The recorded SSH exec
   requests stayed equal while the user edited and cleared the draft.
   [Native d14 decisions and takeover](PORTING-PARITY.md#november-26-native-cursor-decisions-and-ssh-takeover)
   Native d14 dismissal frames captured a declining command contrast
   with animations enabled. The first frame after Escape cleared the
   command with reduced animations.
   [Native d14 dismissal frames](PORTING-PARITY.md#november-26-native-cursor-dismissal-frames)
   The d19 folded window followed two Ask runs and a reopened archived
   answer. Its native identity and bounds survived both the archived
   Activity close and the live Ask handoff to AI Chat. Clipboard copies
   identified the exact answer on each handoff.
   [Native archived Ask handoff](PORTING-PARITY.md#november-26-native-detached-archived-ask-handoff)
   Adaptive Dock kept its countdown and status deadline with animations
   enabled and with reduced motion. Auto-hide zero kept the status visible
   and the manual toggle worked. Splitting the macOS terminal switched the
   source run from Powerline to the compact pill and back.
   [Native Adaptive Dock countdown](PORTING-PARITY.md#november-26-native-adaptive-dock-countdown-and-zero-auto-hide)
   Toast notices expired with auto-hide zero while the pending review
   remained available. Orbit copied the same command output with the side
   Timeline and bottom Log Table. Matched macOS render captures verified
   rotating points with animations enabled and stationary points with
   reduced motion.
   [Native Toasts and Orbit](PORTING-PARITY.md#november-26-native-toast-expiry-and-orbit-motion)
   Saved local shell profiles apply their own design or inherit Standard
   in Ask Setup. The macOS Connection Manager passed discard, save,
   restart and return to inheritance for a local profile. A saved SSH
   override passed restart, a reviewed live Run and return to Standard.
   Teamwork imports the shared Java design ID and resolves it against
   the local catalogue. This Mac verified a known Teamwork design, the
   unknown-ID fallback and separate local SSH settings at the same endpoint.
   Native reviewed runs on this Mac now cover Side Timeline, Card Stack,
   Plan and Execution, tmux and Conversation in their history docks.
   The expanded bottom dock keeps the terminal usable when the
   finished-run follow-up controls appear.
   The compact AI Manager passed profile search, wizard cancellation,
   model discovery, a reviewed CLI list, explicit Save and restart with
   private loopback and CLI fixtures. A configured LM Studio installation
   retains separate acceptance. The native main-window transparency menu
   passed pointer input, delayed save, restart and live alpha adjustment.
   The native saved temporary-key editor passed Paste, discard, Save,
   restart and same-tab isolated reconnect over pinned OpenSSH on this
   Mac. An open SSH form now disables Connect when its saved key expires.
   Pasting a fresh key enabled Connect and restored the isolated session.
   Quick Connect passed live SFTP login and SSH retry after a one-minute
   temporary key expired. Both routes used an owned OpenSSH server. The
   compact desktop dialog passed the Security opt-in, restart, lifetime
   editing and cancellation checks for SSH and SFTP.
   Native Paste and Connect now pass for both protocols on this Mac. The
   second Settings window can disable and re-enable the method in an open
   retry. The draft keeps its endpoint and requires a fresh key.
   [Native paste and retry](PORTING-PARITY.md#november-26-native-quick-connect-paste-and-retry)
   [Live activity evidence](PORTING-PARITY.md#november-26-native-live-agent-activity-windows)
   [Docked Log Table evidence](PORTING-PARITY.md#november-26-docked-log-table-review-on-macos)
   [Short side dock retest](PORTING-PARITY.md#november-26-compact-right-log-table-keyboard-focus)
   [Log Table row reveal verification](PORTING-PARITY.md#november-26-log-table-keyboard-row-reveal)
   [Saved local shell design overrides](PORTING-PARITY.md#november-26-saved-local-agent-design-overrides)
   [Terminal tab tooltip](PORTING-PARITY.md#november-26-terminal-tab-isolation-tooltip)
   [Local Agent design editing](PORTING-PARITY.md#november-26-local-agent-design-editing)
   [Saved SSH Agent design](PORTING-PARITY.md#november-26-saved-ssh-agent-design)
   [Teamwork Agent design](PORTING-PARITY.md#november-26-teamwork-agent-design)
   [Live history docks](PORTING-PARITY.md#november-26-live-agent-history-docks-on-macos)
   [AI Manager profile and wizard acceptance](PORTING-PARITY.md#november-26-ai-manager-profiles-wizard-and-model-lists)
   [Transparency quick-menu acceptance](PORTING-PARITY.md#november-26-native-transparency-quick-menu)
   [Saved temporary-key replacement and expiry](PORTING-PARITY.md#november-26-native-saved-ssh-key-replacement-and-expiry)
   [Quick Connect temporary-key acceptance](PORTING-PARITY.md#november-26-quick-connect-temporary-keys-on-macos)
   The finished hosted Ask retest confirmed that the token line and activity
   remain legible after scrolling. [Hosted Ask evidence](PORTING-PARITY.md#november-26-finished-hosted-ask-activity)
   [Agent web-tool contract](PORTING-AGENT-WEB-TOOLS.md) · [General field inventory](target/verification/20261125-searxng-global-reconciliation.json) · [Transparency desktop checks](PORTING-PARITY.md#november-25-native-transparency-settings) · [Saved-key editor](PORTING-PARITY.md#november-25-saved-temporary-key-editor-feedback)

The compact Scheduler parent and target picker have macOS desktop evidence.
With the vault rotated while the app was closed, the running Scheduler rejected
old routes, required reselection and fresh approval, and uploaded 258,802
verified bytes twice through a pinned jump host in a manually fired job.
Subsequent runs on this Mac verified Calendar and Chain SFTP transfers,
reviewed Calendar rsync downloads and recovery after a sender interruption.
Open cases include independently entered target and jump key replacements,
deployed recurring transfers, protected receivers and application crash recovery.
[Scheduler parent](PORTING-PARITY.md#november-25-compact-scheduler-parent-layout) · [Key rotation and rsync approval](PORTING-PARITY.md#november-25-native-key-rotation-and-renewed-rsync-approval) · [Recurring transfers](PORTING-PARITY.md#november-26-native-macos-recurring-file-transfers) · [Interrupted download](PORTING-PARITY.md#november-26-native-rsync-backpressure-and-interrupted-download)

The release gates still require a refreshed locked SSH and OpenPGP dependency
audit, independent SSH review, configured AI providers, signed-runtime
acceptance, Intel macOS and native Windows x64 evidence. Record and qualify a
single release revision across the applicable targets. The retained development and
runtime packages under `target/dist/` do not establish a single current release candidate. [Evidence by revision](#current-evidence-and-distribution) · [Release gates](#native-acceptance-and-release-gates)

### November 25 primary-dialog checkpoints on macOS

The November 25 pass aligned Security heading/help sizes and spacing, added
keyboard access to its actions and switches, and placed the Settings footer's
Cancel and Save actions in the Java order with keyboard activation. Native
macOS verified toggling, saved-draft cancellation and persistence across restart;
108 focused Settings tests and strict application Clippy passed.

The stale isolation label below the page viewport is fixed in the shared
software renderer. Cached text now honors its local clip, and damage calculation
includes the pixels above/left of alignment anchors. Six renderer tests, strict
renderer Clippy and native 850 × 712 resize/scroll verification passed.
[Renderer correction](PORTING-PARITY.md#november-25-cached-labels-at-viewport-edges)

The follow-up completed Security search-to-control focus and keyboard access
to the isolation selector. Native Save, Cancel and restart checks passed. The
SSH editor now supports Journal keyboard navigation, places Cancel before Save,
and clears the previous page's scroll/focus when switching tabs. All eight
editor tabs were compared at the Java reference's actual 1044 × 722 size; native
checks also covered 860 × 722 and the 640 × 462 minimum window. This is bounded
acceptance, not whole-editor design parity. The focused suites passed 111
Settings tests and 71 Connection Manager tests. The explicitly run
OpenSSH temporary-key lifecycle test also passed.
[Security and editor follow-up](PORTING-PARITY.md#november-25-security-search-and-ssh-editor-navigation)

The next continuation added owned native private-key Browse actions for both
target and jump host, with stale-result protection and keyboard focus return.
The Jump Server label, field alignment and route help now follow the reference.
New saved SSH drafts use Java's 15-second timeout and four total attempts; a new
jump host starts without a username. Existing profiles and general transport
settings keep their values. Native 1044 × 722 and 640 × 462 checks verified key
selection, Cancel, Save/restart and disabled Browse. All 76 focused Connection
Manager tests and the explicit temporary-key lifecycle test passed.
[Private-key chooser and defaults](PORTING-PARITY.md#november-25-private-key-choosers-and-new-profile-defaults)

The terminal-settings continuation now follows the Java section order and
control widths, with a separate global/own paste pause and permanently visible,
properly disabled effect speed controls. Native 1044 × 722 and 640 × 462 checks
verified keyboard editing, retained drafts, Save/Cancel/restart, explicit zero
and restored inheritance. All 79 focused Connection Manager tests and two
effect-control tests passed, together with strict application Clippy.
[Terminal settings and paste inheritance](PORTING-PARITY.md#november-25-terminal-settings-and-paste-inheritance)

The authentication continuation aligns the primary SSH fields and keeps stored
credentials, registered keys, key files and passphrases in a stable order.
Source selection now changes the saved authentication directly. This desktop
verified password selection after unlocking the private fixture vault, return
to the existing editor, Save/restart, key/passphrase persistence, disabled
controls and compact cancellation. Installed sans-serif fonts corrected the
observed bold-heading fallback in Terminal Settings, Security and AI tabs.
83 Connection Manager, 111 Settings, nine SSH-dialog and two effect tests passed.
[Authentication layout and vault return](PORTING-PARITY.md#november-25-authentication-sources-and-dialog-fonts)

The next continuation stores inactive ordinary file-key paths and vault references
separately from the active login. The macOS desktop verified password → key →
password across restarts, including compact Save/Cancel. Existing temporary-key
cleanup is preserved, and inactive editor data is excluded from execution
identities. Native backup and credential-free export handling have regressions.
The full parallel application suite passed 4,349 tests, with 200 regular skips;
the explicitly selected OpenSSH temporary-key lifecycle test also passed.
Three existing tests now coordinate contention for global model-operation and
AI-worker limits without changing production limits.
[Retained authentication preferences](PORTING-PARITY.md#november-25-retained-authentication-preferences)

The inline continuation adds masked password and file-key passphrase inputs
for target and jump host. New entries are encrypted in the native vault;
existing credentials remain unchanged. Native desktop checks covered locked
Save, vault return, restart, erased replacements and compact Cancel. Four
entered values were decrypted and compared byte-for-byte, with exactly six
fixture vault entries including the two originals. The final full parallel
regression passed 4,355 tests with 200 regular skips; the explicit OpenSSH
temporary-key lifecycle test passed as well. The initial new test fixture was
corrected because it attempted an edit while the jump host was disabled.
The tagged Java editor persists the jump-server password and file-key
passphrase, but its target password field is not read by the save converter.
The native implementation deliberately supplies working persistence rather
than copying that reference gap.
[Inline credential verification](PORTING-PARITY.md#november-25-inline-passwords-and-passphrases)

The protocol picker now uses one eight-tab editor for SSH, local shell and
serial profiles. The desktop verified SSH → local → serial → SSH with a stable
ID, preserved inactive values, private-vault save/return, restart and compact
640 × 462 operation. Changing all three variants and cancelling left the whole
store byte-for-byte unchanged. A new local draft is valid without an SSH host.
The full parallel application suite passed 4,368 tests, with 200 regular skips.
The explicit OpenSSH temporary-key lifecycle test also passed.
Shared editor settings are retained even where the active native profile does
not represent them. That retention does not establish runtime parity for every
shared setting. The original store revision remains frozen throughout editing,
and save uses the atomic protocol publication with credential rollback.

The layout continuation now keeps inactive local, serial and SSH authentication
fields visible and disabled. It aligns the protocol/Shell widths and serial
control labels and sizes, and puts custom commands in the Shell selector.
Native 1044 × 722 and 640 × 462 checks verified mixed mouse/keyboard selection,
argument add/remove, port refresh focus, serial checkboxes, Save/restart and
byte-identical Cancel. The found focus defects were corrected and documented.
Formatting, strict Clippy and 4,372 application tests passed; 200 regular skips
remain. The explicit OpenSSH temporary-key lifecycle test also passed.
[Protocol field layout](PORTING-PARITY.md#november-25-protocol-field-layout)

The common-settings continuation now applies saved local/serial presentation,
scrollback, paste warning, tab color, timestamps and terminal logging before
stream output is consumed. It rejects stale transport identities and keeps the
original live-pane snapshot after protocol conversion. Incognito is applied
before logging and usage capture; an old project cannot restart a connection
that has become private. Serial process/sandbox requirements fail closed.
Both inspectors expose explicit new-window launches with saved geometry.
Native 1240 × 792 / 940 × 600 checks verified the actions, separate 980 × 670
content windows, paste cancellation, close confirmation, masked local/serial
logs and the private profile's absence from logs and recent usage. Formatting,
strict Clippy, the native build, all eight runtime tests and 4,380 application
tests passed (200 regular skips); the explicit temporary-key test also passed.
The requested window position and maximized behavior remain separate native
acceptance cases.
[Common runtime verification](PORTING-PARITY.md#november-25-common-local-and-serial-runtime-settings)

Quick Connect now keeps the primary protocol fields in the Java order, with
inactive values visible, fixed selector widths and the reference footer order.
This desktop verified the final 750 × 730 and 700 × 400 content layouts,
keyboard focus/scrolling, argument add/remove, the owned log-folder chooser,
and unchanged-store cancellation. Real local and PTY serial launches captured
their first output; both saved profiles restored their separate log settings
after restart. Twenty focused tests, strict Clippy, formatting and all 4,385
application tests passed (200 regular skips), together with the explicit
OpenSSH temporary-key test. This is bounded Quick Connect acceptance, not full
dialog or physical serial parity.
[Quick Connect verification](PORTING-PARITY.md#november-25-quick-connect-layout-and-native-logging)

The Scheduler route picker now opens an owned server/group tree, with search,
preselection, replacement, keyboard navigation and double-click acceptance. Formatting, strict Clippy, 222 focused tests,
the owned-window regression and all 4,392 application tests passed (200 regular
skips); the explicit temporary-key editor test also passed.
Native macOS checks covered normal and compact sizes, standalone and hosted
owners, unchanged-store cancellation, Save/restart and rejection of a route
changed while the picker was open. The final build also verified scoped focus
and double-click return. This is bounded target-picker acceptance; the parent
Scheduler and live shared-route execution still have separate open checks.
[Scheduler target selection](PORTING-PARITY.md#november-25-scheduler-target-selection)

The parent Scheduler now preserves the job list when actions and status text
wrap. A separate scrolling action area, readable horizontal table, scoped
keyboard navigation and row reveal after Save passed native hosted, 700 × 440
and 1360 × 800 checks. Eighteen disabled fixture jobs survived Save, discarded
edits and restart without a run. Formatting, strict Clippy, two layout/keyboard
regressions and all 4,394 application tests passed (200 regular skips). This is
bounded parent-layout acceptance, not whole-Scheduler parity.
[Parent layout](PORTING-PARITY.md#november-25-compact-scheduler-parent-layout)

Native Scheduler checks now cover locked and expired credentials, independent
target/jump-key replacement, reopening and reselection, invalidation of a
previously saved rsync approval, and two explicitly reviewed 258,802-byte
uploads through the replacement keys. The real one-minute project-reconnect
expiry test also passed. Final verification passed 20 native OpenSSH integration
tests and 4,394 application tests (200 regular skips), with strict Clippy.
These GUI rotations used fixture vault setup while
the app was closed; they do not establish every credential-editing interaction.
[Native key and approval verification](PORTING-PARITY.md#november-25-native-key-rotation-and-renewed-rsync-approval)

The saved temporary-key editor now checks the unlocked vault and exact SSH
account before reporting a key as available. Native 1044 × 722 and 640 × 462
checks covered locked, expired, missing and changed-target feedback, discard,
Save and restart. A name-only save preserved every saved login and the vault
bytes. Strict Clippy, the real key replacement/removal persistence test and all
4,395 application tests passed (200 regular skips).
[Saved-key editor verification](PORTING-PARITY.md#november-25-saved-temporary-key-editor-feedback)

Window Settings now has separate search destinations for output restoration,
its line limit and the four geometry fields. Search focuses the corresponding
switch, number or selector. Native checks covered Save/restart, rejected input,
Cancel, normal size and 850 × 712 layout. The Java fixture constrained its
requested compact size to 1120 × 988. Rust's smaller layout is additional
coverage, not equal minimum-size parity. Formatting, strict Clippy, 115 Settings
tests and all 4,399 application tests passed (200 regular skips).
[Window search and layout](PORTING-PARITY.md#november-25-window-settings-search-and-native-geometry)

Native transparency Settings now stages its changes until Save. The reproduced
Cancel persistence bug is fixed, search focuses the slider, and arrow/Home/End
keys update only the draft. Desktop checks at 1120 × 1112 and 850 × 712 verified
Cancel, Save and restart. Formatting, strict Clippy, 118 Settings tests, four
surface tests and all 4,402 application tests passed (200 regular skips).
[Transparency Settings verification](PORTING-PARITY.md#november-25-native-transparency-settings)

AI Manager General now gives its seven switches, four selectors and four
imported-preference actions keyboard focus after search. Tab/Shift+Tab wrap
within General and its close review, including with an unfinished search.
Native normal, compact and hosted checks verified Save, discard and restart.
Formatting, strict Clippy, 425 Manager tests and all 4,409 application tests
passed (12 and 200 regular skips respectively).
[General keyboard verification](PORTING-PARITY.md#november-25-ai-manager-general-keyboard-navigation)

At the shared-defaults checkpoint, 14 of the 30 Java General controls had
direct native counterparts. General's
prompt-history limit, snippet instructions and alternative count now share the
existing stores with Recent prompts and Settings. Native normal, compact and
hosted workflows verified save, discard, boundaries, restart and both directions
of the shared settings. General command keys are handled before focused text
inputs consume them. Formatting, strict Clippy, two navigation tests, six focused
store tests, 431 Manager tests and all 4,421 application tests passed. The
Windows desktop comparison was pending at that checkpoint.
[Shared General defaults](PORTING-PARITY.md#november-25-shared-general-defaults)

The terminal confirmation preference now supports one-shot initial text actions
through the ordinary masked sender. Ask, follow-up turns and requests including
files, memory, web context or a configured CLI retain visible review. The four
terminal AI actions also have native AI menu entries with the existing focused
selection and policy checks. Desktop checks verified default review, direct
submission, discard, restart, compact Save and restoration of review. This adds
a fifteenth native General control with explicit limits on Java attachment
parity. The Windows desktop confirmation workflow remains to be checked.
[Terminal confirmation](PORTING-PARITY.md#november-25-terminal-confirmation-and-native-ai-actions)

General now exposes both default-off Agent message preferences after the chat
terminal actions. New live runs snapshot their defaults and allow setup-only
overrides; Ask forces runtime off. Completed masked debug captures have their
own bounded display and do not change model/journal evidence. Native normal,
compact and hosted Manager checks passed, together with real probe runs showing
and suppressing debug messages. Java's running output chunks remain a functional
gap; the pinned runtime flag has no presentation consumer. There are now seventeen
native General controls, with the explicit diagnostic and earlier request-review
differences retained. Formatting, strict Clippy, 433 Manager and all 4,434
application tests passed. Windows desktop acceptance of these preferences remains open.
[Agent message preferences](PORTING-PARITY.md#november-25-agent-message-preferences-and-bounded-diagnostics)

The live diagnostic continuation now observes the existing bounded command
captures on local, direct SSH, isolated SSH and saved-route paths. Only masked
complete-line snapshots reach the UI; managed replacement rules retain their
completion gate. Current epoch, source and policy checks reject late/revoked
updates. This desktop verified explicitly reviewed running stdout/stderr,
split-token masking, automatic tail following, completion and the short stopped
viewport. Real OpenSSH verified direct/process-worker streaming and use of the
same connection after command cancellation. Formatting, strict Clippy, focused
regressions and the repeated full parallel suite passed 4,438 application tests
(201 regular skips; the new SSH test was explicitly run). A prior six-second
Quick Connect output timeout did not reproduce in the isolated recheck, 24 more
repetitions or that full recheck. Its cause remains unresolved; retain it as a
native acceptance concern. This does not close the remaining Agent GUI matrix.
[Live diagnostics](PORTING-PARITY.md#november-25-live-agent-diagnostics)

The native reliability continuation independently reproduced short-program
output loss when macOS closes a PTY before its first read. A startup slave
descriptor now protects buffered output until the first empty read. Identical
before/after regressions cover both reader APIs, resize, EOF and successful
exit. The continuation also isolated the Quick Connect test's real preference
write after proving that its Sandbox default caused three following Teamwork
tests to reject authentication correctly. Both 256-launch same-process runs,
36 ordinary PTY tests, explicit Seatbelt containment, formatting, strict Clippy
and the final full parallel suite of 4,438 application tests passed. This
desktop's actual Quick Connect dialog launched printf and cat, including paths
with spaces, and retained both outputs after exit code 0. The original isolated
six-second timeout is not causally identified; status, grid, PID and directory
diagnostics now accompany its unchanged assertion.
[Short-command acceptance](PORTING-PARITY.md#november-25-native-short-command-output-and-test-profile-isolation)

Five global Internet defaults now configure the two per-request MCP labels and
three inherited plugin IDs. Explicit profile overrides remain unchanged; changing
the globals invalidates prior web reviews. Native normal/compact, keyboard,
Save/restart and policy-locked saves passed on this desktop. Unicode and blank
normalization match five getters from the actual Java v2.26.0 model. The reviewed
loopback fixture verified seven requests, including two rejected stale providers.
Formatting, strict Clippy, 437 Manager and all 4,445 application tests passed.
At that checkpoint 22 of 30 General controls had native counterparts. The
global SearXNG URL was the next control verified on this Mac.
[Global MCP defaults](PORTING-PARITY.md#november-25-global-mcp-defaults)

The global SearXNG URL is now persisted and required for that integration, taking
the bounded General mapping to 23 of 30 controls. An immutable source trace and
the actual original Java configuration class establish that this is a setup
prerequisite, not a direct HTTP destination. Plugin routing and the independent
profile page endpoint remain unchanged. This desktop verified search, keyboard
input, discard, normalized Save/restart, compact scrolling and policy-locked
saves. The final build repeated the native save/restart/policy checks and passed
12 regular Scheduler execution tests, 438 Manager tests and all 4,447 application
tests, with format and strict application Clippy clean. Existing SearXNG profiles
need the global URL before web review; README now documents this setup step.
[SearXNG prerequisite](PORTING-PARITY.md#november-25-global-searxng-configuration-prerequisite)

The native Agent Design continuation now verifies selected naming prompts,
Unicode names, duplicate/rename, immediate default persistence, same-profile
restart, deletion cancellation and Standard fallback on this desktop against
the actual Java chooser. It fixes the clipped compact Description heading and
keyboard navigation that revealed an inner row without revealing its outer
viewport. Normal, compact, stacked and minimum-size native views were exercised;
Space created the expected owned copy without changing Standard. Format, strict
application Clippy, 138 design tests and all 4,448 application tests passed.
That run reproduced a tooltip overlapping the combination picker and Escape
closing the chooser. The following checkpoint verified both corrections.
[Agent Design desktop continuation](PORTING-PARITY.md#november-25-agent-design-desktop-naming-layout-and-navigation)

The combination picker now enables keyboard navigation and yields Escape to its
open menu. Its opaque hint is suppressed while that menu is open, including the
upward-opening list in minimum Settings. This desktop verified normal, compact
and minimum views against the original Java interaction; the final source passed
two picker regressions, 140 design tests and all 4,450 application tests. Eight
owned app processes and seven shells were closed; private runs and dev artifacts
were removed. The live Agent activity/module matrix remains open.
[Combination picker and Escape](PORTING-PARITY.md#november-25-agent-design-combination-picker-and-escape)

An original-service audit now fixes the contract for the missing always-offer-web
preference: it controls model-side direct Tavily tools, and requires a native
tool-aware completion/review loop before its checkbox can work. Twenty-six
original-service cases verified 32 loopback model requests, both tool types,
three-call and two-round bounds, and eligibility edge cases. That audit found
missing native tool definitions/results and a text stream that rejects tool
calls. The General count stays 23 of 30. The remaining implementation
and acceptance scopes are recorded in the [Agent web-tool contract](PORTING-AGENT-WEB-TOOLS.md).

The native single-turn transport now has typed tool proposals and ordered
call/result history, bounded arguments/history/requests, explicit final tool
omission, and guard/credential/policy checks. Twelve transport tests and five
original/native framing comparisons pass, as do all 4,462 application tests,
formatting and strict application Clippy. Ordinary Agent requests keep tools
absent and reject actual unsolicited calls; empty arrays remain valid. Reviews,
provider dispatch, two-round orchestration, usage aggregation and the saved
preference remained pending at that transport checkpoint. No additional General
control was counted as complete.

Interactive Run now connects those proposals to the existing query/page and
masked-excerpt reviews. Original-task eligibility, two executable rounds,
three-call batches, result/context limits, ordered declined/unsupported results,
usage aggregation and repair history are covered by nine new regressions. The
full application suite passes 4,471 tests with 203 regular skips; format, strict
application Clippy and the native build pass. This macOS desktop verified edited
search, exact-page review, excerpt publication, decline and cancellation in
normal and compact windows. Five actual loopback model requests are retained;
provider output was an explicit debug fixture, not a real Tavily request.
Later native work extended the review workflow to Ask, all three planning
stages, Run triage and interactive Swarm members. The General audit counted
23 of 30 controls at the interactive Run checkpoint. Subsequent Scheduler
runs verified the per-job opt-in, and the November 26 desktop check verified
the saved offering preference. All 30 General controls now have native
counterparts. Configured-provider acceptance remains open.
[Interactive Run web rounds](PORTING-PARITY.md#november-25-interactive-run-model-web-rounds)
[Reviewed Ask](PORTING-PARITY.md#november-25-reviewed-web-tools-in-native-agent-ask) · [Planning and triage](PORTING-PARITY.md#november-25-reviewed-web-tools-in-native-planning-and-triage) · [Interactive Swarm](PORTING-PARITY.md#november-25-reviewed-web-tools-for-interactive-swarm)
· [Scheduler opt-in](PORTING-PARITY.md#november-25-direct-model-web-tool-approval-in-jobscheduler) · [Saved offering preference](PORTING-PARITY.md#november-26-saved-agent-web-tool-offering-preference) · [Provider credential controls](PORTING-PARITY.md#november-26-global-web-provider-credentials)

### Implementation baseline

[PR #35](https://github.com/chardonnay/korTTY_rust/pull/35)
includes device-local vault unlock (`fe110de1`), saved temporary SSH keys
(`cff7d8e7`), reviewed Java key import (`08567961`) and automatic project
reconnect with eligible keys (`b046b261`). It builds on the PR #34 merge
at `10e4ee78`.
Windows ARM64 desktop checks cover the Settings frame and Font and Window
pages, the Connection Manager and selected SSH editor tabs, and specific
AI Manager and Agent Design workflows. The standalone Agent Design editor
already saves changes to a built-in as a custom copy. GGUF and MLX have
owned Configure dialogs. The recorded desktop save and cancel check covered
GGUF. [November 23 review and test scope](PORTING-PARITY.md#november-23-dialog-parity-review)

The follow-up implements the Plan and execution layout, retains the
publication date when registering a Hub MLX model, and adds owned prompts
for naming Agent designs and reviewing GGUF imports and backend changes.
The same checkpoint restores Knowledge Store source outcomes after restart,
copies the complete retained and masked output of the selected Agent step,
and applies the Java matching and ranking rules to Settings and AI Manager.
The GGUF Configure window now sizes to the model path and keeps the action
buttons visible when the form scrolls. The Windows ARM64 comparison also
covered the compact field layout and both native import storage choices.
Knowledge Stores opens with its model inventory loading intact, and a
Windows ARM64 restart restored both manual and automatic source outcomes.
Global Settings groups password rotation, the password requirement and
optional device-local vault auto-unlock under Security. A password
requirement takes precedence, and unavailable or stale device credentials
return to the typed password prompt. The temporary-key switch enables
both Quick Connect and encrypted temporary credentials in the saved SSH
editor. Java backup review can seal supported temporary keys for exact new
saved profiles. The imported lifetime starts at credential review.
The Apple Silicon tests authenticated SSH and SFTP with an imported key.
They also exercised automatic project reconnect after vault unlock and
deferral after expiry. Scheduler jobs now retain a reviewed binding to
eligible temporary SSH keys for the target and any jump host.
[Import verification](PORTING-PARITY.md#november-23-java-temporary-ssh-key-restore)
· [Project reconnect verification](PORTING-PARITY.md#november-23-project-reconnect-with-temporary-ssh-keys)

Security also provides the global session isolation default and shows the
native local-shell and SSH sandbox prerequisites. New local shells, ad hoc
SSH and SFTP, and Teamwork SSH use the default subject to their applicable
managed limits.

The Connection Manager now stores session isolation on folders and offers
inheritance as a separate SSH profile choice. The editor shows the effective
level and its source. Interactive saved SSH launches and Teamwork use the
folder rules. Saved local-shell profiles can inherit the nearest folder or
choose a level directly. Older Rust local profiles keep their global
default. Java-format profile XML preserves explicit None and inheritance.
Java backup restore applies unambiguous isolation levels to exact new
folders. It stages other folder levels, the global default and the
temporary-key option for explicit review in the native editors.
[Connection isolation checkpoint](PORTING-PARITY.md#november-23-connection-and-folder-isolation)
· [Java backup security checkpoint](PORTING-PARITY.md#november-23-java-backup-security-settings)
The Windows ARM64 comparison verified effective isolation in the profile
inspectors and the managed Security display. Native application recovery
reopened a saved local profile in the sandbox under both folder inheritance
and an installed minimum. [Windows isolation checks](PORTING-PARITY.md#november-23-windows-isolation-dialogs-and-launches)
On Apple Silicon, the native application fixture reconnected saved SSH
and Teamwork terminals through a pinned direct OpenSSH route. Saved SSH
picked up a stricter folder rule, and Teamwork retained its reviewed route
and the existing isolation floor. Both replaced the original pane in
place. Windows ARM64 passed 36 focused regressions at that checkpoint.
Apple Silicon, Fedora ARM64 and Windows ARM64 subsequently verified a real
two-hop transport cut and replacement of the original pane. Live Vault
account-password and fresh keyboard-interactive sign-in remain open.
[Initial SSH reconnect checks](PORTING-PARITY.md#november-23-saved-and-teamwork-ssh-reconnect) · [Forwarded loss](PORTING-PARITY.md#december-2-forwarded-ssh-transport-loss) · [Credential and catalog checks](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks)

The [work package notes](#implementation-order) link the implementation,
native checks and product decisions behind the milestones. The
[November 19 audit](PORTING-PARITY.md#november-19-java-release-source-comparison)
records the broader comparison with the tagged Java release.

### Settings implementation and search coverage

| Area | Verified | Remaining acceptance |
| --- | --- | --- |
| D4 · SFTP executable settings | Both searchable fields and their owned file choosers passed Save, Cancel, restart and keyboard Browse on macOS and Windows ARM64. This Mac verified an external edit returned to its original SFTP path, a reviewed rsync transfer, and fresh review after either program changed. [Java Settings](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SettingsDialog.java#L2464-L2540) · [Rust Settings](src/workspace/settings_window/sftp_settings.rs) · [Live transfers](PORTING-PARITY.md#november-24-native-macos-sftp-executable-live-use-acceptance) | This milestone is complete for its recorded desktop and live-transfer cases. |
| D4 · Settings search | The November 26 fixture declared 116 targets and offered 114. Of these, 104 transferred focus. Ten had explicit conditional or read-only dispositions. Native checks include first visits, switches, selectors, sliders, footer actions, Agent Design preview and Theme entry. [Inventory and ten exceptions](PORTING-PARITY.md#november-26-conditional-settings-controls-and-action-anchors) · [Preview and Theme](PORTING-PARITY.md#november-26-settings-preview-focus-and-theme-form-entry) | Exercise restore and imported restore with their prerequisites, and remaining conditional pages and nested dialogs. Check the visible control, focus and Save/Cancel behavior at normal and compact sizes. |
| B4 · AI Manager search | The November 27 inventory exercised 351 search keys in 47 states. It observed 225 offered targets and 158 focused targets. Every offered row rendered, and every focused control was visible. [Recorded inventory](PORTING-PARITY.md#november-27-knowledge-store-and-source-table-keyboard-navigation) | Extend native first-visit, selection retention and keyboard activation checks to the remaining configured-provider and runtime states. [AI Manager workflows](#remaining-ai-manager-native-cases) |

The [November 23 review](PORTING-PARITY.md#november-23-dialog-parity-review)
records the dialog differences. The [November 22 comparison](PORTING-PARITY.md#november-22-design-editing-command-output-and-settings-search)
traces step copying and both search matchers.

### GUI dialog design parity

**Open, highest UI priority. Every Rust GUI dialog with a Java counterpart
must match the design of that dialog in Java v2.26.0.** The current Rust
dialogs have been reported as difficult to scan. Use the tagged Java dialog
as the reference for these corrections.

- **Structure.** Match the navigation, tab and section order, field groups,
  and the sequence of labels and controls. Keep related settings together
  and put advanced options and contextual help where the Java dialog puts them.
- **Visual hierarchy.** Match the typography of headings and labels, theme
  colors, icon placement, field alignment and widths, and spacing within
  and between groups. Match the placement and order of primary, secondary
  and cancel actions.
- **Resizing.** Compare the initial window size, which regions grow or scroll,
  and where the action buttons sit. At small window sizes and higher display
  scaling, labels and fields must remain readable and all actions reachable.
- **Verification.** Inventory the dialogs from their normal menu entries.
  Start with Settings, Connection Manager and its connection editor, AI
  Manager and the Agent Design chooser. Include Scheduler, SFTP and the
  remaining dialogs. For each, compare Java and Rust screenshots side by
  side on the same platform, with the same state, language, theme, window
  size and display scale. Record those conditions, correct visible
  differences, and verify the revised
  layout on the native desktops covered by V2. For a Rust-only dialog,
  follow the grouping and action placement of the closest Java workflow.

The [tagged Java dialog sources](https://github.com/chardonnay/korTTY/tree/v2.26.0/src/main/java/de/kortty/ui)
and the [native acceptance matrix](#native-acceptance-and-release-gates)
define the reference and target platforms for this work.

The shared Settings frame and Font page now follow the Normal Java design.
The Window page groups tool-window hosting with window preferences. A
Windows ARM64 comparison covered both pages, search result focus, the
font-size preview and cancellation. A direct-start recheck confirmed the
Font field order. Rust has 18 tabs and shows an overflow menu when the
full strip exceeds the available width. Java has 21 sections. The first
Security comparison covered the master-password group and both search
results. Control styling and deeper Settings pages still need visual
work. [Desktop comparison](PORTING-PARITY.md#november-22-java-dialog-design-on-windows-arm64)

#### December 1 Settings frame and Font controls

The shared frame uses the Primer Light header, outlined navigation controls
and blue active-tab rule. Previous, Next and the contextual manual can be
reached from the keyboard. The section overflow keeps every Rust section
available at smaller widths. Font Family, Font Size and Preview share an
aligned label column that is measured in the active UI font. The editable
8–72 font-size stepper updates the terminal preview and can recover an
invalid draft by stepping from the last valid size.
The paired Java and Rust captures cover Normal and Primer Light on Apple
Silicon. The 620 × 450 Rust window was exercised on both Fedora backends
and on Windows ARM64. The compact Windows desktop verified search focus
and stepping the terminal font to 21, with the preview updating.
[Settings frame and Font evidence](PORTING-PARITY.md#december-1-settings-frame-and-font-controls)

A later desktop comparison found that Windows rendered the previous and
next triangles as colored emoji. The Settings frame and the Appearance
design selector now use the same text-only triangles as the Connection
Editor. Settings search uses a translucent theme accent to mark a result
while preserving the surrounding page surface and label colors. The
Normal macOS Export capture shows the watermark labels after search.
[Settings desktop follow-up](PORTING-PARITY.md#december-3-settings-search-and-navigation)

#### December 1 Appearance settings

The Appearance page groups the UI font size and automatic display matching
on the same row where space permits. The read-only spinner advances in
steps of five percentage points in the 80–160% range. Automatic mode displays the effective scale and
disables the spinner while retaining the manual value. The design selector
and step buttons update a fixed-size preview with all 16 original v2.26.0
images. Default shows the placeholder in the same card. The chat profile,
design, animation and scale choices apply after Settings Save.
Wayland now initializes the saved automatic scale from an available output
when the new window has not entered an output yet. The 2560 × 1440 test
desktop retained 110% after restart. The compact Windows ARM64 desktop
verified the Font Size and Match display resolution row, the design
selector, and stepping the manual draft from 100% to 105%. Windows
automatic scale after restart and live profile changes in open AI Chat
and Swarm remain open.
[Appearance settings evidence](PORTING-PARITY.md#december-1-appearance-settings)

#### December 1 Video and Export settings

The released Java Settings dialog was captured on Apple Silicon using the
Normal design at 1120 × 1080 client pixels and Primer Light at 1000 × 960.
Rust Video now follows the reference's two-checkbox layout with help on
each control. The managed recording notice is shown when recording is
unavailable. Rust Export now aligns the text, color and help rows and
limits the separators to the form width. Saving from another tab with
an invalid watermark color switches to Export and focuses the exact
field while retaining the draft.

On Apple Silicon, all 139 Settings tests passed, including correction
from the focused color field in a 620 × 450 interface. The same test
binary passed 19 AI Manager search tests, including the conditional
control inventory. [Settings tests](target/verification/20261201-settings-export-video/settings-final.log) · [AI Manager search tests](target/verification/20261201-settings-export-video/ai-manager-search.log)

Native Rust captures at the same client sizes show the revised spacing
and field alignment. The Normal 1120 × 700 and Primer Light 620 × 450
walkthroughs also rejected a five-digit color on Save from the Video tab.
The next keystroke corrected the color in Export and Save persisted its
value after restart. The 620 × 450 run verified Cancel and the persistence
of both Video settings. [Rust Normal Export](target/verification/20261201-settings-export-video/normal-java-size-export.png) · [Rust Primer Light Export](target/verification/20261201-settings-export-video/compact-java-size-export.png) · [Compact validation](target/verification/20261201-settings-export-video/compact-invalid-save.png) · [Video after restart](target/verification/20261201-settings-export-video/compact-video-restart.png) · [Verification record](target/verification/20261201-settings-export-video/verified-results.json)

The watermark uses the same standard and custom color palette as the
Connection Editor. It retains direct hex entry and opens an owned
custom editor with HSB, RGB and Web modes. Applying a color updates
the Settings draft. Settings Save persists the draft. Fedora ARM64 X11
and Wayland passed the guided Video and Export review, cross-tab
validation, Save, restart and Cancel. Windows ARM64 verified the compact
forms and the focus return to the invalid watermark field. Its test
showed the corrected color in the draft. The final Save left the dialog
open and the private profile retained its starting values. A follow-up
traced this to the Windows cursor re-entering the window at identical
coordinates. The native event loop now emits the move event on re-entry.
Windows ARM64 passed the corrected Save, restart and Cancel with both
Save clicks at the same screen pixel and the cursor parked outside the
window between them.
[Native desktop checkpoints](PORTING-PARITY.md#december-3-settings-search-and-navigation) · [Windows cursor re-entry regression](PORTING-PARITY.md#december-3-windows-cursor-re-entry-at-the-same-position)
[Java Normal Export](target/verification/20261201-settings-export-video/java-normal/export.png) · [Java Normal Video](target/verification/20261201-settings-export-video/java-normal/video.png) · [Java Primer Light Export](target/verification/20261201-settings-export-video/java-compact/export.png) · [Java Primer Light Video](target/verification/20261201-settings-export-video/java-compact/video.png)

Apple Silicon verified the palette at 1120 × 700 and 620 × 450. Normal
applied cyan, discarded a custom edit, saved a Web value and reopened
with that value after restart. Primer Light opened the custom editor
from the palette with Enter, closed the child with Escape and discarded
the later preset change with Settings Cancel.
[Normal palette](target/verification/20261201-settings-watermark-backup/normal-palette.png) · [Compact palette](target/verification/20261201-settings-watermark-backup/compact-palette.png) · [Custom draft](target/verification/20261201-settings-watermark-backup/normal-custom-code.png)

#### Backup and Logging settings

The December 1 paired Backup and Logging captures establish the
comparison. Rust Backup now presents both password and OpenPGP encryption
modes, with the corresponding selectors before the automatic schedule.
Only the selected mode accepts credential, recipient and management
actions. The same radio group supports keyboard selection after Settings
search. Apple Silicon at 620 × 450 verified mode switching by keyboard,
and the selected encryption mode and directory after Save and restart.
That run used the earlier embedded folder browser.
[Compact Backup](target/verification/20261201-settings-watermark-backup/compact-openpgp-keyboard.png) · [Verification record](target/verification/20261201-settings-watermark-backup/verified-results.json)

The Apple Silicon suite passed 142 Settings tests and two existing
keyboard and draft regressions for the shared connection palette.
[Settings tests](target/verification/20261201-settings-watermark-backup/settings-final.log) · [Connection palette tests](target/verification/20261201-settings-watermark-backup/shared-palette.log)

Backup, Application Log and Session Journal now open an owned platform
directory chooser, matching the tagged Java application. Selecting a
folder changes its Settings draft. Settings Save persists the path.
The Settings dialog checks policy both when opening the chooser and
when receiving its result.

Logging puts the summary and clickable-link switches above the editable
interval and both profile selectors, in Java order. The interval and
local profile changes remain in the Settings draft until Save. The Rust
interval continues to accept saved values up to 1,440 minutes.
A change that requires new outbound authority opens the shared summary
review with the selected profiles. Approving it applies the review's own
choices and returns to Logging with the other Settings drafts available
for Save. **Advanced summary settings…** opens the same Session Journal
Manager review for evidence, title requests and source-specific approvals.
[Java Backup](target/verification/20261201-settings-backup-logging-reference/java-normal/backup.png) · [Java Logging](target/verification/20261201-settings-backup-logging-reference/java-normal/logging.png) · [Shared folder chooser](src/workspace/settings_window/folder_picker.rs) · [Summary review](src/workspace/journal_access/summaries.rs)

Apple Silicon verified the application and journal directories at
1120 × 700 and the three Browse entry points in 620 × 450 Primer Light.
Cancelling the compact Backup picker returned focus to its folder field.
Both Logging drafts survived Escape from the summary review. The review
saved a 17-minute interval separately. After Settings Save and restart,
the new folders and interval reopened, and the application log wrote into
the selected private folder. The compact Journal and Backup paths also
passed Save. In the compact summary review, the interval retained its
visible label, zero minutes showed a validation message and disabled
Save, and the corrected value reopened after restart.
[Native results](target/verification/20261201-settings-native-folders-logging/native-results.json) · [Logging after restart](target/verification/20261201-settings-native-folders-logging/normal-logging-restart.png) · [Compact Backup focus](target/verification/20261201-settings-native-folders-logging/compact-backup-cancel-focus.png) · [Compact Journal folder](target/verification/20261201-settings-native-folders-logging/compact-journal-folder-return.png) · [Compact interval after restart](target/verification/20261201-settings-native-folders-logging/compact-review-labeled-restart.png)

The focused Apple Silicon run passed 172 Settings, journal summary and
terminal logging tests. It verified that Enter reopens the summary review
after Escape, and covered stale folder results and policy changes. The
private LM Studio TLS integration fixture remained ignored.
[Focused tests](target/verification/20261201-settings-native-folders-logging/focused-tests.log)

On commit `b2e68b9`, native Apple Silicon Normal and compact Primer Light
confirmed that Escape restores visible focus to **Interval and AI
profiles…**. Enter reopens the review after Escape, Space reopens it after
Cancel, and keypad Enter reopens it after Save. In both designs, Tab from
the application log folder field and Enter opened the platform picker.
Escape cancelled it and returned visible focus to the folder field. The
earlier attempted Enter carried a Command modifier from the test driver.
The repeat explicitly cleared the modifier and confirmed the behavior
with the uninstrumented build.
[Native key results](target/verification/20261201-settings-journal-native-keys/verified-results.json) · [Compact focus after Escape](target/verification/20261201-settings-journal-native-keys/compact-baseline-after-escape.png) · [Normal review after Enter](target/verification/20261201-settings-journal-native-keys/normal-baseline-after-enter.png)

The same commit passed 172 focused Rust tests on Windows ARM64, including
the keyboard reopening, stale chooser result, policy change and retained
journal draft cases. The private LM Studio TLS integration fixture remained
ignored. The runner removed the copied sources, build outputs and test files.
[Windows focused tests](target/verification/20261201-settings-journal-windows-arm64/windows-focused.log) · [Windows cleanup](target/verification/20261201-settings-journal-windows-arm64/cleanup.log)

After moving the three controls into Logging, Apple Silicon passed 174
focused Settings, journal summary and terminal logging tests. Native
Normal at 1120 × 1080 checked the rows against the tagged Java layout and
verified Save, Cancel and restart for the local choices. Primer Light at
620 × 450 verified the interval's arrow keys and Tab/Enter activation of
both selectors. Selecting HTTPS and pressing Settings Save opened the
review. Cancel preserved the saved local choice. Approval saved the
selected recording scope separately from the other Settings draft.
Changing automation from local to inheriting that HTTPS profile required
a separate approval for the new scope. The final build kept the selected
profile names visible when summaries were switched off. The compact
restart reopened the edited interval and inherited local profile.
[Focused tests](target/verification/20261201-settings-inline-summary/final-tests.log) · [Native results](target/verification/20261201-settings-inline-summary/desktop-flow.json) · [Normal Logging](target/verification/20261201-settings-inline-summary/normal-logging-final.png) · [Disabled summary controls](target/verification/20261201-settings-inline-summary/normal-logging-with-summaries-off.png) · [Compact Logging after restart](target/verification/20261201-settings-inline-summary/compact-final-controls-after-restart.png) · [Outbound scope review](target/verification/20261201-settings-inline-summary/normal-automation-inherit-review.png)

Windows ARM64 and Fedora 44 ARM64 repeated the native Logging workflow on
`6228ef8`. The Windows console session used 125% scaling and a maximized
Settings window for the outbound reviews. Fedora ran separate Sway Wayland
and Xvfb/Openbox X11 sessions with the GTK file chooser portal. Xwayland
was disabled in Sway.

On all three desktops, both folder choosers accepted a different folder.
Canceling the journal chooser retained its draft path. The interval of 17
minutes, the selected folders and the two local profile choices persisted
across restart. On Windows and Fedora X11, dismissing the first HTTPS
review and the Settings draft preserved the saved local choices and
seven-day retention. All three desktops kept Save disabled until automatic
recording summaries were explicitly enabled. Approving the recording
profile kept automation on its local profile and left the retention draft
pending. Switching automation to inherit the recording profile prompted a
second review. After that approval and a separate Settings Save, restart
retained HTTPS profile 2, the inherited automation approval and eight-day
retention.

At 620 × 450 in Windows Primer Light, Up changed the interval and Tab
and Enter opened both profile pickers. Save and restart retained the
six-minute interval and both local selections.

[Windows final preferences](target/verification/20261201-settings-inline-summary-windows/final-state.jsonl) · [Windows automation review](target/verification/20261201-settings-inline-summary-windows/normal-automation-inherit-review.png) · [Windows compact selections](target/verification/20261201-settings-inline-summary-windows/compact-keyboard-draft.png) · [Windows cleanup](target/verification/20261201-settings-inline-summary-windows/cleanup.log) · [Fedora X11 after restart](target/verification/20261201-settings-inline-summary-fedora/x11-final-after-restart.png) · [Fedora Wayland after restart](target/verification/20261201-settings-inline-summary-fedora/wayland-final-after-restart.png) · [Fedora cleanup](target/verification/20261201-settings-inline-summary-fedora/cleanup.log)

#### December 1 Messaging and Updates settings

The tagged Java Messaging page groups coding agent and terminal notifications
separately. Rust now follows that order and uses two editable duration
spinners, with ranges of 1–3,600 seconds for command completion and
5–3,600 seconds for silence. Search focuses each duration independently.
Save switches to Messaging and focuses an invalid active draft. Command
completion depends on command marks and desktop notification policy.

The Updates page uses an integer slider from one to thirty days, with a
visible cadence. Turning automatic checks off keeps the selected cadence
visible and disables the slider. Managed policy also disables the controls.
The installed release source and background-check status remain visible.
New Rust profiles retain the explicit opt-in for automatic checks.
[Java Messaging](target/verification/20261201-settings-messaging-updates/java-normal/messaging.png) · [Java Updates](target/verification/20261201-settings-messaging-updates/java-normal/updates.png)

Apple Silicon passed 148 Settings tests, seven terminal notification tests
and six background update tests. The Settings cases cover search and
keyboard adjustment, invalid duration handling, policy changes during a
draft and persistence after Save.
[Settings tests](target/verification/20261201-settings-messaging-updates/settings-tests.log) · [Runtime tests](target/verification/20261201-settings-messaging-updates/runtime-tests.log)

In the native Normal window, Save from Updates returned to the invalid
3,601-second command runtime and focused its input. Correction and a second
Save persisted 47 seconds for command completion and 55 for silence. The saved
14-day update interval remained visible with automatic checks off. In
Primer Light at 620 × 450, Settings search and the arrow keys adjusted both
duration fields. End and Left moved the update slider to 29 days. Cancel
preserved the saved values. Final captures at 1120 × 1080 Normal and
1000 × 960 Primer Light verified the headings and slider width against the
Java layout. Restart retained 47 seconds, 55 seconds and the inactive
14-day cadence. Strict Clippy passed for the final native preview build.
[Invalid draft and focus](target/verification/20261201-settings-messaging-updates/normal-invalid-save-returned-to-messaging.png) · [Compact command runtime](target/verification/20261201-settings-messaging-updates/compact-keyboard-draft.png) · [Compact silence duration](target/verification/20261201-settings-messaging-updates/compact-silence-keyboard-draft.png) · [Compact update slider](target/verification/20261201-settings-messaging-updates/compact-final-updates-enabled.png) · [Settings after restart](target/verification/20261201-settings-messaging-updates/normal-final-messaging.png) · [Saved update cadence](target/verification/20261201-settings-messaging-updates/normal-final-updates-disabled.png)

Windows ARM64 passed all 148 Settings tests on the functional snapshot
before the final heading font and slider width refinements. This run used
the native ARM64 toolchain and the repository's isolated test profile.
[Windows tests](target/verification/20261201-settings-messaging-updates-windows/settings-tests.log) · [Windows source snapshot](target/verification/20261201-settings-messaging-updates-windows/source.json) · [Windows cleanup](target/verification/20261201-settings-messaging-updates-windows/cleanup.log)

Fedora 44 ARM64 key-based SSH is working. The first build exceeded the
guest's memory and the kernel terminated `rustc`. With one Cargo job and
debug information disabled, GNU `ld` rejected the resulting test binary
with `R_AARCH64_CALL26` relocation overflows before any test ran. Both
failed runs removed their guest scratch files. Fedora's signed LLD 22.1.8
packages linked the newer Editor settings snapshot on the same VM. All
151 Settings tests passed, including Messaging and Updates, along with
seven terminal-link tests. The build, linker files and source copy were
removed afterward.
[Fedora kernel log](target/verification/20261201-settings-messaging-updates-fedora/kernel-oom.log) · [GNU linker retry](target/verification/20261201-settings-messaging-updates-fedora-retry/settings-tests.log) · [Retry cleanup](target/verification/20261201-settings-messaging-updates-fedora-retry/cleanup.log) · [LLD smoke test](target/verification/20261201-settings-messaging-updates-fedora-retry/lld-smoke.log) · [Fedora ARM64 results](PORTING-PARITY.md#december-1-fedora-arm64-settings-and-terminal-links-with-lld)

Native desktop walkthroughs of these two pages remain open on Windows ARM64
and Fedora. Replay the invalid-duration focus recovery and the compact
update slider flow on each desktop.

#### December 1 Terminal settings

The December 1 tagged Java Terminal captures show separate Columns, Rows
and Scrollback spinners before the scrollback memory slider. Encoding,
bold text and the basic terminal switches precede Keyword highlighting,
Links and Paste Protection. Rust uses these groups in the same order and
has three separate editable spinners with independent search targets.
Leave either dimension blank for automatic sizing. Scrollback accepts
100 to 100,000 lines and steps by 1,000. The separate SSH and serial
encodings and the clipboard policy controls remain available.
[Java Normal Terminal](target/verification/20261201-settings-terminal-reference/java-normal/terminal-top.png) · [Java Primer Light Terminal](target/verification/20261201-settings-terminal-reference/java-light/terminal-top.png) · [Java Terminal groups](target/verification/20261201-settings-terminal-reference/java-normal/terminal-middle.png)

The macOS comparison uses the Java client sizes of 1446 × 1080 Normal
and 1449 × 960 Primer Light. The upper fields share a control column,
and the explanatory text is available as tooltips. The native Normal
dialog returned to the invalid Rows and Scrollback fields when Save was
pressed from Messaging. Corrections made from the focused fields persisted
81 columns, 48 rows and 12,500 lines across restart. In Primer Light at
620 × 450, search and arrow keys adjusted all three spinners. Cancel
retained automatic dimensions and the default scrollback after restart.
[Normal](target/verification/20261201-settings-terminal/normal-terminal-top.png) · [Primer Light](target/verification/20261201-settings-terminal/light-terminal-top.png) · [Rows validation](target/verification/20261201-settings-terminal/normal-invalid-rows.png) · [Scrollback validation](target/verification/20261201-settings-terminal/normal-invalid-scrollback-final.png) · [Compact draft](target/verification/20261201-settings-terminal/compact-terminal-draft.png) · [Native results](target/verification/20261201-settings-terminal/native-results.json)

The lower page now uses the same label and control columns. Edit Rules
sits beside the bounded Default rule set selector, and the Quick Select
fields align with the paste controls. Save reveals and focuses invalid
Quick Select input even when pressed from another page. The paste-size
warning, paste line delay and SSH keepalive interval use editable spinners.
Their arrow increments are 1 KiB, 10 ms and 5 seconds respectively. The
keepalive interval remains visible when disabled and retains the last valid
value. The paste warning options continue to reflect the policy floor.

At 620 × 450 in Primer Light, Save from Messaging returned focus to
duplicate Quick Select letters, a malformed pattern and an out-of-range
paste warning in separate attempts. Corrections persisted 12 KiB, 75 ms,
the Quick Select draft and a disabled 65-second keepalive across restart.
Cancel then discarded a change to 13 KiB.
[Quick Select validation](target/verification/20261201-terminal-lower-settings/compact-invalid-quick-select.png) · [Pattern validation](target/verification/20261201-terminal-lower-settings/compact-invalid-pattern.png) · [Paste validation](target/verification/20261201-terminal-lower-settings/compact-invalid-paste-limit.png) · [Disabled keepalive](target/verification/20261201-terminal-lower-settings/compact-keepalive-after-restart.png) · [Saved and discarded drafts](target/verification/20261201-terminal-lower-settings/functional-native-results.json)

At the Java client sizes in Normal and Primer Light, the rule set selector
uses the control column and the pattern editor is capped at 560 pixels.
At 620 × 450 it fits the available column. The final compact build returned
focus to the malformed pattern and accepted its correction from the keyboard.
[Normal](target/verification/20261201-terminal-lower-settings/normal-lower-settings-final.png) · [Primer Light](target/verification/20261201-terminal-lower-settings/light-lower-settings-final.png) · [Compact pattern focus](target/verification/20261201-terminal-lower-settings/compact-final-pattern-focus.png)

Cmd/Ctrl-click on a printed path or an explicit OSC 8 file link now opens
the file in the native Editor. The context menu offers Open File and Copy
Path. Printed paths follow the detection setting and can retain a line and
column across a terminal wrap. Explicit OSC 8 file links work with printed
link detection disabled. Named file authorities are checked against the
local or connected SSH pane, and file access uses the same local or SFTP
editor route and policies as Quick Select.
[Java terminal link routing](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/TerminalView.java#L7687-L7726) · [Native link recognition](src/terminal_links.rs) · [Native terminal file opener](src/workspace/terminal_file_access.rs)

Apple Silicon verified Cmd-click on both link types in a local shell and
in a pinned OpenSSH connection. The SFTP editor showed the remote file
contents, and both printed paths opened at line 2, column 3. The context
menu also opened the remote file. Fedora ARM64 passed the seven focused
terminal-link tests. Repeat the native gestures on Fedora Wayland and X11
and on Windows ARM64, including a Windows drive-letter path.
[Native file-link results](PORTING-PARITY.md#december-1-terminal-file-links) · [Fedora ARM64 tests](PORTING-PARITY.md#december-1-fedora-arm64-settings-and-terminal-links-with-lld)

Windows ARM64 passed 149 focused Settings tests on the upper-control
functional snapshot. The scratch source and build were removed afterward.
The final layout still needs native desktop checks on Windows ARM64 and
Fedora.
[Windows snapshot](target/verification/20261201-settings-terminal-windows/source.json) · [Windows tests](target/verification/20261201-settings-terminal-windows/settings-tests.log) · [Windows cleanup](target/verification/20261201-settings-terminal-windows/cleanup.log)

#### December 1 Editor settings

Java puts the inherited font and color explanation above the 150-pixel
cursor-style and cursor-color controls. The native form uses the same order,
aligns the controls and provides a standard color palette and a separate
custom color dialog. Hex entry and Reset color are available in the color
row. The palette scrolls when the window cannot fit all the swatches and
the custom color action together. Standard and custom colors change the
Settings draft. Save applies the selected cursor style and color to the
File Editor.
[Java Normal](target/verification/20261201-settings-editor-color/java-normal/editor.png) · [Java Primer Light](target/verification/20261201-settings-editor-color/java-light/editor.png) · [Native Editor settings](src/workspace/settings_window/editor_settings.rs)

Apple Silicon verified the form at the Java reference client sizes and
the palette at 620 × 450 in Primer Light. The compact custom color survived
Save and restart, and Cancel discarded a later Reset color. The Settings,
custom color and Editor caret suites passed 158 tests. Fedora ARM64 passed
all 151 Settings tests. Repeat the native desktop workflow on the other
platforms.
[Native Editor verification](PORTING-PARITY.md#december-1-editor-cursor-settings) · [Fedora ARM64 tests](PORTING-PARITY.md#december-1-fedora-arm64-settings-and-terminal-links-with-lld)

#### December 1 Snippet Editor settings

The form follows the Java order for font, colors, cursor, completion
shortcut, analysis history and stored source. Font size and analysis
history use editable spinners with bounds of 0–72 and 1–20. Zero inherits
the terminal font size. The color pickers show the effective inherited
swatches and offer standard colors, custom colors and Inherit. The three
channels keep independent overrides and still accept hex input. Save
returns to and focuses an invalid draft. The history impact preview updates
with the current valid draft and leaves the stored reports in place.

Stored source uses an exact byte field and displays its managed limit.
The native version-history limit, alternative count, line numbers, word
wrap, preview and additional-instructions option remain available after
the Java form fields. The tagged Java prewarm switch controls its embedded
Monaco WebView.
[Java Normal](target/verification/20261201-settings-snippet-editor/java-normal/snippet-editor.png) · [Java Primer Light](target/verification/20261201-settings-snippet-editor/java-light/snippet-editor.png) · [Native controls](src/workspace/settings_window/snippet_editor_settings.rs)

Apple Silicon verified the matched client sizes and the 620 × 450 compact
form. Save from another tab returned focus to the invalid analysis limit.
Correction, both standard text colors and the selected font size survived
restart. In the compact window, Custom Color opened with the inherited
File Editor color. Its override survived restart, Cancel discarded a later
Inherit selection, and a subsequent Save restored inheritance.
[Native Snippet Editor verification](PORTING-PARITY.md#december-1-snippet-editor-settings)

Fedora ARM64 repeated the compact workflow on X11 and Wayland. Both
returned focus to the invalid field, persisted a four-report limit,
17-point text and cyan foreground, and discarded a later Inherit draft.
All 153 focused Settings tests passed on Fedora. The Windows ARM64
desktop also returned focus to the invalid history field from Editor
and reopened a saved four-report limit.
[Fedora desktop results](PORTING-PARITY.md#fedora-native-snippet-editor-settings) · [Windows desktop results](PORTING-PARITY.md#windows-arm64-colors-and-snippet-editor-settings)

#### December 1 terminal Colors settings

The Colors tab follows the Java order for color profile, text, background,
cursor, cursor blink, selection and terminal colors. The Normal and Bright
rows expose all 16 ANSI swatches in separate compact selectors. All 20
color selectors share the native preset palette and custom color dialog.
The four main colors retain direct hex entry. The Web tab in Custom Color
accepts exact hex values for ANSI swatches.

A selected profile supplies text, background and cursor colors. Selection
and ANSI overrides stay independent of the profile. Disabling terminal
colors disables both ANSI rows and retains the overrides. Save returns to
Colors and focuses an invalid hex field so it can be corrected in place.
[Java Normal](target/verification/20261201-settings-colors/java-normal/colors.png) · [Java Primer Light](target/verification/20261201-settings-colors/java-light/colors.png) · [Native Colors settings](src/workspace/settings_window/color_settings.rs)

Apple Silicon verified the reference sizes and the compact 620 × 450
form. The invalid text color could be corrected after Save returned
focus to it from another section. The compact profile selection, selection
color, cursor blink and custom Bright Red override survived restart.
All 154 Settings tests and the shared color conversion test passed.
[Native Colors verification](PORTING-PARITY.md#december-1-terminal-colors-settings)

Windows ARM64 verified the Bright Red custom color dialog, restart
persistence and Cancel after switching off terminal colors. The same
source passed all 154 Settings tests. The initial capture showed that the
Color Profile label needed more room at 125% display scaling. The final
layout kept the label on one line in the compact window. The color dialog
recovered from a saved 224-pixel height and reopened at the same size
after restart. Both the keyboard and pointer confirmed a custom color.
The final revision passed all 154 Settings tests and the two focused
color picker and dialog geometry tests on Windows ARM64.
[Earlier Windows desktop results](PORTING-PARITY.md#windows-arm64-colors-and-snippet-editor-settings) · [Final Windows layout](PORTING-PARITY.md#windows-arm64-compact-color-dialog)

On Fedora ARM64, X11 retained the color profile, selection, cursor blink
and Bright Red override through restart. Mutter Wayland clipped the
fixed-size custom dialog's footer. The follow-up places the three actions
below a scrollable color editor and widens the Colors labels. Both Linux
desktops repeated pointer-based color selection and retained the settings
through restart and Cancel. A separate minimum size addresses the height
Mutter lost on successive openings. Fedora X11, Fedora Wayland and Apple
Silicon reopened the color dialog at a stable size with a 224-pixel height
seeded in its remembered geometry. Fedora ARM64 and Apple Silicon each
passed 156 targeted tests on the final source.
[Fedora desktop comparison](PORTING-PARITY.md#fedora-arm64-colors-settings)

#### December 1 terminal Themes settings

The theme inventory and adjacent sample now grow with the Settings
viewport. The Add, Edit, Duplicate and Delete actions remain below the
inventory, with Java import and export following the list. The preview
uses the open Settings draft's color profile, cursor and ANSI overrides.
It updates after a Colors change before Settings Save and previews the
custom terminal colors when no profile is selected. The Agent background,
Run and error samples display the selected theme's resolved Agent colors.

The packaged Java comparison and the Apple Silicon Normal and Primer
Light captures cover the same client sizes. An unsaved ANSI change
recolored the preview, and Save kept it through restart. Primer Light
reopened with the selected font preference. Both Fedora backends reached
the palette and theme actions at 620 × 450 and retained their ANSI changes
after restart. The exact inventory styling, title fonts and separate Java
theme editor layout were the next V2 items after this comparison.
Apple Silicon and Fedora ARM64 each passed all 154 Settings tests on the
Themes revision.
[Java comparison and native results](PORTING-PARITY.md#december-1-terminal-themes-settings)

#### December 1 owned theme editor

Add, Edit and Duplicate open an owned theme form with the Java default
client size of 520 × 740. The scrollable body orders name, font family,
editable font size, the three terminal colors, cursor style and six
Agent colors. The Rust live preview and background image editor follow
those fields. Save and Cancel stay in the footer. The shared palettes
open from the swatches and offer a separate custom color dialog. An Agent
swatch can return to its derived value through Inherit. Saving the child
updates the Settings draft. Settings Save persists the theme and Settings
Cancel discards it.

The Settings inventory uses the UI font, a distinct Primer Light
selection surface, design-specific row density and centered actions.
Apple Silicon, Fedora X11 and Fedora Wayland exercised keyboard focus at
420 × 340. Tab revealed the focused Agent border swatch while the footer
remained visible. macOS and Fedora passed 154 Settings tests each. The
native runs covered the two Save steps, restart and cancellation.
Windows ARM64 verified the native owner and input chain at 125% display
scaling, including the custom color dialog and the return of input at
each close. The final Windows form also passed the 420 × 340 keyboard
check. The Settings suite passed 154 tests before the ownership
follow-up, and all five focused Win32 tests passed after it.
[Java Normal New Theme](target/verification/20261201-settings-themes/java-normal/new-theme.png) · [Java Primer Light New Theme](target/verification/20261201-settings-themes/java-light/new-theme.png)
[Owned theme editor results](PORTING-PARITY.md#december-1-owned-theme-editor)

#### December 1 Window settings

The Window page uses the Java section order and aligns the Toolbar, Session
Restore and Fixed Window Geometry control rows. Compact clients wrap the
geometry fields and preserve the search focus target for each field.
Encrypted output uses 100-line keyboard and spinner steps within the
100–5000 range. Save with invalid input reveals the whole row, including its
range error. Fixed Window Geometry supports signed monitor positions
and maximized startup. Apple Silicon, Fedora X11 and Fedora Wayland
passed the compact validation and restart flows. A Windows ARM64 desktop
recheck for this update is due.
[Window Settings evidence](PORTING-PARITY.md#december-1-window-settings)

#### December 1 Security and Keyboard settings

The Security form wraps imported setting reviews and shows the locked
vault warning when an existing vault has both startup unlock options off.
Apple Silicon, X11 and Wayland verified explicit adoption of the Java
isolation and temporary SSH key settings, Save, restart and Cancel.
The existing managed-policy checks cover locked switches and the
minimum isolation level.

The Keyboard table supports Up, Down, Home and End and reveals the
selected row. Tab navigates out of the focused recorder, and Escape
returns focus to the table. Save reveals shared shortcuts and prevents
a conflict from reaching persistence. Apple Silicon, X11 and Wayland
verified conflict review, corrected recording, restart and activation
from the main window. The Mac also exercised the compact controls at
160% UI scale in that run.
[Security and Keyboard evidence](PORTING-PARITY.md#december-1-security-and-keyboard-settings)

The December 2 Keyboard table fills the room available between the
filters and the recorder. Its header stays above the action list and
shares the four column widths with the rows. Normal uses denser rows
than Primer Light. The right-aligned Reset All and the recorder actions
use the form button styles. The compact form scrolls inside the Settings
window while its Save and Cancel stay in view. Apple Silicon verified
the two matched sizes and compact Remove, Reset and Save. Fedora X11,
Wayland and Windows ARM64 verified compact filtering and shortcut
recording. Windows also verified the saved shortcut after restart.
The 160% follow-up on Apple Silicon and Windows ARM64 verified that
scrolling the compact viewport reveals the action rows and editor controls.
The table keeps the header in view while its list scrolls. The next
comparison closed the clipped-cell finding on Apple Silicon and Windows
ARM64. Column widths accommodate the current text and horizontal scroll
moves the header and rows together. The Fedora X11 and Wayland sessions
both confirmed the complete New Tab shortcut at 160% and saved its
removal from the scrolled table.
[Keyboard table verification](PORTING-PARITY.md#december-2-keyboard-settings-table)
[Scaled Keyboard on Apple Silicon](PORTING-PARITY.md#december-2-compact-keyboard-settings-at-160-scale) · [Scaled Keyboard on Windows ARM64](PORTING-PARITY.md#december-2-windows-arm64-compact-keyboard-settings-at-160-scale) · [Measured column widths](PORTING-PARITY.md#december-2-keyboard-settings-column-widths)

#### Other Settings pages

The SFTP worktree changes implement editable timeout, parallel-transfer and
ZIP compression controls and search targets. The Windows ARM64 and Apple
Silicon logs initially reported 108 focused tests passed. The subsequent
paired Windows ARM64 comparison and macOS compact-layout recheck completed
executable settings acceptance, followed by real macOS editor writeback and
reviewed rsync transfer. The shared form now follows the reference row
widths on Apple Silicon and Fedora X11. Primer Light shows its validation
messages within the search highlight. Fedora X11 and Wayland verified
search, range errors, keyboard correction, Save, restart and Cancel for
parallel transfers and ZIP compression. Apple Silicon also checked idle
timeout retention, ZIP path validation and the rsync field at 160% in the
compact window. Windows ARM64 verified the revised compact presentation,
focused range errors, keyboard correction, Save, fresh launch and Cancel
for parallel transfers and compression.
[SFTP Settings evidence](PORTING-PARITY.md#november-24-sftp-settings-layout-and-search)
[Updated SFTP presentation and validation](PORTING-PARITY.md#december-1-sftp-settings-presentation-and-validation) · [Windows ARM64 compact check](PORTING-PARITY.md#december-2-windows-arm64-compact-sftp-settings)

Java Resources selects a packaged JVM launch profile. Balanced uses a
2 GiB G1 heap. High sizes the heap to 50% of detected physical memory and
Maximum uses 75% with ZGC, subject to the 2 GiB floor. The native port
handles memory at the workloads that consume it. Terminal Settings has a
scrollback memory limit and idle compression, which apply to existing and
new streams. Local AI Setup uses detected physical memory in its model
recommendations, and AI Manager warns before starting a managed model whose
estimated memory use approaches available physical RAM. These controls are
the native disposition for JVM Resources under the recorded port scope.
[Java Resources](target/verification/20261201-settings-editor-color/java-normal/resources.png) · [Java profile calculation](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/model/JvmResourceProfile.java) · [Native host detection](src/host_memory.rs) · [AI Setup](src/ai_manager/setup.rs) · [Managed model warnings](src/ai_manager/local/managed.rs)

The Security page offers the imported global isolation and Quick Connect
temporary-key choices for explicit adoption. Windows ARM64 verified the
managed display, below-minimum rejection and folder review presentation.
This Mac also verified search, keyboard activation, Save, Cancel and restart
for the native isolation and temporary-key options. The tagged Java backup
fixture verified that both imported suggestions take effect after explicit
adoption and Save in a fresh profile. Cancel retained local values in the
colliding profile. The December 1 desktop checks also verified adoption
and restart on Fedora X11 and Wayland. Verify the import adoption on
Windows ARM64.
[macOS Security checks](PORTING-PARITY.md#november-25-security-search-and-ssh-editor-navigation) · [Tagged backup adoption](PORTING-PARITY.md#november-26-mixed-tagged-java-backup-restore)

Java Privacy manages analytics consent and the date and version of that
decision. Rust validates the shared `allow-telemetry` policy field, and
Java backup restore drops telemetry consent. [Policy validation](src/clipboard_policy.rs)
· [Backup restore regression](src/workspace/backup_data/maintenance.rs).
Java Language selects the application locale. Java Translation manages
profiles, runs and generated UI and guide locales. Application localization
is deferred under the [port constraints](#scope-and-recorded-decisions). Assess
the generated guide workflow on its own. The implemented snippet and
journal translation actions operate on user content.
[Tagged Java Settings](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SettingsDialog.java)

The Connection Manager adopts the Java toolbar order, places Undo in the
Folder group and groups Connect and Close at the right. The SSH editor
organizes its existing form into Connection, Terminal Settings, SSH Tunnels,
Jump Server, Terminal Logging, Journal, Window Geometry and AI. The
[Journal and AI tabs](PORTING-PARITY.md#november-24-ssh-editor-journal-and-ai-tabs)
use the existing saved connection options. The [Journal editor comparison](PORTING-PARITY.md#november-24-ssh-journal-editor-desktop-comparison)
covered the aligned controls, the managed rotation ceiling and profile
reopening after a Windows ARM64 application restart. The
[connection memory shortcut](PORTING-PARITY.md#november-24-memory-from-the-ssh-editor)
opens the exact saved SSH profile's memory in a separate owned window.
The [AI editor comparison](PORTING-PARITY.md#november-24-ssh-connection-ai-editor)
covered the Java control order and skill search by label, description,
tag and target. Windows ARM64 verified that saving from a filtered list
keeps both the new selection and unrelated existing assignments. The
[keyboard update](PORTING-PARITY.md#november-24-ssh-connection-ai-keyboard)
adds focused profile and design pickers, skill navigation and keyboard
access to the editor actions. Repeat the visual comparison and keyboard
traversal on macOS and Linux.
The [SSH connection form update](PORTING-PARITY.md#november-24-ssh-connection-form-alignment)
aligns destination, terminal options, organization, startup, and
authentication fields with the Java Connection page. Destination and
jump host have the same port stepper and separate username rows. The
[SSH editor controls update](PORTING-PARITY.md#november-24-ssh-editor-keyboard-and-disabled-jump-host)
adds timeout and retry steppers, a disabled Jump Server form and keyboard
traversal for Connection and Jump Server. Apple Silicon passed the focused
regressions and strict Clippy. Windows ARM64 passed the focused regressions
and preview build. The Windows walkthrough stopped at a Graphics Capture failure.
This Mac subsequently verified the target and jump file-key choosers, saved
paths after restart, Cancel and disabled Browse. [macOS editor checks](PORTING-PARITY.md#november-25-private-key-choosers-and-new-profile-defaults)
The [Window Geometry page](PORTING-PARITY.md#november-24-ssh-editor-window-geometry)
now groups size and position steppers and keeps disabled controls visible.
This Mac verifies both sources, forward traversal, validation, draft retention,
Save/Cancel/restart and own/maximized/global window launches. Normal and minimum
Primer Light also passed reverse-Tab/Space reactivation and rapid Tab followed by
Enter on Save or Discard. The compact Windows ARM64 editor at 125% display
scaling passed overflow navigation, validation on Enter, reverse-Tab/Space
reactivation, Save, restart and Discard. The Connection Manager regained
focus after both Save and Discard. Exact theme metrics, absolute placement,
terminal window launches on Windows and the remaining desktop contexts
are open. [Geometry and new windows](PORTING-PARITY.md#november-29-connection-editor-geometry-and-native-window-launch) · [Reverse traversal and rapid keys](PORTING-PARITY.md#november-29-connection-editor-immediate-keyboard-focus) · [Compact Windows geometry](PORTING-PARITY.md#december-4-windows-arm64-compact-connection-editor-geometry)
The [Terminal Settings page](PORTING-PARITY.md#november-24-ssh-terminal-settings-source)
shows the effective global values and keeps the connection's own draft
available while switching between sources. Existing per-field overrides
remain editable. The appearance controls precede the independent behavior
and launch settings. Windows ARM64 verified source switching, draft recovery
and persistence against the Java dialog. Apple Silicon passed 104 focused
tests and strict Clippy. The [font and color controls](PORTING-PARITY.md#november-24-ssh-font-and-color-selectors)
now use a font selector and foreground and background color popovers. The
[tab color and custom color editor](PORTING-PARITY.md#november-24-ssh-tab-color-and-custom-color-editor)
share the palettes. Windows ARM64 verified the owned editor, its application
and cancellation actions, and independent profile persistence. Apple
Silicon passed 78 focused tests and strict Clippy. Compare the remaining
typography, palette shades and color-dialog placement and repeat the
desktop flow on macOS and Linux. The
[SSH Tunnels page](PORTING-PARITY.md#november-24-ssh-tunnel-list-and-editor)
shows configured tunnels, an aggregate enable switch and owned Add and
Edit dialogs. Apple Silicon verified the saved route's approval boundary
with a live OpenSSH loopback fixture. The Windows ARM64 walkthrough saw
the mixed state and both owned dialogs. Repeat the list and dialog
walkthrough on Linux. This Mac now verifies all three tunnel modes, the mixed
state, scoped keyboard traversal, explicit child/parent saves and restart in
Normal and minimum Primer Light. The parent editor used 860 × 690 content in
that tunnel run. Other parent sizes, warning presentation against Java and rapid
keyboard activation in the child still need paired checks. [macOS Tunnel Editor acceptance](PORTING-PARITY.md#november-29-ssh-tunnel-editor-focus-and-native-staged-saves) · [Next child keyboard check](#tunnel-editor-rapid-keyboard-input)
The [Terminal Logging page](PORTING-PARITY.md#november-24-ssh-terminal-logging-editor)
keeps the disabled fields visible, offers an owned folder chooser, and
previews the Rust writer's filename. Compare the layout and the chooser's
select and cancel behavior on macOS and Linux. Windows ARM64 confirmed
the chooser's starting folder, cancellation, and adoption of a different
directory in the connection draft. The
[Quick Connect terminal logging section](PORTING-PARITY.md#november-24-quick-connect-terminal-logging)
uses the same owned chooser and shows the directory, format, and gzip
settings while logging is disabled. Windows ARM64 verified both the
disabled controls and a saved profile's enabled values, cancellation,
and selection of a different directory. The November 25 macOS check covered
the compact section, the native chooser and real local/serial logging with
saved-profile restart. Linux comparison remains open.
The [1,000 MiB terminal logfile update](PORTING-PARITY.md#november-24-terminal-logfile-size-limit)
matches the Java size range. Rotated files are closed before background
gzip publication. The viewer indexes plain logs and streams compressed
images into a private temporary file. The compatibility test exercises
rotation, cancelled compression, plain and gzip viewing, and export at the
limit.
The [terminal logfile naming update](PORTING-PARITY.md#november-24-terminal-logfile-naming)
applies the Java connection-name, timestamp, sequence, and part conventions
to the writer and the connection editor's preview. The viewer continues to
recognize existing Rust and Java filenames. Windows ARM64 verified the
revised preview with a saved connection and a live format change. Repeat
that preview walkthrough on macOS and Linux desktops.
The [terminal logging XML update](PORTING-PARITY.md#november-24-java-terminal-logging-xml)
maps the Java `logConfig` record during direct import and portable Java backup
restore. A request to enable logging and a Java path are stored for explicit
review on the Terminal Logging page. A native absolute legacy file path can
suggest its parent directory. The review retains any out-of-range Java
value and lets the user adopt a now-supported size from older imports.
The [managed Journal requirement](PORTING-PARITY.md#november-24-managed-session-journal)
locks the SSH editor's autostart control and starts capture on eligible
terminal streams. A native Apple Silicon OpenSSH test covered automatic
start and masked capture from a private saved profile. The
[SSH editor tab strip](PORTING-PARITY.md#november-24-ssh-editor-tab-navigation)
uses one row with an overflow menu and a separate position counter and
arrow controls. Ctrl+Tab, Ctrl+Shift+Tab and Ctrl+Page Up or Down step
through the tabs from the editor. Compare the compact and wide variants
on the native desktops at the same font scale as the Java reference.
The [Journal rotation update](PORTING-PARITY.md#november-24-java-journal-rotation-limits)
matches Java's 1,000 MiB part size and default editor ceiling of 500 parts.
Rust accepts the same positive 32-bit managed part count as Java. The
editor, policy parser, profile interchange, capture writer and log
readers share the same range. Discovery memory follows the files found on
disk even when metadata declares more parts.
The reader, search, [replacement](PORTING-PARITY.md#november-24-streaming-journal-replacement),
and [HTML bundle](PORTING-PARITY.md#november-24-streaming-html-journal-bundles)
use the larger part budgets. OpenPGP HTML bundles stream the ZIP directly
into encryption. An [active SSH journal](PORTING-PARITY.md#november-24-ssh-journal-reconnect)
survives disconnects and returns to the same journal on a committed
reconnect. Apple Silicon verified this over pinned OpenSSH with managed
masking in an incognito tab. The [isolation entry](PORTING-PARITY.md#november-24-journal-isolation-status)
records the effective startup or replacement stream isolation. Verify the
rotation settings in native desktop editors, including managed values and
rotation across a reconnect.
The [Teamwork sidebar update](PORTING-PARITY.md#november-24-connection-manager-teamwork-sidebar)
places Teamwork after the library, folders and tags, and includes non-incognito
Teamwork sessions in Open now. The [Teamwork results tree](PORTING-PARITY.md#november-24-connection-manager-teamwork-tree)
adds expandable read-only folders and keeps the authentication controls
inside the center pane. Continue the remaining form alignment and compare
the Manager on macOS and Linux at the Java reference scale.

The AI Manager now uses the Java window size, a search overlay, underlined
primary tabs and General subpages. The profile form retains its four
sections without a selection, and the empty and editable forms share
field alignment. Endpoint capabilities determine the model modes and
discovery offered by the form and search. Tab traverses the ordinary
profile form as well as the wizard. The selected model can be saved
from the keyboard. Connection tests now show progress and the result above
the profile sections. The setup wizard shows the same feedback on its test
step. Continue the light header, list selection and button comparison and
the runtime inventory and repair states.
[Model controls and focus record](PORTING-PARITY.md#december-1-ai-manager-model-controls-and-profile-keyboard-focus)

Budget & usage contains the tokenizer, quota, warning
thresholds, reset and prices. Local AI separates
profile roles, runtime settings and Hugging Face access. Local Models
starts with runtime and GGUF inventories. Knowledge Stores stacks
store and source inventories and places file and folder selection below
the source table. The shared picker can review multiple files together.
Folder selection opens the existing scan review. Create and Configure
open a separate owned store settings window with model and role fields
and collapsible advanced storage settings. Create continues to a compact
initial-source dialog. Approving the file or folder review stages the new
store and its sources together. AI Manager Save applies the draft and
indexing requires separate consent. Knowledge source actions use native
file and folder pickers. Individual files are scanned locally before an
owned preview shows the usable files and the reasons for skipped entries.
Approving the preview checks the reviewed contents again before staging
the usable sources. Oversized files can be rescanned with a reviewed
per-file limit before they are added. The Advanced form exposes local
embedding dimensions from 1 to 65,536. New stores suggest the selected
registered GGUF model's declared size, and a blank field retains automatic
detection. The local index checks the selected size before publishing vectors
and retains compatibility with existing snapshots. Verify the native pickers
and previews on macOS and Linux. The Windows comparison confirmed the
single-line dimension label, arrow controls, and inactive Qdrant fields
in Java's order. Both applications step the same GGUF dimension up and
down. The Rust spinner enforces the limit of the selected backend. The
advanced spacing and active Qdrant credential rows still differ. Rust
now supports range and toggle selection in the source inventory. Update
reads the selected enabled sources, or all enabled sources with an empty
selection, and preserves existing compatible vectors for other sources.
Removal opens a separate confirmation owned by AI Manager and lists the
exact selected paths before changing the store draft. Save applies the
draft change. Both inventories grow with the AI Manager window. At
standard height the source inventory has room for four rows. The shared
source action row wraps at smaller widths, and the page scrolls to keep
the tables and controls reachable at the minimum size. The source actions
now stay in the Java order, and secondary index actions sit below them.
Refresh reloads the selected store's index inventory. Sync mode opens
an owned choice dialog. Changing a folder's mode requires reviewing its
file list, and AI Manager Save applies the staged changes. Both tables
use neutral selected rows in the Normal theme. Advanced opens an owned
file or folder editor. Folder include and exclude globs each have a
multiline field. Review checks the file list before updating the draft.
The owned editors use an editable MiB value and adjacent increment and
decrement buttons. A B suffix accepts or displays exact byte limits
already present in saved profiles. Align the remaining table column
widths. Java also shows filters in its individual-file form. Its
scanner and watcher apply those filters during folder traversal.
Update scans the selected enabled files and folders together, or all enabled sources
when no source is selected. The owned preview shows path, format, size,
status, and reason. Approval stages the folder manifests and holds the
reviewed individual-file digests for the approved selection. Index
reviewed sources remains a separate action with embedding consent.
It verifies the reviewed contents before sending them to the provider.
The source table shows Files / chunks, Skipped / failed and Last indexed.
File and folder totals reflect the matching index snapshot. New snapshots
carry per-file timestamps, and partial refreshes retain the times of
unchanged sources. Earlier snapshots retain their counts and show no
timestamp. Folder review problems persist with the approved manifest.
Manual updates show scanning, indexing and cancellation in the requested
source rows. Cancel sits beside Update now and keeps the operation pending
until its worker returns. An unreadable folder appears as a skipped row in
the mixed review. Ready sources can still be approved, and the unavailable
folder retains its saved manifest and vectors. An indexing failure tied to
a particular file marks its source row and keeps the previous committed index.
Automatic sync now reports scanning, indexing, unavailable sources,
required review and source-specific indexing failures in the same inventory.
The latest completed result and problem count survive reopening the manager
after a restart. A failed attempt leaves the last published index and its
timestamp available to the source inventory. [Source outcome checkpoint](PORTING-PARITY.md#november-23-knowledge-source-outcomes)
At the source limit, a mixed folder review now counts all successful
decreases before admitting growth in inventory order. Skipped folders
continue to count with their saved manifests. Folder preview rows
distinguish unchanged files from files to be indexed, in the Status column.
Align the remaining control styling and source actions.
[Windows ARM64 source inventory and control comparisons](PORTING-PARITY.md#november-22-ai-manager-and-agent-design-on-windows-arm64)

Skills places preferences and the Local/External switch next to the
editor. Memory groups entry and Markdown actions beneath the selected
view. Local Models places the runtime inventory above the installed
models and groups the actions immediately below each table. Its model
columns follow the Java order. New Hugging Face GGUF downloads retain
the repository publication timestamp, and existing registrations
without publication metadata show an em dash. The signed-package import
discloses its verification fields. Import GGUF opens a native multiple-file
picker and then an owned review with the selected paths, model purpose,
and private-copy or external-reference options. An eligible detached
registration can be reattached through its existing review. A manual path
entry remains available.
The installed model table combines GGUF and MLX registrations on Apple
Silicon. Other hosts display GGUF. The headers sort by the selected column
in either direction. Ctrl or Command toggles rows, Shift extends the range
in the displayed order, and the focused table accepts the arrow keys and
Select All. Refresh reads both supported registries. Configure follows the
current row. Start, Stop, and Remove act on the selected models across
both runtimes. Start can warm two models concurrently. Its estimate
includes selected and resident GGUF and MLX weights and opens a separate
confirmation at the 80 percent threshold. Remove opens a separate
confirmation listing the reviewed registrations and validates each
registration again under its registry lock before unpublishing it.
Install runtime and Other versions open separate dialogs. Starting selected
GGUF models without a compatible runtime offers the signed installation
first. Cancel preserves the selection. After the reviewed online package
activates, the manager checks the selected registrations again before
starting them. The version chooser filters the signed channel for the
current host and backend, and lets users return a pinned install to
stable updates. The toolbar and row context menu set or clear a single
default for GGUF or MLX. The manager restores its star and preselects it
when there is no live selection. Existing GGUF preferences keep their
format. MLX preferences record the model family explicitly.
New Hub MLX downloads retain the upstream publication date. The installed
table reads the saved value and uses the shared Age sort. Older registrations
without a date still show an em dash. Apple Silicon passed the registered
date round trip and mixed-table sort fixtures. Verify the displayed age and
sorting after a desktop restart, the MLX default and live model starts.
[Apple Silicon checks](PORTING-PARITY.md#november-23-mlx-publication-date-on-apple-silicon)
Native Windows ARM64 installation,
version selection with rows, and the subsequent model start need a
compatible signed runtime.
Configure opens an owned window for GGUF and MLX. Both show the model
location and use numeric steppers for the editable unload time. GGUF also
shows backend, purpose, context size, CPU threads, and GPU layers in the
Java order. Escape dismisses the draft. Save checks the current
registration before writing it. When a saved GGUF model requires a
different backend from the active signed runtime, Configure offers
to keep that runtime or open the existing signed-runtime review.
Enter path opens the manual import fields in the manager. GGUF Configure
uses the compact Java label column, adjacent spinner arrows and a fixed
Save and Cancel row. The path is one line when the available width permits
it and wraps within the scrollable form at smaller sizes. Windows ARM64
compared the same long path against the Java desktop, saved from the narrow
form, and verified private copy, external reference and cancellation from
the native import review. Verify split-model reattachment and both responses
to the matching-runtime offer in the desktop.
[Windows ARM64 model and runtime comparisons](PORTING-PARITY.md#november-22-ai-manager-and-agent-design-on-windows-arm64) · [GGUF import and backend review](PORTING-PARITY.md#november-23-gguf-import-and-backend-review)

Agent Design now opens
as a standalone dialog with a module table and adjacent sample. Changing
a built-in creates a custom copy named from the built-in's full name.
New, Duplicate and Rename open an owned dialog with the proposed name
selected. The standalone dialog saves its own
preferences as they change, including auto-hide and reduced animations.
Replay and changes to Reduce animations restart the selected module
preview. The disclosure next to Replay opens the sample controls and
dock preferences. The General Settings entry
retains its draft behavior. The Windows comparison confirmed the auto-hide
stepper, the Standard choice caption, bold table headings, and measured
ellipses with full description tooltips in the standard and compact views.
The shared Metro presenter now places the title and prompt on the left,
the station track in the center, and run metadata and actions on the right
in a 52-pixel logical bar. Windows confirmed the standard and compact
previews, the compact sample approval strip, and the steps menu. The
module selection highlight spans the full table row, including the Active
column. The table participates in Tab focus. Up, Down, Home and End preview
and reveal the selected row. Space activates a module using the existing
custom-copy behavior. Compare the remaining sample content, approval
actions, keyboard details and additional preview and dock actions. Side
timeline uses Java's default 240-pixel panel width. The shared presenter
shows the run title, usage, elapsed time, prompt, and actions. Metro
spans the terminal and side dock in the shared composition. Windows
confirmed the row-driven timeline preview, independent hide, and
restoration through Replay. The timeline uses the Java role colors,
transparent header actions, and the Java preview prompt, answer and
reported token count. It also shows exit codes with available output line
counts and wraps long commands within the dock. Side timeline now uses
the reference panel insets and more compact text, a muted scrollbar,
and inline command review controls. The existing bound approval and
number-key checks still apply. Metro groups compact token usage and
elapsed time into one label, also used by Side timeline. Continue
comparing the remaining module details, preview controls and dock actions.
Plan and execution places Metro above its bottom panel and shows the
prompt, run controls and Plan checklist. The panel starts at 152 logical
pixels and its adjustable divider starts at 42%. Windows ARM64 verified the
standard and compact previews, divider movement and Metro across a side
timeline. Verify the bound review and command output in a live desktop
run. [Plan and execution checks](PORTING-PARITY.md#november-23-plan-and-execution-layout)
The sample prompt, disk-usage output and outline caret now render from
ANSI terminal cells. Blocks in the terminal show the action-step count and
compact token usage. The summary wraps at words within the terminal cell
width. Continue comparing the presentation of each module around the shared
sample.
[AI dialog comparison](PORTING-PARITY.md#november-22-ai-manager-and-agent-design-on-windows-arm64)

On the Windows ARM64 desktop, build standalone previews with
`cargo rustc --locked -p kortty --bin kortty --features dialog-preview -- -C linker=rust-lld`.
Run `scripts/preview-windows-dialog.ps1` with `-Dialog settings-sftp` to
open the SFTP page directly. The other selectors are `settings`,
`connections`, `quick-connect`, `ai-manager`, `agent-design` and `agent-design-compact`.
The compact variant opens Agent Design at its 940 by 480 minimum client size.
Each run creates a private
Normal-theme profile and opens the requested dialog through the application's
usual startup and window routes. Use these entry points for Windows desktop
comparison without operator interaction in the terminal window. The preview
feature is opt-in and its startup command is available in debug builds.

### Reconciliation against the current working tree

| Implemented in the working tree | Evidence and remaining acceptance |
| --- | --- |
| Windows ARM64 portable ZIP, November 19 | Its exact source passed 4,526 native workspace tests with 96 ignored and strict workspace Clippy. The subsequent Agent Design changes have a separate native development build, focused tests and live desktop evidence. [ZIP and suite](PORTING-PARITY.md#november-19-windows-arm64-portable-release) · [Agent Design desktop checks](PORTING-PARITY.md#agent-design-module-preview-and-status-preferences) |
| Saved local shell profiles, local and SSH `agent` recognition, connection overrides and the three OS sandbox paths | Verify remaining shells, packaged isolation and desktop behavior on the outstanding native targets (D1/D2/A1/T5). |
| Journal HTTPS credential binding for questions, summary preflight, streaming and retries | F1 has focused native regressions on Windows ARM64, Apple Silicon and Fedora ARM64. Exercise configured providers and the desktop review under V5. |
| Calendar and Chain transfers to protected files and folders, including creation followed by a merge into the same confirmed folder | State and editor fixtures cover both triggers, both directions and both sudo modes. Fedora verified all four Chain combinations with the installed helper. The Mac verified native passwordless Chain upload, Vault unlock and real Calendar upload and download. Continue native Windows and Fedora desktop review and complete the remaining destination and deployment checks. [Chain verification](PORTING-PARITY.md#december-2-protected-scheduler-folder-transfers-over-openssh) · [Calendar and Vault verification](PORTING-PARITY.md#december-2-live-protected-folder-calendar-and-vault) |
| Reviewed recursive SFTP deletion, terminal text/file drop routing, remembered snippet translation language and selectable AI alternatives with diff and undo | Direct and jump OpenSSH deletion passed on Apple Silicon and Fedora. The GTK text gesture reached the inactive split on X11 at 100% and 200% and on Xwayland at 100%. Remaining desktop sources and live provider interaction are in V1–V5. [Desktop drop evidence](PORTING-PARITY.md#x11-text-drops-in-terminal-panes) · [Snippet evidence](PORTING-PARITY.md#selectable-snippet-alternatives) |
| Local knowledge snapshots up to five million passages and 64 GiB, recording interchange, diagram export and native package staging | Measure real corpora, check configured Qdrant recovery, and complete native playback, exports and release verification. Merge CI passed for Windows, macOS and Ubuntu. Later local changes have targeted records. [Merge CI](https://github.com/chardonnay/korTTY_rust/actions/runs/44106367721) |

### Implemented features with outstanding checks

| Area | Implemented in Rust | Remaining verification |
| --- | --- | --- |
| D4 · Settings section navigation | The [Settings section menu](PORTING-PARITY.md#november-24-settings-section-overflow) appears when the tab labels exceed the available width at the current application font scale. It lists every Rust section in tab order and marks the active section. [Keyboard navigation](PORTING-PARITY.md#november-24-settings-section-keyboard-navigation) reaches the trigger, reveals highlighted options and closes the menu before Settings handles Escape. | Compare the styling with Java and exercise the menu with keyboard and pointer on the remaining native desktops. |
| Appearance preferences | [Chat color profile](PORTING-PARITY.md#november-24-appearance-inventory) is available in Settings and the AI Chat toolbar. [UI font size](PORTING-PARITY.md#november-24-application-font-scale) and Match display resolution are searchable in Settings. Java backup import preserves the application and guide scales independently. | Verify the theme-following and fixed profiles in running AI Chat and Swarm views, including when a chat is already open. Compare manual and automatic UI font scale at multiple native display scales with Java, including popups and the terminal, editor and chat font boundaries. |
| D4/P1 · Vault startup | An explicit profile opt-in stores the current derived vault key in the protected device credential store. Startup authenticates the vault, falls back to the password prompt on failure, and checks both managed and personal password requirements. Native credential-store fixtures on Windows ARM64 and Fedora ARM64 verified rotation, reopen and removal. Apple Silicon passed the vault and startup suites. | Exercise Security through an actual restart on each native desktop. Include interactive Keychain access with a signed macOS app, the installed Flatpak Secret portal and a managed startup policy set after opting in. [Startup unlock checkpoint](PORTING-PARITY.md#november-23-native-vault-startup-unlock) |
| D2/P1 · Session isolation and reconnect | Effective isolation appears in the folder and connection editors. Windows ARM64 verified saved local-shell recovery with inherited and managed Sandbox choices. Apple Silicon verified saved SSH and Teamwork reconnect over pinned direct OpenSSH. Native Normal and compact Primer Light verified saved jump-host launch, live and offline reconnect in the same SSH tab with Own process isolation and retained history. A private macOS bundle without the SSH sandbox helper displayed the unavailable reason and disabled Connect without starting SSH. Both designs now also pass fresh saved /bin/sh launch with folder-inherited Seatbelt and an explicit Own process override, local live reconnect, editor Save/Discard and actual restart recovery with renewed file-access probes. The current ad hoc development package passes six SSH App Sandbox transport tests; native copies using its identical signed helper also pass saved jump-host launch and both reconnect paths in both designs. Both designs now also verify changed installed minimums and malformed-policy recovery before TCP, and fresh review after inherited folder escalation. Reconnect retains App Sandbox after the folder is relaxed. Both designs also keep the unavailable Sandbox choice fully visible and disabled before and after a changed installed minimum, without opening TCP. Tab/Shift-Tab now reach and reveal the isolation menu and explicit Connect/Cancel controls. Native menu-only Escape, selection commit and renewed keyboard approval pass in both designs. Authentication, emulation and registered-key menus and both SSH switches now also pass keyboard review and explicit two-hop Connect in both designs. Both designs also pass keyboard logging setup, invalid-folder refusal, Cancel/reopen and custom-folder JSON gzip publication over the pinned jump route. Both designs now pass native Vault open/cancel/unlock, independent saved temporary-key selection and independent in-memory target/jump paste through internal clipboard, followed by separately approved two-hop execution. Both designs now also pass real idle expiry of pasted target keys without Vault, target-port edit invalidation, attached SFTP channel reuse, separately approved standalone SFTP reconnect and an exact small-file download. Both now also pass real idle jump-key expiry, jump-port edit invalidation, and Global Settings Cancel, saved disable and re-enable with open saved SSH and standalone SFTP drafts. Re-enable requires fresh method selection, paste and explicit Connect; the original SSH worker survives. Both designs now also disable native Global Settings during inline SSH/SFTP review, retain the New Window exception, allow Settings from that separate owner and restore Settings after Cancel. Both designs now also pass native saved-Vault preference revocation with reversed manual/automatic target and jump choices. Settings Cancel preserves the selected SSH draft; saved disable clears both choices in saved SSH and standalone SFTP. Re-enable and fresh method selection leave both unselected across native clock ticks. Independent Use saved key actions and explicit Connect restore two-hop execution and an exact SFTP download while the original SSH worker survives. Both designs now also pass saved SSH and standalone SFTP jump host/account edit invalidation, including returning to the original text without reviving the cleared key reference. Incorrect target and jump pins stop before authentication at the affected hop; unverified replacement stays disabled, Cancel preserves the pin, and restoring correct pins requires fresh key selection and explicit Connect. Both designs execute SSH and download an exact SFTP proof afterward, retaining the original SSH worker during the separate SFTP checks. Both designs now also reject obsolete SSH/SFTP results after installed minimum escalation or malformed-policy changes following real TCP admission. Restoring policy performs no automatic retry; renewed explicit review restores SSH execution and an exact SFTP download while the original SSH worker persists. Fresh installed target/jump server rules are checked at form dispatch, queued pre-TCP admission and result adoption. Both native designs reject direct target-deny changes after TCP acceptance, require a fresh Connect after restoration, preserve the existing SSH worker and clear the resolved main-window error after successful SFTP open. Completed saved dials now also recheck inherited folder isolation and target/jump endpoint identity. Both native designs discard a Process result after inherited folder escalation to Sandbox, retain that stronger review after relaxation, and require Cancel plus a fresh saved selection. A saved direct SFTP target-port change after TCP acceptance discards only the new worker; restoration requires fresh selection and Connect, with the existing SSH worker preserved. Both native designs now also reject SSH and SFTP results after a jump-port-only installed denial following target TCP admission. Repeated denied Connect opens neither hop, and policy restoration requires renewed explicit approval. Both designs also reject a two-hop SFTP result after concurrent saved membership movement from a parent-inherited Process folder to Sandbox. Restoring the former membership retains the stronger review; Cancel, fresh saved selection and explicit Connect recover while the original SSH worker survives. Saved global isolation defaults are now read freshly before inherited SSH/SFTP dispatch and completed-result adoption, including saved reopen and Teamwork resolution. Four new regressions preserve connection/folder overrides, the stronger Teamwork floor, malformed-default refusal and review revisions. Both native designs also discard SSH and standalone SFTP results after a concurrent global Process-to-Sandbox default change following target TCP admission. Restoration leaves the stronger review intact without retry; Cancel, fresh selection and explicit Connect recover SSH execution and an exact 33-byte SFTP download while the original SSH worker survives. | Repeat helper acceptance with the installed Developer ID release candidate. Exercise additional route and pin-replacement scenarios, remaining SFTP and other password/vault variants, local presets and Global Settings selection, other policy classes, additional server-rule, default-isolation, folder-move and route variants after TCP admission, and remaining host-pin/credential variants. Repeat applicable native desktop checks on Linux and on the current Windows ARM64 build. [Windows desktop checks](PORTING-PARITY.md#november-23-windows-isolation-dialogs-and-launches) · [Direct OpenSSH reconnect](PORTING-PARITY.md#november-23-saved-and-teamwork-ssh-reconnect) · [Native jump-host reconnect](PORTING-PARITY.md#november-28-native-saved-ssh-jump-reconnect-and-isolation) · [Native local launch and restart](PORTING-PARITY.md#november-28-native-saved-local-shell-isolation-and-restart) · [Packaged App Sandbox helper](PORTING-PARITY.md#november-28-packaged-macos-ssh-app-sandbox-and-native-reconnect) · [Renewed isolation review](PORTING-PARITY.md#november-28-renewed-ssh-isolation-review-after-policy-changes) · [Unavailable choice rendering](PORTING-PARITY.md#november-28-visible-unavailable-ssh-isolation-choice) · [Isolation keyboard navigation](PORTING-PARITY.md#november-28-keyboard-ssh-isolation-and-explicit-connection) · [SSH selectors and switches](PORTING-PARITY.md#november-28-keyboard-ssh-authentication-emulation-and-key-selection) · [SSH logging keyboard and publication](PORTING-PARITY.md#november-28-keyboard-ssh-logging-and-native-json-gzip-publication) · [Target/jump temporary keys](PORTING-PARITY.md#november-28-native-temporary-ssh-keys-for-target-and-jump-host) · [Idle expiry and standalone SFTP](PORTING-PARITY.md#november-28-idle-temporary-key-expiry-in-ssh-and-standalone-sftp) · [Jump expiry and preference recovery](PORTING-PARITY.md#november-28-jump-key-expiry-and-temporary-key-preference-recovery) · [Native menu review gates](PORTING-PARITY.md#november-28-native-menu-gates-during-inline-connection-review) · [Saved Vault preference recovery](PORTING-PARITY.md#november-28-native-saved-vault-key-preference-recovery) · [Jump route edits and pin refusal](PORTING-PARITY.md#november-28-native-jump-route-edits-and-host-pin-refusal) · [Completed-result isolation review](PORTING-PARITY.md#november-28-completed-ssh-result-isolation-review) · [Installed server rules and SFTP recovery](PORTING-PARITY.md#november-28-installed-server-rules-and-sftp-policy-recovery) · [In-flight folder and route review](PORTING-PARITY.md#november-28-in-flight-ssh-folder-and-route-review) · [Native jump policy and folder moves](PORTING-PARITY.md#november-29-native-jump-policy-changes-and-folder-moves) · [Fresh global defaults](PORTING-PARITY.md#november-29-fresh-global-isolation-defaults-for-ssh-and-sftp) |
| D2/D4 · Quick Connect temporary keys | This Mac verified Security opt-in and restart, controls at 700 × 400, and native Paste and Connect for both SSH and SFTP against pinned OpenSSH. Cancel in a second Settings window preserves the open retry. Saving the disabled setting clears its key. Re-enabling makes the method available and requires a new paste for the retained endpoint. An automated OpenSSH run verified one-minute expiry. | Repeat native Paste, Connect and the Settings change with an open draft on the outstanding desktops. [Native paste and retry](PORTING-PARITY.md#november-26-native-quick-connect-paste-and-retry) · [Older macOS compact and expiry checks](PORTING-PARITY.md#november-26-quick-connect-temporary-keys-on-macos) |
| D2 · Saved temporary keys | Connection Manager binds each saved key to its expiry, account and destination. This Mac verified SSH and SFTP after unlock and the editor's locked, available, expired, missing and changed-endpoint feedback. A name-only save survived restart with the vault contents preserved. An automated editor replacement reopened the vault and reconnected the same tab through the isolated SSH worker with the replacement fingerprint. | Enter and submit a replacement private key in the native editor during a manual handoff. Exercise locked unrelated saves and native interactive reconnect after expiry or replacement. [Transport checks](PORTING-PARITY.md#november-23-native-saved-temporary-ssh-keys) · [Native editor checks](PORTING-PARITY.md#november-25-saved-temporary-key-editor-feedback) · [Replacement and isolated reconnect](PORTING-PARITY.md#november-26-saved-temporary-key-editor-and-isolated-reconnect) |
| D2/M1 · Java temporary-key backup restore | Credential review decrypts compatible keys into a sealed vault transaction and binds each reference to an exact eligible new profile and route. Apple Silicon verified an imported key after startup restore by authenticating to pinned OpenSSH and downloading the exact SFTP fixture bytes. | Exercise Review SSH Credentials and Merge on Restart on native desktops. Verify the displayed omissions, subsequent expiry and the login response after an account change. [Java restore checkpoint](PORTING-PARITY.md#november-23-java-temporary-ssh-key-restore) |
| D2 · Project reconnect with a temporary key | A restored project pane can use an exact saved profile with an eligible temporary key when automatic selection is active. The Apple Silicon fixture verified retry after vault unlock over pinned OpenSSH, preservation of the tab and deferral after key expiry. | Exercise the native desktop attention bar, automatic retry after unlock, and expired-key review with an existing project and its saved jump route. [Project reconnect checkpoint](PORTING-PARITY.md#november-23-project-reconnect-with-temporary-ssh-keys) |
| Q1/Q2 · Scheduler and rsync with temporary keys | Saved jobs bind target and jump credentials separately. Portable backups remove the binding and disable the job. Fedora ARM64 verified a download through a pinned jump host. This Mac verified locked and expired keys, route reselection after vault rotation, old approval invalidation and reviewed uploads from a non-recurring job. | Exercise recurring firings, protected receivers, recovery and the remaining platform and managed-policy cases in milestone 4. [Fedora transfer](PORTING-PARITY.md#scheduled-ssh-and-rsync-with-temporary-keys) · [macOS rotation and reviewed uploads](PORTING-PARITY.md#november-25-native-key-rotation-and-renewed-rsync-approval) |
| B4 · GGUF Configure styling | The measured path width, compact two-column form, joined numeric controls and fixed actions follow the tagged Java layout. [Configure checkpoint](PORTING-PARITY.md#november-23-gguf-configure-sizing) | Compare the same layout with the platform theme on the remaining native desktops. |
| D4 · Search matching | Settings and AI Manager use the shared Java matching and ranking rules for visible page and control names, aliases, duplicate suppression and the 40-result limit. Available controls are filtered before ranking. Imported model IDs remain selectable when their normalized names collide. | Compare result labels, ranking and keyboard and pointer navigation against the tagged dialogs on native desktops. [Search matching checkpoint](PORTING-PARITY.md#november-23-settings-search-matching) |
| A2 · Copying a command step's output | **Copy output** uses all masked stdout and stderr retained for the selected step within the existing capture limits. The compact preview still shows the last eight lines. Retained runs use the same action and clipboard policy. | This Mac verified all 26 masked lines from both streams in the original and reopened Activity windows. The longest lines were 746 and 626 Unicode characters. Copy selected produced the exact eight-line preview after attempted typing. Continue on the outstanding desktops. [Native clipboard evidence](PORTING-PARITY.md#november-26-full-and-selected-agent-output-on-macos) · [Step-copy checkpoint](PORTING-PARITY.md#november-23-complete-masked-step-copy) |
| B5 · Knowledge source status | Completed source outcomes and problem counts are restored with the existing index metadata. Windows ARM64 confirmed manual and automatic missing-file results after a process restart, preserved index metadata and automatic recovery of the repaired file. The desktop review recognized the restored manual file. The manual recovery test indexed it and checked the unchanged sibling after reopening the Manager. | Complete the Windows desktop manual indexing flow after repair. Repeat the desktop restart and recovery paths on the other supported native platforms. [Source outcome checkpoint](PORTING-PARITY.md#november-23-knowledge-source-outcomes) |
| A2 · Naming Agent designs | New, Duplicate and Rename use owned prompts with the suggested text selected. Modifying a built-in creates a custom copy with the full preset name and a numeric suffix. The catalog keeps stable IDs and the Settings entry keeps changes in the active draft. This macOS desktop verified Unicode naming, owner return, same-profile restart, deletion cancellation/fallback and keyboard activation against the actual Java chooser. Compact headings and nested keyboard reveal are corrected. | The combination picker keeps its options readable and handles Escape within the open menu on this Mac. The live activity windows now cover Standard, Classic, Floating and a compact Log Table. Complete the remaining live activity/module matrix, connection overrides and the remaining Windows ARM64 desktop comparison. [Desktop continuation](PORTING-PARITY.md#november-25-agent-design-desktop-naming-layout-and-navigation) · [Earlier naming checkpoint](PORTING-PARITY.md#november-23-agent-design-naming) |
| B4 · GGUF import and backend review | A native multi-file selection opens a private-copy or external-reference review. Windows ARM64 verified both storage choices with the native picker and checked that Cancel preserved the registrations. The manual entry and detached-model reattachment paths remain available. Saving an incompatible backend offers the existing signed-runtime review. | Repeat the storage choices on the remaining desktops. Exercise reattachment of a split model and both backend responses in the desktop. Verify runtime readiness with a compatible signed package. [GGUF checkpoint](PORTING-PARITY.md#november-23-gguf-import-and-backend-review) |
| A2 · Terminal Agent | The design presenters and earlier-run selection paths are implemented. The Log Table shows sortable typed step metadata and a live Duration column that adopts the measured result at completion. A double-click opens the selected masked output or the finished answer. Live step and answer details allow read-only selection and policy-checked partial copying. A right-click offers step actions on retained rows and run actions on the answer or table background, including Earlier runs. Export all finished runs remains available while a different run is active. The export review fixes the selection when it opens. New rows flash for 900 ms and running rows use a 120 ms spinner. Reduced animations keeps the running marker still, omits the flash and updates elapsed time once per second. Reviewed model requests create a running row and update it with the accepted response metadata. An outstanding command review has a masked, read-only Approval row that is removed when the review ends. | The live table, detached history and Settings preview support focused keyboard navigation. Ctrl+Shift+F6 focuses the visible table in the active terminal pane. Tab reaches the detached table and scrolls the Settings preview into view. With live table focus, the Context Menu key or unassigned Shift+F10 opens the selected row's actions. Fedora ARM64 X11 verified focus, row selection, opening details, the keyboard step menu and source terminal input isolation in a docked table. Open details receive more of the dock height, with model usage in a compact scrollable summary. Fedora ARM64 X11 verified Tab entry, row details, exact output copying and reattachment in detached history. It also verified that the Settings preview reveals the table and selected sample output with the keyboard. Verify the keyboard paths on the other native desktops. Columns fit the viewport above font-scaled minimum widths. Verify resizing and numeric alignment on native desktops. Chronological tables follow new rows at the bottom and preserve the reading position when reviewing older activity. Scrolling up exposes Latest activity without selecting a row. Fedora ARM64 X11 verified stable reading through command approvals and continued following after Latest activity. Fixed column headers stay visible during vertical scrolling and follow the data cells horizontally. Column dividers adjust widths within the fitted table. Fedora ARM64 X11 verified Step sorting in both directions, fixed headings while scrolling vertically and horizontally, divider dragging and sort retention after resizing. This Mac verified bottom and right command reviews, Step sorting, keyboard and pointer step menus, horizontal header alignment and vertical fixed headings. The compact right dock preserves the row viewport after selection and opens the pending approval with Enter. The last row stays above the horizontal scrollbar with the horizontal offset intact on this Mac. This Mac also verified the live command duration, its completed value, and the Approval row replacement in the compact Activity window. This Mac measured the running marker and one-second duration updates with reduced animations, including duration sorting in the live table and keyboard navigation in Settings. The 800 × 500 Activity window verified the initial flash and fade on live Approval, Command and Answer rows, including the reduced-motion case. This Mac also verified Home and End in the 640 × 400 Activity window, including 18-point text and a horizontal offset. [Minimum Log Table](PORTING-PARITY.md#november-26-minimum-macos-log-table-keyboard-navigation) [Mac motion evidence](PORTING-PARITY.md#november-26-reduced-animation-log-table-timing-on-macos) [Native row flash](PORTING-PARITY.md#november-26-native-log-table-entry-flash-on-macos) [Docked macOS checkpoint](PORTING-PARITY.md#november-26-docked-log-table-review-on-macos) Verify the decision and repair rows with a configured provider. This Mac verified the native terminal context, Earlier runs, retained step copying, a single-run export, frozen and fresh all-run exports, and an unsaved command snippet. Continue the remaining keyboard and pointer paths on the outstanding desktops. [Native run history](PORTING-PARITY.md#november-26-native-agent-history-and-activity-exports) |
| D4 · AI Manager search | The search reveals provider presets, CLI and MiniMax fields, reviewed HTTPS options, usage quota and cost, and the Web search controls exposed by the active provider and policy. The profile wizard searches its reachable steps using the same validation as Next. General search reveals the shortcut toggle, alias name, case preference and retained Java settings individually. The Profiles search reveals connection and CLI tests, model discovery and inventory refresh, imported model mapping and the active deletion review. Local AI search opens the relevant Profile roles, Local runtime or Hugging Face subtab and reveals the matching control. Runtime repair searches its signed-package fields and compatible release controls. The search highlights active signed-runtime cancellation and pause, the separate keep and discard actions, and the open llama.cpp runtime removal review. Selecting one of these results preserves the operation or review. Knowledge Store search follows the selected backend, source options and embedding mode, and reveals active folder reviews, source file size edits, store removal controls, profile bindings, Agent availability and embedding consent. Local Models search reaches Hugging Face and the managed GGUF and Apple MLX workflows, including model selection, runtime controls, configuration and active reviews. Imported GGUF and MLX settings can be found by name, format or registry ID. The result highlights the matching row and leaves review and adoption explicit. Memory search reveals imported preferences, active Markdown and entry editor actions, history restore and external file review controls. Skills search reveals the library filter and sort, the direct Java-style Providers entry point, available editor fields and actions, eligible Java preference suggestions, and the fields and actions of the open provider editor. | Select a control by keyboard and mouse, verify its page, scroll position and highlight, and preserve editor-local Find in Skills and Memory. Native widget tests verify keyboard focus and draft retention for GGUF and MLX controls and MLX runtime download policy. Exercise search from a partially completed wizard, repair or model review and verify draft retention and cancellation on native desktops. |
| B4 · Hugging Face model browser | Rust loads additional pages, sorts metadata and resolves missing sizes for the RAM filter. Apple Silicon offers All formats, GGUF and MLX with independent continuations. Review MLX package fixes the commit, exact sizes and SHA-256 digests. Download and register validates the complete directory through the native MLX registry. Paused MLX downloads can be found, reviewed, resumed or discarded after restart. | Exercise continuation, sorting, RAM filtering, format changes, review, installation and recovery in the native desktop. The native transfer has passed a live pause, resume and registration test against a pinned public Hub package. [Java browser](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/LocalModelManagerPane.java#L803) · [Rust MLX Hub transfer](src/local_ai/managed_models/huggingface/mlx/download.rs) |
| D2 · Connection folders | Drag writable SSH and serial rows to local folders in the list or sidebar. List and map share successive Undo. This Mac now passes native Normal and minimum-size Primer Light moves, three successive cross-view Undo steps, protected source/destination refusals and saved membership after full process restart. [Native folder acceptance](PORTING-PARITY.md#november-28-native-connection-folder-moves-and-successive-undo) | Native Normal and minimum Primer Light now also pass stale move/Undo refusal, earlier valid Undo recovery and peer-preserving process restart after controlled external writes. [Native conflict recovery](PORTING-PARITY.md#november-28-native-connection-manager-conflict-recovery) Repeat on other designs and native desktops; mid-write lock collisions and crash recovery remain outside this check. Investigate the first Light map size transition separately; its larger results are excluded from minimum-size acceptance, which passed after restart with explicit geometry receipts. Verify the same moves and Undo on the Windows desktop. |
| Q1 · Scheduler target picker | An owned server/group tree preselects and filters targets. This Mac verified normal and compact standalone/hosted ownership, keyboard and double-click selection, Save/restart, Cancel and stale-route rejection. The compact parent also passed job-list scrolling, keyboard editing and discard checks. Focus returns to the originating trigger after Select, Cancel, Escape and native close on this Mac. VoiceOver navigates from search to nested target cells and preserves hidden selections when toggling a visible target with VO-Space. | The macOS desktop verified overlapping source-qualified Teamwork groups, exact saved order, and one OpenSSH command per route. The native macOS job list, toolbar, tabs and job-name editing now pass selection, Save and Run checks. The macOS confirmation controls now pass keyboard focus, draft and execution checks. Compact Journal rows now stay visible and support keyboard, native and VoiceOver selection on this Mac. The compact Journal search, retention, linked results and per-target proposal review now pass keyboard and native checks. The Action source, execution settings and primary AI review controls expose keyboard focus and the displayed approval on macOS. The optional Swarm comparison now passes separate keyboard and VoiceOver approval on macOS. The knowledge store picker, retrieval, cancellation and excerpt review now pass keyboard and VoiceOver checks on macOS. The manual web panel now passes URL review, exact search dispatch, cancellation and separate excerpt inclusion on macOS. The automatic web scope now passes keyboard and VoiceOver review on macOS, including the iterative Swarm switches in the detached window. The per-firing reviews expose the current run, target, request and excerpts to keyboard and native accessibility. Apple Silicon and Windows ARM64 verified later-round search and webpage reviews with pinned OpenSSH, along with per-start and direct model-tool reviews at both compact sizes. Fedora X11 and Wayland verified per-start and direct model-tool reviews, later-round search and webpage reviews, and separate command approval with pinned OpenSSH. Complete the remaining Action controls and qualify a configured external web provider. [Running web reviews](#scheduler-web-review-during-a-run) · [Automatic web lookup](#scheduler-action-automatic-web-lookup-accessibility) · [Manual web review](#scheduler-action-web-review-accessibility) · [Knowledge review](#scheduler-action-knowledge-review-accessibility) · [Swarm comparison](#scheduler-action-swarm-comparison-accessibility) · [AI review accessibility](#scheduler-action-ai-review-accessibility) · [Action controls](#scheduler-action-source-and-execution-controls) · [Proposal review](#scheduler-journal-proposal-review-accessibility) · [Linked results](#linked-scheduler-journal-results) · [Journal filters and retention](#scheduler-journal-filters-and-retention-accessibility) · [Compact Journal](#compact-scheduler-journal-and-native-run-selection) · [Confirmations](#scheduler-confirmation-accessibility) [Parent accessibility](#scheduler-parent-accessibility) [Overlapping Teamwork groups](#scheduler-selection-of-overlapping-teamwork-groups) [Target picker](PORTING-PARITY.md#november-25-scheduler-target-selection) · [Compact parent](PORTING-PARITY.md#november-25-compact-scheduler-parent-layout) · [macOS accessibility](#scheduler-target-picker-accessibility) |
| T2 · SFTP | The Local and Server panes review and clean up regular transfer parts in the displayed folder. Current-process stages are reserved during transfer and checked again before removal. | Exercise the confirmation and cancellation on native desktops. Verify protected deletion over a configured SSH route, including a replacement during review and a partial failure. |
| D4 · Logfile Manager | Apple Silicon, Fedora X11, Fedora native Wayland and Windows ARM64 verified discovery, saved-path deduplication, Cancel, manual registration, protected saved folders, restart, and forgetting and re-adding an entry while preserving all files. Windows verified the catalogue visually at 125 percent scaling under a standard account with a junction alias. Native SSH logging registered a custom folder and the Manager rediscovered the protected logfile after restart with the saved connection removed on all three platforms. [Packaged folder lifecycle](PORTING-PARITY.md#december-4-native-logfile-manager-folder-registration-on-arm64) · [Fedora and Windows live logging](PORTING-PARITY.md#december-4-live-ssh-logfile-discovery-on-fedora-and-windows-arm64) · [Mac live logger and keyboard cases](PORTING-PARITY.md#november-29-logfile-manager-keyboard-and-native-folder-discovery) | Repeat verified Manager and Viewer re-entry, Delete cancellation, and Badge and Export keyboard cases on the applicable release candidates. [Keyboard evidence and pending cases](#logfile-keyboard-and-wayland-re-entry) |
| U1 · Update prompts | About offers a version-specific skip and a reminder on the next local day. Successful verified publication suppresses that version's automatic prompt. Startup and periodic prompts have separate repeat limits, and manual checks can still show the version. | Exercise the native About dialog and background notices across restart against a configured managed feed and an owner-published stable release. |
| M1 · Portable data | Java folder colors with ambiguous or unmatched paths are available for explicit assignment in the folder color editor. Exact existing favorite profiles offer explicit review. Java backups retain custom OS symbol definitions for review in the symbol manager, including definitions without connection references. Imported connections retain pending assignments. | Exercise folder color and favorite review on native desktops. Exercise the symbol manager and connection picker with a missing PNG, a supplied image and a colliding local badge ID. Verify reviewed assignments after restart. |

### Implemented workflows awaiting acceptance and requested extensions

External skill providers (U3) accept an explicitly selected vault entry or an
environment variable. The provider editor binds a vault assignment to the
provider type, URL and HTTP Basic username. Changing those fields requires a
fresh credential choice. Search, preview, updates and provider tests check the
unlocked vault revision and the request URL. Java settings import retains
supported providers as inactive suggestions. Adoption starts from a disabled
draft and requires a separate local credential choice for providers with Java
authentication. The migration report counts omitted encrypted secret fields.
Verify import review, credential selection and removal on native desktops
and exercise configured provider deployments.

| Work item | Implemented behavior and next verification or extension |
| --- | --- |
| Q1/M1 · Verify and extend Teamwork scheduling | Rust supports direct and jump-host Teamwork SSH targets and source-qualified groups with descendants for commands, scripts, snippets and SFTP actions including reviewed folder sync. The Scheduler retains the reviewed source, endpoint, effective login and host-key pin and rechecks the selection before execution. Verify native OpenSSH firing and reviewed rsync with both local authentication methods. Verify protected SFTP actions on shared routes. Scheduled Agent/Swarm now use the live Teamwork catalog for model reviews, masking, execution and journal validation. This Mac passed direct Agent and mixed Teamwork/local iterative Swarm OpenSSH fixtures. Native group selection and separate model/command approvals passed; changed membership and a changed pin each blocked the old command review. Restoring the reviewed source and pin and approving a new firing executed exactly once. A native Agent group now also passes through a pinned OpenSSH bastion and refuses changed local jump authentication and jump pins. A native two-target iterative Swarm now also passes through a pinned jump route with separate round approvals and completed journals. A saved Teamwork follow-up now also passes native review, two-hop execution and reopen. Continue vault-password authentication and configured providers. The saved-tool quit review now remains visible above its modeless children on this Mac. [Agent jump-host acceptance](PORTING-PARITY.md#november-27-teamwork-agent-jump-host-acceptance) · [Swarm jump-host acceptance](PORTING-PARITY.md#november-27-teamwork-swarm-jump-host-acceptance) · [Saved Teamwork follow-up acceptance](PORTING-PARITY.md#november-27-saved-teamwork-swarm-follow-ups) Java's picker draws on locally configured connections. [November 27 Teamwork Agent verification](PORTING-PARITY.md#november-27-teamwork-agent-and-swarm-scheduling) [Scheduler eligibility checks](src/scheduler_window.rs) · [Native Scheduler targets](src/scheduler_window/connection.rs) · [Shared route](src/connection_store/teamwork/reviewed_route.rs) |
| T3/T4/Q1/Q2 · Verify SFTP comparison and transfer recovery | After generating an AI draft, Rust can switch among the masked originals and either original against the draft. Verify the picker in the native desktop. Rust supports a new remote name and reviewed replacement of the right server file or another selected existing file through the Linux, macOS and Windows helpers. Verify macOS and Windows replacement over native OpenSSH, including permissions, backup and conflict recovery. The Linux helper reclaims marked stages left by a terminated helper. Verify native recovery through the deployed helper. [Java comparison](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SftpFileDiffDialog.java) · [Draft preview](src/sftp_window/compare/ai.rs) · [Server save](src/sftp_window/compare/ai/server.rs) · [Helper cleanup](crates/server-archive/src/server/privileged_rsync/upload/handoff.rs) |
| S2/S3 · Verify mixed-language snippet workflows | The snippet assistant detects embedded programs locally and distinguishes ordinary scripts from orchestration formats. Whole-script migration offers the Java target languages, a reviewed request, and a before/after diff with migration notes. Applying updates the snippet language and the extension of an existing filename. Undo restores the original source and metadata. Mixed steps in Azure Pipelines, GitHub Actions, and Jenkins can use the same review workflow with host-specific targets and byte-preserving scaffold checks. Explicit platform conversion offers the Java destination formats and checks the result against the selected format and any selected step language. Selected security fixes can start with optional migration. The editor previews the migrated source and reviews the separate fix request before sending it. Apply and Undo cover the combined proposal. Full-analysis Apply can begin with the chosen migration and pass the validated source to the finding and hardening stages. The migration checkpoint supports resuming the remaining work or reviewing the completed migration. Verify the native workflows with configured providers. [Java language unification](https://github.com/chardonnay/korTTY/blob/v2.26.0/app-docs/site/docs/en/reference/language-migration.md) · [Native detection](src/snippet_window/languages/mix.rs) · [Migration plans](src/snippet_window/ai_assist/migration.rs) |
| S2 · Verify snippet review actions | The standalone security report sorts findings by severity and lets users select individual findings before reviewing a fix request. Fix requests bind the selected findings to the exact reviewed source. Verify the desktop flow against a configured provider. Full code analysis has a separate selection workflow. Formatting and syntax checks offer a reviewed AI fallback when a local tool is unsupported or unavailable. Verify the fallback and its request and result reviews on native desktops. [Java report](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SnippetSecurityReportDialog.java) · [Native review and fix](src/workspace/snippet_access/ai_assist.rs) · [Native tools](src/editor_window/tools.rs) |
| S1/S2/M1 · Verify editor controls and migration | The library/editor divider resizes and remembers its position, including a matching Java backup setting when unset. Java restore maps open and active tabs to exact restored snippet records, including identical native records with different IDs. The snippet editor honors the Java preference for optional AI instructions and restores independent font sizes for alternatives, diffs, and reviews. Alternatives have read-only code previews, expansion, and selection copying. Verify divider dragging, restoration of tabs and font sizes, preview interaction, and reviewed requests on native desktops with a configured provider. [Java workspace](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SnippetWorkspaceDialog.java) · [Native layout](src/snippet_window.rs) · [Tab persistence](src/snippet_window/session.rs) |
| M1/B4 · Complete portable data adoption | Java backup retention and frequency initialize unset native backup settings. ASCII Art applies restored image-size and copy-format choices where local preferences are unset. The Java preview explains highlight ID collisions and binds archive references to a separate imported copy. The toolbar editor can assign unresolved Java buttons to saved connections or groups. Continue explicit review for other ambiguous group references. Native restore can reattach reviewed standalone and split GGUF files, GGUF vision pairs, and MLX directories to their original model IDs. Java model-catalog adoption already exists. Verify native desktop review and startup after restore on another host. [Field and identity audit](#remaining-field-and-identity-audit) · [Portable model metadata](src/profile_backup/data/ai.rs) |

The reduced editor has a multi-language completion list, a configurable
shortcut and reviewed opt-in inline AI suggestions after a typing pause.
Remaining gaps in the language data and native desktop verification are
tracked under [Editor, snippets and diagrams](#editor-snippets-and-diagrams).
Also decide which remaining consumers can accept server-selected AI models
(Swarm, scheduled AI, vision and embeddings). Track the
native and external release requirements separately under [V1–V7](#native-acceptance-and-release-gates).

### Work package references

The following work packages record the supported cases and remaining
implementation, acceptance or scope decisions. In this table, J code
paths are relative to `src/main/java/de/kortty/`, J manual paths to
`app-docs/site/docs/en/`, and R paths to this Rust working tree.

| Work package | Implemented scope and remaining work | Source comparison and completion condition |
| --- | --- | --- |
| B1 / M1 | Manual and server-selected profiles preserve validated exact loopback chat and OpenAI-compatible HTTPS completion paths, including custom OpenAI-compatible gateway paths, case variants and a trailing slash. Automatic inventory requires the canonical route. An omitted mode with a Java-blank model infers Auto where discovery is supported. Explicit `DEFAULT` restores as a server-selected chat profile. A reviewed Java global assignment can be adopted as the Terminal Chat default. A reviewed Java Text assignment applies to Terminal Chat, manual questions and journal note translation. A reviewed Java Agent assignment applies to standalone Ask and Run. Reviewed Java Coding and Security assignments apply to interactive snippet and file assistance. Reviewed loopback and exact HTTPS Anthropic Messages profiles preserve the Messages route and explicit model, including Java Auto and Default profiles. Journal questions support saved server-selected HTTP loopback and reviewed HTTPS profiles; text summaries support reviewed OpenAI-compatible HTTPS and compatible loopback HTTPS. Java Journal-role adoption is implemented. Other Java path families and the named exact-model consumers below still need a disposition. | J `core/AiServiceFactory.java`, `core/LocalLmModelResolver.java`, `model/AiProfile.java`. R `src/ai_manager/profiles/java_backup.rs::read_http_profile`. Preserve endpoint, protocol, source identity and earlier import fingerprints. Verify native review against a configured HTTPS gateway and assess explicitly reviewed use in other foreground workflows. |
| B4 | Finish the local-model dialogs and verify the managed runtimes. Signed mlx-lm 0.31.3 passed Qwen3 On/None, GPT-OSS Low/Medium/High, stale-setting rejection, Java profile adoption and startup rollback. GGUF vision and external inference with a single file and with three shards passed on Apple Silicon, Fedora ARM64 and Windows x64 under emulation. MLX settings offer the Java Never unload checkbox and retain the unsaved timed value while it is checked. | J `ai/mlx/EmbeddedMlxAiService.java`; R `src/ai_manager/profiles/imported_model.rs`, `src/local_ai/mlx_models/reasoning.rs`, `src/local_ai/streaming/harmony.rs`, `src/local_ai/managed_models/tests.rs`. The [MLX settings round trip](PORTING-PARITY.md#november-20-mlx-idle-timeout-and-never-unload) passed on Apple Silicon. Verify its desktop interaction, native Windows inference and additional signed runtime versions when available. |
| B6 | Newly added files and folders default to 50 MiB per file. Reviewed UTF-8, PDF and folder settings accept up to 1 GiB, with a 500 MiB scan limit. Legacy approvals retain their earlier bounds. Native Windows and Fedora ARM64 workers processed 500 MiB fixtures. Windows also passed cancellation and cleanup tests. | J `features/rag.md` and `rag/RagSourceScanner.java`. R `src/ai_manager/local/knowledge/source.rs` and `src/knowledge_pdf.rs`. Apple Silicon passed packaged-worker extraction, the exact 500 MiB limit, cancellation and spool cleanup. The local backend supports 5,000,000 passages and 64 GiB per snapshot. Above 8,192 passages, search reads vectors from the validated snapshot and index construction stages vectors in a temporary file. The expanded local format uses a 32-bit passage count. Fedora ARM64 passed staging, exact search, refresh and replacement publication with 524,288 dense synthetic 1,536-dimensional vectors. Apple Silicon passed the same workflow at 1,048,576 passages. Windows ARM64 passed 524,288 passages after correcting publication with an open reader. Verify higher corpus tiers with configured providers and real sources. |
| B8 | Verify LM Studio MCP over loopback HTTPS with a configured provider. Java Toolpack profiles can retain an inactive plugin hint. Adoption in AI Manager requires endpoint trust, a locally enrolled credential and exact user-entered tool names. | J `core/AiServiceFactory.java`, `core/LmStudioNativeAiService.java`; R `src/ai_manager/profiles/web.rs`, `src/local_ai/web_search/mcp.rs::search`. Verify native adoption and invocation with an installed LM Studio and the configured plugin. Preserve certificate validation, exact integration, masked query/excerpt review and model binding. Broader automatic web selection from later command output requires a scope decision. |
| T3 / T4 | Reviewed existing-file replacement destinations and native acceptance of macOS file drag-out. AppKit Copy starts from the original mouse gesture in the SFTP Manager or terminal sidebar. Reviewed AI replacement of the compared right server file uses the native Linux, macOS or Windows helper. | J `ui/SFTPManagerTab.java`, `ui/TerminalRemoteSidebar.java`; R `src/sftp_window/drag.rs`, `src/workspace/remote_dock/desktop_drag.rs`, `src/sftp_window/compare/ai.rs`. Verify the new AppKit drags in Finder, including cancellation, delayed file reads and route or policy revocation. General replacement must preserve reviewed identity, metadata and recovery under external changes. |
| Q1 | rsync accepts separate vacant-output batches and combined transfers mixing files, named folders and folder contents. Each saved route has a reviewed source projection and destination. Combined transfers publish one vacant or reviewed existing tree with scoped mirror deletion and recovery. Existing Linux uploads use the protected receiver helper. Recurring existing-directory approval binds calendar and Chain firings to the eligible saved routes and advances each receiver only after confirmed publication. Recurring uploads require the Linux v3 helper. Passwordless elevation supports reviewed files, directories and combined sources per route with separate protected Linux read, create and replacement roots. An upload can replace one exact reviewed Linux file. A direct ordinary or passwordless download can replace one reviewed local file per route. Both retain the original and preserve supported receiver metadata. Confirmed recurring file replacements record the exact successor and consume no removals. Windows supports a reviewed executable with a private staged DLL bundle. One-use changed-file SFTP downloads are implemented for Windows and Unix. The upload path supports login-owned private remote files with recovery. Explicit recurring SFTP calendar approval supports ordinary replacements in both directions with per-firing bounds and recovery. Recurring SFTP Chain approval passed pinned OpenSSH acceptance on Fedora. Privileged file transfers support one-use and bounded recurring replacement approval. Privileged folder uploads and downloads support one-use and recurring merges, including confirmed vacant-to-existing receiver progression. Configured desktop deployments and broader target metadata compatibility remain open. | J `features/jobscheduler.md`, `jobscheduler/JobSchedulerJobRunner.java`; R `src/job_executor/rsync.rs`, `src/job_executor/rsync/native/mixed.rs`, `src/scheduler_window/rsync.rs`, `src/scheduler_window/sync.rs`. Verify recurring approval and reapproval in native Scheduler windows, recovery after interrupted publication and guarded SFTP replacement. Fedora verified combined elevation with real sudo and pinned OpenSSH. Verify configured deployments and remaining native editor paths. Local file receiver regressions and the opt-in Fedora and Windows pinned SSH cases passed. Complete native Scheduler editor and remaining platform checks. Verify recurring passwordless receivers on remaining platforms. The reviewed creation-to-replacement layouts are implemented; derive any additional destination layout from a pinned Java case. |
| Q2 | Privileged SFTP transfers support one-use and bounded recurring replacement of a reviewed local or server file in both sudo modes. The ordinary and sudo Linux Scheduler routes implement opt-in archive path reuse per firing, ZIP Add, TAR regeneration and recovery for server and local output. Fedora passed isolated helper checks with real sudo and PAM. Pinned OpenSSH client fixtures passed for both sudo modes. Ordinary SFTP and the Linux sudo route support reviewed explicit-class symbolic permissions and owner/group name resolution. The Linux sudo archive helper creates root-private ZIP, including vault-backed password ZIP, and streams a verified local copy from an administrator download root. A separate protocol supports a reviewed vault-backed sudo challenge. | J `features/jobscheduler.md`, `features/sftp.md`, `ui/JobSchedulerDialog.java`. R `src/scheduler_window/remote.rs`, `src/scheduler_window/ownership.rs`, `src/job_executor/remote/server_archive.rs`, `src/job_executor/remote/privileged.rs`. Verify repeated schedules, local-copy replacement, cancellation and same-path archival through authorized sudo. Check named resolution, symbolic modes, changed pins and denied policy. |
| M1 | Java backups fill unset Coding Agents, remote sidebar, supported keyboard and recording preferences. Restored terminal preferences include shell tab titles, command timestamps, link detection, transparency and silence threshold. The Scheduler menu status and field-by-field terminal notification settings also restore. Supported SFTP transfer, idle and archive defaults fill unset fields. The preview identifies replace-on-conflict. Journal appearance, capture format, link behavior, and PDF branding fill unset fields. Terminal selection, paste protection and pacing, and compatible Quick Select patterns fill unset fields. Quick Select and terminal highlighting preserve supported Java expressions, including named captures, word boundaries and final-line anchors. The bounded matcher also imports lookarounds, numeric and named backreferences, atomic groups and possessive quantifiers. Inline and scoped Java case, Unicode-class, comments and line flags restore. Java grapheme escapes use the bounded matcher with grapheme classifications matching OpenJDK 25.0.2 and Unicode 16.0. Numeric and named backreferences apply the ASCII or Unicode case mode active at the reference. The Unicode backreference table matches JDK 25. Supported Unicode case-insensitive bracket classes match Java singleton and range rules. Unicode case-insensitive literals preserve Java single-character, literal-run, and quantifier boundaries. All 18 Java-named character properties use Unicode 16.0 and Java-specific identifier and whitespace rules. POSIX and binary Unicode properties preserve Java flag handling and category aliases. Java script and block selectors use Unicode 16.0 with Java's short script aliases and historical block names. Java octal, control, paired UTF-16, named scalar and short category escapes restore, and the bounded matcher preserves the previous-match anchor and subsequent empty matches. The generated Unicode 16.0 scalar name catalog matches OpenJDK 25.0.2. Java quote delimiters are removed before parsing expressions. Empty quote sequences preserve adjacency in classes and elsewhere. Isolated UTF-16 surrogate literals support bounded repetition, alternation and fixed-width lookbehind. Matching keeps UTF-16 positions internally and returns complete UTF-8 characters when displaying partial matches. Numbered and named backreferences can compare partial UTF-16 captures and follow Java case modes. Surrogate literals and ranges in character classes, the surrogate category and surrogate blocks use UTF-16 matching. Negation and intersections preserve low-surrogate membership. Other character predicates carry their surrogate membership in that mode. The UTF-16 matcher supports variable-width lookbehind with Java's width limits, nearest-first candidate order and original endpoint check. The bounded Java matcher uses UTF-16 positions for ordinary predicates and empty matches without an explicit surrogate atom. Linear Java matching returns empty matches after nonempty matches and checks low-surrogate positions after empty matches. The bounded matcher applies Java word boundaries and selects code-unit or code-point scanning from the source predicates. Regular word assertions use the bounded Java matcher when supplementary characters or nonspacing marks can affect them. Escaped supplementary characters in literal runs preserve Java's scanner selection. The 3,251-case comparison matches OpenJDK. The recorded Java line-ending cases cover CRLF retry, direct and grouped repetition, and lookbehind. Imported whole-word highlight rules retry alternatives inside Java boundary assertions in the terminal and logfile viewer. Inline canonical-equivalence flags cover bracket classes and explicit Unicode properties. Pending Java highlight restores recover the marker for legacy literals. Reimport upgrades a legacy remapped set in place when its content-derived ID proves the relationship. Ambiguous legacy source IDs preserve the local set and show the explicit mapping to a separate imported set during review. Audit other regex syntax and the limits of the bounded fallback. Compound class negation and property complements subtract from the scalar range, including at U+D7FF and U+E000. Nested classes and intersections preserve Java set operations, including empty operands, lone ampersands after nested operands and vertical-whitespace escapes in ranges. Remembered-window and dashboard options and fixed startup geometry with signed coordinates and maximization fill unset fields. Java startup applies stored bounds and maximization. The restore preserves those values when the record includes fullscreen metadata. Snippet analysis diagram, modularization, and source-code export defaults fill unset fields. File-editor caret preferences and the active Java snippet editor font and palette fields also restore. The logfile viewer uses native terminal highlight sets and a saved link, path and keyword presentation. Java backups restore compatible custom highlight sets for presentation and resolve logfile viewer references at ID conflicts. Existing local selections are preserved. Verify native clicks and presentation across desktop backends. Live terminal master and alternate-screen settings fill unset fields. The global default and imported SSH, local shell and serial choices follow remapped custom IDs. Transactional restore verifies the reviewed mapping before publishing connections. Serial connection editing exposes the same set selector. Custom Journal markers and ordered rules restore with exact remapping at conflicts. Remaining Java backup work covers residual regex semantics, unmapped global settings and unresolved or ambiguous identities. Native inspection of retained analysis snapshots and diagrams is implemented and awaits desktop acceptance. Java GGUF and MLX registry metadata restores as inactive hints for separately reviewed native models. Saved snippet and folder analyses can restore from matching Java library entries with inert workflow evidence and verified source snapshots. Read-only run history includes reviewed options, stages, completion markers, checkpoints and model provenance. Unique built-in skill identities restore historical usage and Java-specific size measurements. Custom, deleted and otherwise unmapped Java IDs restore as separate read-only usage histories in native skill reports. Exact new SSH, local shell, and serial profiles can restore Memory documents, history and fully matched mixed archives using canonical and supported legacy scope IDs. Default, text, coding, Agent and snippet security role references restore as inactive suggestions. Java RAG definitions restore as inactive suggestions. Java Scheduler file transfers, sudo staging, ordinary or privileged archives, and sudo commands, snippets and file actions restore as disabled drafts. Staging, archives, sudo file actions and sudo virtual terminals bind exact individual routes. Adoption requires a reviewed sudo mode and current policy. Archive and protected transfer workflows verify their installed helper where required. Java rsync jobs restore as disabled route-bound drafts with independently selected native destinations and fresh review. | J `core/BackupManager.java`, `features/backup.md`. R `src/profile_backup/archive/java.rs::classify`, `src/profile_backup/java_migration.rs`, `src/profile_backup/java_scheduler.rs`. Existing saved connections support explicit AI Memory destinations. Colliding Java filenames are reported and exact archive IDs restore independently. Windows ARM64 verified the assignment dialog and restart. Verify the workflow on macOS and Linux desktops. Verify serial Memory in a native desktop terminal. Verify adoption of imported roles and model settings on native desktops. Keep credentials, host pins, executable paths and execution approvals subject to separate review. See the detailed M1 row for remaining Scheduler and Memory cases. |
| U4 | ZIP/TAR.GZ and optional Windows MSI and Linux ZIP/DEB/RPM/Pacman/Flatpak staging exist. ARM64 passed the real Java-to-Rust Pacman downgrade and Flatpak replacement. Host-shell integration and required local Landlock isolation passed in the Fedora ARM64 Flatpak. Both MSI architectures passed Windows Installer database and cabinet verification using retained executables. Native Apple Silicon DMG creation, app copy and launch passed. | Java v2.26.0 release assets and R `packaging/src/main.rs`, `packaging/src/dmg.rs`, `packaging/src/msi.rs`, `packaging/src/linux.rs`. Verify the remaining clean-system install, upgrade, removal, dependency and signing cases on native systems. Repeat the Flatpak launch and Landlock checks on x86-64. The earlier notarized Apple Silicon ZIP covers its recorded source. |

For OpenAI-compatible and native LM Studio chat, Java DEFAULT omits `model`
even when a stored model name is present. Rust preserves that behavior in
OpenAI-compatible, native LM Studio chat and MCP requests. The Terminal Chat and MCP search reviews identify
the server as the model selector. Standalone terminal Agent Ask and Run also
offer loopback profiles and trusted OpenAI-compatible HTTPS profiles. A
saved Agent role assignment, including an adopted Java assignment, selects
the profile for standalone Ask and Run. HTTPS requires a saved Agent opt-in,
and the outbound request still requires review.
Reviewed Java Coding and Security role assignments can also select the
server-default profile for interactive snippet and file assistance. The
review shows the destination and identifies the server as the model selector.
Standalone Agent Ask and Run also use an eligible Coding assignment when
no Agent assignment takes precedence. The same HTTPS opt-in applies.
The reviewed full code analysis chooser accepts server-selected profiles
for single snippets and folders and follows the Coding assignment. A report
records the server selection mode. Verification of accepted changes may use
the same profile through a fresh analysis review. HTTPS split planning,
module generation and repair use separately reviewed requests and bind the
server-selection mode and endpoint. Local split planning and generation
can use a saved loopback server-selected profile. The plan retains the
reviewed profile revision and blocks generation if that revision changes.
Applying findings to snippets and folders also accepts saved loopback
server-selected profiles. Interrupted snippet applies retain the approved
profile revision. Reviewed diagrams from saved analyses also allow saved
loopback server-selected profiles and recheck the profile before a repair.
Single-snippet and folder apply accept saved trusted HTTPS profiles. The
folder review checks all project context, including files outside the
selected findings. Both workflows check each request and returned
replacement for protected values and require a separate review before
publishing changes. The private TLS fixtures cover the exact reviewed
requests for folder analysis, split planning after report storage, and
accepted-file publication. Verify these workflows against a configured
external HTTPS gateway.
Model discovery is skipped. Provider-reported
metadata can inform usage records after a response. Exact-model workflows keep
their own profile restrictions. APIs that require an explicit model can reject
these requests. [LM Studio documents that rejection](https://lmstudio.ai/docs/developer/rest/streaming-events#error).

The following work requires native acceptance or a scope decision.

- **Native acceptance, V1–V5:** window/split movement, geometry and focus,
  notifications, supported shells, the 21 terminal profiles, editor/diagram
  interaction, configured providers and installed signed GGUF/MLX runtimes.
  Windows ARM64, Apple Silicon and Fedora have useful partial evidence;
  native Windows x64, macOS Intel, Wayland and X11 need their remaining cases.
- **Security and release, V6–V7:** resolve the recorded dependency advisories,
  obtain independent external SSH review, build and verify one fixed source
  snapshot per target, and measure startup, idle memory and p95 input latency.
  An existing test count or notarization does not cover subsequent source edits.
- **Product decisions** cover automatic web requests using later command
  output and round-wide approval of future commands across Swarm targets.
  An explicit grant for one run or one target already exists.
  Larger or dynamic Swarms, incognito scope,
  optional telemetry and third-party effects also need decisions. Review
  additional language coverage against the agreed reduced-editor scope.
- **Explicit scope/deferments:** both Mosh modes are excluded; application
  text stays English; JVM/JMX/JAR mechanisms use native equivalents. Real
  IBM/HP and physical serial checks remain deferred by the user.

## Recorded implementation checkpoints

The [existing-folder Scheduler and skill history checkpoint](PORTING-PARITY.md#scheduler-rsync-uploads-to-existing-linux-folders-and-java-skill-statistics)
connects the native receiver protocol to saved uploads and adds read-only
statistics for unbound Java skill IDs.

The [existing rsync receiver, archive sudo and Java history checkpoint](PORTING-PARITY.md#existing-rsync-receiver-helper-archive-sudo-credentials-and-java-apply-history)
adds a protected Linux receiver protocol for an exact tree, vault-backed
sudo for installed Scheduler archives, and read-only Java apply-run details.

The [scheduled transfer and archive checkpoint](PORTING-PARITY.md#scheduled-transfer-batches-protected-archive-copies-and-java-archive-targets)
adds Unix rsync source batches, Unix one-use replacement downloads, protected
archive copies and exact-route drafts for ordinary Java archive fan-out.

The [knowledge, archive and Pacman checkpoint](PORTING-PARITY.md#java-knowledge-and-archive-drafts-protected-zip-and-pacman-packaging)
adds inactive Java RAG and Scheduler archive migration, AES-256 ZIP through
the protected sudo helper, and native Pacman packaging.

The [exact HTTPS, Java model registry and password ZIP checkpoint](PORTING-PARITY.md#exact-https-routes-java-model-metadata-and-password-zip)
adds reviewed exact completion paths, inactive native model metadata,
password ZIP on the ordinary Scheduler server route and streamed PDF input.

The [loopback Messages, analysis history and archive checkpoint](PORTING-PARITY.md#local-messages-profiles-analysis-histories-and-verified-archive-copies)
adds reviewed local Messages profiles, verified Java analysis history restore
and optional digest-verified local copies of Scheduler server archives.

The D1/A1 shell integration and Agent recognition checkpoint retains its
acceptance and distribution work. Step 2 records the D2, A5 and P1
implementation for connection input settings and managed policy. Step 3 records
SFTP transfer settings, replacement hardening, browser image and external-file
editing, server-only archive creation, Unix rsync upload, and typed sudo file
actions. Step 4 records interactive Swarm persistence, reviewed provider
routes and tools, selectable tokenizers, and larger knowledge and journal
indexes.
The [reviewed HTTPS workflow checkpoint](PORTING-PARITY.md#reviewed-https-profiles-for-swarm-scheduler-and-journal-summaries)
extends that provider support to interactive Swarm, scheduled Agent and Swarm,
and journal summaries.
The [external skills and editor checkpoint](PORTING-PARITY.md#external-skills-python-structure-and-java-effect-exchange)
adds reviewed provider discovery and updates, Python bindings, and
fractional effect interchange.
The [command summaries, Lua tools, and backup checkpoint](PORTING-PARITY.md#command-summaries-lua-editor-tools-and-ai-profile-backup)
adds the release-specific editor and journal workflows, AI data backup, and
the personal startup password setting.
The [Scheduler replacement, directory rsync, and MiniMax CLI checkpoint](PORTING-PARITY.md#scheduled-changed-file-downloads-rsync-directories-and-minimax-cli)
extends the one-use Windows download workflow and adds the Unix directory and
explicitly reviewed CLI paths.
The [reviewed CLI workflow checkpoint](PORTING-PARITY.md#reviewed-cli-profiles-for-agent-swarm-scheduler-and-journals)
adds CLI execution to Agent Ask/Run, interactive and scheduled Swarm, scheduled
Agent and manual and automatic journal summaries.
The [CLI catalogue and profile preferences checkpoint](PORTING-PARITY.md#cli-catalogue-lm-studio-model-loading-and-profile-preferences)
adds the named provider catalogue, passive installation suggestions, reviewed
LM Studio model loading and eligible CLI profile preselection.
The [Swarm draft and command review checkpoint](PORTING-PARITY.md#named-swarm-drafts-and-command-batch-review)
adds named target setups, named completed rounds and one confirmation for the
exact commands currently ready across several targets.
The [scheduled Swarm capacity checkpoint](PORTING-PARITY.md#scheduled-swarm-target-capacity)
adds parallelism up to sixteen and up to 32 reviewed SSH targets for both
read-only advice and iterative runs.
The [reviewed snippet split checkpoint](PORTING-PARITY.md#reviewed-https-and-cli-snippet-splits)
adds masked HTTPS and CLI planning and generation for saved analyses, with a
fresh review for each outbound module or repair.
The [reviewed CLI answers and analyses checkpoint](PORTING-PARITY.md#reviewed-cli-journal-answers-and-snippet-analyses)
adds journal and cross-journal answers, single-snippet and folder analyses,
and a separately reviewed split after the outbound analysis is saved.
The [model-family prompt checkpoint](PORTING-PARITY.md#model-family-prompt-presets)
adds saved profile presets and effective prompts in the main reviewed workflows.
The [autonomous knowledge checkpoint](PORTING-PARITY.md#reviewed-autonomous-knowledge)
adds per-store opt-in and separately reviewed retrieval for Agent, Planning,
Swarm and the Scheduler.
The [AI setup and scheduled Qdrant checkpoint](PORTING-PARITY.md#ai-setup-and-scheduled-qdrant)
adds role/RAM-based GGUF recommendations, cloud presets, loopback model-server
discovery and offline reuse of approved Qdrant excerpts in the Scheduler.
The [guided local AI and knowledge scale checkpoint](PORTING-PARITY.md#guided-local-ai-and-knowledge-scale)
adds the managed GGUF setup and raises the explicitly reviewed index limits.
The [signed catalog, Swarm and journal checkpoint](PORTING-PARITY.md#signed-catalog-swarm-renaming-and-journal-status)
adds catalog refresh, completed Swarm renaming and classified journal totals.
The [manual, chat, memory and editor checkpoint](PORTING-PARITY.md#manual-cli-chat-previews-memory-cleanup-and-editor-tools)
adds the reviewed manual CLI path, native chat previews, reviewed AI Memory
cleanup, shared editor formatters and saved SFTP archive defaults.
The [Swarm, file comparison, table and Linux badge checkpoint](PORTING-PARITY.md#swarm-scheduling-file-comparison-ai-tables-and-the-linux-badge)
adds a disabled Scheduler handoff draft, reviewed comparison requests and
local file drafts, native Markdown tables, and the persistent LauncherEntry
counter.
The [Swarm controls, remote drafts and desktop exports checkpoint](PORTING-PARITY.md#swarm-controls-remote-drafts-and-desktop-exports)
adds one-target scheduled Swarms, per-target and whole-Swarm controls, a
reviewed SFTP new-file workflow, desktop export handoff and native chat math
and raster clipboard actions.
The [Scheduler groups, Swarm command sequences and browser journals checkpoint](PORTING-PARITY.md#scheduler-groups-swarm-command-sequences-and-browser-journals)
adds persisted group selection with fresh route validation, ordered exact
command batches and reviewed standalone journal HTML.
The [outbound editor and connection checkpoint](PORTING-PARITY.md#outbound-editor-workflows-and-saved-connection-window-geometry)
adds reviewed Journal note translation and CLI snippet assistance, SFTP AI
streaming, built-in Groovy indentation and private connection window geometry.
The [migration and file operation checkpoint](PORTING-PARITY.md#java-snippet-migration-password-commands-and-rsync-directory-upload)
adds private Java snippet library import, manual SSH and SFTP password programs,
Unix rsync directory upload to a new path, and prompt Windows AI stream cancellation.
The [file actions, drag transfers and knowledge checkpoint](PORTING-PARITY.md#protected-file-actions-sftp-drag-and-larger-knowledge-indexes)
adds typed Linux Scheduler rename and delete, SFTP drag and draft destinations,
larger local knowledge indexes, and an optional Linux ZIP. Fedora namespace
fixtures cover the privileged file protocol and filesystem operations.
Installed sudo over authenticated SSH remains an acceptance case.
The [local drop, protected copy and package checkpoint](PORTING-PARITY.md#local-sftp-drops-protected-folder-copy-and-linux-packages)
adds desktop copies in the Local pane, replacement and refresh of the
compared right local file, protected Scheduler folder copy, and optional
native Linux DEB and RPM staging.
The [privileged archive checkpoint](PORTING-PARITY.md#privileged-scheduler-archives)
adds a separately installed Linux helper mode with configured source and
destination roots, and an exact Scheduler approval for passwordless
server-only archive creation.
The [journal, desktop and knowledge checkpoint](PORTING-PARITY.md#startup-recovery-native-desktop-actions-and-larger-knowledge-stores) adds startup recovery for native interactive journals,
local Windows Quick Select file opening, a macOS status item, expanded
knowledge-source capacity, and a checked Linux server-file replacement path.

## Confirmed differences from the Java v2.26.0 release

The [tagged release notes](https://github.com/chardonnay/korTTY/releases/tag/v2.26.0)
were checked against the working source. Agent-to-Chat continuation, the Agent
profile role, journal chat transcripts and exports, and the native editor
structure panel are present. Finished terminal Run presentations now offer
Chat with a follow-up field beneath the pane, including Classic. When Chat
is unavailable, the offer and the entries in the existing run menus stay
visible and disabled. The status pill, Orbit, Minimap, and the toast badge
now expose the shared run actions and earlier-run chooser on right-click.
Fedora verified Spotlight, Orbit, Minimap, the toast badge, and managed
Chat denial under X11 and native Wayland. Windows ARM64 verified
Copy answer from Spotlight and Continue in AI Chat from the terminal
footer. A2 tracks the rest of the Windows matrix and the macOS workflow.
The design editor supports owned naming prompts, and the step menu copies
the full retained masked output. Both have [outstanding desktop checks](#implemented-features-with-outstanding-checks).
Settings and AI Manager share the Java matching rules. Remaining control
coverage is tracked in the [search inventory](#settings-implementation-and-search-coverage).
[Terminal handoff comparison](PORTING-PARITY.md#november-21-terminal-run-chat-handoff).

- **S1 — Editor tools.** Native Lua highlighting, completion, and LuaJIT
  detection are available in the snippet and file editors. Reviewed tool
  actions use installed StyLua and `luac -p`. Tool discovery includes the usual
  macOS locations for Finder and Dock launches. Verify the native UI and actual
  macOS launch environment. The reviewed tool menu covers Lua, shell, Rust,
  Go, Python Black and Ruby RuboCop. Native editors also offer built-in
  JSON, INI/Properties and Groovy indentation and reviewed installed tools for XML,
  YAML, TOML, HTML, CSS, JavaScript, TypeScript, Java, Perl, SQL and Terraform.
  Java bundles more formatter runtimes.
  Verify the newly added installed-tool routes on each native platform.
  The snippet editor also offers built-in and remembered language
  labels. Java's `customSnippetCodeLanguages` list appends validated,
  normalized entries to the existing Rust list on additive restore.
  Verify selecting and remembering labels across native editor windows.
  Snippet editors and previews share saved line-number and word-wrap
  toggles. Java `snippetLineNumbers` and `snippetWordWrap` fill unset
  Rust choices independently. Unwrapped lines support horizontal
  scrolling and caret tracking. Verify both switches during live
  editing, scrolling and window transfers on native desktops.
  Snippet and folder analysis history supports a saved 1–20 report
  limit, with a default of five. Java `snippetAnalysisHistoryMaxSize`
  fills the unset Rust preference. Saving a new report applies the
  limit and preserves pinned records, verified evidence and pending
  recovery. In Settings, lowering the limit previews how many reports
  across current snippets and folders would be removed as new analyses
  are saved. The preview and publication share the same retention
  rules. Verify both on native desktops.
  The separate `snippetAnalysisMaxStoredContentBytes` preference fills
  an unset Rust source limit. New report, apply and checkpoint source
  fields use the lower of the user limit and the managed ceiling.
  Existing snapshots remain subject to the managed ceiling and the
  file budget. Verify the storage control on native desktops.
  Snippet editor tabs capture debounced source versions and navigate
  them in the editor. Saving a snippet persists its versions. Java's
  `snippetHistoryMaxSize` restores as an unset global preference, and
  the private library restore preserves saved versions and per-snippet
  overrides. Verify the slider, tab transfers, and overrides on
  native desktops.
  The Structure panel restores unset visibility and requested width
  from Java's `snippetStructurePanelVisible` and
  `snippetStructurePanelWidth` independently. Verify drag and reopen
  behavior on native desktops. The analysis report can appear beside
  its matching editor with a draggable width. Java's
  `snippetAnalysisPanelVisible` and `snippetAnalysisPanelWidth` fill
  unset fields separately. Opening an editor with saved analysis
  history reopens the enabled panel. Narrow layouts and active reviews
  use the full report tab. Verify docking, resizing and source jumps
  on native desktops. Apply progress can move between the report and
  a right-hand dock. Live and same-session runs follow the saved
  placement, and restored runs can be docked explicitly. Java
  `snippetAiProgressDockVisible` fills the unset placement preference.
  Verify moving live and saved progress, narrow-window fallback, and
  opening review from the dock on native desktops.
  The saved code-analysis report font and the default expansion state
  of classic hardening options restore from Java's
  `codeAnalysisFontSize` and `codeAnalysisHardeningExpanded` when the
  matching Rust preferences are unset. The analysis preview and
  enlarged flowchart share a saved diagram-options toggle. Java's
  `codeAnalysisDiagramOptionsExpanded` fills that preference when
  unset. Project analysis also saves its diagram visibility independently
  of automatic generation, and Java `codeAnalysisProjectDiagramVisible`
  fills that unset choice. Snippet diagrams and analysis previews share
  a saved vertical or horizontal layout. Java `snippetDiagramLayout`
  fills the unset layout preference. Snippet diagrams and analysis
  previews share the saved system, light or dark palette and a custom
  light canvas. SVG and PNG diagram exports use those same colors.
  Java `snippetDiagramColorMode` and `snippetDiagramBackgroundColor`
  fill the matching unset preferences independently. Verify controls,
  OS theme changes and reopen behavior on native desktops.
  Java's saved classic and input-hardening selections, input enable
  switch, and file-size limit fill unset Rust preferences independently.
  Snippet Analysis and Terminal Workflow use those defaults when
  initializing reviewed requests. Verify the restored choices in both
  native dialogs.
- **J2 — Journal summaries and progress.** Summary cards follow command
  boundaries and omit help-only calls and recognized failed starts. The
  reviewed chunk option processes retained long command output in multiple
  masked requests. The progress window can reopen while the pass runs and
  shows elapsed time and an estimate for planned work. The native viewer and
  HTML bundle use a 40-pixel minimum scrollbar thumb. Verify dragging on native
  desktops and in browsers that support the export's scrollbar styling. The
  Java and Rust filtered raw bundle counters both count retained non-partial
  input records. Rust also persists the classified command count for the
  full-journal header and exports, including recovery from retained capture.
  The startup pass also finalizes abandoned native interactive journals with
  automatic summaries disabled. A linked chat that is unavailable opens in a
  read-only transcript tab. Verify the tab from the viewer and the journal dock
  on native desktops. Live running cards use Java v2.26.0's 15-minute initial
  age and minimum interval after a successful preview for the same command.
  The native viewer exposes the explicit Summary now override. Journal cards,
  closing summaries, single-journal questions and screenshot descriptions store
  observed token totals. The journal manager uses configured profile rates and
  marks incomplete estimates, including grouped totals with mixed currencies.
  Verify live desktop controls and configured provider usage on native targets.
  Multi-journal requests and CLI answers without token reports have no
  per-journal attribution. New Java profile imports retain supported token
  prices and currency. Usage stores the selected profile's identity and display
  name. Re-evaluation suggests that profile when it is still available and
  resolves original Java IDs through unique imported profile provenance.
  Reviewed OpenAI-compatible HTTPS profiles can use the server's default model
  for journal summaries. Manual runs require an explicit review. Recording and
  Scheduler use separately saved approvals. Changing the model selection mode
  invalidates the existing approval. A private TLS fixture verified the
  evidence-free probe, masked summary request, omitted `model` field and
  revocation on macOS ARM64 and Fedora ARM64. Verify the settings and run
  against a configured provider on a native desktop.
- **P1/U3 — Startup and backup.** The managed password gate also supports an
  opt-in personal startup password. Java prompts by default and offers saved
  unlock. Native personal startup protection defaults to off. Security settings
  offer device-local saved unlock. A password requirement takes precedence and
  stale or unavailable device credentials return to the typed password prompt.
  Encrypted profile backup now includes saved AI and Swarm chats,
  eligible AI memory, skill statistics, and AI model and knowledge-source
  metadata. Restore retains local memory/statistics and removes portable AI
  approvals. The AI Manager can reattach a reviewed local GGUF file or complete
  shard set to an empty restored registration, retaining its ID and settings.
  Vision reattachment publishes the verified private copies of weights and
  projector together. MLX reattachment reviews the local directory, matches
  its saved asset inventory and publishes the private copy as one directory.
  Complete native desktop and cross-host restore acceptance.
  Java AES-256 and legacy ZipCrypto backups can add supported connection,
  snippet, theme, project, credential environment and saved AI chat data
  through an omission-aware preview and
  startup restore. The Windows ARM64 fixture covers repeated startup replay.
  Java GnuPG archives for one supported recipient use the same preview and
  startup restore. Native fixtures cover the default GnuPG envelope and one
  compressed packet. Java chat UUIDs and environment IDs are preserved.
  AI chat restoration reuses standalone masking and retains Agent history
  without carrying provider authority or live links. Java Swarm conversations
  restore as read-only archives with messages, server outcomes and usage.
  Java SSH host keys have a separate fingerprint review in the backup dialog.
  The selected new keys are published through the native trust store.
  The Java SSH credential review imports supported managed private key copies,
  stored SSH passwords and inline target or jump passwords. The source master
  password and unlocked destination vault protect passphrases and passwords.
  Unencrypted managed keys can be reviewed without a vault. Active assignments
  bind to exact new routes without modifying colliding native entries. Startup
  checks the vault, key catalogue, managed destinations and connection catalogue
  before publishing and can replay a partially installed transaction. An
  unstarted stale import can be discarded from the startup error screen.
  Supported Java HTTPS, loopback, embedded-model and CLI AI profiles restore
  as drafts subject to current managed policy. Local profile names take
  precedence. AI Manager reviews the endpoint, registered model mapping, or
  native executable and literal arguments before use. A default is chosen
  separately. Recording and automation Journal profile assignments and
  evidence limits have explicit adoption suggestions. Default, text, coding,
  Agent and snippet security roles, model registry metadata and RAG definitions
  can also restore as inactive suggestions. Other global settings and unresolved
  scopes remain in M1. Provider credentials and execution approvals require
  separate native review.
  Supported Java Scheduler command, snippet-script, AI Agent, AI Swarm, and
  file jobs restore disabled. They bind to SSH connections added by that restore.
  Selected connection folders retain their ordered target expansion, including
  nested folders. Each folder's expansion must exactly match the source backup.
  See the [Scheduler folder restore checkpoint](PORTING-PARITY.md#java-scheduler-connection-group-restore).
  Snippet jobs also require matching snippet and variable definitions. Existing
  job IDs take precedence.
  The Rust importer dispatches all 15 action names in the tagged
  `JobActionType.java`. Unsupported option combinations, unresolved or
  conflicting target and snippet references, Scheduler credentials, host
  pins, history and webhooks have their own omission or review paths.
  Later Windows ARM64 runs supersede the earlier interrupted application run.
  The connection-group checkpoint passed 3,308 application tests, including
  encrypted backup/startup replay coverage. A later historical checkpoint passed
  3,320. Native desktop review and cross-host acceptance remain open. M1 tracks
  remaining fields, action options and shared target identities. The
  [Java temporary-key restore](PORTING-PARITY.md#november-23-java-temporary-ssh-key-restore)
  already binds reviewed credentials to eligible new profiles. Native
  restore review and expiry feedback remain open.

The Rust packager stages ZIP archives for Windows and macOS and a TAR.GZ for
Linux. The optional `--linux-zip` flag emits a portable Linux ZIP and checksum
alongside the TAR.GZ. Matching Linux build hosts can also request
`--linux-deb` and `--linux-rpm`. Native install and clean-system verification
remain in V7. MSI, DMG, Flatpak and Pacman staging are also implemented
under U4. Their remaining work includes native distribution acceptance.

The broader release audit also confirmed these workflow differences:

- **A3/B1/S3 — AI.** Native Swarm can save a named target-only draft for
  saved SSH connections and give a single approval to the ordinary commands
  shown across several targets. Native **Schedule…** stages a disabled
  draft for one or more eligible saved SSH routes. Interactive Swarm can
  pause, resume and restart an individual target, or restart the whole round.
  Restarts drain prior work and use fresh reviews. Rust also runs saved
  snippets through its reviewed Swarm mode. Java's standing round-wide
  approval extends to later commands that were absent from the initial review.
  A native batch includes the currently known ordinary commands in order per
  target. A separate explicit per-target grant can cover later ordinary
  commands in that run. Elevation and managed per-command confirmation retain
  their own reviews. Native scheduled Swarm
  supports sixteen parallel slots and 32 selected saved SSH routes. Java can
  resolve current group membership including descendants. Native jobs persist
  selected groups and validate the effective route list at firing and dispatch.
  A membership or route change requires refreshing and reviewing the job.
  Larger groups need a separate capacity check. Reviewed CLI profiles serve journal summaries
  and scheduled Agent/Swarm alongside the reviewed HTTPS routes. The Java CLI provider
  catalogue has 18 named descriptors, seven with executable discovery hints,
  and built-in templates for Codex, LM Studio and MiniMax. The native catalogue
  offers the same names and passive suggestions for seven routes, including
  verified Node and package review for MiniMax. Reviewed LM Studio model load
  and eligible CLI role preselection are implemented. Saved snippet splits
  can review HTTPS or CLI planning and generation. The automatic follow-up
  after a saved analysis can offer a separate HTTPS or CLI planning review.
  Journal questions and regular snippet analysis accept reviewed CLI profiles.
  The shared HTTP provider applies compatible MiniMax thinking settings and
  handles native response envelopes and streams. The Java importer retains an
  exact supported MiniMax native endpoint in its own connection mode. Regional
  accounts and live inference still need acceptance.
- **B1/B5/J3 — AI profiles and knowledge.** Java has model-family prompt
  presets and a separate per-store opt-in for autonomous retrieval in Agent,
  Planning, Swarm and jobs. Rust supports those review flows alongside
  Text and Coding retrieval. Live review supports local indexes and Qdrant.
  Scheduler reviews support local, anonymous Qdrant and vault-backed Qdrant
  indexes. Real-corpus performance at the implemented local ceiling and the
  separate Qdrant capacity review remain open. Durable environment-key
  Qdrant is a native extension beyond the Java vault-key route.
  Native model-family presets and GGUF recommendations use the pinned
  catalogue. Cloud setup offers eight presets with offline examples. The guided
  GGUF setup is in the working source, with native acceptance pending. Signed
  catalog refresh and verified fallback are implemented. A live release and
  its independent publisher trust key are needed for production acceptance.
  AI Chat and Session Journal can hand verified exports to the desktop's
  registered application. The journal viewer can save standalone local HTML
  and open the verified file in the registered HTML application. Native
  handler launch still needs acceptance.
  The Java chat renders inline SVG, raster data URLs, Mermaid, LaTeX and
  Markdown tables. It offers copy actions for a whole table, column or cell.
  Native chat previews static SVG, Mermaid and embedded raster images in
  bounded local memory and retains source fallback. Native Markdown tables
  support table, column and cell copying. Fenced and display LaTeX math have
  a bounded native preview. Embedded raster images can be copied at their
  original resolution. Verify the native view and clipboard ownership on each
  desktop. Unsupported math remains available as source.
  Native AI Memory now has separate reviewed merge and shorten actions with
  a proposal diff and revision-checked apply. Complete native UI and live
  provider acceptance for both actions.
- **T3/Q1/Q2 — File operations.** Java's SFTP manager has drag transfers between
  panes and bounded external drag-out, including from the terminal file
  sidebar. Native drag transfers between the panes use the same file manager
  queue as its upload and download actions. Native desktop drops in the Server
  pane use the same upload queue on Windows, macOS, X11 and Wayland. Drops in the
  Local pane copy files and folders with no-replace naming, including with
  SSH disconnected or remote transfer denied. Native Windows, Wayland and X11 can also offer
  Local pane selections to other applications using its drag grip. The Server
  pane prepares up to 20 files and 16 MiB on the verified SFTP connection before
  offering the same native Copy gesture. The terminal's Remote files sidebar
  uses the same preparation and Copy source for its current regular-file
  selection. Native desktop acceptance, including the implemented macOS
  AppKit drag-out in Finder, remains open. Native archive dialogs have per-archive options and saved
  remote directory and
  compression defaults. The Java transfer settings exchange carries
  explicitly provided archive fields. The SFTP file comparison can review
  an AI explanation request or generate a draft from both versions. Prompt
  presets are editable. A draft can open as a new local file or unsaved
  snippet, or be reviewed for publication under a new name in a canonical
  directory on the same authenticated server connection. The server operation
  publishes only exact reviewed bytes and requires OpenSSH-compatible
  no-replace hard links. Streaming profiles show masked partial responses and
  can stop before publication. Rust can replace a separately selected existing
  local file with an optional new `.bak` copy. The compared right local
  file can be selected directly and the comparison refreshes from the same
  pair after success. The right compared server file can also be replaced with
  a reviewed optional `.bak` through the native Linux, macOS or Windows helper. It
  requires a protected directory and matching ownership, bytes and access metadata.
  The same helper supports another existing file selected by folder and name
  or from the server listing. Native macOS and Windows OpenSSH acceptance
  remain open. The draft result lets users switch
  between both masked originals or compare either original with the draft. Native UI and
  configured provider acceptance remain open.
  The remaining Scheduler replacement, rsync and sudo variants are tracked
  in Q1 and Q2.
- **D2/P1 — Connection settings and credentials.** Java stores per-connection
  outer window geometry in its editor and private connection XML. The pinned
  Java launch reads project and global geometry. Its portable connection
  exporter and Duplicate omit that machine-local value. Native saved SSH
  connections can edit and import the private value. **Connect in New Window**
  applies it without changing the shared window or remembered global placement.
  Manual SSH and SFTP can use a private vault password program with exact
  executable and arguments, reviewed SSH pins and one approval per launch.
  Java also supports free-form shell commands. Define any additional shell,
  Java credential migration or unattended support before implementing it.
  Optional startup unlock and reviewed Java temporary-key restore are
  implemented. Eligible saved local SSH profiles support unattended
  temporary keys for Scheduler and rsync, including a distinct jump-host
  key. After fixture vault rotation this Mac verified native route reselection,
  renewed approval and successful rsync. Automated editor replacement and
  isolated reconnect passed. This Mac also verified manual replacement in the
  saved connection editor, Discard, Save, restart, expiry and a fresh isolated
  reconnect. [Native key replacement](PORTING-PARITY.md#november-26-native-saved-ssh-key-replacement-and-expiry) · [Scheduler rotation](PORTING-PARITY.md#november-25-native-key-rotation-and-renewed-rsync-approval)
  · [Editor replacement](PORTING-PARITY.md#november-26-saved-temporary-key-editor-and-isolated-reconnect)
  · [Backup review and editor checks](#implemented-features-with-outstanding-checks)
- **D5/A4 — Coding-agent indicators.** Native badges exist on macOS and
  Windows. Linux emits a persistent LauncherEntry D-Bus counter with an
  installed desktop entry. The native bus and count lifecycle have a
  Fedora fixture. Visible dock acceptance remains open.

## Basis and confidence

- Java reference is the exact `v2.26.0` tag at
  `b235d91f20356f8a9b33ad5398550a043cc21ed2`. The earlier audited release
  commit `1ebbe724ee84d55f31295ec3060eecad3653d2f2` differs only in
  `package/size-baselines.json`. The latest spot checks use the tagged tree.
- The November 19 comparison used the worktree based on `68d3093f` and the tagged Java documentation and source. The November 18 audit used uncommitted Rust source on `main`
  at `e3c1760a576f0f358d529c5076537f60d32e7f22`. The previous audit on
  `8fdb5d4` and the earlier PR #4 runs are historical. GitHub records
  successful format, Clippy, test, release-build and staging steps for all
  three runners on the PR #7 merge commit. The later working-tree changes have
  individual verification records. [Merge CI](https://github.com/chardonnay/korTTY_rust/actions/runs/44106367721)
- SithTermFX remains v1.2.7 at
  `8b02de38b7c6396f1af2558b0b00477cfb9a2871`. Retained reference fixtures
  and their recorded runs were inspected. This audit did not repeat an
  exhaustive opcode comparison or regenerate fixtures from a fresh checkout.
- Earlier read-only reviews covered desktop/editor/journals,
  AI/agents, and transport/scheduler/policy. The review compared current
  entry points, persistence, pinned Java behavior and verification records.
  That original audit did not run new builds, native GUI tests or real-provider
  tests. The 2026-11-14 follow-up rechecked provider migration, MLX settings,
  knowledge limits, Java backup conversion, file drag, Scheduler variants,
  package formats and release/security prerequisites. It also checked the
  tagged release notes against the implemented release-specific workflows.
  The latest Java checkout HEAD is newer than v2.26.0; comparisons use
  `git show v2.26.0:<path>`, not that checkout's default working files.
- **Implementation** identifies a demonstrated missing behavior.
  **Acceptance** identifies implemented behavior needing specified live or
  platform evidence. **Audit** requires a bounded reference comparison or
  scope decision before prescribing code. **Resolved** closes a proposed
  requirement that the pinned reference does not require. A row can have
  more than one state. Completion percentages are not inferred from tests
  or file counts.

In source references below, **J** means
`src/main/java/de/kortty/` at the pinned Java commit and **R** means this
Rust working tree. Paths describe the audited snapshot, not an installed
user executable.

### Current evidence and distribution

The December 2 workspace checks cover the common application code on Apple
Silicon, Windows ARM64 and Fedora ARM64. The later SSH checks cover the
specific routes and credentials exercised on each host. Package records
below identify the source used to build each archive.
[Workspace results](PORTING-PARITY.md#december-2-three-platform-workspace-recheck) · [SSH results](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks)

The original Windows run recorded eleven failures on `6bc071c`. All eleven
passed on the corrected Windows snapshot.
[Original Windows run](#windows-arm64-checks-on-the-merged-november-29-tree) · [Corrected Windows snapshot](#december-1-windows-arm64-ai-manager-and-editor-recheck)

#### November 30 Apple Silicon release preflight

The 2,910-file worktree snapshot based on `6bc071cd05fa` passed the native
release build for the app, control client and packager. The distribution ZIP
contains all three ARM64 executables with matching build and packaged Mach-O
UUIDs. The app and worker passed strict ad hoc signature verification. The
worker has the single expected App Sandbox entitlement. The extracted CLI
reported protocol 1 and the archive checksum and project license matched.
[Source snapshot](target/verification/20261130-macos-java-rust-performance/source.json) · [Package verification](target/verification/20261130-macos-java-rust-performance/package-preflight.json) · [Apple Silicon ZIP](target/dist/macos-aarch64-preflight-bb910980044d/kortty-0.1.0-aarch64-apple-darwin.zip) · [Checksum](target/dist/macos-aarch64-preflight-bb910980044d/kortty-0.1.0-aarch64-apple-darwin.zip.sha256)

The December 3 preflight verified and started the Java v2.26.0 and historical
Rust app packages on the same Apple Silicon desktop with separate profiles.
The Java ZIP needed the 63 legal-file symlinks specified by its signed resource
manifest reconstructed. Both apps then passed deep strict signature
verification and showed their main windows. The comparison still needs quiet
measurements on the fixed release candidate. This virtual display reaches
5,120 × 2,160 pixels at 1×.
The 5,120 × 2,880 mode for the 5K gate is unavailable here.
[Packaged startup preflight](PORTING-PARITY.md#december-3-apple-silicon-benchmark-reference-startup) · [Display modes](target/verification/20261130-macos-java-rust-performance/display.json) · [Java release assets](https://github.com/chardonnay/korTTY/releases/expanded_assets/v2.26.0)

The December 4 comparison reused the integrated Rust release ZIP and the
Java v2.26.0 ZIP. On six measured launch pairs at 5,120 × 2,160, median
time to a visible 1,000 × 672 main window was 617 ms for Rust and 2,650 ms
for Java. Median idle physical footprint for each application and its
children was 40.4 MiB for Rust and 286.7 MiB for Java.
[Matched-window measurement and results](PORTING-PARITY.md#december-4-apple-silicon-packaged-startup-and-idle-memory)

On the same packages and desktop, 120 native key-down measurements
per app through the same local PTY workload gave a p95 of 64.1 ms for
Rust and 72.8 ms for Java. The endpoint was the first WindowServer frame
showing the terminal marker. Repeat the comparison on the signed
candidate and include the maximized 5,120 × 2,880 case.
[Local terminal latency results](PORTING-PARITY.md#december-4-apple-silicon-packaged-local-terminal-input-latency)

The December 3 display preflight confirmed the active 5,120 × 2,160
raster. The December 4 keychain recheck found zero Developer ID Application
identities in the current search list. The release gates still require a
publisher signing identity and a desktop at the specified 5,120 × 2,880
resolution.
[Active display](target/verification/desktop-acceptance-de4f798ac07f/agent-design-mac-fedora/appkit-display-preflight.log) · [Signing identity preflight](target/verification/desktop-acceptance-de4f798ac07f/agent-design-mac-fedora/developer-id-preflight.log)

The November 25 review verified all 243 SHA-256 entries in the six local
manifests for priority 1, global SearXNG, the original Agent web-tool offer,
typed tool turns, interactive Run rounds and compact Agent Setup. The two
application snapshots compared that day used development builds and differed
in the Setup view and its layout test within the recorded scope. At the time,
74 historical artifact paths were absent from this checkout, including the
November 19 Windows ZIP and its sidecar. [November 25 application checks](target/verification/20261125-web-rounds-results.json) · [Setup candidate and cleanup](target/verification/20261125-agent-setup-paused-notes.md)

The historical November 17 Apple Silicon ZIP described below was built from
`af1c17601ffa2f32c3aade762b13eca1727c0d6f0c826a631844d7d94baf65ed`
on base `8fdb5d4`. Subsequent Journal, Scheduler, SFTP, desktop and snippet
results cover the individual scopes below and in the parity record.

| Snapshot and platform | Retained result | Limit of the result |
| --- | --- | --- |
| November 26 Metro rail (d08), this Mac | Review reopened the original Activity window. Command output waited for separate approval. The rail hid after five seconds, restored manually and kept overflow and Answer in the source pane after a split. Captures showed 13 intermediate light positions with animations and a direct jump with reduced motion. [Metro desktop captures and workspace suite](PORTING-PARITY.md#november-26-native-metro-rail-on-macos) | That rail run used a local shell. The separate [overlapping SSH desktop check](#run-ask-and-planning-on-one-ssh-pane) now passes bounded macOS loopback acceptance; SSH rail animation comparison remains separate. |
| November 26 tmux dock (d09), this Mac | The digit row and mouse approved visible reviews. A hidden review left the digit in the shell. Both command outputs reached the model in order after separate approval, and the corrected build displayed the German and Japanese answer. [tmux review and Unicode](PORTING-PARITY.md#november-26-native-tmux-review-and-unicode-on-macos) | Numeric keypad input still needs a macOS desktop check. |
| November 26 Frosted Glass HUD (d04) and Neon Ticker (d18), this Mac | Both HUD copy actions reproduced the 85-byte UTF-8 answer. The ticker displayed its full review label, reopened the original Activity window and held command output across Pause/Resume until approval. [HUD motion and split scope](PORTING-PARITY.md#november-26-native-hud-motion-split-scope-and-contrast-on-macos) · [HUD copy](PORTING-PARITY.md#november-26-native-frosted-glass-hud-answer-copy-on-macos) · [Ticker controls and motion](PORTING-PARITY.md#november-26-native-neon-ticker-controls-and-motion-on-macos) | The desktop runs used local fixtures. |
| November 26 saved Agent web-tool offering preference, this Mac | The application suite passed 4,483 tests with 203 ignored. The desktop verified search, discard, Save, restart, policy locking, separate tool decisions and a stopped review after a saved change. The same local task offered two tools only with the setting enabled. [Desktop and model evidence](PORTING-PARITY.md#november-26-saved-agent-web-tool-offering-preference) | The desktop used the debug provider fixture and a loopback model. |
| November 25 read-only Swarm revocation reasons, this Mac | Two desktop runs with two local OpenSSH targets recorded individual blocks for Internet policy and changed masking rules. No model continuation occurred. The application suite passed 4,481 tests with 203 ignored. [Desktop and model evidence](PORTING-PARITY.md#november-25-scheduled-read-only-swarm-revocation-reasons) | The desktop used the debug provider fixture and a loopback model. |
| November 25 guided read-only Swarm web tools, this Mac | The application suite passed 4,481 tests with 203 ignored. The compact Scheduler saved the opt-in, ran two local OpenSSH probes and saved both advisories after an exact page approval and a separate decline. [Desktop and model evidence](PORTING-PARITY.md#november-25-reviewed-web-tools-for-scheduled-read-only-swarm) | The manual firings used the debug provider fixture and a loopback model. Configured providers and Windows remain separate acceptance checks. |
| November 25 direct model web tools in JobScheduler, this Mac | The application suite passed 4,480 tests with 203 ignored. The desktop covered one manual Agent firing, two successful calendar firings, blocked stale calendar and model-profile authority, and two iterative Swarm targets with pinned OpenSSH probes. [Desktop, model requests and suite evidence](PORTING-PARITY.md#november-25-direct-model-web-tool-approval-in-jobscheduler) | Web evidence used the debug provider and a loopback model. The snapshot covered guided Agent and iterative Swarm. |
| November 25 reviewed interactive Swarm web tools, this Mac | The application suite passed 4,479 tests with 203 ignored. Two compact advisory members completed with their own separately approved evidence, and a command-review member completed with a declined tool result. [Desktop and suite evidence](PORTING-PARITY.md#november-25-reviewed-web-tools-for-interactive-swarm) | Native desktop used two local shells, a loopback model and a debug provider. Configured providers, the Scheduler model-tool path and the Windows desktop have separate acceptance cases. |
| November 25 reviewed planning and Run triage, this Mac | The application suite passed 4,477 tests with 203 ignored. Compact Triage kept its actions visible and the selected approach appeared in a separate Run review. Native Plan and Triage recorded eight reviewed loopback model requests. [Checks and evidence](PORTING-PARITY.md#november-25-reviewed-web-tools-in-native-planning-and-triage) | The web provider used the debug fixture. Compact Plan Questions still require a layout check with expanded activity. |
| November 25 compact Agent Setup and Pause/Resume, this Mac | The merged PR #38 tree passed 5,143 native workspace tests with 233 ignored. The live app passed Setup and Close at three sizes and compact Pause/Resume for both an edited query and loaded excerpts. [Desktop, model and workspace evidence](PORTING-PARITY.md#november-25-agent-setup-pause-and-resume-on-macos) | Standalone Run used a local model server and debug provider fixture. Configured service, other Agent routes and Windows desktop acceptance are tracked separately. |
| November 25 compact Agent Setup candidate before PR #38, this Mac | A scrollable body keeps the actions below it. Format, test compilation, one layout regression over 18 combinations, strict application Clippy and the debug build passed. [Source manifest](target/verification/20261125-agent-setup-paused-source.json) · [Check results](target/verification/20261125-agent-setup-paused-checks.json) | The full application run ended on pause (wrapper exit 143). The desktop fixture stopped before its first model request. The merged checkpoint above completed the desktop checks. |
| November 25 interactive Agent Run, this Mac | The previous application suite passed 4,471 tests with 203 ignored. Normal and compact desktop runs recorded five loopback model requests across approval, decline and cancellation. [Desktop and suite evidence](PORTING-PARITY.md#november-25-interactive-run-model-web-rounds) | Run used a debug provider fixture. Real Tavily, installed services, signed runtimes and other Agent routes require their own evidence. |
| PR #35, `ab5b101e`, native ARM64 | Full workspace suites passed on Windows (4,804 tests), Apple Silicon (4,909) and Fedora (4,953). All three passed formatting and strict workspace Clippy. [Native test record](PORTING-PARITY.md#november-23-full-native-workspace-tests) | Covers the tested source revision. Package verification, remaining interactive desktop checks and independent SSH review stay open. |
| November 23 Knowledge Store restart, Windows ARM64 | Manual review and automatic sync each recorded a missing file. A separate process showed both stored outcomes and retained Last indexed times without rescanning. Automatic recovery changed only the repaired row. [Source outcome evidence](PORTING-PARITY.md#november-23-knowledge-source-outcomes) | Uses a bounded synthetic loopback embedding service. Configured provider, Qdrant and other native desktop acceptance remain open. |
| November 23 compact GGUF Configure and import review, Windows ARM64 | A native development build passed. The serial AI Manager local suite passed 141 tests with six ignored. The desktop comparison checked one-line paths in Java and Rust, scrolling and Save at a narrow width, and each storage choice plus cancellation from the native file picker. [Configure evidence](PORTING-PARITY.md#november-23-gguf-configure-sizing) · [Import evidence](PORTING-PARITY.md#november-23-gguf-import-and-backend-review) | Uses synthetic GGUF registrations. Native split reattachment and the backend offer with an active signed runtime remain open. |
| November 23 follow-up in PR #35, Apple Silicon and Windows ARM64 | Apple Silicon passed focused selections for Knowledge source outcomes (99 passed, six ignored), Agent output (125 passed), Settings and AI Manager search (506 passed, 12 ignored), and GGUF Configure sizing (52 passed). Windows ARM64 passed the all-target check and a native development build for the final sizing change. Native desktop checks exercised AI Manager search and compared the same GGUF path in wide and narrow layouts. [Search evidence](PORTING-PARITY.md#november-23-settings-search-matching) · [Configure evidence](PORTING-PARITY.md#november-23-gguf-configure-sizing) | The selections overlap and cover successive revisions. Full workspace suites and package verification remain release gates. |
| November 23 dialog implementation in PR #34, Windows ARM64 | The recorded native development run passed 571 focused tests, with 12 ignored and 3,611 filtered out. Automatic desktop launches compared GGUF Configure and Plan and execution with the Java x64 release on the same host. [Dialog review](PORTING-PARITY.md#november-23-dialog-parity-review) | Selected dialogs and a focused suite. The release candidate still needs full native suites and package verification. |
| PR #33 implementation `abca21a5`, Windows ARM64 | 4,731 workspace tests passed with 98 ignored and zero failed across 74 binaries. Strict workspace Clippy passed. [PR verification](https://github.com/chardonnay/korTTY_rust/pull/33) | Predates the dialog changes in PR #34. |
| PR #8 head `fb8870149949`, November 18 | Full native suites and release builds passed on Windows ARM64 (4,371 passed, 95 ignored), Apple Silicon (4,474 passed, 208 ignored) and Fedora ARM64 (4,524 passed, 269 ignored). Checksums, architecture and packaged CLI startup passed on all three. The Mac ZIP passed ad hoc signature verification. [PR verification](https://github.com/chardonnay/korTTY_rust/pull/8) | Covers the tested PR head. Subsequent worktree changes require a new candidate. |
| November 19 Windows ARM64 | The [portable release](PORTING-PARITY.md#november-19-windows-arm64-portable-release) and matching full suite cover source fingerprint `64f505367778`. The subsequent [Agent Design desktop run](PORTING-PARITY.md#agent-design-module-preview-and-status-preferences) used a development executable with SHA-256 prefix `3efbe2807fba`. | The later desktop run covers the Agent interactions recorded there. |
| PR #7 merge, `e3c1760` | Windows, Ubuntu and macOS passed their configured tests and release staging. [GitHub Actions](https://github.com/chardonnay/korTTY_rust/actions/runs/44106367721) | Covers the merged revision. |
| Post-merge Journal HTTPS binding (F1) | Four opt-in TLS cases passed on each of Windows ARM64, Apple Silicon and Fedora ARM64, alongside the regular Journal tests at the recorded revisions. [Apple Silicon and Windows](PORTING-PARITY.md#reviewed-journal-credentials-after-pr-7) · [Fedora follow-up](PORTING-PARITY.md#scheduler-diagram-preferences-after-pr-7) | Configured provider and packaged desktop acceptance remain open. |
| November 18 snippet alternatives | Fedora ARM64 passed 35 focused tests. Windows ARM64 passed app and test-target Clippy. [Native snippet checks](PORTING-PARITY.md#selectable-snippet-alternatives) | Covers the imported count, candidate handling and reviewed assistant paths. Live provider and GUI acceptance remain open. |
| Pre-merge PR preparation, Windows ARM64, Rust 1.99.1 | `cargo fmt --all --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` passed. | Static checks on that revision. |
| `af1c17601ffa`, Apple Silicon | 612 regular Journal tests passed, with 12 ignored; two opt-in loopback TLS question/summary tests passed separately. The release ZIP passed checksum, ARM64, strict ad hoc app/SSH worker signatures and CLI startup. Separate Seatbelt and packaged backup-startup checks passed. | Targeted application tests; no new full workspace, desktop GUI acceptance, Developer ID signing or notarization. |
| `af1c17601ffa`, Fedora ARM64 | One regular loopback TLS selection test passed, with two ignored; both opt-in TLS fixtures passed separately with TLS 1.3. | Targeted tests, not a full suite or a Fedora release package. |
| `af1c17601ffa`, Windows ARM64 | `cargo check --locked -p kortty --tests` passed. | Compilation only; no execution of the latest Journal tests on Windows. |
| `e75aff4df394`, Apple Silicon | This earlier full workspace run passed 4,332 tests, with zero failures and 198 ignored. | Earlier full-analysis snapshot; later source changes require a new suite. |

Archived verification files include PR preparation Clippy (`20261117-pr-current-833377bc5b-windows-clippy-final.log`),
Mac package source context (`20261117-native-journal-loopback-tls-macos-af1c17601ffa-source-context.txt`),
source manifest (`20261117-native-journal-loopback-tls-macos-af1c17601ffa-source.sha256`),
Mac Journal tests (`20261117-native-journal-loopback-tls-macos-af1c17601ffa-tests.log`),
Mac package checks (`20261117-native-journal-loopback-tls-macos-af1c17601ffa-package.log`),
Mac isolation and startup checks (`20261117-native-journal-loopback-tls-macos-af1c17601ffa-scale.log`),
Fedora regular tests (`20261117-native-journal-loopback-tls-fedora-lld-af1c17601ffa-tests.log`),
Fedora TLS fixtures (`20261117-native-journal-loopback-tls-fedora-lld-af1c17601ffa-scale.log`),
Windows compilation (`20261117-native-journal-loopback-tls-windows-af1c17601ffa.log`)
and earlier full workspace run (`20261117-native-full-analysis-default-macos-e75aff4df394-tests.log`).

The November 17 Apple Silicon ZIP measured 41,292,554 bytes and had SHA-256
`988a378e3f02fbc1e94b002ae461356a858510f5a3ea301bb2f4a23e0af0da48`.
Its ad hoc signature predates the credential-binding follow-up. The notarized Developer ID package also belongs to an earlier source revision.

#### Earlier snapshot evidence

The 2026-11-16 working snapshot based on
`bf757dce9fcb766593625960194891c593ace7cd` built natively for Apple Silicon
with Rust 1.100.0. The workspace test binaries reported 4,246 passed,
zero failed and 186 ignored. Cargo used 20 build jobs for release and 17
for tests, based on available memory at each phase. The ad hoc ZIP passed
checksum, architecture and strict signature checks after extraction.
Its SSH worker has the App Sandbox entitlement. The publisher signing and
notarization checks under V7 still apply. Fedora ARM64 used 26 build jobs
for 91 passing archive and filesystem tests on the same source snapshot.
Source manifest (`20261116-native-macos-951c74d138ba-source.sha256`),
Mac build (`20261116-native-macos-951c74d138ba-release.log`),
Mac tests (`20261116-native-macos-951c74d138ba-tests.log`),
Mac package (`20261116-native-macos-951c74d138ba-package.log`)
and Fedora tests (`20261116-native-current-fedora-tests.log`).

The test follow-up uses a private receiver directory for the reviewed archive
copy, representable timestamps for Chain admission, and an archive integration
test name that runs on Windows without an elevation request. Apple Silicon
again passed all 4,246 workspace tests with 186 ignored. The opt-in native
Seatbelt test also passed. Fedora passed the six named archive reuse fixtures.
Updated source manifest (`20261116-native-macos-55867a98d73d-source.sha256`),
Mac rerun (`20261116-native-macos-55867a98d73d-tests.log`),
Seatbelt (`20261116-native-macos-55867a98d73d-seatbelt.log`)
and Fedora archive reuse (`20261116-native-current-fedora-archive-reuse.log`).

The final Apple Silicon rerun reproduced the workspace result at 20 Cargo
jobs and eight test threads. The `--zsh-tests` wrapper now gives tests a
private fallback profile. Subprocess fixtures with their own home directories
continue to exercise the native profile path. The rerun observed
window-settings output in the private profile and verified the default
window-settings file's identity and metadata before and after the suite.
Isolated test suite (`20261116-native-macos-87e84b8bc81f-tests.log`)
and profile verification (`20261116-native-macos-87e84b8bc81f-profile.log`).

Windows ARM64 passed 654 component tests in the workspace run and 3,493
application tests in a separate rerun. These results include 85 ignored
tests. The native build used 24 Cargo jobs and the Rust toolchain's LLVM
LLD. The application
rerun used eight test threads. It followed one intermittent LM Studio
scheduling failure and twelve passing isolated repeats. The reconnect
fixture now waits for a CMD prompt on the actual anchor row. The updated
reconnect test passed twelve consecutive runs and the full application
harness.
Windows build and components (`20261116-native-current-windows-final.log`),
isolated LM Studio tests (`20261116-native-current-windows-repeat-tests.log`)
and application suite (`20261116-native-current-windows-app-verified.log`).

PR #4 at `590acff495710843614c60028e347361beb0734e` passed formatting,
strict workspace Clippy, workspace tests, release builds and package staging
on `ubuntu-24.04`, `windows-2025` and `macos-15`. The PR workflow passed
3,563 application tests on Ubuntu, 3,458 on Windows and 3,570 on macOS.
The fixes cover Scheduler file download adoption, explicit Windows ownership
for private rsync staging, archive mode conversion and loss of plain journal
output under scheduling delays. The final macOS push job completed in nearly
64 minutes with the 90-minute limit.
[PR workflow](https://github.com/chardonnay/korTTY_rust/actions/runs/43733461845)
and [Push workflow](https://github.com/chardonnay/korTTY_rust/actions/runs/43733458752).

On merged main `bf757dce9fcb766593625960194891c593ace7cd`, Fedora ARM64 passed
both opt-in existing-local-file rsync fixtures against pinned OpenSSH. The
protected fixture used real passwordless sudo in an isolated namespace with an
exact helper rule. Both verified two Calendar firings, metadata and receiver
identity, recovery and rejection of stale approval. The protected fixture also
verified managed denial and handoff cleanup. Windows ARM64 passed the opt-in
pinned OpenSSH file replacement against Fedora, preserving the ACL and
timestamps, retaining the original for recovery and rejecting reuse of the approval. Five
Windows local publication and migration regressions also passed. Verify the
remaining native target cases and editing, approval and reapproval in native
Scheduler windows. Complete package acceptance under V7, including clean-system
installation and signing.
Fedora OpenSSH record (`20261115-pr4-rsync-fedora-native.log`)
and sudo record (`20261115-pr4-rsync-fedora-sudo.log`).
Windows OpenSSH record (`20261115-pr4-merged-rsync-windows-pinned.log`)
and Windows local regression record (`20261115-pr4-merged-rsync-windows-local.log`).

An earlier application-suite checkpoint on 2026-11-15 passed
3,556 tests on Fedora ARM64 and 3,450 on Windows ARM64. The first Windows
run had a report-cancellation cleanup failure, followed by 30 isolated passes
and a successful full retry. Strict Clippy and an Apple Silicon cross-check
passed for that recorded source, which preceded the direct local file receiver.
See the recurring sudo rsync record (`20261115-recurring-sudo-rsync-acceptance.md`).

After resuming implementation on 2026-11-14, the Windows ARM64 application
suite passed **3,328 tests with zero failures and 62 ignored**. Updated
LM Studio import, reviewed MCP, managed MLX controls, knowledge limits,
ordinary symbolic SFTP permissions and additive Java OpenPGP references are
recorded in [the checkpoint](PORTING-PARITY.md#lm-studio-migration-and-https-mcp-mlx-reasoning-and-knowledge-limits).
The isolated MCP TLS fixture and application-test cross-compilation check
for Apple Silicon passed. Installed providers, physical Mac inference and
the other native release gates remain open.

The preceding recorded Windows ARM64 application run on 2026-11-14 passed
**3,320 tests with zero failures and 61 ignored**. Two isolated loopback TLS
tests passed separately. They cover both LM Studio chat protocols, inventory,
certificate/hostname rejection, and Scheduler/Swarm/journal model bindings.
Application Clippy, formatting and the Apple Silicon application-test
cross-compilation check passed. These are application counts, not a new full
workspace or native Mac run. Installed LM Studio desktop acceptance remains
open. See the [LM Studio loopback checkpoint](PORTING-PARITY.md#lm-studio-auto-over-localhost-and-loopback-https)
and its verification record (`20261114-lm-studio-loopback-windows-arm64.txt`).

The checks below describe **earlier source snapshots**. The November 13
Windows ARM64 size-optimized package measured 81,262,080 bytes (77.50 MiB)
for `kortty.exe`; its source predates the current AI and migration changes.
The Apple Silicon signature, notarization, Gatekeeper, Seatbelt and packaged
SSH evidence also applies only to its recorded package. Rebuild the current
working tree and repeat the affected V7 checks before distributing it.
See the Windows package record (`20261113-windows-arm64-release-size-optimized.md`)
and Mac notarization record (`20261112-macos-notary.md`).

The [Step 4 implementation](PORTING-PARITY.md#interactive-swarm-reviewed-ai-providers-and-persistent-indexes)
covers saved Swarm rounds, reviewed Agent and Terminal Chat provider paths,
local tokenizers, and knowledge and journal persistence. Native Windows ARM64
passed 3,340 workspace tests with 54 ignored. Clippy passed on Windows and as
a macOS ARM64 cross-check. The Windows PDF helper fixture passed at the new
input boundary. See the
verification record (`20261112-step4-ai-workflows.md`).

The [Step 3 implementation](PORTING-PARITY.md#sftp-file-operations-and-server-only-archives)
covers the attached-session lane cap, resume and cancellation preferences,
browser file actions, server-side archive creation, reviewed Unix rsync upload,
and typed sudo file actions. Native Windows ARM64 workspace verification
passed 3,328 tests with 54 ignored, including the resume, cancellation and
replacement regressions. The Fedora archive helper suite passed 17 tests
and Clippy. Fedora also passed native OpenSSH file editing and both
scheduled rsync directions with the application bridge. Native desktop and
installed-helper acceptance remain open in T1–T4 and Q2. See the
verification record (`20261112-step3-file-operations.md`).

The [Step 2 implementation](PORTING-PARITY.md#connection-input-settings-and-managed-policy)
covers connection input overrides, Control and MCP policy, SFTP transfer
restrictions, the managed application update feed, and encrypted recovery
output. Native Windows ARM64 workspace verification passed 3,316 tests
with 54 ignored. Clippy and the macOS ARM64 cross-check passed. See the
verification record (`20261112-step2-connection-policy.md`).

The D1/A1 checkpoint records **3,305 passing Windows workspace tests
and 53 ignored tests across 67 test summaries**. This includes **2,713 passing
application-binary tests and 50 ignored tests**; these counts are not additive.
Windows Clippy with warnings denied and formatting passed. The macOS ARM64
all-workspace/all-targets check passed as a cross-check, not native execution.
Native ConPTY tests covered PowerShell 5.1 and CMD Agent routes and opted-in
Git Bash `-i`/`-il` startup integration. A native SSH Agent route against Fedora
passed; the Fedora PTY subset recorded **29 passed and 4 ignored**, with Clippy
passing. These are automated execution checks, not a completed manual GUI matrix.

See [the shell/Agent checkpoint](PORTING-PARITY.md#local-shell-integration-and-terminal-agent-recognition)
and its verification record (`20261112-shell-integration-agent.md`).
The earlier automation/SFTP checkpoint recorded **2,694 passing
application-binary tests and 49 ignored tests**. Its private Windows ARM64 GUI
checks covered the managed AI default, colliding personal profile IDs,
policy-locked SFTP preferences and the corrected Settings tab scrollbar.

See [the recorded checkpoint](PORTING-PARITY.md#scoped-automation-capture-and-sftp-conflict-settings)
and the local
verification record (`20261112-automation-journal-and-sftp-policy.md`).
A real SSH conflict under the managed choice and a successful scheduled
command under an installed automation-capture denial still need acceptance.

The November 12 Windows ARM64 static-CRT ZIP passed a private-profile test
covering Control ping, one restored PowerShell pane, graceful exit and
cleanup. The original checkout recorded its archive under
`target/dist/kortty-0.1.0-aarch64-pc-windows-msvc-20261112-shell-agent/`.
The subsequent November 19 Windows ARM64 ZIP matched its recorded SHA-256
and sidecar on November 22. The November 25 review found neither archive in
this worktree. [November 12 shell and Agent checkpoint](PORTING-PARITY.md#local-shell-integration-and-terminal-agent-recognition)
· [November 19 package and checksum record](PORTING-PARITY.md#november-19-windows-arm64-portable-release)
The current source checkpoint awaits packaging under V7. The x64 ZIP still
needs a current build and verification. The exact executable and
configuration used in the user's originally reported failing session have
not been identified.

## Scope and recorded decisions

- Native Windows, macOS, Wayland and X11 remain required. The highest product
  priority remains usable Java-equivalent windows, dialogs, menus and tool
  windows. Every implementation step includes its corresponding UI.
  Dialog changes must meet the [Java design criteria](#gui-dialog-design-parity).
- Preserve native Rust and OS APIs and the current Iced architecture.
  No required Java runtime, WebView or browser renderer. Both Mosh modes
  remain excluded.
- The smaller native editor still requires class/function/variable/placeholder
  navigation. All currently implemented scanners must be evaluated before
  adding a missing-language ticket.
- Application text, source comments and repository documentation stay English.
  Java application localization is not scheduled. User-content translation
  is a separate implemented AI action.
- Platform TLS for HTTPS AI was approved. The bounded RustCrypto `cmov`
  exception was also approved for the corrected SSH RSA implementation.
  Neither is a pending authorization or an unimplemented RSA feature.
- Reviewed Java temporary-key import and unattended use on eligible saved
  local SSH routes are implemented. Scheduled Agent and Swarm jobs require
  other authentication. The requested Teamwork extension concerns target
  selection and route-bound approval. [Scheduler validation](src/scheduler_window.rs)
  · [Target and jump-host key binding](src/scheduler_window/connection.rs)
- Real IBM/HP and physical serial tests are **deferred by the user**.
  Keep them visible under V4 without blocking independent software work.
- Optional providers, MLX, external editors, rsync and video encoders remain
  explicitly enabled integrations. Core terminal use remains independent.
- S4's durable folder Apply/POST proposal is resolved as outside confirmed
  Java parity. Durable single-snippet recovery already exists.
- JVM heap/GC/JMX and JAR loading require native capability mapping, not a
  literal JVM port. All eleven supplied terminal effects are implemented.
- Full Monaco formatting/rulers/named profiles, arbitrary third-party effect
  extensions and optional telemetry/feedback need a recorded product
  disposition. Do not introduce a collection endpoint to close a table row.
- Existing bounded authority and privacy choices remain explicit. Imported
  Java auto-approval does not grant command execution authority. Typed journal
  capture stays opt-in in Rust, unlike Java's default-on field. Test explicit
  and omitted imported values. Rust limits interactive Swarm to eight targets.
  Scheduled Swarm parallelism is capped at sixteen with up to 32 selected SSH
  routes. The provider worker pool and iterative SSH/journal limits still
  apply. Review larger dynamic-group workflows before increasing that bound.

## Implementation order

Use the [next milestones in priority order](#next-milestones-in-priority-order)
to select work. The notes below give the detailed cases for those milestones.

For the Security, connection and Scheduler walkthrough, use disposable
credentials. Cover a fresh sandboxed local launch, unavailable-backend
feedback and vault unlock. Reuse the direct and two-hop reconnect results
for their verified scenarios. The next live run covers the two remaining
post-loss sign-in cases. Scheduled authentication and the Fedora rsync
transfer have their own acceptance evidence.
[Isolation](PORTING-PARITY.md#november-23-windows-isolation-dialogs-and-launches)
· [Forwarded transport loss](PORTING-PARITY.md#december-2-forwarded-ssh-transport-loss)
· [Credential and catalog checks](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks)
· [Scheduler and rsync](PORTING-PARITY.md#scheduled-ssh-and-rsync-with-temporary-keys)

**F1 — Implemented and verified Journal HTTPS credential binding.**
Questions and summaries now pass the captured credential into the HTTPS
completion attempt. Summary connection checks and retries retain the same
snapshot, and the transport applies it to LM Studio model lookups before
completion where applicable. The summary TLS fixture checks stale credentials,
revocation, cancellation and a retry after the provider rejects the requested
structured format. Windows ARM64 passed 606 Journal tests, 53 LM Studio tests
and four private TLS cases before the startup cache follow-up. The cache now
keys HTTPS results on the same credential used by the reviewed request. The
summary fixture also exercises removal of a previously approved credential.
Windows ARM64 passed 606 Journal tests (10 ignored) and all four TLS cases
after the cache follow-up. Apple Silicon passed 612 Journal tests (12 ignored)
and all four TLS cases, including the removal and retry checks, on source manifest
`bf19c116594c8be69026e5d63ccee8295847e4c37f81c7326cb285e0063cbad7`.
[Windows and macOS test record](PORTING-PARITY.md#reviewed-journal-credentials-after-pr-7)
Fedora ARM64 passed 614 Journal tests (12 ignored), 206 Scheduler tests, the
diagram import fixture and all four TLS cases on the later source manifest
`94e140faf0376a978b7ccfb46f22ba8626b115a39d2e71a920f1ca84ddfbdc23`.
[Fedora record](PORTING-PARITY.md#scheduler-diagram-preferences-after-pr-7).
The implementation and focused native regressions for F1 are complete.
Configured-provider desktop acceptance remains under V5 and current release
packages under V7.

The existing-local-file rsync runtime fixtures passed on Fedora and Windows.
Recurring direct file downloads can start at an initially vacant name on one
or several saved SSH routes. Group reviews bind a distinct local file path and
initial receiver state per route. The mixed-source mode can create a reviewed
vacant local tree, including for a single Java directory source with named or
contents placement. Direct directory downloads support an explicit option for
creation at reviewed vacant paths. Checked direct and mixed directory
downloads can create missing local parents, including common parents of
disjoint reviewed receivers in a group. Java download drafts prefill the
original per-route folder layout on compatible local paths. Direct file
downloads can also create missing local parents. Ordinary and passwordless
uploads can start at a reviewed vacant file, named directory, directory
contents or combined receiver in a checked Linux parent. Later firings
replace the exact receiver confirmed by publication. Fedora passed Calendar
and Chain fixtures for these transitions. Protected single-file replacement
and one-use folder merges are also implemented and have native OpenSSH/sudo
evidence. The Fedora helper accepted recurring protected folder creation
and merges in both directions and sudo modes, and refused a replaced
receiver. The Mac verified native recurring Chain approval and upload.
It also verified Vault unlock and three automatic Calendar firings for a
Vault-backed upload and a passwordless download. The remaining destination
contracts, deployment checks and desktop checks on Windows and Fedora are open.
[Chain](PORTING-PARITY.md#december-2-protected-scheduler-folder-transfers-over-openssh) · [Calendar and Vault](PORTING-PARITY.md#december-2-live-protected-folder-calendar-and-vault) · [Missing parents](PORTING-PARITY.md#scheduler-rsync-downloads-with-missing-local-parents-and-java-group-paths) · [Shared directory](PORTING-PARITY.md#scheduler-rsync-groups-sharing-missing-local-parents) · [Direct files](PORTING-PARITY.md#scheduler-direct-rsync-files-with-missing-local-parents)

- **AI provider compatibility and acceptance (B1/B4/B8).** Verify the implemented
   Manual and omitted-mode LM Studio migration and reviewed loopback HTTPS
   MCP. Preserve the passed Apple Silicon signed-MLX reasoning checks and
   complete the remaining native Windows GGUF/runtime cases. Cover AI Manager
   and affected Agent, Swarm, Scheduler and journal workflows. Resolve the
   remaining noncanonical endpoint routes and automatic web-tool scope cases.
   Reviewed exact OpenAI-compatible HTTPS completion URLs preserve prefixed
   paths, case and a trailing slash in Manual and DEFAULT modes. Verify native
   AI Manager adoption and a configured gateway with its deployment CA and
   credential. Automatic discovery uses the existing canonical route.
   Verify server-selected profiles with a compatible live provider and Toolpack
   adoption with an installed LM Studio.
   Verify the implemented loopback and exact HTTPS Anthropic Messages flows in native UI and
   with a configured HTTPS provider. Native HTTP JSON and SSE passed with
   the signed llama.cpp test runtime. Java selects its Anthropic transport
   before resolving the model mode. The restored profile therefore retains
   the explicit model and exact reviewed path. The native Messages runtime
   has bounded extended-thinking budgets, adaptive effort, and guarded
   compatibility retries before response generation. One configured deadline
   governs the initial request and its retries. Verify the behavior against a
   configured gateway and model that reject the original mode or output limit.
- **Data migration and knowledge acceptance (M1/B6).** Convert the
   remaining non-secret Java stores with review and restart replay. Check
   the outstanding options and target bindings for the 15 recognized Java
   Scheduler action kinds. Imported jobs stay disabled pending review. Keep external
   model files, credentials and execution authority separate. The local
   passage ceiling now matches Java at 5,000,000 and the snapshot byte limit
   is 64 GiB. Keep the disk-backed implementation and complete real-corpus
   memory, disk, CPU and cancellation measurements at higher tiers. Assess
   the separate Qdrant limits explicitly. Source file-size settings are implemented.
   Java allows a reviewed 1 GiB PDF setting with a 500 MiB aggregate input
   scan limit. Rust matches those size settings and streams reviewed large
   PDFs to a private mapping after the worker permit. Native 500 MiB worker
   checks exist; complete representative parser-memory measurements and
   larger snapshots with realistic embedding dimensions near the byte limit.
   The portable GGUF and MLX registry hints from `llm/models.xml` and
   `llm/mlx-models.json` now retain runtime type and exact Java model ID.
   Verify the native settings review and use explicit native model adoption to
   resolve future knowledge-store references.
   Verify native Skill Statistics interaction and cross-host restore of Java
   histories. Built-in usage and Java size measurements use separate history.
   Unmapped ledger entries retain their exact Java IDs in read-only reports.
   Verify sparse window preferences, automatic Java favorites for newly
   imported profiles with unambiguous source IDs, explicit favorite review for
   exact existing profiles, and exact colors for newly imported groups.
   Review the remaining global settings and conflicts with existing profiles.
   Verify the implemented
   snippet/folder analysis history restore and review on native desktops.
   Verify the implemented native inspection paths for retained run snapshots
   and preserved historical diagrams. Identify any unsupported diagram
   syntax with a pinned example before adding a new implementation task.
   Apply options, checklist stages, checkpoint
   statistics, retries and failure codes restore as read-only run evidence.
   Verify the native file editor and
   snippet profile routing with configured providers and connection overrides.
- **File and Scheduler variants (T2/T3/T4/Q1/Q2).** Verify reviewed
   folder-wide SFTP part cleanup on native desktops. Verify searchable multi-selection of
   Scheduler targets in the native job editor. Verify reviewed
   rsync creation and replacement on the remaining native desktop routes.
   Verify the existing shared routes for shell and file actions under deployed
   OpenSSH and sudo. Extend shared-route review and execution-time checks to
   scheduled Agent/Swarm. Verify the three draft comparison pairs in the
   native SFTP Manager, along with reviewed replacement of another existing
   server file using the Linux, macOS or Windows helper. Verify the macOS
   and Windows helpers on native OpenSSH routes.
   Recurring privileged single-file transfers and protected folder transfers to
   existing or initially vacant receivers are implemented, including bounded
   recurring Calendar and Chain approval. First publication binds the confirmed
   created receiver; later runs merge only into that identity. Verify this
   progression, failure recovery and reapproval through deployed native routes.
   The receiver-witness protocol and local merge completion now have backend
   support: optional legacy-compatible receipt requests, held receiver identity
   and metadata, and pre-transfer action/payload accounting. Existing-receiver
   recurrence now connects per-firing admission, durable pending/completed state,
   reapproval/recovery, schedule/sudo-mode binding and the review UI. The earlier
   macOS/Fedora checkpoint passed two focused state tests, the eight-combination
   editor fixture, all 208 Scheduler tests and 30 privileged tests per platform;
   explicit helper fixtures remained ignored. Windows ARM64 Clippy passed.
   Vacant receiver progression is now connected in both directions and both
   sudo modes. The first creation charges the receiver root as an action even
   for an empty source. The creation checkpoint passed the expanded sixteen-case
   editor fixture and focused state/publication tests on macOS, Fedora and
   Windows; Scheduler counts were 209, 209 and 210 respectively. Explicit native
   SSH/helper fixtures remain excluded from those counts. Fedora used LLD after
   a GNU AArch64 test-link failure. See the
   [creation verification entry](PORTING-PARITY.md#recurring-protected-folder-creation-and-confirmed-receiver-progression).
   Download review and limits include the entire streamed manifest, including
   unchanged files. Earlier native protocol, local-merge and Linux server
   receiver-anchor tests also passed at their recorded snapshots. Live
   helper, recurring-job and native UI acceptance remain open. See the protected-
   folder receiver entry in PORTING-PARITY.md for exact scope and records.
   Cover reference-required destinations outside the supported ownership
   and metadata scope.
   Fedora passed pinned OpenSSH ordinary SFTP Chain starts in both directions
   and the calendar regressions. Verify approval, reopen and reapproval
   in native Scheduler windows.
   Existing-tree uploads enroll a reviewed receiver fingerprint for each pinned
   route and recheck authority before quarantine and publication. Existing-tree
   downloads apply the same review and recovery model to a protected local
   receiver. Mixed routes retain ordered file and directory sources, named
   and contents layouts, and the projected tree inventory. The review shows
   the placement and overlap decisions. Mirror scope derives from the exact
   synchronized directories. Each route publishes one verified tree into a
   vacant or reviewed existing folder. Existing mixed uploads use the Linux
   v2 helper. Java passes the source list to rsync in one command per server
   (`RsyncCommandBuilder.java`). Verify grouped runs on the remaining native
   desktop platforms.
   Recurring existing-directory replacement saves a device-local approval and
   a durable per-route receipt for the published root. Each calendar or Chain
   firing takes fresh source evidence within its approved ordered paths,
   placement and deletion scope. The aggregate limits apply to transferred
   bytes, entries and removed paths. The v3 Linux helper and the protected
   local receiver return exact post-move snapshots. An armed attempt without
   a confirmed result requires receiver and recovery review before another
   firing. The nominal calendar time or admitted predecessor round is
   captured at dispatch and consumed independently of retained run history.
   Native editor acceptance remains open.
   Java rsync elevation uses passwordless `sudo -n`. Rust has an explicit
   passwordless mode for a single file, a directory or combined sources per
   route. The fixed Linux helper checks exact caller IDs and protected source,
   create and replacement roots. Ordinary rsync transfers verified bytes through a
   dedicated handoff. Remote directory replacement uses guarded quarantine
   and publication with recovery. Isolated native Fedora acceptance covers
   the installed helper, real sudo and pinned OpenSSH for the six file and
   directory cases. For combined sources the helper reviews one effective
   upload receiver or streams the ordered protected source inventories for
   a download. Execution verifies every source and publishes one combined
   tree. Isolated Fedora acceptance covered both directions with vacant,
   merge and scoped mirror receivers, owner-private new local downloads,
   recovery and denial of stale or unauthorized sources. Direct protected
   directory downloads also use owner-private publication at a new local
   path. Protected regular-file uploads can replace one reviewed server
   file. The approval binds the actual file identity, content and supported
   metadata. The fixed helper guards quarantine, publishes without replacing
   a late arrival and retains the original. Fedora verified exact file
   replacement and stale-file refusal with OpenSSH and real sudo. Recurring
   passwordless uploads support reviewed existing files and directories.
   Direct ordinary and passwordless downloads can replace one reviewed
   local file on each route, with explicit distinct paths for grouped jobs.
   The local publisher verifies the captured receiver and staged contents,
   retains the original for recovery and preserves supported receiver metadata.
   A recurring direct file download counts one entry and its source bytes.
   The receiver path remains present, so its replacement consumes zero
   removals. Only a confirmed publication records the exact successor for the
   next firing. Recurring passwordless downloads also support reviewed
   existing local directories. Combined transfers use the same scoped
   placement and deletion rules. The protected download preview bounds fresh per-firing
   source inventories under the saved policy and exact paths before creating
   a data handoff. A guarded upload supplies the held successor receipt.
   Fedora verified successive protected firings over both Calendar and
   Chain with real sudo and pinned OpenSSH. Verify configured
   deployments and native editor use. The local receiver regressions passed in
   PR #4 CI, and the opt-in pinned SSH cases passed on Fedora and Windows.
   Direct file downloads can start at reviewed vacant local file paths on saved
   single or grouped routes.
   Verify first publication and subsequent replacement with the installed
   helper on configured saved routes, including grouped targets.
   The Linux helper reclaims marked upload and download handoffs during a
   later preparation for the same configured account. Verify forced
   termination and concurrent transfer protection natively on Fedora.
   Four native desktop sessions verified an imported symbolic mode on its
   reviewed direct Teamwork SSH route, including refusal after a catalog
   port change. [Symbolic mode verification](PORTING-PARITY.md#december-4-java-scheduler-teamwork-permissions-on-arm64)
   All four desktop sessions passed the initial ZIP publication and two manual replacements
   with passwordless sudo and verified local recovery. The same four desktop
   sessions also passed two actual TAR calendar firings and two TAR.BZ2 Chain
   firings after successful predecessors. Both cases used the installed helper
   and preserved identical local and server recovery copies. The same builds
   also passed Vault-backed reuse of an AES-256 ZIP, including preservation
   of the existing copies while the Vault was locked.
   [Checked ZIP reuse](PORTING-PARITY.md#december-4-java-scheduler-checked-zip-reuse-on-arm64) · [Scheduled TAR reuse](PORTING-PARITY.md#december-4-java-scheduler-calendar-tar-reuse-on-arm64) · [Chain TAR.BZ2 reuse](PORTING-PARITY.md#december-4-java-scheduler-chain-tarbz2-reuse-on-arm64) · [Password ZIP reuse with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-reuse-with-vault-sudo-on-arm64)
   The detached and hosted macOS Scheduler verified adopted Java ownership
   against a pinned Fedora OpenSSH target. The hosted tab verified cancel
   and reopen with the saved disabled job. Verify the dialog on the Windows
   and Fedora desktops, including hosted layouts. The Mac verified full
   status labels and scrollable retained summaries in the compact Journal.
   Windows ARM64 reproduced a clipped hosted Journal row and detail
   pane at 830 × 590 and 125% display scaling. The layout fix reserves
   height for the list and details while keeping the tool strips scrollable.
   The native Windows build verified the repaired hosted layout, status
   sorting and the final line of a long retained summary. The detached
   Windows window and its restart verified the full status and short
   summary. Both Fedora backends verified the short cases and reached the
   final line of the long summary in the hosted tab, detached window and
   detached window after restarting the application. A standard Windows
   ARM64 session at 125% scaling also reached the final line in the
   detached window before and after restart using the integrated ZIP.
   Repeat these layout checks from the fixed release candidate.
   [Compact Journal columns](PORTING-PARITY.md#compact-scheduler-journal-columns-and-retained-details)
   [Hosted Journal reproduction and fix](PORTING-PARITY.md#december-4-compact-hosted-scheduler-journal)
   [Long Journal detail verification](PORTING-PARITY.md#december-4-long-scheduler-journal-details-on-fedora-and-windows-arm64)
   [Named ownership](PORTING-PARITY.md#december-2-imported-scheduler-ownership-by-name)
   Verify the implemented ordinary server-archive local copy, optional
   password ZIP and their digest and permission checks on native desktops.
   Ordinary password ZIP uses the vault reference and sends the secret after
   the helper's acknowledgement, followed by a guarded publication marker.
   Imported password ZIP passes on Apple Silicon, Fedora X11 and Wayland,
   and Windows ARM64 through the installed V2 helper with Vault-backed sudo
   and the V1 helper with passwordless sudo. Both routes require the Vault
   archive credential at execution. Carry both cases through release
   acceptance.
   [Password ZIP with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-vault-sudo-on-arm64) · [Password ZIP with passwordless sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-passwordless-sudo-on-arm64)
   Verify macOS Finder drag-out independently of the replacement work.
- **Remaining scope decisions.** Record decisions for password-command
   adoption and unattended use, automatic web requests, Swarm capacity,
   remaining language coverage in the existing completion lists, other
   reduced-editor differences and optional telemetry/plugins. Verify the
   existing opt-in inline AI suggestions with a configured provider. Derive
   any new implementation from a named pinned Java action. Do not infer a missing
   terminal opcode, SSH algorithm or editor language from a historical summary.
- **Native workflow acceptance (D/A/B/S/J/T/P/R and V1–V5).** Cover
   configured providers, signed local runtimes, shell opt-ins, window behavior,
   notification activation, current policy enforcement, restored data, SFTP
   and real authorized sudo. Obtain the missing Windows x64/macOS Intel
   evidence and finish native Wayland/X11 cases. Hardware stays deferred.
- **Distribution and release (U1/U4/V6/V7).** Resolve active
   security findings and obtain independent SSH review. Verify Flatpak local
   isolation on x86-64 and build current fixed-snapshot packages in the
   implemented formats. Repeat native tests and
   signing/notarization/Gatekeeper where applicable, check clean-system
   install/upgrade/removal, and measure comparative performance. Publish a
   stable release and signed model/runtime feeds only through their explicit
   release process. Their availability is an external prerequisite.

## Desktop, connections and terminal behavior

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| D1 | Acceptance. Saved local-shell program/arguments/directory and launch routes preserve the integration opt-in. Supported custom Bash/Zsh/Fish startup flags and qualifying Windows executable paths use private startup wrappers. PowerShell/CMD presets are supported. Java `shellIntegrationAutoInject` is imported/exported and the legacy native flag remains readable. Supported default-shell Java project routes preserve the opt-in and validate the saved catalogue identity. Fedora ARM64 verified Flatpak Bash, Zsh and Fish host startup and required Landlock sessions inside the runtime. R `src/connection_store/local.rs`, `src/connection_window/local.rs`, `src/profile/projects/java/routes.rs`, `crates/pty/src/flatpak.rs`. | Verify native launch/edit/restart, live Java exchange, PowerShell 7 and Zsh/Fish startup on the remaining native platforms. J `core/LocalShellTtyConnector.java`, `shellintegration/ShellIntegrationInjection.java`. Preserve exact-argument native extensions. The Java portable project format covers the subset without machine-local command, directory or Teamwork identities. |
| D2 | Implementation, acceptance and bounded audit. Saved SSH, local shell and serial settings support inherited paste line delay and strict terminal overrides, including Java connection XML. HP2392 paste uses its existing line handling. Themes, independent appearance/scrollback/PTY dimensions, keepalive, project split presentation, local image backgrounds and remote hosted tool restoration also exist. J `model/ConnectionSettings.java`, `ui/ConnectionEditDialog.java`. R `src/connection_store/terminal.rs`, `src/connection_window/terminal_overrides.rs`, `src/workspace/paste_protection.rs`. | Verify tree/sidebar drag-to-folder and successive Undo shared by the list and map. [Folder move parity](PORTING-PARITY.md#november-20-connection-manager-folder-moves) Verify native editing, launch, reconnect, paste routing, Java exchange, and the theme/project/sizing/authentication workflows. The user-deferred HP and physical serial acceptance remains in V4. Verify standalone saved SSH window geometry, private Java XML import, and portable omission. |
| D3 | Acceptance + bounded audit. Named highlight sets, per-connection selection, bounded network matchers, rule editor/preview, interchange, notification and reviewed snippet triggers exist. R `src/terminal_highlight.rs`, `src/workspace/highlight.rs`. | Native pinned-set acceptance under changing output, palette, policy and snippet authority. Java XML and backup rules use a bounded Java syntax translator shared with Quick Select and Journal markers. A bounded matcher supports lookarounds, backreferences, atomic groups and possessive quantifiers. Audit remaining Java syntax and test visible behavior on native desktops. Do not reimplement the existing set picker or master controls. |
| D4 | Implementation + acceptance. Native lifecycle, placement, menu routing, hosted/detached tools and Settings/AI Manager keyboard guards exist. Selected Windows ARM64 default-selection, dirty-close and tab-label behavior is verified. Quick Select opens files in native Windows PowerShell/CMD panes. macOS has a separate status item for New Window and Quit and App Nap activity scopes for recent terminal I/O, running jobs and active AI requests. | Both dialogs use the tagged search matcher. The default Settings inventory now checks all 116 declared targets: 114 are offered, 104 transfer focus and ten have explicit inactive or read-only dispositions. [Settings control focus](PORTING-PARITY.md#november-26-conditional-settings-controls-and-action-anchors) The native Agent Design footer cycle and Theme form entry now pass compact/normal Mac acceptance. [Follow-up verification](PORTING-PARITY.md#november-26-settings-preview-focus-and-theme-form-entry) Verify the remaining conditional-state and nested-dialog workflows. The November 27 AI Manager inventory covers 351 keys in 47 fixture states with 225 offered and 158 focused targets. Every offered row rendered and every focused control was visible. [Search inventory results](PORTING-PARITY.md#november-27-knowledge-store-and-source-table-keyboard-navigation) Hugging Face selectors and actions now have scoped keyboard activation, and result navigation follows the visible sorted rows while preserving separate review and download actions. [Hub keyboard follow-up](PORTING-PARITY.md#november-27-hugging-face-keyboard-controls) Native anonymous search, review and a checksum-verified small GGUF download passed on this Mac, including stopped-model restoration. Parent Local Models and Local AI Tab/Shift-Tab cycles now pass widget and native Mac checks, including menu cancellation, page scrolling and footer wraparound. Asynchronous Refresh now restores its trigger only for the matching request while focus remains vacant; compact/normal native checks preserve later keyboard focus, pointer focus and page changes. [Refresh focus follow-up](PORTING-PARITY.md#november-27-local-models-focus-after-refresh) Selected native model/runtime child forms now have scoped Tab cycles and matching keyboard actions; first-open GGUF/MLX search uses the child viewport. Save/Cancel/restart of model metadata passed on this Mac. Initial GGUF/MLX inventory focus passed the separately recorded November 27 compact/normal native checks, including registry contention and explicit retry; the current unchanged full-test source includes those regressions. [Initial inventory acceptance](PORTING-PARITY.md#november-27-initial-model-inventory-focus-and-native-dialog-minimum) [Child navigation](PORTING-PARITY.md#november-27-native-ai-manager-child-navigation) [Tab follow-up](PORTING-PARITY.md#november-27-local-models-tab-navigation) Profile selectors, trust and default switches, reviewed HTTPS permissions and unset overrides now have keyboard bindings. [Profile keyboard follow-up](PORTING-PARITY.md#november-26-ai-profile-keyboard-controls) Native Mac acceptance also verified Command-F, Command-S and Command-W from profile inputs, including Save, restart and dirty-close discard. [Command routing](PORTING-PARITY.md#november-26-ai-profile-command-routing) Profile action buttons and provider/model selectors now have matching keyboard activation; native cancellation, deletion, Save and restart are verified. [Profile action focus](PORTING-PARITY.md#november-26-ai-profile-action-focus) The native Mac Escape follow-up preserves focus when Provider, Reasoning, General and wizard selectors close, and permits immediate keyboard reopening. [Escape focus](PORTING-PARITY.md#november-26-picker-escape-focus) Local AI role, runtime-policy and backend selectors now receive search focus without starting an unrelated model inventory; manual embedding input has the same Command-F/S/W guard. [Local preference focus](PORTING-PARITY.md#november-26-local-ai-preference-focus) The default embedding source now transfers focus after the complete inventory, preserves worker contention, and rejects stale focus replies; the shared knowledge-store picker also has a keyboard binding. [Embedding source focus](PORTING-PARITY.md#november-26-embedding-source-search-focus) Hugging Face access selectors and the embedding setup/refresh actions now have matching keyboard activation; refresh reloads the policy inventory as well as the local registry. [Local AI access and actions](PORTING-PARITY.md#november-27-local-ai-access-and-actions) Native addition of a newly available policy model still needs an administrator-controlled source fixture; the current user-owned scratch path is correctly rejected. Continue the remaining conditional contexts. Inactive and informational controls remain distinguished from keyboard work. [AI Manager inventory](PORTING-PARITY.md#november-26-ai-manager-search-inventory) The tested Available Models and knowledge-editor availability gaps are resolved. [Offered-row follow-up](PORTING-PARITY.md#november-26-ai-manager-offered-row-consistency) Complete missing keyboard bindings and verify the remaining provider, policy and runtime contexts. [Search implementation](PORTING-PARITY.md#november-23-settings-search-matching) Native Mac Normal and compact Primer Light windows now verify saved capture-disabled folders, canonical alias deduplication, manually added folders and discovery from an actual logger registration after its saved connection is removed. Forgetting and re-adding a manual folder preserves the files. A hosted Light tab also verifies keyboard actions and inline SSH dialog priority. Badges, Export and Viewer now have scoped keyboard controls; native Mac checks verify explicit Apply, retained and discarded drafts, gzip byte preservation, a bounded XML/bzip2 export and search focus from text inputs. Continue the remaining contexts and sizes on the other desktop platforms, including Windows. [Child controls acceptance](PORTING-PARITY.md#november-29-logfile-badges-export-and-viewer-keyboard-controls) [Logfile Manager acceptance](PORTING-PARITY.md#november-29-logfile-manager-keyboard-and-native-folder-discovery) The packaged Mac build verified New Window, right-click and Quit from the status item with zero windows, with focus return from compact Settings. [Status item acceptance](PORTING-PARITY.md#december-4-apple-silicon-packaged-status-item) The packaged Mac build passed hidden terminal output with no idle-system-sleep assertion. Activity Monitor still reported App Nap No after 78.8 seconds of PTY silence. Verify activity-scope release separately from system App Nap eligibility, and observe Scheduler and AI scopes. [Hidden terminal activity](PORTING-PARITY.md#december-4-apple-silicon-hidden-terminal-activity) Complete V1/V2 across native desktops. Cover fresh-profile size, footer reachability, preferred geometry, toolbar overflow, keyboard traversal, owner modality, dirty close and search focus in both hosted and detached forms. |
| D5 | Acceptance. General BEL/OSC, shell, highlighting, Chat, Agent/Swarm and Scheduler notifications exist. Windows OSC 777 click routing to the original inactive split was measured. [Native macOS terminal notifications](#macos-native-terminal-notifications) cover OSC 777, OSC 9, BEL and Zsh command completion, including exact split activation, OSC coalescing and visible-tab suppression. [macOS private-tab checks](#macos-private-tab-notification-suppression) verified suppression of terminal and Gemini decision notices alongside five regular-tab controls. The Linux LauncherEntry backend emits on a persistent D-Bus name and the portable archive stages a matching desktop entry and icon. | Verify the Linux counter on a supporting launcher and complete native sudo/password waits, moved/closed/stale targets, remaining suppression/coalescing and revocation. Complete the remaining platform cases under V3. |

Quick Connect and the saved local-shell editor offer detected Windows
PowerShell, Command Prompt, Git Bash, Cygwin and WSL presets, macOS Zsh and
Bash, and Linux Bash. Git Bash also has a Windows toolbar action with exact
Java backup mapping. Native interchange retains the selected preset and
automatic integration option where supported. Complete live Cygwin and WSL
acceptance, native desktop interaction and the remaining Flatpak launch cases.
See the [local shell preset checkpoint](PORTING-PARITY.md#native-local-shell-presets).

Quick Connect also accepts a custom executable, individual arguments and a
starting directory. Selecting a saved shell loads its launch settings for
one-use edits. Saving as a new connection creates a separate profile.
The November 25 macOS pass verified keyboard editing, argument add/remove,
a real custom command, saved-profile restart and unchanged-store cancellation
at normal and compact sizes. Other native desktops remain open. See the
[Quick Connect local shell checkpoint](PORTING-PARITY.md#quick-connect-local-shell-commands-and-directories).

Evidence for the completed D2/D3 work includes
[terminal dimensions](PORTING-PARITY.md#initial-terminal-size-for-local-shells-and-ssh),
[Java project dimensions](PORTING-PARITY.md#java-project-initial-terminal-dimensions),
[theme exchange](PORTING-PARITY.md#java-theme-and-project-appearance-exchange) and
[named highlighting](PORTING-PARITY.md#reviewed-changed-file-batches-and-named-highlighting-selection).

## Built-in agents and external coding-agent control

Swarm comparisons in Rust use the English `Errors` column. The tagged
Java validator requires the literal `Fehler` in the final column, even for
an English answer. Keep this difference visible when comparing transcripts.
[Java aggregator](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/core/swarm/SwarmAggregator.java) · [Rust comparison](src/terminal_agent/swarm/comparison.rs)

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| A1 | Implementation + acceptance. Built-in Run/Ask/Plan, reviewed local/SSH execution, skills/quota, bounded history, opt-in `agent` aliases, Tab completion, sudo/vault challenges and mirror holds exist. PowerShell/CMD integration and per-pane setup/status now ship in source. Native ConPTY PowerShell 5.1/CMD and Fedora SSH Agent routes passed. Permitted terminal AI initializes an in-memory SSH credential mask independently of capture, including incognito, without enabling logging. R `src/workspace/terminal_agent/shortcut.rs`, `src/workspace/ssh_access.rs`, `src/session/shell_activity.rs`, `crates/pty/src/shell_integration.rs`. | The inline root-bypass option and grant revocation passed targeted native macOS/Fedora tests; automatic read-only dispatch and inline per-run confirmation passed targeted native macOS/Fedora tests. Verify remaining supported shells, native desktops and current packages. The sandboxed SSH manual password flow passed on Fedora Wayland and X11. Verify the manual flow and local system sudo on macOS, and exercise history and run controls, mirror release, changed targets, and revocation. Direct custom Bash, Zsh, Fish, PowerShell and CMD profiles can use the Agent with validated interactive startup flags and a reviewed native runner. Verify the custom profiles in live desktop panes. See the diagnostic contract below. |
| A2 | Implementation, acceptance and bounded audit. Planning stages, design module IDs d01–d20, docking/status/approval placement, inline history, picture-in-picture, usage/repair display, seven activity export formats and Agent-to-Chat/Journal links exist. The worktree includes the in-pane Spotlight prompt with entry and submission transitions, compact step progress, animated toast entry, countdown, fade and collapse, Orbit and the Adaptive Dock countdown. A chooser switches between retained runs in the same pane from status, history and the terminal context menu. Up to five finished runs remain available after the Activity window closes, bound to the original non-private stream. The standalone editor creates a custom copy on module activation and writes committed edits and display preferences immediately. General Settings applies its draft on Save. Java restore fills both unset preferences independently. Windows ARM64 verified the earlier Settings workflow, live d14 display and cancellation, d19 layering and detach/reattach, and d20 pane resizing. [Spotlight and status checkpoint](PORTING-PARITY.md#november-20-terminal-agent-spotlight-and-status) | This Mac verified d06 pointer and numbered decisions in the dock and numbered decisions and reattachment in the detached d19 view with both motion settings. Native macOS compositor frames verified intermediate progress and check strokes and immediate completion with reduced motion. [Native d06 evidence](PORTING-PARITY.md#november-26-plan-and-execution-decisions-and-detached-history) This macOS desktop verified naming, duplicate/rename/default persistence and the combination picker in normal, compact and minimum Settings views. [Picker and Escape](PORTING-PARITY.md#november-25-agent-design-combination-picker-and-escape) The step menu copies the complete retained and masked output for the selected step. This Mac verified reopening finished runs, earlier-run selection and contextual run and step actions. [Native run history](PORTING-PARITY.md#november-26-native-agent-history-and-activity-exports) This Mac verified Spotlight prompt focus, history recall, keyboard and pointer profile selection, and explicit release to the chosen endpoint. Continue Spotlight on the outstanding desktops and verify a physically held d14 approval key. This Mac verified Toast expiry and pending-review retention, Orbit point motion and the system clipboard in both layouts. Native frames verified Toast entry, fade and collapse, Orbit drawer reveal and close, and Orbit Pause/Resume with both motion settings. [Native Toast and Orbit evidence](PORTING-PARITY.md#november-26-native-toast-expiry-and-orbit-motion) [Transition and Pause/Resume evidence](PORTING-PARITY.md#november-26-native-toast-and-orbit-transitions) This Mac verified Adaptive Dock with reduced motion and with auto-hide zero. [Native Adaptive Dock evidence](PORTING-PARITY.md#november-26-native-adaptive-dock-countdown-and-zero-auto-hide) This Mac passed the d19 archived Ask handoff, folded menu and live Chat transition. [Native d19 evidence](PORTING-PARITY.md#november-26-native-detached-archived-ask-handoff) This Mac passed d14 numeric decisions and live local and SSH takeover. [Native d14 evidence](PORTING-PARITY.md#november-26-native-cursor-decisions-and-ssh-takeover) [Spotlight desktop evidence](PORTING-PARITY.md#november-26-native-spotlight-focus-and-profile-selection) Verify inline selection and Kitty row mapping, exports, linked Journal cards, live provider usage/repair and native desktop behavior across platforms. |
| A3 | Acceptance + bounded audit. Live and saved targets, named pre-run saved SSH drafts, completed interactive rounds with renaming, reviewed continuation, connection groups and working-directory metadata, history search, Markdown/text/PDF export, saved journal defaults, estimate and journal links are implemented. A batch review binds one approval to the displayed ordinary commands and target identities. R `src/workspace/terminal_agent/swarm.rs` and its `batch.rs`/`comparison.rs`/`conversation.rs`. | Verify native renaming, selection, batch review and revocation, comparison, failure isolation, workflow drafts and continuation over pinned SSH. Evaluate Java's standing batch policy and incognito target scope against native authority requirements. Saved follow-up uses reviewed saved SSH routes. |
| A4 | Acceptance. All eight pinned Agent verbs, events, wait/start/rename and `notification.show` have native Control/CLI routes. Windows socket backpressure and [native banner delivery](#windows-arm64-native-notification-delivery) have evidence. [Native macOS delivery and target lifecycle](#macos-native-notification-target-lifecycle) cover a visible decision banner, moved and closed splits, agent replacement, an owner dialog and revoked app permission. | Finish cross-desktop acceptance for delivery, focus, timeouts and losses. Use a visible notice and observed focus or OS response as evidence of display and activation. |
| A5 | Acceptance. Explicit `control-api = "allow"` starts the listener and locks the setting while retaining the personal preference. The parser normalizes feature keys and values. MCP stdio keeps its independent opt-in, retains its write tools preference while disabled, and gates writes on effective policy and consent. Masked reads, reconnect identity guards and managed MCP denial exist. | Verify managed activation, lock display and relaxation on native desktops. Complete affirmative write consent and invalidation across those desktops. P1 owns shared policy acceptance. |

A detached d19 history window retains its identity and folded state
while following runs of the same terminal stream. Closing the Activity
of a reopened run or continuing an Ask in Chat hands the window to the
next eligible run. A stream change invalidates that handoff. The PiP
title menu uses the shared run actions in the folded and unfolded panel.
The folded detached window temporarily makes room for the popup and
restores its height on dismissal or selection. Fedora ARM64 passed a
native X11 Openbox run and a native Wayland Mutter run with two reviewed
Ask requests, copied responses, an archived run reopened and closed, and
reattachment. The Wayland test verified that Iced applies an inner size
returned synchronously by Winit and renders a buffer of the new size.
On macOS, a detached Plan and Execution history kept the same native window
and folded size while following a second Run and returning to the finished
Run when the pending setup closed. The folded Ask window also followed two
completed runs and an archived answer. Closing the archive and replacing
the live Ask with AI Chat each returned the same window to the next eligible
answer. Repeat the archived Ask workflow on Windows and continue placement
checks across monitors.
[Java pane presenter](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentDesignHost.java#L1556)
· [Fedora native desktop acceptance](PORTING-PARITY.md#november-21-detached-terminal-agent-history-follows-its-pane)
· [macOS Run handoff](PORTING-PARITY.md#november-26-plan-and-execution-decisions-and-detached-history)
· [macOS archived Ask handoff](PORTING-PARITY.md#november-26-native-detached-archived-ask-handoff)

The status pill (including Spotlight and Adaptive Dock's pill), Orbit,
Minimap rail, and the toast badge open the displayed run's actions on
right-click. The same menu selects earlier runs on the pane's stream.
An open menu keeps its status visible through the auto-hide deadline and
closes when the pane grid changes. On the Minimap, a step's menu takes
precedence over the rail menu. Fedora X11 and Wayland copied answers
from all four status menus, selected an earlier run, opened its Chat
from the pane footer, and verified the disabled Chat entry. Both Linux
desktops also copied distinct answers from two live splits and reopened
the Adaptive Dock menu after a split narrowed its pane. The X11 run
verified that the left pane's footer opened a Chat with its own answer.
Windows ARM64 confirmed **Copy answer** from the Spotlight pill and
**Continue in AI Chat** from the pane footer in a native private session.
Repeat the other status presentations, earlier-run selection, split
and resize checks on Windows. The live macOS workflow remains open.
[Status-menu parity and tests](PORTING-PARITY.md#november-21-run-menus-on-agent-status-displays)

The d01 Powerline and Adaptive Dock's bottom mode show the current typed
step, command count, elapsed time and available model usage in a
24-pixel bar. A step drawer opens above the bar over the terminal rows.
It displays the latest eight typed entries and counts the earlier
entries. A pending review opens it automatically. Resolving the review
closes an automatically opened drawer. A manually opened drawer stays
available until closed or hidden. The Settings preview uses the same
presenter and respects the reduced-motion setting. Fedora ARM64 X11
verified automatic opening, Review focus, exact step output, stable pane
geometry, and hiding and restoring the bar. Shared step rows show the
typed state marker, command exit code and retained output line count,
live elapsed time, or the model's reported token count. Fedora X11
verified the marker and result labels in Dark and IntelliJ Light, the
latter with reduced animations. Fedora X11 verified F8 and
Ctrl+Shift+F7 before and after copying a step's output. The earlier
fixture sent an unintended Alt modifier with F8. The native check
now sends the level-zero X11 keycodes and holds only the modifiers
specified by the binding. The clean X11 build verified the shortcut
in standalone Powerline and Adaptive Dock's bottom mode. Adaptive
Dock switched from Powerline at 1230 pixels to the side timeline at
1400, stayed on the side at 1230 on the way back, and returned to
Powerline at 1160. A macOS split switched from Powerline to the compact
pill and back while retaining the original run and its Activity action.
Complete the remaining live Wayland, Windows and macOS checks, including
the side timeline width thresholds on this Mac.
[Powerline step drawer](PORTING-PARITY.md#powerline-status-and-step-drawer)
· [Adaptive Dock split and countdown](PORTING-PARITY.md#november-26-native-adaptive-dock-countdown-and-zero-auto-hide)

The d12 Top Bar shows the current step, command count, elapsed time and
available model usage. Its track sweeps while an active run is unpaused
and uses warning, success and error colors for the corresponding states.
The drawer opens over older terminal rows, shows the recorded step list and
offers the exact step actions. The bar and drawer stay within their own
terminal column next to a docked history. Reduced animations keeps the
track steady and opens the drawer immediately. The Settings preview uses
the same 30-pixel presenter and icon actions for pause, cancel, steps,
run menu and hide. A compact header keeps the step toggle early in the action row,
places run metadata in the progress tooltip, and scrolls the action row
when it overflows. Fedora ARM64 Wayland verified Review focus, drawer
motion, the step and run menus in a 42-column split, and stable pane
geometry. It also verified the review, completion and blocked track
colors, the active sweep and the steady track with reduced animations.
Fedora ARM64 X11 verified Review focus, all three track colors, the
active sweep and the steady reduced-animation track, and both action
menus in a 41-column split. Repeat the desktop workflow on Windows and
macOS.
[Top Bar with Drawer](PORTING-PARITY.md#top-bar-with-drawer-follows-typed-steps)

The d11 Minimap uses a 14-pixel rail beside the terminal, with a colored
segment per typed step. The hover preview opens to its left and shows the
step's result and output excerpt, the run phase and reported usage. Its
segment reveal, running glow and hover transition share the reduced-motion
preference with the Settings preview. The step menu stays reachable after
the normal hide delay while it is open. Fedora ARM64 Wayland verified the
hover preview and both context menus beside a docked history in the Dark
and IntelliJ Light themes. X11 verified both themes and both menus. In
a 39-column split with reduced animations, the first visible preview was
fully rendered, and the step menu stayed available until it closed past
the auto-hide deadline. Fedora ARM64 X11 also verified wheel scrolling
and exact output copying at both ends of a 21-command run. The typed
history retains every step during the run and when reopened. Complete
Minimap desktop acceptance on Windows and macOS.
[Minimap rail](PORTING-PARITY.md#minimap-rail-shows-typed-step-previews)

The d15 Orbit ring and its step list stay in the terminal beside a side
history or above a bottom history. The 72-pixel ring eases changes in
step progress over 400 ms. Its dots take 1.6 seconds to make a revolution,
hold their position when paused, and stay still with reduced animations.
The step list shows up to twelve recent entries above the circle and keeps
their contextual actions. The retained run keeps its own ring and labels.
The list opens radially from the center of the ring in 340 ms and folds
back in 260 ms. During opening, the circle limits pointer input to the
visible part of the list. The list is inert during folding. Reduced
animations skips both transitions. Fedora ARM64 verified animated opening
and closing with the side timeline and immediate transitions with the
bottom Log Table in both X11 and native Sway Wayland. The selected step's
exact output reached the desktop clipboard in each run. The terminal grid
and ring position stayed fixed. On Windows ARM64 the user saw the list
animate in a live terminal and used **Copy output** on the command step.
Verify the exact system clipboard result and reduced-motion workflow on
Windows. This Mac verified both layouts, exact system clipboard output,
and rendered moving and stationary points. Intermediate macOS drawer
frames verified the reveal and close. The ring held its position through
Pause and moved after Resume with animation enabled. Reduced motion kept
the drawer transitions immediate and the ring steady. The November 25
macOS application suite passed the expanded Orbit step-menu regression,
which checks the application's internal clipboard.
[Orbit desktop evidence](PORTING-PARITY.md#orbit-progress-and-terminal-placement) · [Native macOS clipboard and Orbit frames](PORTING-PARITY.md#november-26-native-toast-expiry-and-orbit-motion) · [Native transition and Pause/Resume evidence](PORTING-PARITY.md#november-26-native-toast-and-orbit-transitions) · [macOS application test log](target/verification/20261125-web-rounds-final-application.log)

The d04 Frosted Glass HUD shows typed progress, model usage and the current
step in the lower-right corner of its terminal. The blur samples the rendered
terminal behind the card. The terminal viewport keeps its size while Details
opens the typed list above the card. Keyboard input in the terminal dims the
card to 35 percent until the typing idle interval elapses. The Settings
preview shares the presenter and the reduced animation preference. The HUD
fades in over 220 ms and grows from 94 to 100 percent over 240 ms around its
center on the first show and after hiding. Hiding the HUD closes its step
drawer and clears its temporary typing fade. Fedora ARM64 X11 and Wayland
verified the live drawer alongside side history, typing fade and idle
recovery, and copying the displayed answer. Wayland also verified a narrow
split and that typing in its neighbor leaves the original HUD undimmed.
A Wayland follow-up verified that the details stay closed on reopen. Frame
samples showed intermediate states with animations enabled and a fully
visible card in the first painted frame with reduced animations. An X11
retest verified that the menu hides the open HUD and reopens it with
Details closed. The Wayland contrast check sampled the Details label over
a plain terminal and over two contrasting bands of colored output in the
Dark and IntelliJ Light themes. This Mac verified opening the details,
independent history and status visibility, review handoff and completion
with both motion settings. Native frames on this Mac verified the show
transition, typing fade and recovery, and separate input routes for the
source and neighboring splits. The Details label was sampled over plain
and colored terminal backgrounds in the default dark presentation and
IntelliJ Light. This Mac verified the exact two-line answer from both
HUD menus on the native pasteboard. Continue Windows acceptance when
the test desktop returns.
[Frosted Glass HUD](PORTING-PARITY.md#frosted-glass-hud-with-typed-progress) · [Native macOS HUD controls](PORTING-PARITY.md#november-26-native-frosted-glass-hud-controls-on-macos) · [Native macOS motion, split scope and contrast](PORTING-PARITY.md#november-26-native-hud-motion-split-scope-and-contrast-on-macos) · [Native HUD answer copy](PORTING-PARITY.md#november-26-native-frosted-glass-hud-answer-copy-on-macos).

The terminal context menu's **Last agent run** actions resolve against
the newest traced run on that pane, including retained history. Design
menus keep the user's displayed run. The action checks the pane stream
and the newest run again at invocation. Desktop acceptance still needs
an older run selected in the design, a newer retained run, and a second
split with its own answer.
[Latest run selection](PORTING-PARITY.md#terminal-context-menu-selects-the-latest-agent-run).

The Conversation history (d13) offers a follow-up field in the pane and
detached history. Send or Enter opens a fresh Agent run on the same
terminal stream through the usual setup or environment review. The
conversation keeps the most recent five earlier questions and answers
from that stream when their run history is available. Verify draft entry,
stream replacement, policy changes, and the live history on native
desktops, including a split with its own Conversation history.
The presenter uses typed command bubbles with expandable output, exit
codes, and a pending-response indicator that stays still with reduced
animations. Verify live and retained output disclosures on native
desktops. Earlier turns open their step menus directly, including
retained steps. Verify copying and the Snippet Editor from both live and
retained turns, inside the pane and in a detached history.
The inline command approval bubble uses the exact reviewed command in
the active terminal stream. It works in the pane and the attached or
detached picture-in-picture history, with the Activity window available
for reviews that need its controls. New bubbles animate from their
creation time and render immediately with reduced animations. Verify
the controls, focus changes, narrow viewports and motion live on native
desktops.
[Conversation follow-up](PORTING-PARITY.md#conversation-design-follow-up-runs).

The side timeline (d02), Plan and Execution (d06), Card Stack (d07) and
Log Table (d16) present the same bound command approval at the newest
node, in the execution column, on the front card, or above the table.
Verify pointer and numeric decisions in live panes and attached and
detached history. Card Stack browses older cards using the wheel or
trackpad and resumes following the newest card when the user returns to
it. The six standard docks share Hide and Show actions while preserving
their run. Verify scoping, resize and restored review on native desktops.
The side timeline shows typed step nodes, pending review, and the final
answer. A new entry follows the end of the timeline. Updates to a step
preserve a manual scroll position. New nodes and connectors animate
with the native reduced-animations preference. Verify the rail motion,
scrolling, and the live review in docked and detached desktops.
Plan and Execution shows typed steps and progress beside the most recent
command, its exit code, elapsed time, and an output tail. Pending review
takes precedence and the final answer takes over when the run ends.
The detached view passed native progress-frame checks on this Mac in both
animation modes. Repeat the layout and motion checks on the outstanding
desktops.
Plan and Execution draws a newly completed step's check mark over
320 milliseconds. Updates to an existing result retain the original
completion time. Reduced animations show the check mark immediately.
The same Mac runs recorded the animated check stroke and the complete
check mark in the first reduced-motion completion frame.
[Native Plan and Execution motion](PORTING-PARITY.md#november-26-native-plan-and-execution-motion-frames)
Card Stack shows typed
cards with command results and output excerpts, a browsable final-answer
card, and transitions for the front and receding cards. Verify visible
card controls, wheel navigation, and both animation modes on native
desktops.
[History-panel approval](PORTING-PARITY.md#command-review-in-the-other-agent-histories)
· [Side timeline](PORTING-PARITY.md#side-timeline-follows-typed-activity)
· [Plan and Execution](PORTING-PARITY.md#plan-and-execution-uses-typed-command-results)
· [Card Stack](PORTING-PARITY.md#card-stack-shows-typed-steps-and-the-final-answer).

Activity entries for recorded commands, their results and model steps
keep the typed step ID through activity eviction and finished-run
reopening. The timeline, plan and execution, card stack, conversation,
tmux and transcript histories offer the same step context menu as the
Log Table. The Minimap, step toasts and the PiP step list share the
command, output, entry and snippet actions. A toast remains visible
while its step menu is open. Native widget tests cover identically
titled steps and the exact copied output across six history modules.
Fedora X11 verified that the Minimap copied the exact command output and
that the PiP step list copied the approved command. Exercise the menus on
native desktops with a restored run and masked output.
[Java step menu reference](https://github.com/chardonnay/korTTY/blob/v2.26.0/app-docs/site/docs/en/features/ai-agent-designs.md#run-menu-and-step-menu)
· [Native test results](PORTING-PARITY.md#november-21-exact-step-actions-in-terminal-agent-history)

The d14 cursor suggestion and its Settings preview reveal the text
at 18 ms per character and pulse the Enter hint. Reduced animations
shows the complete command immediately and disables the pulse. Pressing
Enter or 1 while the suggestion is still appearing reveals the full
command. A fresh press can then approve that review. Holding the key
through a review transition preserves shell input isolation. Fedora X11
verified the held and fresh Enter presses and the Tab handoff to an
editable Bash prompt. The d14 review now maps 1 to a single approval.
When the Activity window offers approval for the remaining ordinary
commands, 2 grants that approval and 3 dismisses the review. Otherwise,
2 dismisses it. The keyboard action retains the displayed decision and
rechecks it before dispatch. Fedora X11 verified both approval modes,
including the exact command output and shell input isolation. The cursor
suggestion and Settings preview fade over 180 ms when the review closes.
Reduced animations clears the suggestion immediately. A fading suggestion
has no keyboard actions. Fedora X11 verified both settings and input
delivery during the fade. Complete the outstanding cursor interactions
on Windows and Wayland, including both animation modes.
This Mac verified the early and fresh digit, both numeric approval modes,
the first sampled review with reduced animations, and editable local and
pinned SSH Zsh drafts. Its native frames verified intermediate fading and
immediate clearing with reduced animations. A physically held key remains
open on macOS.
The SSH takeover binds the reported working directory to the current
shell prompt, including when the directory and prompt arrive in separate
transport reads. Fedora Wayland verified that Tab inserted an editable
draft at an authenticated Bash prompt without sending an SSH exec request.
[Java cursor approval](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentDesignCursorApproval.java)
· [Cursor verification](PORTING-PARITY.md#november-21-terminal-agent-cursor-suggestion-motion)
· [Numeric decision verification](PORTING-PARITY.md#november-21-numeric-decisions-in-terminal-agent-cursor-approval)
· [Dismissal animation verification](PORTING-PARITY.md#november-21-terminal-agent-cursor-dismissal-animation)
· [macOS cursor decisions and SSH takeover](PORTING-PARITY.md#november-26-native-cursor-decisions-and-ssh-takeover)
· [macOS cursor dismissal frames](PORTING-PARITY.md#november-26-native-cursor-dismissal-frames)

The d08 Metro line follows typed command, analysis and question steps
and reserves an Answer station. Active stations pulse, a pending review
is amber, and a light moves to the current station. Reduced animations
keeps the rail still. The visible stations fit the terminal width and
the oldest retained stations collapse into a count. Clicking a station
opens its typed detail or the current review. The live status and the
Settings preview share the rail. Fedora Wayland verified station selection,
request review, completion, hiding and restoring the rail, and a vertical
split that narrowed the source terminal from 112 to 54 columns. Standard
selects d03 in-terminal blocks and the d08 Metro line with approval in
history and a fixed arrangement. Unavailable roles in saved designs
fall back independently to the Standard modules. The Metro header
counts unfinished runs on the same stream that share its status and
history panel. The same pane accepts up to five standalone Run, Ask, or
Planning runs with individual reviews and output routing. Environment
probes, ordinary commands and sudo operations acquire the pane's worker
slot. A competing approval returns to review with a fresh epoch.
Typed shortcuts also use the same five-run limit. A recognized
submission at the limit stays local, and an edited shortcut stays bound
to its original stream, privacy state, window and prompt. On Fedora,
both direct and Landlock-confined OpenSSH pass the real sudo/PAM
contention tests. The Fedora Wayland and X11 desktops verified
mixed-mode aliases on a sandboxed OpenSSH pane, separate Ask and
Planning reviews, the busy notice on a competing sudo approval, and
successful execution after a fresh approval and masked password entry.
X11 also showed the extra-run badge on that pane. On local panes, the
live Metro light crossed intermediate positions with animations enabled
and snapped to the next station with reduced animations. On Windows
ARM64, the native direct and LPAC test routes also verified separate
Ask and Planning reviews while Run completed real sudo/PAM. The
[mixed-mode SSH desktop workflow](#run-ask-and-planning-on-one-ssh-pane)
also passed the bounded macOS native loopback acceptance, including renewed
approval after both SSH and model-worker contention. Verify that complete
sequence on the Windows ARM64 desktop. On macOS, live
frames showed intermediate light positions after the reviewed local
command and a direct jump with reduced motion. Review raised its
original Activity window. In a split, overflow and Answer stayed in
the source pane. Verify rail motion on Wayland and Windows.
[Java Metro line](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentDesignMetroBar.java)
· [Java Standard preset](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/agentdesign/AgentDesignPresets.java)
· [Metro line verification](PORTING-PARITY.md#november-21-terminal-agent-metro-line)
· [Native macOS Metro rail](PORTING-PARITY.md#november-26-native-metro-rail-on-macos)
· [Mixed SSH verification](PORTING-PARITY.md#november-21-overlapping-terminal-agent-runs)

The d09 tmux history shows the masked goal, one entry per typed step with
its command or title and result, and a terminal-style footer. A completed
answer appears behind a block cursor at 24 ms per character. Reduced
animations displays the full answer and keeps the cursor still. The
Settings preview uses the same history renderer. The side dock defaults
to about 40% of the pane and retains custom placement and width.
The docked d09 review uses numbered buttons and accepts the same choices
from the digit row or numeric keypad. A complete visible review is
required. The choice is rechecked against the pane, stream, review
revision, and current approval policy before dispatch. Per-command
confirmation offers only a single approval and cancellation. Java keeps
the d09 history visible after completion. Its timed setting applies to
eligible status displays. The block cursor keeps blinking while the
finished history is visible. Run actions and View › AI Agent Panel
hide and restore the history, releasing and reclaiming its dock space.
A new review brings the history back. Fedora Wayland verified hide and
restore, the animated and reduced-motion cursor, and digit 1 on the
environment-probe review. The review ends the scrollable history so
the cursor does not push it past the bottom anchor. Fedora Wayland
verified that a hidden card leaves digit 2 with the shell, a complete
card at the bottom accepts approval for remaining ordinary commands,
and digit 3 cancels a complete review. On macOS, the digit row and mouse
were verified with live reviews, including a hidden card and dock
restoration. The completed Japanese answer and block cursor render with
both animation settings. Verify the numeric keypad on macOS and repeat
the desktop checks on the Windows ARM64 desktop.
[Java tmux pane](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentDesignTmuxPane.java)
· [Tmux history verification](PORTING-PARITY.md#november-21-terminal-agent-tmux-history)
· [Native macOS tmux review and Unicode](PORTING-PARITY.md#november-26-native-tmux-review-and-unicode-on-macos)

The d18 Neon Ticker and Settings preview share the flicker, rolling
message transition and pulsing activity light. Reduced animations keeps
the complete label and light steady. Amber identifies pending input, and
Review opens the Activity window. Pause, resume, cancel and run actions
use the existing run. The close button hides the status and View › AI
Agent Panel can restore it. Fedora Wayland verified the visibility
controls and the activation of the existing Activity window from both
Review controls. The activation uses the click's serial and leaves the
probe awaiting approval. On this Mac, the Java-style compact controls
preserved the full review and finished labels beside a Timeline. The
native runs verified review handoff, hiding and restoring, Pause/Resume,
cancellation, and animated and reduced-motion presentation. Continue
Windows and X11 acceptance and exercise the Wayland handoff on additional
compositors and with keyboard and touch input.
[Java Neon Ticker](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentDesignNeonTicker.java)
· [Ticker implementation](PORTING-PARITY.md#november-21-terminal-agent-neon-ticker)
· [Native macOS Neon Ticker](PORTING-PARITY.md#november-26-native-neon-ticker-controls-and-motion-on-macos)

Timed status displays and the Settings preview share a 250 ms fade after
the configured delay. During the fade, the status retains its place in
the layout. Reduced animations removes the status at the deadline.
With a zero delay or a manually restored status, the display stays until
the next visibility change. Fedora Wayland verified the intermediate
frames, reduced motion, zero delay and manual restoration for the Metro
line. macOS verified the five-second Metro hide, an intermediate fade
frame, direct hiding with reduced motion and persistent manual restoration.
Repeat the visibility checks for the remaining status designs and native
desktops.
[Java status visibility](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AgentStatusVisibility.java)
· [Status fade verification](PORTING-PARITY.md#november-21-terminal-agent-status-auto-hide-fade)
· [Native macOS Metro fade](PORTING-PARITY.md#november-26-native-metro-rail-on-macos)

Interactive Run can review a complexity assessment after the environment
probe. The AI Manager preference and the managed override select when to
offer solutions. A selected approach, an original idea or additional
instructions enter the next reviewed request as plan context. The pinned
OpenSSH fixture verifies the reviewed directory and rejects a directory
change before sending the next request. Verify the choice card,
cancellation, timeout and policy locking on native desktops with local
and SSH targets and a configured provider.
[Java triage](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/core/TerminalAgentService.java#L927)

Run clarification offers the model's suggestions, an editable answer, optional
instructions and a choice to let the model decide. Expiry discards the draft.
Answers remain tied to the question across later decisions and the final
response. After the interactive question limit, the next review includes the
unanswered question and consumes the previous model turn. Verify response
entry, cancellation and the next masked preview in native Agent and Swarm
windows. [Java question handling](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/core/TerminalAgentService.java#L1108)

AI Manager General offers a default presentation for interactive Run. Its
Chat tab keeps the source terminal binding, reviewed requests and command
approvals. Closing the tab cancels its owned operation. Java backups fill the
unset preference. Planning opens a dedicated tab. Implement rechecks the
plan destination and selected profile, then opens a separate Run using the
current presentation preference. The accepted plan remains readable and the
new Run starts with an environment-probe review. Verify tab-based planning,
handoff, request review and cancellation on native desktops.
[Java Run tab](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/MainWindow.java#L12244)
· [Java accepted-plan launch](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/MainWindow.java#L13209)

Choose Implement this approach to request a report for a selected approach
and review it for implementation. Accept plan and open Agent checks the
original stream, profile and reviewed directory, then opens the separate
Run with a fresh probe approval. Keep plan for later retains the report in
Planning. Verify both actions and the report preview on native desktops.
[Java implementation entry point](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AiAgentPlanTab.java#L561)

An implementation run on SSH, in a native POSIX shell or in a Flatpak host
shell offers sudo authentication before its first model request when the
fresh approved probe finds a non-root account with sudo and passwordless
sudo is unavailable.
The user can authorize manual password entry or continue to model review.
SSH also offers a matching vault credential. The run retains its private
authenticated terminal and continues to review each elevated command
separately. Rejected preflight authentication permits up to three separately
approved retries. The native local PTY starts from the opened directory
descriptor and checks its working directory before privileged commands.
Flatpak checks the physical path and identity against the opened directory
before prompting on a private host PTY. Authentication stays bound to that
route for subsequent approved commands.
Fedora ARM64 passed native local system sudo/PAM and real OpenSSH sudo/PAM
for synthetic accounts in disposable namespaces. The direct and
Landlock-confined SSH paths rejected a wrong vault password, approved a
fresh retry, and reused the authenticated terminal for a separately
approved command in the pinned directory. A separate
Flatpak test used the actual host service to verify prompt handling,
directory rejection and cancellation. The system sudo/PAM fixture also
passed through the Flatpak host service. It rejected an incorrect password
and reused the authenticated private PTY for a separately approved elevated
command. The ARM64 release bundle passed installation, native Wayland
startup and a packaged CLI check of the host terminal. A separate native
X11 run of the installed bundle accepted a plan, rejected a wrong password,
accepted an explicitly approved retry and ran the separately approved step
through its private sudo terminal. Apple Silicon passed the direct and App
Sandbox client paths against the isolated Fedora server with real sudo/PAM.
Windows ARM64 passed the same server checks through direct SSH and the
native LPAC worker, including cancellation while the peer stayed open.
The macOS helper has ten seconds to confirm sandbox startup. A packaged
test also verified the separate configured SSH handshake timeout and
cancellation. Verify the remaining desktop choices and policy changes and
the local macOS system sudo route.
[OpenSSH sudo/PAM verification](PORTING-PARITY.md#november-21-real-openssh-sudopam-for-the-terminal-agent)
[Flatpak sudo and package verification](PORTING-PARITY.md#november-21-flatpak-host-sudo-for-the-terminal-agent)
[Java sudo preflight](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/core/TerminalAgentService.java#L1620)

The Planning tab shows all clarifying questions together. Users can revise
each suggested answer and add multiline details where allowed. Review
answers prepares one masked model preview for the whole set. Users can edit
their answers again from the approaches or final report. An unsuccessful
revision keeps the previous approaches and report available. Verify scrolling,
editing and returning to earlier results on native desktops.
[Java clarification form](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AiAgentPlanTab.java#L269)

The Planning tab accepts multiline refinement notes. Review revised
approaches or draft the final report from a selected approach using the
notes. Each request shows its masked content and rechecks the destination.
A failed model revision preserves the last available approaches or report.
Verify editing and repeated refinement on native desktops with a configured
provider.
[Java plan refinement](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AiAgentPlanTab.java#L329)

Ask opens a temporary tab with its existing model review. A follow-up keeps
that tab, the original masked selection, question, and answer and opens the
Chat composer. Before that handoff, the original terminal still shows the
selected Agent design. Each later request uses Chat review and requires the
same live terminal stream and current policy. Save is explicit. When the
selection is one filename, Ask loads a bounded UTF-8 snapshot from the
original local shell directory or SSH connection. The masked preview offers
removal and the send rechecks the source and file version. A missing or
unavailable file leaves the selection in the preview. The approved snapshot
can follow the conversation into Chat. Verify the native tab, attachment
review and cancellation workflows.
[Java Ask workflow](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/MainWindow.java#L12262)

Planning can collect a reviewed environment snapshot from the source local
shell or authenticated SSH session. The fixed probe covers system and account
details, the working directory, free space, available management tools and
sudo capabilities where the shell supports them. Windows Command Prompt
reports system, account and directory details. The planning tab shows a
masked summary and includes the same snapshot in the reviews for questions,
approaches and the final report. Users can also plan without a probe. The
implementation run still requires its own review. The pinned OpenSSH test
verifies the approved probe request, the reviewed model payload and rejection
of a later send after a directory change. Verify the native desktop approval
and skip flows.
[Java planning probe](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AiAgentPlanTab.java#L251)

Interactive Agent and Swarm member reviews include masked memory for the exact
saved target. Swarm workflow script generation and comparison review global
and organization memory. Member requests, workflow scripts and comparisons
revalidate the source revisions and newly enabled memory before dispatch.
Verify the desktop previews and replies with the configured local, HTTPS and
CLI providers used by each workflow.

The Agent's **Sent along** link opens the masked memory entries, skills
and external files from the last confirmed turn that included context,
with counts and estimated tokens. The receipt belongs to the exact run
and follows retained non-private history. A live interactive review can
include previously approved references under the existing memory policy,
and rechecks the included files before dispatch. Verify the disclosure
with simultaneous runs, switched panes, reopened history and Activity
windows on native desktops.
[Sent context parity](PORTING-PARITY.md#context-sent-with-a-reviewed-terminal-agent-request).

The native Agent prompt history adopts masked Java prompts and their original
timestamps and uses the Java entry limit when creating a new store.
Existing Rust entries and the local limit take precedence. Java popup width
and height fill independent unset preferences. The native history chooser
resizes from its top and right edges and saves the adjusted size in the
profile. Delete one entry from the terminal Tab chooser with Delete or the
row button. Clear all requires confirmation of the full saved set. Concurrent
changes reload the chooser for fresh review. Verify restore, recall, editing
and resizing in the native desktop flows.
[Agent prompt history import](PORTING-PARITY.md#java-terminal-agent-prompt-history)

The Swarm workflow dialog offers a multiline instruction editor and a
ten-entry history. Choosing an entry fills the editor for review.
Approved generation persists the masked instruction. Java backup review
includes masked `workflowInstructionsHistory` for available slots.
Verify the chooser and restore review on native desktops.
[Swarm instruction history](PORTING-PARITY.md#swarm-workflow-instruction-history)

The Swarm status strip shows aggregate counts and opens the current target
transcript from its indicator. Target details include elapsed time and model
tokens when available. The slow threshold starts at 180 seconds and becomes
twice the median of successful target times with a 60-second minimum after
two successes. Only active work can be marked slow, and an explicit pause
stops its clock. Saved runs show static indicators with available timing and
usage. Verify the responsive layout and mouse and keyboard navigation in a
native Swarm window, including a retry and an archived run.

### Agent shortcut diagnostic and implementation contract

The built-in Agent exists. Its terminal shortcut is enabled separately and
defaults to off. Recognition requires fresh OSC 133 A/B prompt markers, a live
UTF-8 Xterm primary screen at its bottom, and no password prompt or
incompatible full-screen application. Submission checks the stream's
standalone run limit and Swarm ownership. A previous-prompt marker alone
does not prove that OSC 133 B marked the prompt end and input start.

Five integration snippets now ship: Bash, Zsh, Fish, PowerShell and CMD.
Automatic integration is a separate local-shell opt-in and remains off by
default. Supported presets and validated custom-shell startup arguments use
private startup files or fixed launch commands without editing user profiles.
The Java pin supplies the three POSIX snippets; native Windows integration is
a cross-platform usability addition. Disabled shortcuts preserve ordinary
shell input, and interception requires a newly verified empty prompt.

PowerShell 5.1 and CMD have native ConPTY Agent-route evidence; PowerShell 7
and live Zsh/Fish remain acceptance items. CMD uses the standard path prompt
and emits OSC 133 A/B only. It does not provide C/D command boundaries,
exit status, duration or OSC 7 directory reports. Per-pane setup/status explains
the relevant opt-in, prompt and capability requirements.

For native SSH connections, install the snippet in the remote user's actual
shell startup file and reconnect. Automatic local injection does not install
remote startup files. Prompt/directory markers must arrive through that SSH
pane. Reconnect older SSH sessions to initialize the credential mask required
for permitted terminal AI. This mask does not require logging, journals or
MCP and does not turn on persistent capture in incognito terminals. Running
an `ssh` subprocess inside a local pane does not turn it into a native SSH
target. The menu entry **AI → AI Agent…** supports reviewed local starts,
including Windows absolute-directory review. A direct custom Bash, Zsh or
Fish start with validated interactive flags uses the fixed POSIX runner.
Custom PowerShell and CMD starts with validated flags use the corresponding
system runner on Windows. The review binds the runner and directory. A
saved plan for a custom shell also binds its launch arguments. Local Run
requires an unrestricted local shell under the effective isolation policy.
Native PTY tests verify opening a saved profile, using ordinary shell input,
and reaching the probe review through `agent` on macOS Zsh, Fedora Bash and
Fish, and Windows PowerShell and CMD. The native Windows shell and Agent
worker verify an equivalent drive-letter working directory for extended
local paths. Verify visible desktop interaction and the packaged apps.
[Java local command runner](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/core/agent/LocalShellArgv.java)

Acceptance must record the exact executable, opt-in, shell, received markers,
`agent`/Tab behavior and correct pane identity. Do not infer the user's root
cause from a repository source check or an old ZIP alone.

## AI foundations and AI Manager

Terminal Chat offers a separate ten-entry prompt history for terminal
**Ask**, with recall, clearing and masked persistence after send approval.
Private sessions have no access to it. The Java backup review includes
masked `aiPromptHistory` entries for available history slots. Verify native
selection and clearing, restart and backup review on the remaining desktops.
[Terminal prompt history](PORTING-PARITY.md#terminal-chat-prompt-history)

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| B1 | Implementation + acceptance. Managed/local, native LM Studio, OpenAI-compatible HTTPS, Anthropic HTTPS and reviewed exact HTTP(S) loopback Messages profiles, and reviewed configured CLI profiles exist. Server default can be selected in an explicit Terminal Chat review on supported HTTP transports and in standalone Agent Ask and Run for loopback and explicitly opted-in OpenAI-compatible HTTPS profiles. Advisory Planning supports loopback and explicitly opted-in OpenAI-compatible HTTPS server-selected profiles. Automatic text journal summaries support an explicitly assigned saved HTTP loopback Journal profile with server selection. The named CLI catalogue provides passive native path suggestions, fixed presets and reviewed LM Studio model loading. The Manager offers catalog-based GGUF recommendations by role and RAM, eight cloud presets with offline examples, and anonymous loopback model discovery. The separately signed model and prompt catalog verifies the current sequence and falls back to the verified cache or bundled data. The guided setup reviews the signed runtime and exact model files, runs a local test for each model, and saves the selected roles together. Standalone Agent Ask/Run, interactive and scheduled Swarm and Agent, and journal summaries use reviewed HTTPS or CLI requests. | Verify the live server-default workflows with a provider that supports omission and the loopback Messages flow with configured providers and native review. Assess Swarm, scheduled Agent/Swarm and the vision/embedding consumers that still require a resolved model. Resolve noncanonical Java paths against pinned examples. Verify the live signed catalog with the publisher trust key and audit the remaining specialized prompt consumers. Verify a real guided install, inference, cancellation and role save on native desktops. Verify the reviewed routes with enabled providers and native UI, including MiniMax login and regional endpoints, live LM Studio loading, macOS executable quarantine and owned-helper cancellation. J `core/AiCliProviderRegistry.java`, `core/AiServiceFactory.java`. |
| B2 | Acceptance. Bounded answer/reasoning streams and provisional analysis/progress are implemented for supported native providers. Generic CLI buffering until exit also matches the pinned CLI behavior. R `src/local_ai/streaming.rs`. | Real provider interruption, protocol errors, cancellation and complete saved/exported final results. Do not list streaming itself as absent. |
| B3 | Acceptance. Reviewed single/split GGUF acquisition, resume, signed runtime channels, Off/Notify/Automatic Stable, version pins, withdrawals and idle staged activation exist. | Signed-channel interruption, disk limits, withdrawn packages and actual supported runtime execution on each native target. Preserve leases and last verified usable installation through failures. U1 is the separate application-update channel. |
| B4 | Implementation and acceptance. GGUF and MLX Configure windows are implemented. Windows ARM64 verified GGUF field order, save and cancel. Apple Silicon passed signed MLX reasoning, Java setting adoption, stale-setting rejection, live cancellation, idle restart, runtime reinstallation and rollback. Signed llama.cpp runtimes passed GGUF vision and inference from external single files and split sets on Apple Silicon, Fedora ARM64 and Windows x64 under emulation. All three detected replacement of the final shard, and re-registration restored inference. Windows blocked replacement while the read lease was active. | Verify the compact GGUF Configure layout on the remaining desktops. Complete the owned import and backend reviews. [Completion checks](#implemented-features-with-outstanding-checks) Exercise publication age, sorting after restart, the MLX default and Configure in the combined inventory on Apple Silicon. Exercise native Windows GGUF vision and external references, and additional runtime versions when published. Native Windows x64 needs an x64 host and native Windows ARM64 needs a signed ARM64 package. An unsupported-model request on mlx-lm 0.31.3 reached the configured request timeout. |
| B5 | Implementation and acceptance. Persistent indexes, approved automatic refresh and per-store opt-in exist. Agent Ask/Run, Planning, Swarm members and comparison have separate query and prompt reviews. Scheduler proposals, per-firing Agent and Swarm, read-only Swarm and optional scheduled comparisons can include exact reviewed excerpts from local and anonymous or vault-backed Qdrant indexes. | Repeat the verified Windows source-status restart and recovery checks on the remaining native desktops. [Completion check](#implemented-features-with-outstanding-checks) Verify native Manager and request previews, cancellation, saved/reopened jobs and source/embedding changes with configured providers. Durable environment-key Qdrant is a native extension. Compare larger corpora under B6. J `ui/RagKnowledgeStorePane.java`, `rag/RagRuntimeService.java`. |
| B6 | Acceptance + capacity audit. UTF-8/PDF ingestion, page citations, persistent local HNSW and optional Qdrant exist. The PDF producer streams and hashes the held descriptor in 64 KiB chunks under the worker permit. New sources default to 50 MiB. Reviewed UTF-8, PDF and folder settings support up to 1 GiB with a 500 MiB scan limit. Large PDFs use private temporary input mapping. A store supports up to 5,000 source files. Local snapshots support up to 5,000,000 passages and 64 GiB. Qdrant snapshots are bounded to 16,384 passages and 96 MiB. Above the 8,192-passage HNSW limit, search and refresh read vectors from the validated local snapshot for exact scoring or reuse. New and reused vectors are staged in a private temporary file for large local builds and refreshes. Saved Search bounds the exact score heap to the requested hits. Terminal Chat consumes exact scores in rank order until the excerpt budget is full. Earlier automatic approvals retain their original format, discovery and Qdrant bounds until reviewed again. | The version 8 passage ceiling matches the Java snapshot reader at 5,000,000. Verify indexing, retrieval and refresh with real sources and realistic embeddings at higher corpus tiers. Large queries and refreshes read the previous snapshot text from the held file. Large builds and refreshes stage replacement passage text and vectors in private temporary files. Snapshot decoding and local publication support cancellation. Measure disk and CPU costs at the largest supported sizes. Verify native limit/Vault controls and configured HTTPS Qdrant recovery. J `rag/RagSourceScanner.java` and `rag/LocalHnswStore.java`. |
| B7 | Acceptance + bounded audit. Connection skills, reviewed relevance/classification, usage ledgers, forecasts and graphical profile quota meters exist. Profiles can select Estimate, CL100K, O200K, P50K or R50K for reviewed request forecasts. J `model/AiTokenizerType.java`. | Audit other consumers for exact missing forecast/usage paths. Complete native meter and real-provider accounting acceptance. |
| B8 | Acceptance + scope decision. Reviewed local/SFTP text attachments, saved masked snapshots, native flowcharts, direct Tavily and the five LM Studio MCP internet modes exist through reviewed loopback HTTP or HTTPS. Supported profiles can submit an exact reviewed webpage URL through Tavily Extract, Bright Data or SearXNG. Java migration offers supported integrations for explicit adoption. The imported Toolpack plugin requires exact tool names supplied during configuration. A standing Scheduler review can authorize a model-selected search and up to two follow-up lookups about a public topic at every firing. Guided iterative Swarm supports separately reviewed searches and opt-in page reads after command batches. J `model/AiInternetAccessMode.java`. | Verify the review, TLS and imported Toolpack workflows against installed LM Studio. Verify attachment identity, size and change, archived follow-up and actual configured MCP services. Review the data scope for automatic tool selection from later command output. |

Recent evidence includes
[LM Studio discovery](PORTING-PARITY.md#scheduler-journal-details-java-retention-and-ai-provider-discovery),
[local HNSW](PORTING-PARITY.md#persistent-local-hnsw-knowledge-search),
[Qdrant](PORTING-PARITY.md#optional-qdrant-knowledge-backend),
[reviewed Agent Run](PORTING-PARITY.md#reviewed-standalone-terminal-agent-run-requests),
[interactive Swarm comparison](PORTING-PARITY.md#reviewed-ai-comparison-of-completed-swarm-targets)
and [signed MLX acquisition](PORTING-PARITY.md#bash-declarations-signed-mlx-acquisition-journal-chats-and-attachment-quotas).

Automation closing summaries now support a separate reviewed model choice
from terminal recordings. Existing settings inherit the recording route.
Changing the automation route or the reviewed evidence scope revokes
affected queued approvals. Scheduler jobs and interactive Swarm can select
their own closing-summary profile. The run records the choice, and external
requests require the matching journal approval at the start of the run.
Policy-provisioned HTTPS profiles use exact named identities and bind the
installed definition through Agent, Swarm and Scheduler review and dispatch.
New Scheduler AI drafts offer the available global default for review, and
Swarm can refresh its provider choices. An independent HTTPS or CLI approval
can bind a Scheduler job or interactive Swarm to its selected provider,
redaction rules and journal evidence scope. Each eligible capture carries a
proof tied to its journal and run. Revocation invalidates outstanding proofs,
including when a Scheduler job is deleted. Existing global grants continue
to authorize routes they already cover.
Java Scheduler restore preserves journal options and matches the source
profile by exact Java identity and imported definition from the same backup.
The Scheduler can offer the corresponding native profile after AI Manager
review. The user selects it explicitly, and the journal still requires its
outbound approval. Missing or conflicting profiles remain unresolved.
Java Scheduler AI Agent and AI Swarm actions restore as inactive drafts with
their goal, profile source, targets, schedule, prerequisites and Swarm mode.
The native editor requires an explicit profile selection and validates the
action before conversion. Java command approvals are discarded. Reviewed
per-start Agent and read-only or iterative Swarm jobs support dependency and
cascade starts. The new workflow review binds the dependency settings.
Each firing still requires its own exact command approval for generated
SSH commands. Earlier approvals cover their original manual/calendar scope.
Live native provider acceptance remains open. Java recording and automation
journal profile assignments are restored as separate suggestions. The native
profiles match the imported ID and definition, and each role requires explicit
selection in Journal summary settings and the existing provider approval.
AI Manager can also adopt the imported regular assignment as the Session
Journal role for questions after the profile is reviewed and saved. Adoption
does not create a recording or Scheduler approval.
The Journal role for questions accepts saved server-selected HTTP loopback
profiles. The question retains the reviewed completion path and sends the
prepared messages without a model field. The local route applies to questions.
Automatic summaries and screenshot workflows still need their own eligible
profiles. Reviewed LM Studio-compatible loopback HTTPS profiles use the
existing HTTPS authority for questions and text summaries. The private TLS
fixture exercises exact reviewed requests, the evidence-free summary probe,
and revocation. Native desktop acceptance with a configured server remains
open.
Java profiles with an explicit model or LM Studio automatic selection and a
supported loopback endpoint restore as unreviewed drafts. They preserve the
OpenAI-compatible or native LM Studio transport and require endpoint review
before use. Manual includes additional localhost HTTP and loopback HTTPS
forms. Omitted selection mode follows Java's blank-model Auto rule.
Supported Java web modes appear as inactive profile suggestions. The AI
Manager requires explicit adoption after endpoint review. Verify migrated
choices against configured services on native desktops.
Native LM Studio and managed LM Studio routes read exact model metadata for
vision and reasoning. The profile editor offers the reported native reasoning
settings and the provider default. Journal screenshot analysis checks
automatic vision before preparing or sending an image. Verify the profile
editor, the loaded model switch and actual text and image inference against
configured LM Studio on native desktops. LM Studio Auto resolves the
only loaded chat model or the exact preferred model when several are loaded.
Reviewed requests validate the concrete selection again before sending.
The OpenAI-compatible LM Studio mode uses the same inventory with its own
chat transport. Java Auto imports preserve their optional preferences and
chat protocol for supported `localhost` and numeric loopback destinations
over HTTP and HTTPS. The resolver connects directly to loopback and preserves
the origin for certificate checks. HTTPS profiles use the existing reviewed
workflows. Explicitly configured native MCP uses the same loopback HTTPS
transport with a separate tool review. Native testing against installed
LM Studio remains open. Supported model-less DEFAULT profiles already
restore as server-selected chat drafts. AI Manager can adopt a reviewed
Java global DEFAULT assignment as the Terminal Chat default. The assignment
preselects the profile for request review. Standalone Agent Ask and Run
support explicitly selected profiles. The Java Text assignment can be adopted
for Terminal Chat, reviewed manual questions and journal note translation.
Saved Rust SSH and local shell profiles can select a server-selected chat
profile in Connection Manager. Terminal Chat and eligible standalone Agent
Ask and Run use that binding. Advisory Agent Planning accepts loopback and
trusted OpenAI-compatible HTTPS server-selected profiles. HTTPS requires
its own saved Planning opt-in. The masked request review displays the
endpoint and the server-selection mode before sending a request without a
model field. Verify the workflow with a configured provider and native UI.
Java connection-level AI assignments restore as inactive SSH and local-shell
suggestions. Connection Manager can adopt a reviewed profile with matching
backup provenance. Missing profiles retain the Java ID for manual mapping.
Reimport can add a missing hint to an unambiguous existing connection.
Existing native choices and explicit dismissals take priority.
The imported Default, Text, Coding, Agent, Security and Journal assignment
reviews are implemented. Remaining server-default restrictions are in the
generic Local and ReviewedHttps profile routes: interactive Swarm and
scheduled Agent/Swarm retain their existing compatible-model requirements.
Automatic text journal summaries can use server selection through a saved
HTTP loopback Journal role. The durable receipt binds the profile and exact
destination. Vision and embeddings also require
resolved model identity/capabilities. Audit each consumer separately and
record support or a justified restriction before changing these checks.
Endpoint paths outside the implemented validators also need a disposition.
Embedded Java profiles restore as inactive drafts with the source model ID.
The AI Manager maps each draft explicitly to a registered GGUF chat model or
to an MLX model on Apple Silicon. It checks the registration before enabling
the mapping and again when saving. Journal, Scheduler and Swarm use the
reviewed profile after explicit selection. Verify native MLX and GGUF
inference with a migrated profile. The AI Manager displays supported source
reasoning choices after MLX mapping and requires explicit selection. It keeps
other imported settings as provenance.
Swarm and Scheduler share the Terminal Chat review for direct Tavily and the
five LM Studio MCP search modes. A separate review includes the masked
excerpts in model requests. Standing Scheduler approvals bind the exact
excerpts for Agent, Swarm and optional comparison across firings. Recheck the
configured providers on native desktops. Java also retrieves fresh results
inside the model's tool loop at firing. Direct Tavily and the LM Studio
Tavily and Bright Data profiles support an exact reviewed page URL and a
separate masked excerpt review in the same surfaces. Page requests use
Tavily Extract or the single Bright Data remote MCP `scrape_as_markdown`
call with the submitted URL as its argument.
Standing Agent, iterative Swarm and read-only Swarm jobs can require a fresh
lookup at each start. Each run waits for approval of the exact masked query
or supported URL, then for approval of the returned masked excerpts.
The excerpts apply only to that run and its reviewed Swarm comparison.
Standing Agent and Swarm approvals can instead give one reviewed public
research topic to a planner at each firing. The selected model proposes the
query before any job output or evidence is available. The configured search
route supplies masked excerpts to that run and its reviewed comparison.
The grant binds the profile and redaction rules. A new standing review can
authorize up to two follow-up lookups. The planner receives the approved topic
and masked web excerpts from that run. Page retrieval requires a configured
reader and a source URL from supported results. The excerpts are bounded and
shared across reviewed model requests. Existing grants keep the single-search
scope. Native tests with configured providers remain open. Java's direct
Tavily integration can execute two tool rounds per completion with up to three
lookups in each round. Java can choose tools from a later diagnostic
completion that includes SSH probe details or command output. Guided read-only
and iterative Swarm jobs can review one post-probe search per target. The planner
receives the public topic, OS family and numeric kernel major/minor. Each target
keeps its own masked excerpts, while the run-level lookup and comparison retain
the original excerpts. A guided iterative Swarm can separately allow its
diagnostic model to propose one public search after a command batch. The
Scheduler reviews the exact query and the returned masked excerpts before
resuming that target and round. A separate standing opt-in lets that round
propose an exact page URL through a configured reader. The Scheduler strips
query parameters and fragments and reviews the exact URL and its masked
excerpts separately. Interactive Agent Ask and Run, including
Swarm member requests after a command batch, offer an exact query or page
review with a separate excerpt approval for the current model request. Native
acceptance with configured services remains open. Automatic follow-up selection
from arbitrary command output remains open. LM Studio controls its own tool calls.
J `core/OpenAiCompatibleAiService.java`, `core/TerminalAgentService.java`.
SearXNG profiles can configure a direct Streamable HTTP MCP endpoint for
`web_url_read`. Java's saved site URL describes the search service. Review the
separate MCP endpoint explicitly in Rust after migration. The published
SearXNG MCP 2.10.1 server passed authenticated search and page-read checks on
Windows ARM64 with a local backend. Provider verification (`20261114-searxng-published-provider-windows-arm64.txt`).
Full desktop acceptance with an operated SearXNG instance remains open.
Automation journals keep Internet access disabled.
Journal settings support per-direction line limits, a context-token budget,
context-only mode and explicit adoption of the values and chunking choice
from a Java backup. Summary passes can group adjacent complete commands and
condense or chunk oversized commands within the selected budget. Requests are
checked against the profile's tokenizer. Updated limits require fresh
automatic approval. Complete-output mode splits a retained block into
ordered requests when masking or serialization takes it over the exact
budget, preserving a single checkpoint. Verify native settings and configured
providers. Native CLI argument templates support model, reasoning and
prompt-file substitutions within individual arguments. Prompt content uses
stdin or private files. The exact built-in Java MiniMax preset restores with
the native stdin adapter after review of the local Node executable, MiniMax
package, login configuration and region. Verify a live MiniMax invocation.
Custom templates with inline prompt content require editing during migration.

Ask the manual uses the configured Text and translation role or default,
including a reviewed CLI profile, with the same masked effective prompt in
the review and the worker. Journal note translation, screenshot descriptions,
the journal topic export filter, ASCII Art and skill shortening apply the
selected model-family prompt preset. Note translation prefers the local
Text and translation role or default and retains the previous local Journal
configuration for profiles without either assignment. Outbound journal
note translation uses a separate masked review for saved HTTPS and CLI
profiles. Native desktop and configured-provider acceptance remain open.

## Editor, snippets and diagrams

The shared renderer supports seven diagram families, including one level of
groups in Mermaid architecture diagrams.
[Mermaid architecture results](#mermaid-architecture-groups-in-chat)

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| S1 | Implementation, acceptance and reduced-editor scope. Rust, Python, shell, Markdown, AsciiDoc, Dockerfile, SQL, Perl, Ruby, Lua, PowerShell, Java, Groovy, JavaScript and TypeScript structure scanners exist. Python recognizes `with … as`, `except … as`, unpacking and initial augmented assignments and classifies `dict()` and `tuple()` bindings. Lua syntax and completion, LuaJIT detection, and reviewed native format and syntax actions are implemented. [Native outline jumps](#native-outline-jumps-after-edits) cover edited Python, TypeScript, Rust, Dockerfile and SQL on Apple Silicon, Windows ARM64 and Fedora ARM64 under X11 and native Wayland. | The adjustable library/editor divider remembers its preferred ratio across resizes and restarts. Apple Silicon, Fedora X11 and native Wayland, and Windows ARM64 verified the compact clamp and wide restoration after restart. The corrected compact library passed native row selection and scrolling to a lower action on all three platforms. [Native divider](#native-snippet-manager-divider) The multi-language completion list and opt-in inline AI suggestions are implemented. Review remaining language-specific completion cases and verify preview, acceptance and dismissal in the native editor. Extend these checks to the remaining outline language fixtures and repeat them on the candidate. Verify editor tool review, cancellation and SFTP save, and discovery and launch from Finder or Dock. The [Step 5 product audit](PORTING-PARITY.md#local-terminal-isolation-and-bounded-parity-audits) records the reference structure cases. |
| S2 | Implementation and acceptance. Explicit reviewed completion, improvement, correction, translation, descriptions, selectable snippet alternatives and security actions exist, including description-only Apply/Undo, compact and embedded commands, and reviewed HTTPS and CLI assistance. Standalone Security Check offers per-finding selection and optional migration. Unsupported or unavailable local source tools can open reviewed AI formatting or an advisory syntax review. | Complete the remaining assistant controls and completion behavior described below. Verify configured providers and native selection boundaries, changed source, alternative choice and preview, discard/undo, original-profile reruns and explicit clipboard review on each desktop. |
| S3 | Implementation and acceptance. Hardening, validation, script headers, optional language migration, optional modularization, durable selective publication/recovery and workflow diagrams exist. Manual split planning and per-module generation use reviewed HTTPS or CLI alongside local and managed profiles. Outbound reviews bind the saved source, profile, credential context and current job, and are renewed after restart. Single-snippet and folder analyses accept saved CLI profiles. After a saved HTTPS or CLI analysis, the opt-in follow-up opens a separate split preview for that exact report and profile. | Verify actual configured providers, native optional-chain/option-only flow, language eligibility, migration before selected changes, collisions, cancellation, selected-file publication and restart recovery. |
| S4 | Resolved. Pinned Java project/folder Apply uses task-local preview state and saves accepted files without durable project Apply/POST records. | No new durable folder Apply/POST implementation is required for confirmed parity. Existing single-snippet durable recovery/POST and S3 modularization remain in scope. |
| S5 | Acceptance + bounded audit. Native per-snippet diagram persistence, selection/revision binding, stale previews, source jumps, regeneration/deletion, structured interchange and backup exist. Private Java JAXB `<snippets>` library migration retains diagram ownership, source digest, selection bounds and stale references. | Verify private-library migration on native desktops and review unsupported diagram formats against concrete examples. Java standalone snippet exports omit diagrams. Native focus/navigation/restart/whole-scene export remains acceptance. |

Evidence includes
[snippet HTTPS assistance](PORTING-PARITY.md#correcting-snippet-descriptions-and-reviewed-https-assistance),
[workflow publication](PORTING-PARITY.md#workflow-settings-flowcharts-and-snippet-publication),
[saved diagram navigation](PORTING-PARITY.md#folder-retry-and-saved-diagram-source-navigation)
and [Python bindings](PORTING-PARITY.md#model-policy-enforcement-and-python-structure-bindings).
The native Diagram window exports SVG and PNG for all seven supported families.
Snippet analysis reports embed diagrams in PDF. The remaining interaction and
export matrix belongs to V5.

#### Native Snippet Manager divider

On Apple Silicon a pointer drag widened the library at 1,280 × 852 pixels.
The visible library row ended at x=652 after the drag, up from x=360. At
620 × 500 the layout kept the snippet editor and its bottom actions visible
while the library row ended at x=259. The preference remained 51.4 percent
of the available pane width. Restoring the wide window reproduced x=652.
After quitting at the compact size and restarting in the same private profile,
the wide layout again reproduced x=652. The focused divider regression passed.
[Compact layout](target/verification/20261130-native-snippet-library-divider/compact.png) · [Wide after restart](target/verification/20261130-native-snippet-library-divider/restarted-wide.png) · [Measurements](target/verification/20261130-native-snippet-library-divider/verified-results.json) · [Regression](target/verification/20261130-native-snippet-library-divider/macos-focused.log)

The December 4 local packages also verified divider persistence on
Fedora ARM64 under X11 and native Wayland and on Windows ARM64 under
a standard account at 125% display scaling. Each run dragged the
divider in a 1,120 × 700 logical-pixel client, narrowed it to 620 × 500,
and reopened at the saved compact size. Widening restored the saved
50.0% ratio. The preview kept its Save action visible and the snippet
library bytes stayed unchanged.

At 620 × 500 the wrapped library actions left almost no height below
the table header on all three VM desktop configurations. The local
change makes the library actions scroll at this size and reserves room
for the rows. All 34 focused Snippet Manager tests passed on Apple
Silicon, including the expanded layout regression. The corrected
native applications opened the second snippet and reached Move to
folder by scrolling at 620 × 500. The Mac opened and canceled the
move page. The Fedora and Windows runs also verified divider and
compact size persistence across restart. The library bytes stayed
unchanged. Repeat on the fixed release candidate.
[Native divider measurements and compact layout](PORTING-PARITY.md#december-4-snippet-library-divider-on-fedora-and-windows-arm64) · [Native corrected layout](PORTING-PARITY.md#december-4-corrected-compact-snippet-library-on-arm64) · [Local correction](src/snippet_window.rs)

#### Native outline jumps after edits

The hosted Editor opened the same private UTF-8 Python file with CRLF on
Apple Silicon and Windows ARM64. The inserted first line made the outline
stale. Refresh moved each entry one line down. Clicking the outline selected
the Unicode class name on line 2, the second method named `run` on line 8,
the second binding named `wert` on line 9, and the second placeholder on
line 10. Both placeholders on that line follow a multibyte character.
Typing after each jump replaced the exact selection without another
document click. The original file stayed byte-identical until explicit
Save. Both desktops then wrote the same expected bytes with CRLF and
preserved the other occurrences.
[Apple Silicon result](target/verification/20261130-editor-source-jumps/macos-matching-replacements.json) · [Windows ARM64 result](target/verification/20261130-editor-source-jumps/windows/verified-native.json) · [Stale outline](target/verification/20261130-editor-source-jumps/windows/desktop-3.png) · [Second placeholder selection](target/verification/20261130-editor-source-jumps/macos-second-placeholder-selection.png)

Apple Silicon also inserted a top-level function named `run` in the draft.
Refresh showed it separately from the existing method of the same name.
The new function's source selection accepted an edit and Save wrote the
expected bytes while preserving the method. Apple Silicon used the native
development build. Windows used the verified November 30 ARM64 portable
package from the layout and focus repeat.
[Top-level function selection](target/verification/20261130-editor-source-jumps/macos-top-level-function-selection.png) · [Final macOS record](target/verification/20261130-editor-source-jumps/verified-macos.json) · [Windows cleanup](target/verification/20261130-editor-source-jumps/windows/cleanup.json)

Apple Silicon also repeated the insert, refresh, jump and edit sequence in
TypeScript and Rust hosted tabs. The TypeScript jumps selected a Unicode
class, a top-level function, the second declaration of a repeated variable,
and the second placeholder on the same line. Rust selected a Unicode struct,
a public function, a variable and the second placeholder. Both files kept
LF. Explicit Save wrote exactly the intended edits and preserved the
untargeted declarations and placeholders.
[TypeScript result](target/verification/20261130-editor-source-jumps/additional-languages/verified-typescript.json) · [Rust result](target/verification/20261130-editor-source-jumps/additional-languages/verified-rust.json)

Fedora ARM64 repeated the Python workflow in the detached editor on X11
and native Wayland, and in a hosted Editor tab on native Wayland. In all
three runs, Refresh after an inserted line moved the class, second method,
second binding and second placeholder to their new source positions.
Typing directly after each jump replaced the selected name. All three
files retained their original bytes until Save and then matched the same
expected UTF-8 bytes with CRLF. This batch reused the checked Fedora ARM64
portable package at `1602474bb8e9`.
[Fedora desktop and byte verification](PORTING-PARITY.md#december-3-fedora-editor-outline-jumps-on-x11-and-wayland)

The December 4 batch also verified the TypeScript and Rust cases in
hosted Editor tabs on Fedora ARM64 under X11 and native Wayland and
on Windows ARM64 under a standard account. Each desktop completed
four refreshed jumps per language. The second placeholder on each
target line followed a multibyte character and the first placeholder
was preserved. The files stayed byte-identical until explicit Save.
All three desktops then wrote the same expected UTF-8 bytes with LF
line endings. The batch reused the two integrated local packages.
[Native TypeScript and Rust results](PORTING-PARITY.md#december-4-typescript-and-rust-editor-outline-on-fedora-and-windows-arm64)

Apple Silicon, Fedora ARM64 on X11 and native Wayland, and Windows ARM64
also verified Dockerfile and SQL. After inserting a first line, Refresh
offered the moved Dockerfile stage, exported variable and placeholder, plus the
two SQL tables and a `DECLARE` variable. The jumps selected the intended
spans. Both saved files matched byte for byte across the four desktop
configurations, including the SQL comment's UTF-8 text. All four native
applications quit normally. Repeat the six jumps on the frozen candidate.
[Dockerfile and SQL results](PORTING-PARITY.md#december-4-dockerfile-and-sql-editor-outline-on-arm64)

Apple Silicon passed 101 Editor tests and 10 hosted file tests. Five opt-in
Editor cases were ignored. The verification build used the unchanged
application source from the previous native development check.
[Editor tests](target/verification/20261130-editor-source-jumps/macos-editor-tests.log) · [Hosted file tests](target/verification/20261130-editor-source-jumps/macos-hosted-editor-tests.log) · [Native build source](target/verification/20261130-editor-source-jumps/native-build-source.json)

#### Editor and snippet assistance

For S2, the tagged snippet editor offers optional AI formatting when the
formatter is unavailable or cannot meet a requested line width. It also
offers an AI syntax check for unsupported lint languages. Rust exposes
built-in and installed tools and the two reviewed AI fallback actions.
Verify that formatting preserves the selected range and that syntax review
leaves the draft unchanged on each native desktop.
The native snippet editor offers local completions with Ctrl+Space or
Cmd+Space and with a configurable shortcut. macOS also supports Cmd+I and
Option+Escape. The default Shift+Tab opens the list at the end of a
nonblank line. Snippet Editor settings can record
and reset the shortcut. Java's saved chord fills an unset native preference
and its primary modifier follows the destination platform. The list uses
the detected language at the caret, prioritizes structured bindings over
common identifiers, and offers common Bash, Perl, Python, PowerShell and
Ruby idioms. Lua retains its existing standard library candidates. The
native list filters while the user edits the same token. Enter or Tab
accepts the selected match. Idiom insertion selects the first template
field. Tab and Shift+Tab move between fields, and Tab leaves the template
after the last field. The completion list can request up to five model
candidates through the existing reviewed AI profile workflow. It sends a
bounded code window and known symbols, and adds matching distinct results
after the local entries. Each request opens the standard review by default.
The review can also approve automatic requests when the list opens during
the current Snippet Manager session. The approval covers the reviewed
provider, model, and instructions, and can be revoked from the list.
Inline AI suggestions can be enabled separately by reviewing a request
from the end of an editable line. After a 900 ms typing pause, the editor
can display a continuation at the caret. Tab accepts it, Escape dismisses
it, and Alt plus the physical bracket keys cycles alternatives. Multiline
previews show the continuation's lines in the editor viewport and move
the following source rows and line numbers down until the preview closes.
The same list includes native language suggestions for JavaScript,
TypeScript, JSON, CSS, and HTML. It uses common script globals and
keywords, recognized receivers and simple local declarations, JSON keys
and literals, CSS properties and values, and HTML tags and attributes.
TypeScript suggestions follow explicitly annotated local variables
through object types, interfaces, aliases, and nested member access,
including optional chaining. The same lookup applies to annotated named
parameters in function blocks and in both block- and expression-bodied
arrows. Explicit class types and local constructor calls expose public
instance members, including typed fields and getters. Completion follows
local class inheritance and uses the nearest override. Public constructor
parameter properties are available as instance members and through
inheritance. Explicit generic arguments and declared defaults propagate
through local aliases, interfaces, classes and base classes. Annotated
destructuring in local declarations and function parameters follows
object properties and array or tuple positions, including nested and
renamed bindings. Unescaped string-literal keys in computed bindings,
structural object rest, and array and tuple rest retain their types.
Member lookup follows literal string keys, decimal indices and optional
bracket access. Tuple lookup expands local generic fixed spreads and
resolves trailing array spreads through indexed access and destructuring.
Local unions suggest members shared by their resolved alternatives.
Intersections combine members across their constituent types. Nested
access follows both rules through generic aliases and parenthesized
combinations.
Imported types, runtime-computed and escaped keys, object rest on class instances,
positions whose type depends on a variable-length spread before a suffix,
inferred generic arguments and narrowing nullable or discriminated unions
remain open. Finite mapped types support local literal keys, structural
`keyof` domains, shared value types and homomorphic `T[K]` mappings.
Local completions also resolve `Pick`, `Omit`, `Record`, `Partial`,
`Required` and `Readonly`. Open string and number index signatures,
`Record<string, V>`, `Record<number, V>` and open mapped declarations
resolve the value type for known string and numeric keys. The editor
normalizes signed decimal and exponent literals and binary, octal and
hexadecimal integers within the safe integer range. Declared properties
retain their own types.
Open dictionaries list only declared member names. The editor follows
the exact decimal key produced by `.toString()` on a BigInt literal or its
local constant alias. Direct BigInt subscripts are rejected by TypeScript
with TS2538. For finite mapped declarations, `as` accepts the original
key, `never`, a fixed string or a template with one direct interpolation
of `K` or `K & (string | number)`.
Renamed properties retain the source types. If several source properties
share a replacement name, completion shows the members common to their
value types. Remapped keys also work with structural `keyof`, the supported
utility types and object destructuring. Multiple interpolations, intrinsic
string transformations, general key domains, key-dependent values and
conditional types remain open.
Bracket access also follows visible local constants and constant aliases
initialized from a supported string or numeric literal. Mutable
variables, function parameters and unresolved definitions block fallback
to an outer key of the same name. Constant expressions in declaration
patterns and general runtime key inference remain open.
JSON snippets can load a local schema and save its snapshot in the
native snippet library. Reopening the snippet uses that saved snapshot.
The schema file can be reloaded to update the snapshot. The
same list uses nested properties, array items, enumerations, constants,
defaults, examples, composition branches, and references within the
loaded schema document. The native JSON syntax tool reports parse errors
with line and column and reports mismatches against an attached schema
with instance paths. It applies the loaded schema offline. Diagnostics
with source locations underline the relevant token and can reveal it from
the report. Editing the source or replacing its schema clears stale
results. When loading a schema, an explicit option includes referenced
documents from the selected schema folder and its subfolders. The native
library keeps the loaded resources with the root schema. Completion and
validation use the saved resources offline. Remote schema retrieval and
broader schema associations remain open. Java-compatible
snippet interchange continues to use its existing
fields. Verify these controls,
rendering with long lines, and configured AI providers on native
desktops. CSS suggestions include compact offline MDN data for property
names, explicit value keywords, at-rules, pseudo-classes, pseudo-elements,
and rule-specific descriptors. Completion follows nested style and group
rules, keeps comment and string delimiters out of structural analysis,
and distinguishes custom property names from fallback values in var().
HTML supplements its common entries with
elements, global and element-specific attributes, and explicitly listed
values from the WHATWG index. Its HTML tag completion resumes after the
matching end tag of raw-text and escapable raw-text elements. The catalog
also offers concrete WAI-ARIA 1.2 roles, current state and property names,
and their listed keyword values. Embedded SVG and MathML use their own
element and attribute catalogs and selected keyword values. Completion
resumes the surrounding vocabulary after a closing tag and uses HTML
inside recognized integration points. Common optional HTML end tags
and foreign-content breakout tags update the completion stack. It also
distinguishes HTML void elements from foreign self-closing elements.
Broader attribute-value coverage, host-element and role-specific ARIA
rules, full adoption-agency and table foster-parenting behavior, and
more complete CSS value and selector context remain open.
[MDN CSS data](https://github.com/mdn/data/tree/7d81f7981cc1c7074b887bb2d16aab66b493dc13/css)
[CSS Nesting](https://www.w3.org/TR/css-nesting-1/)
[WHATWG HTML index](https://html.spec.whatwg.org/review-drafts/2026-07/#index)
[WAI-ARIA 1.2](https://www.w3.org/TR/2023/REC-wai-aria-1.2-20230606/)
[SVG 2 element index](https://www.w3.org/TR/2026/CR-SVG2-20261006/eltindex.html)
[MathML Core](https://www.w3.org/TR/2025/CR-mathml-core-20250624/)
[HTML parser](https://html.spec.whatwg.org/multipage/parsing.html)
[JSON Schema core](https://json-schema.org/draft/2020-12/json-schema-core)
[Java editor](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SnippetEditDialog.java) · [Java completion behavior](https://github.com/chardonnay/korTTY/blob/v2.26.0/app-docs/site/docs/en/features/snippets.md#ai-code-completions)

### Mermaid architecture groups in Chat

On November 30 an Apple Silicon application test used the Java v2.26.0
fixture that declares an API group and places a Database service inside it.
The Rust Chat detected the fenced Mermaid block and rendered a raster
preview from the native scene. The Open diagram action opened the original
Mermaid in the Diagram window. The normal SVG export retained both labels,
and the exported group rectangle enclosed the Database node.
[Tagged Java fixture](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/test/java/de/kortty/core/MermaidRenderServiceSmoke.java#L237-L254) · [Chat and SVG export tests](target/verification/20261130-mermaid-architecture-groups/chat-export-tests.log)

The native parser accepts a single level of groups, with service and junction
membership resolved by ID. It continues to apply the diagram and Chat
preview limits. Frames separate grouped and ungrouped nodes in both layout
directions. Group captions and nodes have source line targets. The Mac
passed 37 diagram tests and 27 focused Chat and Diagram window tests, plus
formatting and strict Clippy for both packages.
[Diagram tests](target/verification/20261130-mermaid-architecture-groups/diagram-tests.log) · [Clippy](target/verification/20261130-mermaid-architecture-groups/clippy.log)

### Native diagram zoom, source links and full-scene exports

On Apple Silicon, the Diagram window rendered flowchart, sequence, state,
class, entity relationship, mindmap and architecture fixtures. SVG and PNG
were byte-identical at Fit and after zoom for every family. The SVG viewBox
and decoded PNG dimensions agreed. The long flowchart also produced the same
298 × 2,498 exports after scrolling to its last node at 41 percent. Clicking
that node moved the source caret to line 17. Sequence messages and the tested
state, class and entity nodes also selected their source after zoom.
[Export dimensions and checksums](target/verification/20261130-diagram-native-zoom/verified-native-exports.json) · [Panned flowchart](target/verification/20261130-diagram-native-zoom/flow-zoom-scrolled.png) · [Flowchart source selection](target/verification/20261130-diagram-native-zoom/flow-source-jump.png)

The mindmap parser now records the source lines of nodes and of their
indentation-derived links. The patched build selected the mindmap root
and architecture group caption after zoom in both directions. The horizontal
flowchart also selected its source after zoom. The mindmap range fix
preserved both export hashes. The initial horizontal pointer test shared
screen space with floating windows. A trace showed pointer motion without
the corresponding press. Moving and raising the fixture window cleared the
intersection. The regular development build then repeated all three
horizontal clicks successfully.
[Mindmap source selection](target/verification/20261130-diagram-native-zoom/final/mindmap-source-jump.png) · [Architecture group source selection](target/verification/20261130-diagram-native-zoom/final/architecture-source-jump.png) · [Horizontal navigation record](target/verification/20261130-diagram-native-zoom/final/verified-horizontal-navigation.json) · [Window overlap check](target/verification/20261130-diagram-native-zoom/trace/overlap-before.log)

The renderer passed 37 tests after the mindmap correction. The preceding
application build passed 20 Diagram window and report tests, including
the combined PDF fixture with wide and tall diagrams.
[Renderer regressions](target/verification/20261130-diagram-native-zoom/renderer-patched-tests.log) · [Diagram window and report tests](target/verification/20261130-diagram-native-zoom/app-tests.log) · [Strict Clippy](target/verification/20261130-diagram-native-zoom/patched-clippy.log)

The December 4 follow-up reused the integrated Fedora and Windows ARM64
release applications. All 17 Diagram window and renderer source files
matched the package manifest. Fedora X11, Fedora native Wayland and a
standard Windows session rendered the long flowchart at 21 percent Fit,
zoomed to 52 percent, and scrolled to its last node. SVG and PNG were
byte-identical to their respective Fit exports, with matching 298 × 2,498
dimensions. Clicking the last node placed the caret at the start of line
17. Carry the Diagram evidence into the regression batch for the frozen
release candidate.
[Fedora X11 source jump](target/verification/diagram-native-arm64-20261204/fedora/x11/flowchart-source-jump.png) · [Fedora Wayland source jump](target/verification/diagram-native-arm64-20261204/fedora-wayland-flow/wayland/flowchart-source-jump.png) · [Windows source jump](target/verification/diagram-native-arm64-20261204/windows/flowchart-source-jump.png)

Fedora X11, native Wayland and Windows ARM64 also verified the sequence,
state, class, entity relationship, mindmap and architecture fixtures.
Each used a native click after zoom and confirmed the selected line by
typing in the focused source editor. The full SVG and PNG exports matched
their Fit counterparts byte for byte. The X11 sequence and architecture
source lines were verified visually because the editor wrapped the text
used by the optical check.
[All native family results](PORTING-PARITY.md#december-4-native-mermaid-zoom-and-exports-on-fedora-and-windows-arm64)

### Native combined analysis PDF export

On Apple Silicon, the Snippet Manager exported two saved analyses from the
All snippets context menu. It reported the third snippet as skipped because
it had no saved analysis. Both PDFs list the skipped snippet and have working
internal destinations for the two contents entries and matching bookmarks.
[Export receipt](target/verification/20261130-native-combined-report-pdf/export-default.png) · [Contents page](target/verification/20261130-native-combined-report-pdf/report-contents.png)

The wide flowchart preserved all four nodes and three branches on one A4
landscape page. The following page returned to portrait. The tall flowchart
preserved all twelve nodes across three portrait pages, with connectors
continuing across the page breaks. Both exports embed the same four diagram
images. Rendered page checks covered node labels, margins and page numbers.
[Wide diagram](target/verification/20261130-native-combined-report-pdf/wide-diagram.png) · [Tall diagram start](target/verification/20261130-native-combined-report-pdf/tall-diagram-1.png) · [Continuation](target/verification/20261130-native-combined-report-pdf/tall-diagram-2.png) · [Final nodes](target/verification/20261130-native-combined-report-pdf/tall-diagram-3.png)

The default export contains finding excerpts and spans nine pages. Enabling
Include full script adds both complete 19-line saved sources in order. The
second source continues onto the eleventh page. The batch option resets when
the form is reopened. An attempted repeat to the same destination was refused,
and the existing PDF kept its SHA-256. The test used a private fixture profile,
which was removed along with its report files after the application exited.
[Source continuation](target/verification/20261130-native-combined-report-pdf/source-end.png) · [Destination refusal](target/verification/20261130-native-combined-report-pdf/export-existing-file.png) · [Verification record](target/verification/20261130-native-combined-report-pdf/verified-results.json)

The 24 focused report and export-controller tests passed on the same worktree.
[Report tests](target/verification/20261130-native-combined-report-pdf/macos-report-tests.log)

#### Native destination selection and restart

The Snippet Manager now opens an owner-bound system Save dialog for a
report destination. The selection stages the filename. A successful export
remembers its directory in the local profile for the next export, including
after restart. Java backup migration treats the remembered directory as
a device-local choice.

The first Apple Silicon desktop run verified Cancel, staging before Export,
initial publication and the remembered directory after a full restart.
The second chooser returned a `/tmp` alias for the existing `/private/tmp`
directory. The picker now resolves the chosen directory when direct opening
fails. The corrected Apple Silicon run passed both exports, reopened the
chooser in the remembered directory after restart, and preserved the
existing file on a repeated export. The PDFs passed orientation, diagram,
contents-link, bookmark and source-inclusion checks. Fedora ARM64 verified
the same desktop flow and PDF structure in a detached X11 window and a
hosted Wayland tab with the same build. The Windows ARM64 desktop run at
`de4f798ac07f` used a standard account and a private fixture with protected
owner-only analysis histories. The detached Snippet Manager verified
system Save dialog cancellation, selection without publication, both PDF
variants, destination retention after restart, and existing-file protection.
The saved PDFs passed the same contents, bookmark, orientation, diagram
and source-inclusion checks.
[Windows desktop result](target/verification/desktop-acceptance-de4f798ac07f/windows-pdf/result.json) · [Windows PDF checks](target/verification/desktop-acceptance-de4f798ac07f/windows-pdf/pdf-checks.json)
[Desktop verification](PORTING-PARITY.md#december-3-native-snippet-report-destination) · [Apple Silicon PDFs](target/verification/snippet-report-native-export/pdf-checks.json) · [Fedora X11 PDFs](target/verification/snippet-report-native-export/fedora-x11/pdf-checks.json) · [Fedora Wayland PDFs](target/verification/snippet-report-native-export/fedora-wayland/pdf-checks.json)

Java also remembers the selected model profile when starting a new analysis
with an explicit profile. The chooser uses that profile as its initial
selection if the profile remains available. Rust now stores the selected
profile reference when a new analysis starts from the chooser and uses the
saved reference for future analyses. The active page selection and existing
report provenance take precedence. An unavailable remembered choice falls
back to the configured role and the normal eligibility rules. Apple Silicon
passed the preference round-trip and missing-profile regression and the
saved-policy-reference regression. The Apple Silicon desktop verified the
reviewed request, remembered selection after restart, an unstarted change
and fallback after removing the remembered profile. Fedora ARM64 verified
the same flow under X11 and Wayland. All three native ARM64 builds and
strict application Clippy passed on the same source snapshot. Complete
the Windows ARM64 restart and fallback checks. Windows has already
verified the reviewed request and the first analysis with its saved
profile provenance. Java backup migration now reads
`snippetAnalysisLastProfileId` as an inactive suggestion in AI Manager. The
operator reviews the matching imported profile, adopts it as a fallback and
saves AI Manager. The chooser uses the adopted fallback when it has no
eligible remembered native selection. Existing report provenance and active
page selections retain priority. Five focused Apple Silicon tests and
strict application Clippy passed. The Apple Silicon and Fedora X11 desktops
restored the AES-256 archive produced by Java v2.26.0 and saved the reviewed
fallback through AI Manager. Complete the chooser check after restart and
the remaining native desktop checks.
[Rust selection](src/workspace/snippet_access/analysis.rs#L836) · [Apple Silicon tests](target/verification/snippet-analysis-profile/macos-tests.log) · [Native verification](PORTING-PARITY.md#december-3-remembered-snippet-analysis-profile)
[Java restore coverage](PORTING-PARITY.md#december-3-java-snippet-analysis-profile-migration)

## Session journals

Scheduler virtual-terminal screenshots are saved in the automation journal
after masking terminal text. Eligible closing passes can describe the original
saved frames with an approved local vision profile. Verify the workflow in the
native Scheduler and journal windows with a configured local vision model.
See [Scheduler screenshots and local vision](PORTING-PARITY.md#scheduler-screenshots-and-local-vision).

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| J1 | Acceptance. Per-connection automatic capture, [opt-in typed input](PORTING-PARITY.md#november-24-session-journal-typed-input), XML settings, raw evidence, screenshots, redaction and retention exist. Native PTY coverage exercises the input switch and prompt and command boundaries. Store coverage verifies omitted and explicit XML values and duplicate persistence. Managed policy can require automatic capture and lock manual stop. SSH journals span reconnects in the same tab. Automatic local-shell and SSH journals show effective isolation, and SSH reconnects record the replacement stream's status. [Serial journals](PORTING-PARITY.md#november-24-serial-session-journals) continue when the same device reconnects. [Parsed journal output](PORTING-PARITY.md#november-24-journals-for-petscii-wyse-televideo-and-hp) covers all byte-stream emulations, including PETSCII, Wyse, TeleVideo and HP. [Managed rotation](PORTING-PARITY.md#november-24-managed-journal-rotation-range) supports the Java part-count range through the editor, interchange and capture pipeline. [Windows ARM64 desktop](PORTING-PARITY.md#november-24-ssh-journal-editor-desktop-comparison) verified the managed value and locked switch after restarting the application. | Verify the serial desktop flow and run hardware acceptance when an approved device is available. Repeat the editor checks on macOS and Linux, and verify input capture and journal contents through the desktop UI after restarting the application. Repeat SSH reconnects from the desktop and across the remaining native platforms. Preserve screenshot consent and the native typed-input privacy default. |
| J2 | Acceptance. Local/managed periodic and closing summaries, durable catch-up, re-evaluation, backfill and screenshot re-description exist. Command cards, help and failed-start filtering, the reviewed long-output mode, classified command counts in journal metadata, startup finalization of abandoned native interactive journals, reopenable progress details, and row/group status badges are implemented. F1 binds the HTTPS credential at preflight, streaming and retry. Reviewed HTTPS and CLI approvals bind the profile revision, journal root, source identity, redaction rules and output mode. OpenAI-compatible HTTPS summaries support server-selected models through the same approval checks. Live, entry and screenshot note editors offer separate reviewed HTTPS and CLI translation. The native journal viewer and compatible browsers for HTML bundles have a 40-pixel scrollbar thumb minimum. R `src/session_journal/summary_job.rs`, `src/workspace/journal_access/summaries.rs`. | Verify native close and count recovery, scheduling, cancellation, restart, pending deletion and configured HTTPS and CLI providers. Verify local vision, per-connection overrides, desktop progress lifecycle and native scrollbar dragging. |
| J3 | Acceptance. Reviewed local, HTTPS and CLI Q&A, lexical cross-journal search, reciprocal-rank fusion and exact capture/entry/chat citations exist. Saved HTTP loopback and reviewed OpenAI-compatible HTTPS profiles, including eligible loopback HTTPS, can use server-selected models for Q&A. F1 passes the reviewed HTTPS credential through question dispatch. Each question requires approval of the exact masked evidence and destination. The viewer and manager preselect an eligible saved HTTPS Journal role. Without a dedicated role, the global HTTPS default is used when no configured local answer takes precedence. Recording and Scheduler retain their separate summary approvals. Separately reviewed local semantic ranking reuses a private per-journal vector for the exact document, masked card and model. Stale and unavailable cache entries use fresh reviewed embeddings or lexical fallback. | Verify native citation routing, stale-source/policy rejection, recorded chats and configured providers. The CLI route uses one approved invocation and validates exact quotations from the reviewed evidence. The semantic scope follows the reviewed candidate shortlist. J `core/SessionJournalAskService.java`, `core/SessionJournalSemanticIndex.java`, R `src/session_journal/question/rank.rs`. |

See [HTTPS journal answers](PORTING-PARITY.md#reviewed-https-journal-answers-and-retained-scheduler-totals)
and [journal search and recovery](PORTING-PARITY.md#source-selection-managed-recovery-local-file-ownership-journal-search-and-mlx-removal).
The latter evidence distinguishes journal ranking from persistent knowledge-store indexing.

The shared summary parser checks paths, URLs and quoted commands against the
masked model input before publication. Raw evidence remains available when a
summary is unverifiable. Local closing summaries also use user notes and saved
screenshot descriptions. The approved HTTPS and CLI routes use masked terminal
evidence and summary cards. Summary generation, re-evaluation and resume use
the saved journal language. Reviewed HTTPS and CLI requests receive a
supported language code. Verify the closing workflows on native desktops.
The separate closing-title request uses the saved language and preserves an
existing custom title. Reviewed external profiles need consent for that
additional request. The wrap-up is durable before naming and can be read
while a title attempt is pending. Verify native title and managed rename
behavior with configured local, HTTPS and CLI profiles. Recognized masked
prompt evidence appears on native command cards and in the closing summary.
The startup connection test uses the effective approved journal profile.
Manual capture offers retry, recording without AI and cancellation.
Automatic recording begins immediately and offers retry, recording without
AI and ending the capture if the background check fails. Automation journals
keep the raw capture and record a failed check on their timeline. Recent
successes are reused for the same effective route and approval. Verify
desktop controls and configured local, HTTPS and CLI profiles natively.
Journal progress includes model work after the last command card, including
closing summaries, titles and approved image descriptions. It weights
command work by retained evidence size, plans subsequent journals in the
selected batch and reuses observed throughput for the same resolved model
profile within the application session. Native long-output processing measures
all model calls in a logical command together. Verify the progress surfaces
with the configured providers on native desktops and check accuracy when a
long command is split further according to the preceding response and token
budget.
See [scheduled AI Memory and journal fact checks](PORTING-PARITY.md#scheduled-ai-memory-and-journal-fact-checks).

## SSH, SFTP and serial

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| T1 | Acceptance. Hosted/detached workbench, parallel lanes, idle protection and transfer limits exist. Attached sessions use at most two transfer lanes. A managed cap of one locks the SFTP parallel preference and preserves the personal value. J `ui/SettingsDialog.java`, R `src/sftp_window/parallel.rs`. | Verify native large and colliding transfers, cap changes while lanes drain, idle settings, and hosted/detached behavior. |
| T2 | Implementation + acceptance. Durable single-file downloads/new uploads, reviewed replacement-upload resume, folder child retry and recovery exist. Settings and Java SFTP preference interchange include `sftpResumePartialTransfers` (default on) and dependent `sftpKeepPartialOnCancel` (default off). Turning resume off releases retained offers and history pins and changes waiting retries to fresh copies. The Local and Server panes offer reviewed cleanup of regular part files with active-stage protection. [SFTP cleanup parity](PORTING-PARITY.md#november-20-sftp-transfer-part-cleanup) | Verify the cleanup controls in native desktops and protected server cleanup on configured routes. Verify live Java preference exchange, native Linux/macOS interruption and restart, real parallel-lane retries and remote cancellation cleanup after a lost connection. Remote stage removal requires verification of the authenticated route and stage ownership. |
| T3 | Implementation + acceptance. Browser child-queue folder merge, selective retry, regular-file source links, changed-file batches, destination-only removal and same-server copy exist. Ordinary browser/Scheduler download inheritance and P1's transfer-policy separation are implemented. One-use Windows and Unix Scheduler downloads and ordinary login-owned private remote replacement uploads have reviewed publication, recovery and content-bound approval. Ordinary recurring Calendar and Chain SFTP replacement is implemented in both directions. Protected single-file replacement supports one-use and recurring approval; protected folder transfers support one-use and bounded recurring approval for existing or initially vacant receivers. | Verify extension absence without client-payload fallback, collisions, foreign-owner writes and changed destinations. Verify recurring first publication into vacant protected receivers through the installed helper and configured native routes; retain and verify the implemented file and existing-folder approvals. Ordinary recurring Calendar and Chain replacement already passed pinned OpenSSH fixtures; verify native approval and reapproval. Identify reference-required destinations outside the supported ownership, mode and extended-ACL boundaries and implement their metadata and recovery contract. |
| T4 | Implementation + acceptance. Native text and external file editing, browser **Open image**, Linux guarded elevated text writeback, and reviewed AI comparison with editable presets, three selectable draft comparison pairs and local/unsaved snippet drafts exist. A review can publish a new draft file to a chosen canonical directory on the same authenticated server connection. Local draft replacement reviews an existing target, can create a new `.bak`, and can replace the compared right local file and refresh the exact pair. The right server file or another selected existing server file can be replaced through the checked native Linux, macOS or Windows helper with optional `.bak` and preservation of supported access metadata. Replacing either compared file reloads the exact pair. Local and SFTP file editors offer reviewed AI workflows that use the originating saved connection profile when available. An explicit picker choice persists across actions. J `ui/SFTPManagerTab.java`, R `src/sftp_window/worker.rs`, `src/sftp_window/compare/ai.rs`, `crates/ssh/src/sftp/edit.rs`. | Verify the implemented AppKit Copy drag-out from the file manager and terminal sidebar, including cancellations, revoked transfers and staging lifetime. Verify native UI and configured providers, close/reconnect, bounded masked streaming, cancellation and publication. Verify the native macOS and Windows helpers via direct and isolated SSH. Retain Linux coverage. Verify the pair picker and existing-file chooser in the native window. Verify native image opening, editor launch/writeback/disconnect/recovery and elevated writeback with a real authorized sudo account. |
| T5 | Acceptance + bounded audit. Local PTY sandbox launch paths use Linux Landlock/seccomp, macOS Seatbelt and Windows Process Security Environments. Fedora ARM64 local-shell and worker containment, installed Flatpak local-shell containment, Windows ARM64 ConPTY containment, and native Apple Silicon Seatbelt and packaged SSH isolation passed. Windows uses CMD with Win32k lockdown and rejects the Windows PowerShell preset in sandbox mode. | Run local-shell and packaged SSH fixtures on native macOS Intel and Windows x64, including interactive behavior and containment. Track broader Windows shell compatibility. Direct, process-isolated and jump RSA passed on Apple Silicon. V6 still tracks the external review and active dependency advisories. See the [Apple Silicon verification](PORTING-PARITY.md#native-apple-silicon-release-acceptance). |
| T6 | Acceptance, hardware deferred. Saved serial connections, encodings, grouping/tags/favorites/pins, mixed library actions and import/export exist. | Native Manager selection/actions/interchange. Physical break/modem/flow-control tests remain user-deferred under V4. Serial library organization is no longer an implementation gap. |

Java drag transfers and global archive defaults are in `ui/SFTPManagerTab.java`,
`ui/TerminalRemoteSidebar.java` and `ui/SettingsDialog.java`. The native queue,
archive dialog and transfer preferences live in `src/sftp_window.rs`,
`src/sftp_window/archive.rs` and `src/workspace/settings_window/sftp_settings.rs`.

Java terminal-surface drops use `ui/TerminalView.java`. Text goes to the
exact pane and uses paste protection. A file drop uses the pane's open
SSH route and checks the current shell identity before starting SFTP.
On native Wayland, Rust now routes UTF-8 text offers to the pane under
the pointer through its paste protection. The imported
`terminalDragDropEnabled` preference and the Terminal setting gate
admission. Internal clipboard policy, mirrored input and stale terminal
streams block text drops. Verify compositor interaction with an external
source, tab and stream changes, and copy-only negotiation. Native Wayland
file offers now open a terminal upload review on the exact SSH split.
The review uses the canonical SFTP directory reached from the tracked shell
directory or the SFTP start directory. It binds the stream and shell
context until completion and uses the existing upload conflict controls.
Verify compositor delivery, folder uploads, cancellation and reconnection
on deployed Wayland routes. Windows, macOS and X11 use native file-drop
coordinates to select the terminal pane and send file batches to the
same reviewed uploader. Verify the real desktop gestures from Explorer,
Finder and an X11 file manager, including multiple files and drops outside
the terminal. AppKit accepts external plain-text Copy offers and uses the
same terminal target binding and paste protection as Wayland. File offers
retain the existing AppKit file route. Verify text drops from a native
macOS source into an inactive split, policy changes and no drop over tool
panels. Windows uses a shared OLE drop target for Unicode text and files.
The native client coordinates drive the shared terminal target checks and
paste protection. File offers still emit Iced file events. Verify live
text and file drops from Windows desktop sources across DPI settings,
including inactive terminal splits and drops over tool panels. X11 uses
an Xdnd proxy to receive Unicode text and file offers. Text transfers begin
on drop and follow the shared pane, stream, clipboard and paste checks.
The live GTK 4 fixture reached the intended inactive split and left drops
over the application chrome unprocessed on X11 at 100 and 200 percent
scale and on Mutter Xwayland at 100 percent. Continue live acceptance with
desktop text selections and file managers, including application zoom,
tool overlays, and the Wayland-to-Xwayland path.
Keep terminal-surface routing independent of drops on the SFTP Manager
and the remote-files sidebar.

### File operation contracts to preserve

Ordinary browser folders merge and publish per child. Completed children remain
after cancellation and only unfinished children retry. Source links to canonical
regular files retain the selected destination name, including targets outside the
selected tree. Directory/broken/loop/special links are skipped. Whole-tree
no-replace publication applies to the applicable new-tree workflows, including
legacy Scheduler folder downloads, and does not replace browser child merges.

New browser downloads and their resumed targets apply source POSIX access masked
for the destination, or actual Windows parent inheritance. Reviewed replacements
preserve the existing nine POSIX access bits or Windows access ACL and apply the
source server timestamp. Ordinary Scheduler downloads use normal local
creation/inheritance and local write timestamps. Their existing revised approval
scopes must remain intact. Privileged transfers and other approved scopes must not
silently inherit changed authority.

Same-server copy uses server `copy-data` and checked no-replace publication with
no client-payload fallback. File-transfer denial still rejects client transfer
and export, while in-app file/image viewing follows its independent policy.
Server-only archive creation and extraction use the verified remote helper.
The client-streamed archive mode requires file-transfer permission.

Existing target replacement has no atomic compare-and-publish primitive. Preserve
identity checks and explain each publication mode, including partial visibility
for verified foreign-owner in-place writes. A reviewed race protocol and tests
are a dependency for expanding scheduled replacements.

Windows one-use Scheduler downloads can include changed regular files. The
replacement path holds the reviewed local destination against write and delete
sharing, renames that held object into a private recovery folder, and publishes
only to a vacant name. It binds both content digests, local identity and access
metadata, exact paths and the saved SSH route. Unix one-use downloads and
ordinary private login-owned remote replacements now have reviewed publication
and recovery paths. Their supported cases require protected parents, supported
ownership/access metadata and the applicable server extensions. General SFTP v3
rename has no conditional comparison against the reviewed object.

Scheduled ordinary remote replacement requires a readable login-owned private
file without special mode bits. Unix replacement requires preservable UID/GID
and rejects unsupported extended access ACLs. Browser foreign-owner in-place
replacement is already implemented with its documented partial-visibility
contract. Identify the remaining Java-required destination cases individually
before extending these contracts. Protected single-file replacement and
protected folder transfers support both sudo modes and one-use or bounded
recurring approval. `Copy::validate_job_schedule` admits an enabled calendar
or a Chain with predecessors. Each protected folder run checks the bound
receiver, and an unconfirmed publication requires review before another
firing. The deployed helper and native Scheduler still need this acceptance
case. [Schedule validation](src/scheduler_window/sync.rs) ·
[Standing approval](src/scheduler_window/sync/standing.rs)

Initially vacant recurring rsync downloads of a single file per saved route
review the vacant name and its existing local parent. The first successful
Calendar or Chain firing creates that route's file with no-replace publication
and stores the exact successor for subsequent replacements. Grouped reviews can
also bind existing files, so the same job can be renewed after partial success.
Each route advances independently within the shared firing budget. The review
rejects overlapping physical destinations and names in the same directory that
the supported filesystem lookup checks cannot distinguish. An armed but
unconfirmed publication requires review before another firing.
Fedora ARM64 verified the grouped Calendar and protected Chain workflows over
pinned OpenSSH, including actual passwordless sudo, partial progress, renewal
of mixed existing and vacant routes and the shared per-firing byte budget.
Windows ARM64 verified independent grouped Calendar progression and recovery
over pinned OpenSSH alongside the direct-file regressions.

Direct file review can bind an absent file and its missing parent folders
to a checked ancestor. korTTY verifies and syncs the file inside a private
hierarchy before publishing the first absent component with no-replace
native rename. Grouped targets can reuse confirmed shared parents. A firing
counts the file and only the parents it creates. The first receipt binds the
original vacancy to the exact published file, which is retained for recovery
on replacement. Explicit one-use review can create a vacant file through the
same path. Portable restore keeps the option and requires fresh approval.

Recurring mixed-source downloads can also review a vacant local directory
name in an existing checked parent. The first authorized firing publishes the
verified projected tree without overwriting an arrival and records its exact
identity, contents and metadata for subsequent replacements. The plan keeps
named and contents placement and the corresponding delete scope, including
Java imports with one directory source. Each grouped route can begin with a
vacant or existing tree and has its own receipt within the shared firing
budget. Group review rejects alternate Linux mount views of the same volume
when they could hide nested destinations. Fedora ARM64 verified named,
contents and mixed projections through pinned OpenSSH Calendar and actual
passwordless sudo Chain firings. Windows ARM64 verified a vacant contents
receiver's refusal, creation, replacement and recovery over pinned OpenSSH.

Direct directory downloads use the same checked publisher for first creation
and later replacement. The effective receiver is either the configured path or
the named source folder below it. The review binds this path and its mirror
scope independently for each selected route. One-use jobs use the exact local
vacancy and current approval. Calendar and Chain jobs also require a current
firing lease before their first publication and use the confirmed receiver on
following runs. Fedora ARM64 verified direct named and contents downloads over
pinned OpenSSH and actual passwordless sudo, including mirror removal and
recovery. An ordinary one-use run also verified refusal of a repeated vacancy
approval. Windows ARM64 verified direct named and contents placement, initial
publication, recovery and preservation of a named destination's sibling over
pinned OpenSSH. When the direct or recurring mixed receiver has missing
parents, review binds the first absent component and exact target to a held
ancestor. First publication stages the complete missing hierarchy privately
and installs it with one no-replace operation. The entry limit counts new
parents in addition to the first transfer. The next firing retains the
confirmed leaf as a recovery copy and limits changes to that leaf. The
first confirmed route records the shared parent components it created.
Later routes verify those identities along their originally reviewed path
before using the parents. A firing charges a parent in its entry budget
only when a route creates it.
One-use jobs retain receipts for the batch. Calendar and Chain jobs store
them alongside the confirmed receiver until all dependent destinations have
been published. The mixed-source editor supports explicit one-use review of
vacant paths. Java maps uploads to the saved target on each route and leaves
its parent hierarchy to the server. The protected regular-file upload
accepts an explicit recurring approval for a vacant target in a checked
existing parent. The helper reviews both create and replacement scope and
returns the exact held receiver after no-replace publication. The next firing
matches that receiver and keeps the replaced file in recovery. The same
transition is implemented for protected direct and mixed trees, preserving
named and contents placement and the reviewed mirror scope. Integrated
Fedora Calendar and Chain tests passed through actual sudo and pinned SSH.
The ordinary Linux v3 helper and Scheduler now have the same reviewed
first-publication transition for files, direct and mixed trees. Native Fedora
Calendar and Chain cases passed through pinned OpenSSH, including the exact
successor and recovery. Complete native desktop review and verify configured
deployments on the remaining platforms. See
[protected file creation](PORTING-PARITY.md#scheduler-recurring-passwordless-rsync-to-a-vacant-server-file)
[protected folder creation](PORTING-PARITY.md#scheduler-recurring-passwordless-rsync-to-a-vacant-server-folder)
and [ordinary receivers](PORTING-PARITY.md#scheduler-recurring-ordinary-rsync-to-reviewed-server-receivers).

Archive formats, compression, exclusions, password ZIP and optional local
copies are implemented. The ordinary Linux Scheduler route has opt-in reuse
of the configured archive paths. Each firing binds the prior receiver and
source inventory to that publication. ZIP keeps unmatched members and
replaces matching paths. TAR, TAR.BZ2 and 7z use the current sources. Both
server and optional local replacement retain the displaced file for
recovery. Fedora passed the native helper checks and two successive
scheduled firings through pinned OpenSSH with plain and vault-protected
ZIP. The sudo update helper and Scheduler route are implemented for both
modes. Replacement requires an explicit administrator replacement root
and a distinct Scheduler approval. The native helper passed real sudo and
PAM checks in separate Fedora fixtures. The pinned OpenSSH application
transport passed for both modes and preserved confirmed publication after
a refused or interrupted copy.
Imported Java ZIP, password ZIP, TAR and TAR.BZ2 jobs preserve the
server-path member hierarchy through explicit adoption and can opt into
checked reuse. Fedora passed the helper tests and pinned OpenSSH cases
with archives created by the Java Info-ZIP and GNU tar commands. The
regressions covered disjoint paths with the same basename, disabled backup
restoration, guarded publication and exact recovery bytes. Desktop acceptance
also covers a new plain ZIP, TAR and TAR.BZ2 with passwordless sudo and a new
AES-256 ZIP in both sudo modes. The checks used the installed helper on a
pinned OpenSSH route. Manual ZIP reuse, scheduled TAR reuse and TAR.BZ2
reuse through Chain passed with passwordless sudo and verified local copies.
Manual AES-256 ZIP reuse passed with Vault-backed sudo and verified local
and server recovery. Complete the remaining protected file and Teamwork
routes on the native desktops.
[Protected ZIP adoption](PORTING-PARITY.md#december-4-java-scheduler-protected-zip-adoption-and-firing-on-arm64) · [Password ZIP with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-vault-sudo-on-arm64) · [Password ZIP with passwordless sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-with-passwordless-sudo-on-arm64) · [TAR and TAR.BZ2](PORTING-PARITY.md#december-4-java-scheduler-tar-and-tarbz2-adoption-on-arm64) · [Checked ZIP reuse](PORTING-PARITY.md#december-4-java-scheduler-checked-zip-reuse-on-arm64) · [Scheduled TAR reuse](PORTING-PARITY.md#december-4-java-scheduler-calendar-tar-reuse-on-arm64) · [Chain TAR.BZ2 reuse](PORTING-PARITY.md#december-4-java-scheduler-chain-tarbz2-reuse-on-arm64) · [Password ZIP reuse with Vault sudo](PORTING-PARITY.md#december-4-java-scheduler-password-zip-reuse-with-vault-sudo-on-arm64)
Sources are J `jobscheduler/JobSchedulerArchiveCommandBuilder.java` and
`jobscheduler/JobSchedulerJobRunner.java`, R
`src/job_executor/remote/server_archive.rs` and
`crates/server-archive/src/server/create/update.rs`.

Java's privileged file staging applies when both sudo and staging are
enabled. Its scheduled Sync action dispatches the same file upload or
download as its standalone actions. Rust supports vacant destinations and
reviewed file replacement in both directions and both sudo modes, with a
1 GiB limit for each regular file. An individual replacement approval binds
the destination's identity, contents and metadata to the pinned SSH route and
sudo mode. For an upload it also binds the exact payload and Linux replacement
roots. Recurring replacement approvals bind the same paths and route to an
enabled calendar or Chain and to explicit duration, firing and byte limits.
Each firing reads the current file at the approved source path. It retains the
original and advances the receiver fingerprint only after confirmed publication.
Java staging actions restore as disabled exact-route drafts for new files,
reviewed file replacement, new folders and merges into existing folders.
One-use privileged folder downloads and uploads add missing entries and
replace reviewed files in an existing destination. They preserve receiver-only
entries and retain replaced originals. Downloads recheck local file
fingerprints, the pinned route and current policy. Uploads use the installed
Linux folder helper to bind the server directory scope, destination and
replacement roots, receiver fingerprints and exact payloads. The helper
verifies the private stages before the first publication and rechecks server
authority for each change. Check deployment and recovery through a configured
desktop route and extend metadata coverage in the native release matrix.
The references are J `jobscheduler/JobSchedulerJobRunner.java` and R
`src/job_executor/remote/privileged.rs`, `src/scheduler_window/privileged.rs`
`crates/server-archive/src/server/privileged_rsync/tree_merge.rs`,
`crates/server-archive/src/server/privileged_rsync/file_replace.rs` and
`src/profile_backup/java_scheduler.rs`.

T3 native acceptance also covers destination permissions/default ACLs, mixed
replacement/removal and quarantine recovery in both directions, the deployed
extraction helper on direct/isolated routes and unsupported filesystems, named
ownership, metadata/listing/account labels and allocated-size fallback.

Relevant evidence includes
[ordinary folder queues](PORTING-PARITY.md#ordinary-sftp-folder-queue-and-selective-retry),
[Scheduler download creation](PORTING-PARITY.md#scheduler-ordinary-download-creation-and-approval-renewal),
[folder inheritance](PORTING-PARITY.md#legacy-scheduler-folder-download-inheritance-and-cancellation),
[regular-file links](PORTING-PARITY.md#regular-file-source-links-in-the-sftp-manager),
[foreign-owner replacement](PORTING-PARITY.md#reviewed-foreign-owner-sftp-replacement)
and [replacement-upload resume](PORTING-PARITY.md#resuming-reviewed-server-replacement-uploads).

## Scheduler, policy and recording

Reviewed scheduled Agent and Swarm requests include enabled organization,
global and exact saved-connection memory. The review and dispatch check
the masked memory and its source revisions. One-use proposals send
separate requests when connection memory differs by target. Verify the
workflow with configured profiles in the native Scheduler windows.
The Java reference is `jobscheduler/JobSchedulerAiSupport.java` and
`core/swarm/SwarmOrchestrator.java`.
The Java Scheduler backup importer retains compatible virtual terminal
settings on disabled ordinary command and snippet jobs. Jobs with multiple
targets retain each recording separately. [Scheduler recording coverage](#scheduler-multi-target-recordings)
The Scheduler records separate masked stdout and stderr for ordinary SSH
commands, inline scripts and snippets. Java imports retain the output mode.
The run detail view and search expose both streams with independent fields.
Verify the output controls and journal detail view in native Scheduler windows.
Run details are selectable and copy through the application clipboard policy.
Verify native keyboard, context menu and managed clipboard behavior. Assess
Agent and native-tool outputs against their own review scopes.

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| Q1 | Implementation + acceptance. The job editor supports searchable multi-selection of saved SSH connections and source-qualified groups. A batch rechecks the selected routes, expands group descendants and removes duplicate targets before changing the draft. [Scheduler picker parity](PORTING-PARITY.md#november-20-scheduler-target-picker) Missing-only SFTP sync, one-use/standing/cascade/predecessor reviews, multi-target Agent/Swarm, per-round approval, comparison and saved follow-up exist. Read-only and iterative scheduled Swarms admit up to sixteen reviewed target workflows and queue the remainder of up to 32 routes. Windows and Unix have a one-use reviewed changed-file download path. Ordinary uploads can replace reviewed private files owned by the remote login. Recurring approval can explicitly authorize replacements in either direction within the firing budget. rsync supports reviewed regular-file and directory transfer on Unix and Windows, including literal batches and mixed file and folder projections. Each combined route stages and verifies one tree with named or contents placement, scoped mirror deletion and recovery. Existing downloads support protected local folders and regular files on Linux, macOS and Windows. Direct file replacement supports one-use and recurring approval, with explicit distinct local paths for grouped routes. Recurring single and mixed existing-directory plans bind calendar and Chain occurrences, a reviewed receiver per route, and aggregate byte, entry and removal limits. Recurring Linux uploads use the protected v3 helper. Passwordless elevation uses a fixed Linux helper for direct and combined transfers, including guarded existing-directory upload and download. | Verify Teamwork scheduler and rsync jobs over native OpenSSH. Verify protected operations on shared routes. Shared-route Agent/Swarm approvals now use the live catalog. Native Agent and two-target iterative Swarm jump routes passed, including separate round approval and complete target journals. Vault-password authentication and configured providers remain to be exercised. A saved Teamwork follow-up now passes current-route review, rejection after a moved source entry, separate approvals, two-hop execution and reopening. The blank-owner quit observation was resolved by the subsequent November 27 native ordering check: the terminal close review is raised above maximized modeless Saved Chats. Repeated Quit, Cancel/reopen and fresh Continue passed for the recorded one-owner Normal design, with app exit zero. Retain its original scope. [Quit-ordering follow-up](PORTING-PARITY.md#november-27-native-quit-review-above-modeless-tools) [Saved follow-up acceptance](PORTING-PARITY.md#november-27-saved-teamwork-swarm-follow-ups) Verify native recovery of abandoned private rsync staging after forced helper termination. Verify native larger Swarm runs over pinned SSH with configured providers, cancellation, journal/report/reopen and saved group refresh and reapproval after membership changes. Verify the implemented recurring file replacement paths on native desktops. Verify the implemented recurring vacant-folder progression under T3 through deployed native routes and address reference-required remote destinations outside the supported upload scope. Fedora verified ordinary SFTP Calendar and Chain starts through pinned OpenSSH. Verify configured deployments and remaining native editor paths for combined passwordless transfers. Passwordless standing rsync covers existing protected remote files and remote or local directories. Fedora verified recurring direct-file downloads with ordinary and passwordless pinned OpenSSH. Windows verified the one-use direct-file receiver over pinned OpenSSH. Confirm native approval and recovery and verify the remaining platform cases. Fedora verified first publication and replacement at vacant Linux server file and directory receivers through ordinary and passwordless routes. Verify disjoint and shared file and directory hierarchies and imported group layout through native Scheduler review and adoption. Verify merge, mirror and recurring approval through native desktop interaction. Verify deletion scope, recurrence, cascade and expiry, groups and batches on Windows and native macOS. |
| Q2 | Implementation + acceptance. Elevated command/script/snippet, reviewed new-file/new-tree transfers, one-use and bounded recurring protected file replacement in both directions, one-use and recurring protected folder transfers with confirmed vacant-to-existing receiver progression, desktop outcomes and independently approved HTTPS webhooks exist. Typed Linux sudo actions cover mkdir, octal and explicit-class symbolic chmod, numeric chown, regular-file and recursive folder copy to vacant paths, no-replace file/folder rename and protected deletion. The Scheduler can resolve names through a bounded read-only command on one pinned saved route. Explicit acceptance stores the UID or GID. Recursive operations support up to 128 total entries. The browser and Scheduler support server-only ZIP, TAR, TAR.BZ2 and 7z creation with reviewed output UID, GID and ordinary mode through the updated helper. Ordinary Scheduler jobs can create vault-backed AES-256 ZIP and verify and publish an optional local copy using the same SSH session. An opt-in Linux workflow supports ordinary same-path archive updates, ZIP Add, fresh TAR output and recovery for the remote and local files. A separately installed Linux helper supports these archive formats and AES-256 ZIP through a path-constrained Scheduler sudo route with either an explicit passwordless review or a separately reviewed vault password. An administrator download root can permit a local copy of its newly published archive through the same command channel. | Ordinary SFTP symbolic permissions require a canonical path and the server's no-follow `lsetstat` extension. Verify symbolically computed ordinary modes through the descriptor-held sudo path with an authorized SSH route. Verify recurring vacant-folder progression, existing-folder standing approval, durable pending state and native recovery through the installed helper and native Scheduler windows. Verify the installed folder helper through a configured native Scheduler route. Verify recurring file replacements and reapproval from native Scheduler windows against a deployed helper. Verify native adoption of restored Java sudo staging drafts. Fedora verified ordinary and sudo client update fixtures and the Java archive layouts. Verify a configured desktop route with the installed helper. Verify the optional protected archive copy with pinned SSH, configured download roots, revocation and local publication. The native pinned client and the installed V2 helper passed separate Fedora checks, including actual sudo/PAM in an isolated test account. Verify deployment on a saved desktop route. Verify archive output metadata through the installed helper and live pinned SSH. The privileged route retains root-owned private output, consistent with Java's archive sudo controls. The Mac verified a name lookup and ordinary ownership change over a saved Fedora SSH route. Verify the Windows and Fedora desktop review, the installed archive helper under transfer denial, real authorized sudo, Windows/macOS publication, configured webhooks and live desktop delivery. J `jobscheduler/JobSchedulerJobRunner.java`, R `src/job_executor/remote/privileged.rs`. |
| Q3 | Acceptance. Per-target Session Journals, capture revocation independent of execution, closing summaries, retention, estimates/totals, result links and Java retention-preference XML exist. | Native viewer/details/estimate/options and import/export dialogs, actual run/provider outcomes and target lifecycle. Verify a successful scheduled command under installed capture denial while existing retention continues. Java JAXB 0/37/3650 round trips already exist. |
| P1 | Acceptance + bounded audit. Managed Control activation, SFTP separation, update feed, encrypted recovery output, scoped AI restrictions, protected/provisioned models, custom headers, automation capture and managed SFTP conflict defaults exist. Startup supports managed and personal password requirements and optional device-local vault unlock. The shared `allow-telemetry` Boolean is accepted for compatibility. Scoped `rule.ai-memory.statistics` controls local collection. | Verify the [device credential flow](PORTING-PARITY.md#november-23-native-vault-startup-unlock) on each native desktop. Verify the stricter host-pin lock contract, native worker enforcement, scoped precedence and revocation, SMB sources, signed protected inference and macOS protected-cache restart. See the [field audit](PORTING-PARITY.md#local-terminal-isolation-and-bounded-parity-audits) for the earlier snapshot. |
| R1 | Acceptance. Native/tiled playback, visible IBM recording, Java JSONL/GZIP import/export, legacy plain JSONL import, and reviewed WebM/VP9 and MKV/FFV1 exports exist. Java reader compatibility and both Fedora codecs have evidence. | Native wide/resize/synchronized playback and approved encoder execution/cancellation/cleanup on Windows/macOS. Java recording interchange and video export are no longer implementation gaps. |

### Scheduler multi-target recordings

An ordinary PTY batch executes targets in selection order. Each saved replay
has its own recording file and screenshot directory, linked to its saved
profile in the run journal. An enabled Session Journal is also separate for
each target. The Scheduler detail view offers an independent replay action
for each file. Single-target recordings written by earlier releases still
open. Run deletion and retention remove all replay files and their
screenshot directories.
[Executor](src/job_executor/batch.rs) · [Journal store](crates/jobs/src/store.rs) · [Scheduler replay controls](src/scheduler_window/view.rs)

On November 30 the Java v2.26.0 BackupManager produced a password-encrypted
archive with an explicit two-target job and a two-member group job. The
disposable copy of the retained Java ZIP needed its 63 sealed JDK license
symlinks restored before the bundle passed strict signature verification.
Both jobs restored disabled on Apple Silicon, retaining PTY options and
target order. A second restore preserved the jobs and connection catalogue
byte for byte.
[Java producer and checksum](target/verification/20261130-scheduler-multi-target-recordings/java-provenance.json) · [Signature verification](target/verification/20261130-scheduler-multi-target-recordings/java-signature.log) · [Tagged restore test](target/verification/20261130-scheduler-multi-target-recordings/macos-tagged-restore.log)

A separate loopback OpenSSH test ran an explicit two-target Scheduler job
with a separate pinned host key for each server. After reopening the
Scheduler store, both replays and Session Journals retained the output from
their own target. Deleting the run removed both replays and screenshot
directories. All three opt-in batch tests passed, covering cancellation,
target order, an unpinned route, and the existing ordinary SFTP batch.
The focused application suite passed 371 tests with 50 ignored. The
Scheduler crate passed 45 tests. Formatting and strict Clippy for both
packages passed.
[OpenSSH tests](target/verification/20261130-scheduler-multi-target-recordings/macos-openssh-final.log) · [Focused application tests](target/verification/20261130-scheduler-multi-target-recordings/macos-focused-final.log) · [Scheduler crate tests](target/verification/20261130-scheduler-multi-target-recordings/macos-jobs.log) · [Clippy](target/verification/20261130-scheduler-multi-target-recordings/macos-clippy.log)

The November 30 macOS desktop run imported a tagged Java archive with both
target forms. Restore Review bound both names to the saved, host-key-pinned
OpenSSH routes and retained the group path `Ops/Recorded`. The Scheduler
opened both imported jobs disabled. Each job was enabled manually with its
automatic schedule off and completed a successful two-target PTY run. The
explicit job used connection order `2, 1`; the group expanded in order `1, 2`.
The Scheduler opened four independent replays and four Session Journals.
Each showed the output of its own SSH target. The desktop build used an
isolated scratch profile, and the temporary startup hook was removed from
the source after the build.
[Archive provenance](target/verification/20261130-scheduler-desktop/archive.json) · [Route review](target/verification/20261130-scheduler-desktop/01-reviewed-routes.png) · [Successful runs](target/verification/20261130-scheduler-desktop/05-both-runs-successful.png) · [Group journal](target/verification/20261130-scheduler-desktop/13-group-journal-profile-1.png)

The second import reported two conflicting job definitions. After restarting,
the jobs, saved connections, host pins, replays, screenshots and journals
matched their original bytes. Both completed runs reopened in the Scheduler,
and the group replay played again. All three app instances exited normally.
[Conflict review](target/verification/20261130-scheduler-desktop/15-repeat-reports-conflicts.png) · [Run and file verification](target/verification/20261130-scheduler-desktop/after-repeat.json) · [Replay after restart](target/verification/20261130-scheduler-desktop/17-replay-after-repeat.png)
[Java per-connection recorder](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/jobscheduler/JobSchedulerJobRunner.java#L259-L271) · [Java PTY dispatch](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/jobscheduler/JobSchedulerJobRunner.java#L464-L477)

### Concrete policy work and residual schema audit

1. Verify Control startup and its locked setting under explicit allow and
   deny, then reopen after relaxing the rule. Exercise MCP opt-in and write
   consent with the retained personal preferences and normalized rule values.
2. Exercise browsing, metadata search, ownership, hosted and restored SFTP,
   server copy and extraction under an installed `file-transfer = deny` rule.
   Check blocked client transfers and external edits, and exercise the
   independent in-app editor and image permissions. Server copy requires
   SFTP copy-data and hard-link support. Verify server-only archive creation
   and extraction with the installed helper and client transfer denial.
3. Verify `[rule.updates].feed-url` against a managed HTTP(S) metadata endpoint
   with a native release and digest. Check the reviewed HTTPS archive origin,
   offer invalidation after policy changes, and the distinction between the
   application and AI runtime channels.
4. Verify `[rule.terminal].session-restore-output` with an unlocked vault and
   a native restart. Cover pane identity, mixed private and ordinary tabs,
   vault lock, policy locks, and purging when capture is disabled.
5. Follow up the exact migration differences and deployment evidence in the
   Step 5 managed policy field audit. Keep the Java startup password and
   local skill statistics workflows distinct from telemetry.

Policy entry points include R `src/clipboard_policy.rs`,
`src/workspace/dashboard.rs`, `src/workspace/project_access/local_files.rs`
and `src/sftp_window.rs`. Preserve user-over-group-over-global precedence
per field and same-tier deny. Managed locks must retain the personal
preference for later relaxation.

Scheduled Agent/Swarm authority remains target-, run-, round- and exact-request
bound. Fixed probes and masked results belong to their original target.
Continuation or comparison needs its own reviewed request. Imported
auto-approval flags never authorize native commands.

Evidence includes
[scheduled Swarm continuation](PORTING-PARITY.md#continuing-saved-scheduled-swarm-conversations),
[automation capture and SFTP policy](PORTING-PARITY.md#scoped-automation-capture-and-sftp-conflict-settings),
[provisioned profiles](PORTING-PARITY.md#provisioned-ai-profiles) and
[protected model launch](PORTING-PARITY.md#kernel-protected-policy-model-launch).

## Java data migration

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| M1 | Implementation + acceptance. Java password ZIP/GnuPG backups add supported connections, reviewed SSH credentials/host pins, snippets and diagrams, themes, environments, projects, AI chats, read-only Swarm archives, global AI Memory files, and exactly matched new SSH, local shell, and serial Memory scopes. Validated historical snippet and folder analyses restore additively with exact library binding and current managed retention. Supported AI profiles restore as unreviewed drafts, including Auto and server default, embedded model references and inactive Toolpack hints. GGUF and MLX registry hints can prefill a separately reviewed native registration. RAG definitions restore as inactive store and source hints. The user reviews the native backend and index sources. Command/snippet/Agent/Swarm, supported remote operations, sudo commands and snippets, privileged file actions, ordinary and staged transfers, and ordinary and privileged archives restore as disabled Scheduler jobs with exact source-group matching. Journal, default, text, coding, Agent and snippet security profile suggestions require adoption, and imported deletions require exact-path confirmation. Java OpenPGP references require a matching local public certificate and independent fingerprint confirmation. | Verify the native review of Java custom OS symbol assignments, including missing images and colliding IDs. [OS symbol assignment parity](PORTING-PARITY.md#november-20-java-os-symbol-assignments) Continue field-by-field global setting adoption. Verify AI Memory destination review and collision reporting on macOS and Linux desktops. Windows ARM64 passed the native serial assignment, omission reporting and restart fixture. Verify serial AI Memory in a native desktop terminal session. Verify read-only imported code comparisons and preserved diagrams in a restored desktop profile. Verify historical records for custom and deleted Java skills in the native report and on cross-host restore. Verify native role, model-settings and Knowledge Store adoption, explicit profile selection across actions and saved connection overrides in the file editor. Java Scheduler rsync restores as disabled native-action drafts with original options retained for review. Extend adoption to additional native rsync behaviors as they become available and review remaining execution and credential fields. Archives, ordinary ownership with names, sudo staging, sudo file actions and sudo shell actions with virtual terminals split into individual exact-route jobs when required. Verify native adoption and firing in both sudo modes. Include the installed helper, local destinations and ZIP credentials where applicable. Verify conflict handling, stable IDs, source provenance, omission reporting and restart replay on native desktops and another host. Keep endpoint, file, credential and execution authority subject to separate review. |

### Remaining field and identity audit

The additive importer handles individual fields. The November 18 check
compared the 346 top-level non-static fields in the tagged
`GlobalSettings.java` with the 42 readers in the
[November 17 inventory](PORTING-PARITY.md#agent-command-confirmation-and-per-run-continuation-after-pr-7)
and the six additional Rust modules in `src/workspace/backup_data/`.
The check looked for each exact field name as a quoted string before the
first `#[cfg(test)]` in each of the 48 files. It found 197 names and left
149 for inspection through other readers, aliases, omissions and product
decisions. For example, `aiSkillsEnabled` has a working delegated import.
A literal match also requires checking its behavior. The figures measure
search coverage.

The December 2 pass checked the same 346 pinned declarations against
every Rust source under `src/` before its first test-only block. It found
265 exact quoted names and left 81 without an exact match. The wider
search includes application code outside the importer. Each field still
needs a confirmed reader or an explicit disposition. The remaining
names include known product decisions and device-local authority.
[December 2 field inventory](target/verification/java-workflow-language/global-field-inventory.txt)

The December 3 check parsed all 346 declarations from the tagged Java
source. Of the 81 fields previously missing a quoted name in Rust, ten now
have exact production literals. JAXB gives two more fields a different
serialized name. `favoriteConnectionIds` is read by the native connection
library as `favoriteConnections/connection`. The repeated
`sftpSudoEditStoredPasswordConnection` elements are counted for local
approval review. That leaves 69 fields without either literal in this
search. Review their consumers and separately verify each migration
workflow.
[JAXB name and Rust source inventory](target/verification/dec03-java-field-audit/global-settings-xml-recheck.json) · [Favorite connection reader](src/connection_store/import/java_library.rs) · [SFTP approval reader](src/workspace/backup_data/sftp.rs)

The follow-up found exact Rust source references for 20 of those last
69 names, including the backup encryption mode. The remaining 49 need
inspection for delegated readers, legacy options and device-local
settings. Each new match still needs a migration disposition or
workflow verification.
[Updated field-to-source inventory](target/verification/dec03-java-field-audit/global-settings-follow-up.json)

The restore preview now reports four additional device-local fields.
Logfile Manager calls out remembered terminal-log folders, and the
preview identifies the Session Journal destination, external SFTP
editor and Scheduler rsync executable for local selection. The tagged
Java release verified the element names and logfile folder attributes.
The exact-name inventory has 45 remaining entries for investigation.
[Device-local fields](target/verification/dec03-java-field-audit/global-settings-device-paths.json) · [Tagged Java values](target/verification/java-device-local-paths/tagged-java-local-paths.log)

Of the 45 names from that source search, 19 have documented restore
dispositions. They cover seven legacy fields, six Java update-channel
history fields, two backup progress timestamps, three Java telemetry
consent fields and the JVM resource profile. The telemetry product
decision remains open. Those decisions narrowed the original list to
26 entries for the next pass.

The Agent Design importer now reads the two Java fields for custom
combinations and the global default. It maps the four roles independently,
allocates native IDs and binds new connections to the imported designs.
Apple Silicon passed the tagged archive and collision/replay regressions,
including a preexisting native default and a local edit before reimport.
Fedora ARM64 passed the eight-case focused suite on the 3,001-file snapshot,
including the tagged archive. The merged tree passed the synthetic
collision and replay regression on all three platforms. Apple Silicon,
Fedora X11, Fedora Wayland and Windows ARM64 also imported the tagged
archive on the desktop and displayed the imported default after restart.
[Fedora tagged archive results](target/verification/three-arm64-migration-dialogs/fedora/fedora-tests.log) · [Desktop import and restart](PORTING-PARITY.md#december-3-java-agent-design-archive-identities)

Java stores independent geometry for snippet editing, AI diff,
alternatives, custom improvement and language migration. The native
detached Snippet Editor now uses the archived editor bounds independently
of the Snippet Manager. Verify both windows across restart and font-scale
changes. Proposed AI diffs and alternative solutions now open owned
modeless windows. Improvement and language migration open owned modal
windows. All four use independent bounds from Java backups. Verify their
placement, options, apply, cancellation, stale input and focus return on
the native desktops. Manual snippet comparison keeps its own bounds.
[Remaining settings dispositions and pinned source references](target/verification/dec03-java-field-audit/global-settings-remaining-dispositions.json)
[Tagged Agent Design restore fixture](PORTING-PARITY.md#december-3-java-agent-design-archive-identities)
[Snippet geometry source and native mapping](PORTING-PARITY.md#december-3-snippet-dialog-geometry)

Seven of the 26 inventory entries now have import implementations.
Another seven have source-backed scope decisions. The six translation
profile fields belong to the Java application and guide localization
generator. The native application and guide use English. The existing
Text and translation AI role handles journal and snippet workflows with
its own saved profiles. The native Snippet Editor also has its own startup
path. `snippetEditorPrewarmEnabled` configures only the Java Monaco
WebView. Restore preview now reports the localization fields together
and Monaco prewarming separately. The focused Apple Silicon encrypted
restore regression passed with synthetic values and verified that the
notice and destination profile omit the archived endpoint, ID and
ciphertext.
[Focused restore regression](target/verification/desktop-acceptance-de4f798ac07f/mac-java-localization-preview-tests.log)

The remaining twelve fields now have explicit restore dispositions.
The preview displays notices without copying the archived values into
the destination. The Apple Silicon Java restore filter passed 34 tests,
including the expanded preference fixture. The opt-in tagged Agent
Design test was ignored in this filter. The native Apple Silicon desktop
showed all eight notices for the extended tagged archive. After restart,
the existing clipboard choices and Control API and MCP preferences were
preserved. Strict application Clippy and workspace formatting passed.
Fedora X11, Fedora Wayland and Windows ARM64 each displayed the same
eight notices, excluded the archived private values and preserved the
local clipboard choices and Control API and MCP configuration after
restart.
[Apple Silicon Java restore results](target/verification/desktop-acceptance-de4f798ac07f/agent-design-mac-fedora/mac-java-restore-suite.log) · [Native preview and restart](target/verification/desktop-acceptance-de4f798ac07f/agent-design-mac-fedora/preferences-fixture/mac-desktop-result.json) · [Fedora and Windows desktop receipts](PORTING-PARITY.md#december-3-fedora-and-windows-tagged-java-archive-desktop-checks)

| Fields | Restore disposition |
| --- | --- |
| `accessReasonHistory` (1) | Omit reusable Java CyberArk response history. Native SSH, SFTP and Scheduler continue to request an explicit operator response to a fresh challenge. |
| `aiBrightDataMcpServerLabel`, `aiTavilyMcpServerLabel`, `aiSearxngUrl` (3) | Assign provider details in the local AI Manager. Java web hints still carry supported modes and plugin IDs for review. The local profile owns active provider selections. |
| `aiWizardScanHosts` (1) | Configure model endpoints in the native AI Manager. Restoring an archive sends no discovery requests. |
| `hostKeyCheckDisabledForAllConnections`, `hostKeyCheckDisabledGroups` (2) | Omit legacy host-key exceptions. Native SSH checks host keys. Fingerprint review remains the route for adopting trusted keys. |
| `controlApiEnabled`, `mcpServerEnabled`, `mcpWriteToolsEnabled` (3) | Use the native Control API and MCP decisions on this device. Existing local and managed policy retains authority. |
| `osc52ClipboardWriteEnabled`, `osc5522ClipboardReadEnabled` (2) | Use the terminal clipboard choices on this device within managed policy. Preserve the existing read and write settings. |

[Tagged Java localization and prompt history](PORTING-PARITY.md#december-3-java-localization-and-access-reason-history) · [Tagged archive fields](target/verification/desktop-acceptance-de4f798ac07f/agent-design-mac-fedora/preferences-fixture/tagged-java-preferences.log)

The earlier accessor inventory identified named calls or references outside
`GlobalSettings` for 62 of the 69 fields. The seven without those
references match the already recorded legacy choices for Quick Connect,
menu visibility, snippet layout, prompt integration and editor colors.
Those references supplied the workflow evidence for the later field
decisions above. For example, Java's AI General pane reads and saves the
Agent debug message, runtime message and setup dialog defaults. Rust has
the corresponding settings and launch behavior. The importer now reads
those three XML values independently, preserves preexisting Rust values
and reports malformed or repeated inputs. The Apple Silicon Java
functional filter passed all 474 executed tests with 13 ignored, including
the two Agent preference regressions. Source hashes matched after the
run and the development target was cleaned.
[Accessor inventory](target/verification/dec03-java-field-audit/global-settings-consumers.json) · [Tagged Java AI General pane](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/AiGeneralSettingsPane.java#L147-L197) · [Rust field reader](src/ai_manager/profiles/java_backup.rs) · [Archive verification](target/verification/dec03-java-field-audit/agent-display-mac-tests.log)

Java's `uiFontScalePercentAtGeometrySave` now travels with each supported
imported dialog geometry. On opening a detached dialog, Rust compares
the recorded scale with the active manual or automatic UI font scale.
If they differ, the normal starting size applies and the position still
goes through native screen fitting. An existing native geometry retains
priority. Older restored profiles without the stamp keep their existing
fallback. Apple Silicon, Fedora X11 and Wayland, and Windows ARM64 verified
Quick Connect and AI Manager after an encrypted Java backup restore. X11
and Windows restored the same positions as Apple Silicon. Wayland permits
the compositor to choose global window positions. Acceptance of the
remaining detached dialogs still needs desktop checks.
[Implementation and verification](PORTING-PARITY.md#december-3-java-dialog-geometry-at-different-font-scales)

Java's `requireMasterPasswordOnStartup` now appears as a reviewed Security
setting after import. Save applies the choice on the next launch. Cancel
preserves the current value, and managed policy retains authority. Java's
`skipMasterPasswordPrompt=true` is reported as a device-local choice that
requires explicit automatic unlock setup on the destination.
Apple Silicon, Fedora ARM64 on X11 and Wayland, and Windows ARM64 verified
both encrypted backups from tagged Java through native import and restart.
Each desktop verified that Cancel preserved the active setting and Save
brought up the startup password gate on the next launch. Automatic unlock
required local configuration on every destination.
[Startup preference verification](PORTING-PARITY.md#december-3-java-vault-startup-preferences) · [VM desktop verification](target/verification/java-vault-startup-vms/verified.json)

The Java AI availability, send confirmation and chat code block action
settings now import as inactive suggestions in AI Manager General. The
operator chooses each value and saves it. Existing native preferences
and already recorded suggestions survive repeated restore. Apple Silicon,
Fedora ARM64 on X11 and Wayland, and Windows ARM64 verified explicit
adoption, Discard, Save and restart with the same tagged Java archive.
[AI settings import and desktop verification](PORTING-PARITY.md#december-3-java-ai-controls)

Java enables final-answer mirroring by default for executing Agent runs
presented in the terminal window. The Ask and chat-window routes have the
control disabled. Java uses the original run pane for the local fallback
when the selected design does not already show the answer in the terminal.
The activity and journal receive the answer independently. Rust now
projects the masked final answer into the original live terminal pane for
the same Run route. The display row uses the existing Agent history layer,
which is separate from shell input and the terminal parser. Existing inline
designs keep their own presentation. Setup choices in regular profiles
can be saved for direct runs. Java import fills only an unset preference.
Apple Silicon passed all 18 focused tests in 0.57 s, including the route,
bounded text layout and Java preservation checks. The recorded source
hashes matched and the development target was cleaned. Native Classic
Run checks then verified the original local pane after switching focus
on Apple Silicon, Fedora ARM64 under X11 and Wayland, and Windows ARM64.
On each desktop, turning off mirroring kept the answer out of both
panes while the active Session Journal saved it. The saved journal
reopened with the Agent entry. Closing the original pane kept the
answer out of the surviving terminal when the model response was
released. This desktop batch used one build per platform. Repeat the
native local checks on the fixed release candidate. Terminal Run
completion now joins distinct answer and summary text and displays
overlapping text once, matching the tagged Java formatter. The Agent
filter passed 313 tests on Apple Silicon, 312 on Fedora ARM64 and 310
on Windows ARM64 with the updated expectations.

On Apple Silicon, a native Run over pinned OpenSSH showed the combined
answer and summary only in the original pane after a focus change. A
real TCP cut stopped the next Run and the original pane reconnected.
The model server sent its held response after the new connection had
already answered terminal input. Neither pane received the stale
answer. A fresh Run required fresh probe and model approval on the
reconnected pane. With mirroring cleared, the Session Journal saved
its combined answer and summary. Fedora ARM64 under native X11 and
Wayland and Windows ARM64 also passed the real TCP cut, pinned
reconnect, and fresh probe and model approval. In the VM runs the
pending exchange closed before the fixture wrote the stale response.
Each desktop verified that disabling mirroring leaves the new answer
out of both panes and retains it in the Session Journal. Repeat on the
fixed release candidate.
[Tagged Java setup](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/AiAgentDialog.java#L104-L114) · [Tagged Java completion](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/MainWindow.java#L12717-L12735) · [Rust publication](src/workspace/terminal_agent/inline_history.rs) · [Focused tests](target/verification/dec03-java-field-audit/agent-answer-mirror-mac-tests.log)
[Three-platform desktop verification](PORTING-PARITY.md#december-3-agent-completion-in-the-original-terminal)

The tagged Java Local Preferences save `llamaRuntimeUpdatePolicy` as
Off, Notify or Automatic Stable and `preferredLlamaRuntimeBackend` as
Auto, CPU, Metal or Vulkan. Java defaults to Notify and Auto. Rust
defaults to manual checks. Java restore retains known values as
inactive suggestions and preserves the current native runtime settings.
In AI Manager, Local AI → Runtime offers each supported suggestion
independently. Save applies the selected values to the existing signed
runtime update path, including the MLX update lane on Apple Silicon.
A backend unavailable on the destination is shown without an adoption
action. Rust portable backup resets the active update mode to Off.
The restore report identifies an omitted encrypted Java Hugging Face
token and directs the user to the local Vault.
[Java archive and Apple Silicon desktop results](PORTING-PARITY.md#december-3-java-local-runtime-preferences)

The Java Local Models pane saves `defaultLocalModelId` and passes
`ragEmbeddingModelId` to the Knowledge Store. Java restore retains
both selections as inactive references. AI Manager shows the source
formats and offers a compatible, individually selected native model.
The same Java ID can identify a GGUF and an MLX model. The reviewed
native default retains its selected format. The embedding selection
requires a GGUF registered for embeddings and takes effect on Save.
The two actions recheck the selected registration before publication.
References without compatible source metadata remain visible for review.
[Tagged backup with a shared GGUF and MLX source ID](target/verification/java-local-model-preferences/java-model-fixture-source.json)
[Native adoption and three-platform regression results](PORTING-PARITY.md#december-3-java-default-and-embedding-model-selections)
[Tagged runtime settings](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/model/GlobalSettings.java#L3542-L3560) · [Tagged local model default](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/LocalModelManagerPane.java#L1954-L2000) · [Rust runtime backup policy](src/ai_manager/local.rs) · [Rust model metadata hints](src/ai_manager/java_models.rs)

The snippet migration chooser saves a language target and an automatic
selection toggle. Java backup restore fills these two native preferences
independently. The dedicated Migrate Script action preselects a saved,
eligible language when automatic selection is enabled. Security Fix and
Apply Analysis offer the saved language as an explicit action. Platform
selection belongs to the current request. The operator separately reviews
the model request and any proposed source change.
[Tagged Java selector](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/TargetLanguageSelector.java#L273-L324) · [Assistant](src/workspace/snippet_access/ai_assist.rs) · [Analysis apply](src/workspace/snippet_access/analysis/apply.rs)
[Tagged archive, Mac desktop and three-platform results](PORTING-PARITY.md#december-3-java-snippet-migration-defaults)

The first focused follow-up on `5e1f817` verified native migration for
`connectionRetriesEnabled` and `autoReconnectEnabled`. The tagged Java
application has no conventional
accessor calls outside `GlobalSettings` for nine of the 81 fields. Four
have recorded legacy dispositions for menu visibility, Quick Connect
timeout and retries, and the snippet preview divider. Java replaced
`defaultPromptHookEnabled` with `shellIntegrationEnabled`, which Rust
already restores. The Java file editor takes its colors from terminal
defaults. Its local color variables are independent of the two unused
global editor color accessors.

Two fields have indirect consumers. Java normalizes `aiApiUrl` and its
legacy model and key into an AI profile during settings initialization.
The Rust archive reader also accepts the XML before Java has normalized
it. An empty or omitted named profile list can now produce an inactive
`legacy-default` draft. It uses the same destination validation as named
profiles and reports the old encrypted key as omitted. A present named
profile list takes precedence. The additive restore fixture covers fresh
and populated profiles and repeated import. All 38 related tests passed
on each of the three ARM64 platforms.
[Java normalization](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/model/GlobalSettings.java#L4216-L4231) · [Rust profile reader](src/ai_manager/profiles/java_backup.rs) · [Archive restore fixture](src/profile_backup/restore/java_ai_tests.rs) · [Native checks](PORTING-PARITY.md#legacy-java-global-ai-profile-restore)

A saved SFTP sudo-password allowance is read through
`isSftpSudoEditStoredPasswordAllowed(connectionId)`. Restore preview now
reports saved allowances that require fresh review on the native route.
It also reports Java backup directory, last path, password credential
and OpenPGP key assignments that need local selection. Backup retention,
interval and encryption mode are portable defaults. Java `PASSWORD`
selects AES-256 ZIP and `GPG` selects OpenPGP when the destination profile
has no saved backup settings. The restore preview names the archived mode.
Continue the accessor inventory for persisted behavior, native equivalents
and device-local authority.
[Java SFTP opt-in](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/java/de/kortty/ui/SFTPManagerTab.java#L7137-L7175) · [Restore report](src/profile_backup/java_migration.rs) · [Native checks](PORTING-PARITY.md#december-3-java-sftp-approvals-and-backup-device-settings)
[Tagged Java encryption values](target/verification/java-backup-encryption-mode/tagged-java-mode.log)
[Field-to-source report](target/verification/porting-native-auth-runtime/migration-field-triage.json) · [Retry migration](PORTING-PARITY.md#december-2-global-ssh-connection-retries) · [Automatic reconnect](PORTING-PARITY.md#december-2-automatic-ssh-reconnect)

The pinned Java connection settings have two distinct runtime controls.
`connectionRetriesEnabled` chooses between a single connect attempt and
the profile's retry count. `autoReconnectEnabled` arms the retry timer
after an established terminal connection is lost. Java uses delays of
3, 5, 10, 20, 30 and at most 60 seconds and stops on a permanent failure.
The Terminal settings page applies the global retry gate to interactive
SSH launches and preserves the profile's timeout and keepalive. Disabling
the gate allows one TCP attempt. Java backup restore fills an unset
native preference. Existing native profiles retain their attempt count.
The Java XML reader uses four attempts for missing or nonpositive counts
and 15 seconds for an omitted timeout. Explicit supported values remain
authoritative, including a single attempt in Rust-generated XML.

An authenticated terminal now reports transport loss separately from
terminal exit and other errors. The isolated SSH worker preserves that
reason after delivering already queued output. Regular shell exit and
local cancellation retain their own states.
[Transport loss verification](PORTING-PARITY.md#december-2-ssh-terminal-transport-loss)

The Terminal page now exposes automatic SSH reconnect. A running
saved, Quick Connect or Teamwork session with reusable credentials and
trusted host keys arms the post-loss timer when its transport fails.
The timer follows the Java delay sequence, and reconnect transfers
history into the same pane. Each background dial rechecks trusted pins,
registered keys and applicable saved or Teamwork definitions. The pane
offers Cancel reconnect, and a permanent failure stops the sequence.
Manual and project reconnect retain their own launch paths. Java
backup restore fills an unset native preference.

Native Windows ARM64, Fedora ARM64 and Apple Silicon verified live
transport loss and recovery through a pinned OpenSSH jump with separate
key files. The same platforms verified Vault-backed key passphrases,
the locked-Vault stop, fresh passphrase entry and Teamwork catalog
removal between authentication and pane replacement. Subsequent live
checks verified Vault-backed passwords and fresh server keyboard-interactive
challenges after loss on all three platforms.
[Quick Connect and Teamwork verification](PORTING-PARITY.md#december-2-quick-connect-and-teamwork-ssh-reconnect)
[Forwarded loss verification](PORTING-PARITY.md#december-2-forwarded-ssh-transport-loss)
[Credential and catalog verification](PORTING-PARITY.md#december-2-ssh-reconnect-credential-and-catalog-checks)
[Live password and keyboard-interactive results](PORTING-PARITY.md#december-2-live-ssh-password-reconnect-and-windows-runtime-repair)
[Java Settings controls](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SettingsDialog.java#L1225-L1230) · [Java attempt selection](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/TerminalView.java#L8385-L8402) · [Java reconnect lifecycle](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/TerminalTab.java#L1392-L1459) · [Rust retry loop](src/ssh_worker/connect.rs) · [Rust reconnect routes](src/workspace/ssh_access/reconnect.rs)

`lastQuickConnectTimeout` and `lastQuickConnectRetries` are serialized
Java fields whose accessors have no application call sites in v2.26.0.
They require no migration. Per-profile startup values are independent.
[Java legacy accessors](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/model/GlobalSettings.java#L4431-L4444)

The signed Java v2.26.0 package produced a mixed AES-256 backup on this
Mac. In fresh and colliding profiles, the additive transaction bound
one reviewed password to its exact new SSH route and omitted the missing
credential reference. The colliding profile kept its existing route,
folder isolation, local job and different vault password. Scheduler
reported the conflicting job and its dependent. Replay kept the saved
connection, Scheduler and vault identities. [Mixed restore](PORTING-PARITY.md#november-26-mixed-tagged-java-backup-restore)

- Java `encryptedAiTavilyApiKey`, `encryptedAiBrightDataApiToken` and
  `encryptedAiBraveSearchApiKey` can fill empty native vault slots after
  Java password review. The tagged backup verified the exact destination
  values, a retained local conflict, repeated review and managed Internet
  denial on this Mac. Provider service verification remains separate.
  [Global credential restore](PORTING-PARITY.md#november-26-java-global-web-credential-migration)
- Java `isolationMode` distinguishes inheritance from explicit `none`.
  The backup importer maps `connectionGroupIsolation` to exact new folders
  and stages other entries for review. `connectionIsolationDefault` and
  `temporarySshKeyEnabled` become Security page proposals. Existing native
  choices retain their authority, and the managed minimum applies at
  launch. Native fixtures cover restore and replay of these settings.
  Windows ARM64 verified the managed display and the blocked below-minimum
  proposal. This Mac verified Save and restart for both proposals, plus
  Cancel with explicit native choices. Verify the remaining native
  platforms. Credential review can seal supported key material for an
  eligible new profile during [Java temporary-key restore](PORTING-PARITY.md#november-23-java-temporary-ssh-key-restore).
  [Java backup security checkpoint](PORTING-PARITY.md#november-23-java-backup-security-settings)
- Java restore maps `maxBackupCount` and `autoBackupInterval`. At desktop
  startup these values initialize absent native backup settings. Existing
  settings take precedence. This Mac verified Daily and unlimited retention
  after restart and ran the imported schedule after choosing an owned native
  destination and archive credential. The run authenticated as a native
  encrypted backup and preserved the previous backup byte for byte. Replaying
  the same Java archive preserved a saved Off schedule, retention of seven,
  the native destination and credential, and the recorded run history.
  [Java backup settings](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/model/GlobalSettings.java) · [Native preferences](src/profile_backup/preferences.rs) · [macOS acceptance](PORTING-PARITY.md#november-26-java-backup-schedule-and-retention-on-macos)
- ASCII Art applies restored `asciiArtPictureSize`, `asciiArtImageSize`,
  `asciiArtCopyCommentStyle`, `asciiArtCopyPrintStyle` and `asciiArtCopyGap`
  when the dialog opens. Saved native values take precedence. The import
  uses Java's print-style precedence when both imported formats are active.
  This Mac verified independent imported picture sizes and copied a local
  PNG with the imported Python format. After replay and restart, the
  compact dialog kept both saved native sizes and the zero-gap comment
  setting. Both clipboard outputs matched the tagged Java formatter byte
  for byte when given the same raw preview.
  [Java controls](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/AsciiArtBannerDialog.java) · [Native preferences](src/workspace/ascii_art.rs) · [macOS acceptance](PORTING-PARITY.md#november-26-java-ascii-art-settings-and-clipboard-on-macos)
- Java restore resolves `snippetWorkspaceOpenTabs` and
  `snippetWorkspaceActiveTab` against the merged snippet library. Exact
  matches can have different native IDs. Missing or divergent records are
  skipped, and any existing native session takes precedence. This Mac
  verified ordered tabs, the active remapped tab, and local source precedence
  in the native manager. After replay and restart, the compact window kept
  the locally selected session and resized divider. The global
  `snippetWorkspaceLibraryDividerPosition` fills an unset Rust library-divider
  preference. The deprecated manager preview divider has a separate disposition
  below. [Native tab state](src/snippet_window/session.rs) · [macOS acceptance](PORTING-PARITY.md#november-26-java-snippet-workspace-adoption-and-replay-on-macos)
- The snippet library now has resizable Name, Language, Category,
  Operating System, Tags, Executable, Favorite, Lines, Modified and Uses
  columns. The header remains visible during vertical scrolling. A
  horizontal scrollbar makes the
  full row available in a narrow library pane. Widths save on drag
  completion and the Java `snippetManagerColumnWidths` field fills
  individual unset native widths. Private Java library migration preserves
  favorites, use counts and creation, modification and last-used timestamps.
  The Lines column follows Java line endings. Resolved saved-snippet copies
  and accepted terminal input update the usage count. Incognito sends
  leave usage history untouched. The default order puts favorites first
  and then sorts by descending usage and name. Usage refreshes preserve existing
  visible row positions in default order. Headers cycle through ascending,
  descending and default order. A toolbar or row context action can toggle
  all marked snippets in one save. The analysis status column and filters
  show open findings, stale reports and pending reviews. Status uses the
  latest report against the saved source and surfaces older pending
  reviews and retained unsaved results. A successful native snippet save
  records matching accepted runs with the source, so their saved status
  survives source-history retention. Legacy reports can also use current
  or retained source versions as evidence.
  This Mac verified migrated columns and statistics, header sorting, both
  scroll directions, table-header anchoring, batch favorites via the row
  menu, a saved-snippet copy, and a row dragged into a local folder.
  Replaying the Java backup preserved the changed width and exact library,
  and the compact window exposed the rightmost columns and the folder.
  With saved reports, this Mac verified analysis status sorting and the
  Open findings, Stale analyses and Pending reviews filters. Pending reviews
  included an older review and a retained unsaved result. Saving a snippet
  moved it into Stale analyses immediately. The compact window retained
  the result after restart. The compact editor scrolls with its version
  controls and keeps Save and Close in view. At the minimum size, the
  library actions scroll independently of the snippet list. Both sizes
  passed on this Mac. Continue on the outstanding native platforms.
  [macOS library acceptance](PORTING-PARITY.md#november-26-java-snippet-library-metadata-and-interaction-on-macos)
  · [Saved report filters](PORTING-PARITY.md#november-26-saved-snippet-analysis-filters-on-macos)
- The snippet library can insert a resolved snippet at the caret of a
  hosted file editor or a native editor opened from its main window.
  The variable prompt keeps the chosen target and uses `${cursor}` to
  place the caret. Verify the desktop gesture and focus transfer.
  The separate terminal action edits declared variables and passes one
  positional argument per nonblank line to Bash, Python, Perl or Ruby
  through the existing POSIX terminal route. It binds the target pane
  before review and records one use after terminal input is accepted.
  Verify the dialog and delivery in a native POSIX terminal and an SSH pane.
  [Java library actions](https://github.com/chardonnay/korTTY/blob/v2.26.0/src/main/java/de/kortty/ui/SnippetLibraryPane.java)
- Java `workflowHeaderDefaults` fills unset workflow script header defaults
  for the eight generation languages. Each reference requires an exact
  backed Script-Header snippet in the installed catalogue. Restore can
  map an identical native copy to its current ID. Existing language choices,
  including managed references, take precedence. Language mismatches and
  policy-disabled custom headers are excluded. Verify the chooser and
  generated draft on native desktops.
- Java `aiRequestTimeoutMinutes` imports values from 0 to 1,440 minutes.
  Zero disables the profile request timeout. Connection setup, managed
  model startup, provider metadata probes, explicitly bounded workflows
  and the CLI process ceiling retain their limits.
  Java `aiCodeTextDefaultLanguage` imports codes
  available in AI Manager, including Auto. Each field fills only an unset
  native value. The import preview reports unsupported values. Verify
  indefinite HTTP requests, cancellation and inherited timeouts on the
  remaining native platforms with configured providers.
- Java `preventSystemSleep` fills the unset native power preference.
  On Windows and macOS, opted-in sleep prevention observes active model
  completions, configured CLI requests and embedding requests alongside
  terminal and Scheduler activity. Overlapping requests keep the work
  signal active through the final completion. Verify the OS assertion
  and release with real requests on native desktops.
- The snippet editor respects `aiSnippetEditorAdditionalInstructionsEnabled`
  for assistance, translation, analysis, apply, verification, and
  modularization. Java restore fills the preference when the local value
  is unset. Verify the setting and reviewed requests in native desktop
  windows with a configured provider.
- The alternatives, AI diff, syntax review, description draft and standalone
  security report have independent font controls. Java restore fills unset
  `aiAlternativesFontSize`, `aiDiffFontSize`, `aiReviewFontSize`,
  `aiDescribeFontSize` and `securityReportFontSize` preferences within each
  view's bounds. New AI Chat tabs and recorded chat transcripts start with
  the saved `aiResultFontSize`, defaulting to 13 px. Private chat zoom applies
  for the life of that chat.
  An alternative can be expanded, copied by selection, and opened in the
  existing diff approval flow. Apply proposals and generated modules share
  the AI diff font. The diff and review surfaces support the Java zoom
  shortcuts. Verify preview interaction, chat and review zoom, and
  persistence after reopening on native desktops with a configured provider.
- The Agent activity panel and plan view have independent zoom controls
  and 13 px defaults. Restore fills unset `terminalAgentPanelFontSize`
  (10–20 px) and `terminalAgentPlanFontSize` (10–22 px), including
  fractional values. The activity panel uses its saved size when the
  remember option is on. Restore uses the Java
  `terminalAgentRememberPanelLayout` flag for that option. Plan zoom
  also accepts the primary modifier with plus or minus. Private runs
  keep zoom changes in memory. Verify both views, dock and floating
  layouts, keyboard focus and restart persistence on native desktops.
- The bottom Agent activity dock supports vertical dragging and a
  remembered height. It requests a 230 px default, enforces a 130 px
  drag minimum and fits the panel to leave room for the terminal.
  Java backup restore fills unset height, initial collapse and expand-all
  options. Startup collapse applies to the main, bottom and floating
  activity surfaces. Expansion exposes hidden entries in selectable
  histories. Verify the controls on reopening and on smaller screens.
- Quick Connect remembers its expanded Connection settings, Terminal
  Appearance, Terminal log and Terminal Effect sections. Java restore
  fills unset `quickConnectExpandedSections` and last effect speed.
  The effect picker applies an available effect and fractional speed
  to new terminal sessions and can save them with new SSH, local shell and serial
  profiles. Connection Manager can edit effects on saved local shell and
  serial profiles. The korTTY XML interchange preserves both with their
  fractional speeds. An explicit quick launch choice takes precedence over
  the saved or source pane effect. Verify the rendered effects and pinned
  SSH launches on native desktops. The separate Quick Connect AI section
  selects an available profile and connection skills for the new pane.
  New SSH, local shell and serial profiles can save the selection. Verify desktop
  selection, reopening, and the reviewed request with a configured provider.
- Quick Connect offers theme, font family and size, foreground and background
  colors, and the terminal-color switch. It remembers the last appearance
  and imports the supported fields of Java `lastQuickConnectTerminalSettings`
  when the Rust preference is unset. Supported appearance values can travel
  with new SSH, local shell and serial profiles. Verify rendered colors, font controls
  and reopening on native desktops.
- Java `aiDiffDialogSummaryDividerPosition` fills the unset native
  summary divider. Alternative and migration reviews and staged snippet
  and folder applies share the position. Reviews with a summary and a
  comparison have a vertical resize grip. The initial height follows
  the amount of summary content within the available space. Completing
  a drag saves the preference. Verify dragging, focus and reopening on
  native desktops.
- Java application log retention and the update check interval now fill
  individually unset native fields using the pinned Java bounds. A saved
  disabled update preference can fill an unset field. A saved enabled
  preference is shown in Rust update settings for review and requires the
  existing native opt-in and Save. Java log folder paths require selection on
  the current machine. Old update timestamps and prompt state belong to the
  Java release channel. Java telemetry consent does not opt in to Rust
  telemetry. Verify the displayed preferences in the native settings window.
- The six Teamwork global fields now restore as inactive suggestions. Teamwork
  Settings can copy one proposed source at a time into the native editor as a
  disabled entry, retaining its Java source ID in the proposal. The editor
  checks duplicate source origins and requires a valid native path or Git URL
  before saving. Apply the proposed default interval explicitly. The Java
  credential ID, key ID, username and temporary-key preference are visible in
  the Teamwork view of Connection Manager. Its Java mapping picker offers local
  vault passwords and registered keys by the imported method, and carries the
  Java username into a selected key draft. The existing Apply step checks the
  current local choices and saved state before committing. Verify restore,
  source activation and authentication mapping on native desktops.
  Interactive SSH and SFTP can now retain password, key and temporary-key
  defaults together. They select the first available method in that order
  before opening the login form. The native password must cover the selected
  endpoint. Existing single-method defaults remain readable. Verify the
  configured fallback and vault-unlock interaction on native desktops.
  The Rust Scheduler accepts explicit Teamwork routes and groups including
  their descendants. Shared groups are scoped to a single source. Local jobs
  retain their numeric connection IDs and string group paths. A shared job
  binds its source origin, external ID, exact group, route, effective login,
  local authentication reference and approved host-key pin. Enabled shared
  files are re-read at firing, and Git sources use the last synchronized
  catalog. Hidden routes and changed routes, membership or pins block the
  saved selection. Eligible scoped vault passwords take precedence over
  registered keys. Teamwork temporary keys remain interactive. Scheduled
  local profiles use the [saved target and jump-host key bindings](PORTING-PARITY.md#scheduled-ssh-and-rsync-with-temporary-keys).
  Commands, scripts, snippets and SFTP operations including folder sync use
  the new target resolution. For a shared jump host, save one direct local
  SSH profile with the same host, port, username and authentication method.
  The scheduler binds that profile's unattended login and both host-key
  pins. Re-select the route after a login or host-key change. Apple Silicon
  verified saved Teamwork Agent and Swarm key-authenticated jump routes.
  Vault-password routes still need native acceptance. Rsync review and firing bind the
  complete shared route, with revalidation before connection and protected
  publication.
  Protected files, folders, archives and metadata actions use the Teamwork
  route in their existing single-target review and execution paths. A
  Teamwork target can use a vault sudo password scoped to its exact SSH
  account. Local connection-group sudo fallback applies to local targets.
  Ownership lookup reviews the shared route and pinned host key. Verify
  these paths with the native protected helpers. Agent and Swarm review the
  selected shared routes again after a membership or pin change.
  [Teamwork and saved follow-up checks](#saved-teamwork-swarm-follow-ups-and-app-exit)

  Java backup restore excludes rows marked
  as Teamwork from local profiles and credential bindings. The source group
  inventory retains these rows so restore cannot silently shorten a group
  to its local members. Java Scheduler restore can match source-marked
  rows to active native Teamwork sources using the backed source ID and
  configured origin, exact original SSH endpoints, group, current local
  authentication and pinned host key. Mixed groups preserve Java target
  order after an exact membership check. Managed server and isolation
  restrictions apply during target matching. The import stages disabled
  jobs and rechecks the shared routes before starting publication.
  Imported archive and sudo drafts can be adopted on the exact reviewed
  Teamwork routes. Existing native action reviews still apply. The
  registered-key case now passes native restore and startup membership
  checks on Apple Silicon, Fedora X11 and Wayland, and Windows ARM64. The
  scoped Vault-password case also passes mixed-group restore and manual
  command execution against a pinned SSH fixture on those desktops. Java
  backups without usable source and connection metadata still require
  manual Scheduler target selection. The protected ZIP case also passed
  on a saved local route using pinned OpenSSH and the installed helper.
  Verify protected archive and file actions on the exact shared routes.
  [Registered-key restore](PORTING-PARITY.md#december-4-java-scheduler-teamwork-group-restore-on-arm64) · [Vault-password restore and firing](PORTING-PARITY.md#december-4-java-scheduler-teamwork-vault-password-restore-and-firing-on-arm64)
  `TeamworkSourceConfig.readOnly` is documented as informational in Java and
  is not a missing write-back feature. Its `policyManaged` field is transient
  and must not become policy authority through restore. The wider global-field
  inventory remains open.
- Java `aiSkillsEnabled`, `aiSkillAutoDetectionEnabled`, `aiSkillAutoCreate`
  and `aiSkillStatisticsEnabled` now import as four independent, inactive
  suggestions for the existing native Skills switches. Explicit adoption
  retains the automatic-selection confirmation, managed learning/statistics
  overrides and read-only restrictions; normal Save establishes runtime use.
  Additive replay preserves earlier hints and native preferences. Invalid or
  duplicate fields are reported separately. Apple Silicon and Fedora ARM64
  passed the three new fixtures, 340 AI Manager tests, 147 profile-backup tests
  and 246 Agent tests. Windows ARM64 application/test Clippy passed. The
  [four-field semantic audit](PORTING-PARITY.md#java-ai-skill-preferences-after-pr-7)
  records the exact mappings and pinned reference. Native desktop/cross-host
  adoption and complete field-by-field reconciliation remain open. See the
  skill-preferences entry in PORTING-PARITY.md.
- `terminalAgentConfirmMutatingCommandSets` now imports as an inactive hint and
  can be adopted explicitly in AI Manager. The native preference defaults to
  false, matching Java, and controls whether a command review can grant
  continuation for future ordinary commands in the same run/target. Standalone
  and per-target Swarm reviews expose that explicit action. Grants bind the
  current profile revision and saved settings, and require managed Allow mode.
  Pause, failure, elevation requests, profile/settings changes and run closure
  end the grant. Background dispatch checks it again before starting a command.
  Windows ARM64 Clippy and targeted native Apple Silicon/Fedora Agent,
  scheduler and AI Manager tests passed; see the confirmation entry in
  PORTING-PARITY.md. Native desktop interaction and live SSH acceptance remain
  open. Automatic read-only dispatch now uses Java's command-shape checks plus native
  command-word checks after an explicitly reviewed, successful probe. Explicit
  model confirmation requests remain marked for review. Outside an explicitly
  permitted root bypass, inline `ask=true` and the per-run checkbox prevent
  automatic dispatch and continuation grants.
  Targeted native Apple Silicon/Fedora Agent, backend, Scheduler-Agent and
  AI Manager tests passed for these paths, as did Windows ARM64 Clippy. See the
  automatic-dispatch entry in PORTING-PARITY.md. The inline root-bypass option is now implemented with the current policy,
  profile and credential controls. Its grants share revocation with background
  copies, and pause invalidates pending approved-directory replies. Native
  Apple Silicon/Fedora fixtures and 246 Agent tests passed, alongside backend,
  Scheduler-Agent and AI Manager selections. Windows ARM64 Clippy passed.
  Live SSH root execution and password interaction remain acceptance requirements.
  See the root-bypass entry in PORTING-PARITY.md for snapshot and cleanup records. The native ordinary-command grant
  does not bypass elevation or password approval.
- Java `terminalAgentExecutionEnabled` now imports as an inactive AI Manager
  hint. Explicit adoption and Save control a native execution switch whose
  default remains true, matching Java. Agent Run, executing Swarm and scheduled
  Agent diagnostics enforce it; Ask, planning and ordinary snippets retain
  their separate policy checks. Existing runs are cancelled on reconciliation.
  Background Agent dispatch and scheduled execution reread saved settings
  before dispatch, including previously approved commands. Policy restrictions
  continue to apply. Windows ARM64 application/test Clippy passed with warnings
  denied. Apple Silicon passed the explicit gate fixture, 236 Agent tests
  (three ignored), 27 Agent backend tests, 58 Scheduler-Agent tests and
  335 AI Manager tests (12 ignored). Native desktop, live SSH revocation and
  other target runtime acceptance remain open. See the Agent execution entry
  in PORTING-PARITY.md.
- Java `aiMemoryEnabled` and `aiMemoryLearningMode` now import as
  independently optional, inactive AI Manager hints. Java and Rust both
  support Propose and Off. Missing fields preserve native values; malformed
  fields are reported independently without dropping a valid sibling.
  Additive replay fills only absent hint fields. The Memory page provides
  separate explicit adoption actions, with the current feature, read-only
  and managed learning-policy guards. The token budget is unchanged by these
  actions. Only the normal Save affects the loaded runtime configuration.
  Windows ARM64 application/test Clippy passed with warnings denied. Apple
  Silicon passed the explicit persisted-runtime fixture, 86 Memory tests and
  333 AI Manager tests (12 ignored). Native desktop adoption and the wider
  Memory migration acceptance remain open. See the Memory activation entry
  in PORTING-PARITY.md.
- Java `sessionJournalSemanticSearchEnabled` now imports as an inactive
  AI Manager suggestion. Explicit adoption and Save establish the native
  default for preparing cross-journal questions. Enabled preparation uses
  the configured local embedding model with masked query/search cards, keeps
  the evidence review before answer dispatch, and falls back to lexical
  ranking if no model is available. The preparation view names the embedding
  model and describes the data sent. Configuration changes cancel stale
  preparations. The setting is searchable in AI Manager. Windows ARM64
  application/test Clippy passed with warnings denied. Apple Silicon passed
  the explicit semantic-preparation fixture, 617 Journal tests (12 ignored)
  and 330 AI Manager tests (12 ignored). Native desktop/provider acceptance
  remains open. See the semantic search entry in PORTING-PARITY.md.
- Java `terminalAgentCommandName` and
  `terminalAgentCommandNameCaseInsensitive` now import as independently
  optional, inactive AI Manager suggestions. Additive replay fills missing
  hint fields without replacing native preferences. Explicit adoption changes
  the name/case settings and preserves the shortcut enablement switch; the
  normal Save performs the concurrent-configuration check. Rust now accepts
  names up to 8 KiB instead of 32 bytes, with the same ASCII character rules
  as Java. The capture budget includes the full alias and prompt budgets.
  Java names beyond this bounded input contract are reported as omitted.
  Windows ARM64 application/test Clippy passed with warnings denied. Apple
  Silicon passed 615 Journal tests (12 ignored), 328 AI Manager tests
  (12 ignored) and 36 shortcut tests (one live SSH case ignored), including
  persisted adoption and actual local-shell input with a longer custom name.
  Desktop adoption and live SSH acceptance of an imported custom name remain
  open. See the Agent command migration entry in PORTING-PARITY.md.
- Java `aiMemoryMaxTokens` now imports as an inactive AI Manager suggestion.
  The reader follows Java's 500–4,000 token bounds; malformed values are
  reported as omitted. Additive replay preserves an existing hint and all
  native Memory settings. Explicit adoption changes only the proposed token
  budget, observes the current managed cap and leaves Memory enablement and
  learning unchanged. The normal AI Manager Save persists the choice and
  rejects a concurrently changed configuration. Windows ARM64 application/test
  Clippy passed. Apple Silicon passed 41 Memory tests, eight AI backup tests,
  27 Java profile-import tests and 615 Journal tests (12 ignored). The tests
  cover portable replay, native preference preservation, invalid values,
  explicit adoption and live policy limits. Native desktop adoption remains
  open. See the Memory budget entry in PORTING-PARITY.md.
- Journal summary interval and automatic-title preferences now import as
  inactive, independently optional suggestions. Interval values follow Java
  bounds (1–240 minutes). Additive replay fills missing suggestion fields
  without replacing existing ones. Adoption in Journal summary settings
  rechecks the imported source at Save, retains native settings until explicit
  adoption, and does not enable summaries or grant outbound title requests.
  Windows ARM64 passed 609 Journal tests (10 ignored), seven AI backup
  tests and 27 Java profile-import tests, including adoption, changed-source
  rejection, bounds, omission reporting and portable replay. Application/test
  Clippy passed with warnings denied. The later Apple Silicon Memory-budget
  snapshot also passed the Journal adoption fixtures in its 615 Journal tests
  (12 ignored). Native desktop adoption and remaining cross-host acceptance
  remain open. See the Journal preferences entry in PORTING-PARITY.md.
- Scheduler dependency diagram orientation and Auto, Light, and Dark color
  mode now restore from Java into individually unset fields. The native view
  reads the saved settings, and changes in the diagram persist for the next
  view or restart. Auto follows the native system theme. Verify import,
  native interaction and export on the remaining targets. Windows ARM64
  passed both focused preference tests and 207 Scheduler tests (one ignored).
  [Scheduler record](PORTING-PARITY.md#scheduler-diagram-preferences-after-pr-7).
- The Scheduler journal's table/detail divider accepts the saved Java
  position when the native field is unset. Rust starts at 72 percent for a
  fresh profile, clamps drags between 20 and 90 percent, and saves the position
  after a brief pause or at shutdown. New hosted and separate Scheduler views
  read the saved value. Verify dragging and reopening in native desktop views.
- Java's `sessionJournalLiveTailHeightVh` maps to the native Live Journal
  dock's log allocation when the native preference is unset. The dock
  exposes a height slider from 15 to 85 percent of the space shared by
  the timeline and output. It saves the profile preference on release
  or after a short pause and preserves it when reopening the log.
  Verify the control and anchor behavior during a live desktop capture.
- Java's `journalLivePanelPlacement`, `journalLivePanelWidth`, and
  `sessionJournalViewerEditDividerPosition` fill unset native layout
  preferences independently. The importer applies the native width and
  editor split limits. Saved native values win on restore and replay.
  Verify the imported placement, width and editor divider on native
  desktops after restarting kortty.
- The explicit Java window bounds for Journal Manager, Journal Viewer and
  Screenshot Editor now restore as independent placement fallbacks.
  Existing native per-dialog bounds take precedence. Detached windows
  apply the native screen placement and size limits. Verify all three
  dialogs on native desktops, including an unplugged secondary monitor.
- Imported Java dialog bounds cover AI Manager, Saved Chats, ASCII Art,
  Snippet Manager, Job Scheduler, the Guide Viewer, and the Agent
  workflow script. Exact named keys also cover Settings, Quick Connect,
  connection management, credentials, Teamwork, badges, known hosts,
  SSH keys, log files, recording management and replay, session
  processes, shell integration, environments, terminal effects,
  snippet comparison, highlight rules, and the three Journal dialogs
  with named geometry. Duplicates and unknown keys are reported as
  omissions. Existing native placement wins. Verify hosted and detached
  openings on native desktops after restore. Five separate placements
  now cover the detached Snippet Editor, AI diff, alternatives, custom
  improvement and language migration. Native placement, owner focus and
  restart checks remain open. [Snippet dialog geometry](PORTING-PARITY.md#december-3-snippet-dialog-geometry)
- Java's last main-window bounds, maximized state, and Dashboard
  visibility now restore as startup fallbacks. Active fixed bounds and
  the native last-window record take precedence within their respective
  settings. The local remember-geometry and remember-Dashboard switches
  still apply. Verify restart, maximization, and display changes on
  native desktops.
- Java `sessionRestoreMode`, `sessionRestoreScrollback`, and
  `sessionRestoreScrollbackLines` now restore as independent suggestions.
  The backup preview identifies them separately. In Window settings,
  **Use imported settings** copies the available values into the draft.
  Save applies the draft through the existing managed mode and output
  checks. The native vault requirements still govern encrypted output.
  Verify adoption, restart, and vault-unlock behavior on native desktops.
- Java's `fileBrowserPosition`, `fileBrowserWidth`, and
  `fileBrowserShowHidden` now restore as local file browser defaults.
  Existing native side and width take precedence. An older native dock
  file can still inherit the newly persisted hidden-files choice until
  the user changes it in Rust. The Java last-root path is reported as an
  omission and requires selection on this device. The native file
  browser now remembers the last folder it opened successfully on this
  device and falls back to the home directory if the folder disappears.
  Verify local navigation and restart on native desktops.
- The SFTP file comparison AI panel supports the Java 9–32 point font
  range and 13-point default for questions and answers. The ordinary
  view saves changes as a global preference for newly opened SFTP views.
  Incognito changes remain local to the view. Java `sftpDiffAiFontSize`
  fills the unset native preference with Java's clamping behavior.
  Verify the font controls and reopen behavior on native desktops.
- The SFTP Manager remembers the local and server hidden-entry toggles
  independently for newly opened standalone, attached, and project views.
  Java `sftpShowHiddenLocal` and `sftpShowHiddenRemote` fill unset choices.
  Both panels show hidden entries by default. Changes in incognito views
  stay in the view. The focused file listing accepts Command+Shift+Period
  on macOS and Ctrl+Shift+Period on Windows and Linux. Verify restart and
  the toggles in standalone and hosted views on native desktops.
- Command+L on macOS and Ctrl+L on Windows and Linux focus the active
  SFTP pane's path field and select its existing path. The same field
  handles ordinary editing and navigation. Verify the shortcut with
  native keyboard focus in standalone and hosted views.
- The focused SFTP list accepts F2 for Rename and Delete or
  Command/Ctrl+Backspace for the existing Delete confirmation. The keys
  share the buttons' availability checks. Rename requires a single
  selection. Delete accepts multiple selected files, links or empty
  folders in either pane and shows the directory and selected names.
  The worker checks the selection before starting and reports partial
  completion if an operation fails. Running deletion has a Stop action
  and a close confirmation. Cancellation stops before the next removal.
  The result distinguishes confirmed removals from a server removal
  whose reply was lost. Recursive deletion previews regular files,
  folders, server symbolic links and recognized POSIX special entries,
  whether selected directly or included in a selected server folder.
  A mixed selection containing a special entry can be reviewed for
  deletion. Queued and drag transfers require every selected entry to
  be copyable. Recursive deletion revalidates the reviewed snapshot
  and removes children before their parents. Server links are removed as
  entries using their reviewed link targets, including dangling links.
  Recognized special entries are reviewed and unlinked using metadata
  without opening them.
  The reviewed path requires protected server directories and the SFTP
  POSIX rename extension. On Unix, local recursive removal also reviews
  links and recognized special entries without following or opening them.
  It verifies their identity and metadata through a private quarantine
  in the protected parent and restores a relocated entry on cancellation
  when its original name is vacant. Apple Silicon passed the native
  local link, FIFO and cancellation checks. Windows reviews local
  symbolic links and drive-path junctions by file ID and their reparse
  data. It holds the parent chain and removes the reviewed entry by
  handle. The review excludes volume mount points and unknown reparse
  types. Native Windows ARM64 passed junction removal and stale-review
  refusal. The fixture account could not create a Windows symlink.
  Fedora ARM64 passed local recursive deletion of links, a FIFO and a
  Unix-domain socket, and the authenticated OpenSSH server-side test.
  Verify Windows symlinks. Verify shortcuts,
  deletion review and cancellation in native standalone and hosted views.
  Apple Silicon passed recursive deletion against the native OpenSSH
  SFTP subsystem over pipes, including rejection of a stale review and
  a refreshed listing after removal. The regular SFTP
  Manager worker also passed the same review and removal scenario through
  native loopback OpenSSH on Apple Silicon with public-key authentication
  and a pinned host key. The same native test covered changed link
  targets, dangling links and preservation of a directory link's target.
  Separate runs covered a FIFO inside a selected folder and a FIFO
  directly selected with the folder. The worker refused confirmation
  after the FIFO became a file and removed a nested Unix-domain socket
  and the restored FIFO after a fresh review.
  macOS and Fedora ARM64 also passed the same worker test through a local
  OpenSSH jump, with distinct pinned keys for the jump and target server.
  Acceptance on configured deployment routes and with native desktop
  interaction remains open.
- The Java `showMenuBar` property has no runtime consumers in v2.26.0.
  The in-window menu toggle is session-only in both implementations, so
  a legacy stored value requires no import mapping.
- Java v2.26.0 declares the deprecated `snippetManagerPreviewDividerPosition`
  and the old `dashboardDividerPosition` in its settings models. Their
  accessors have no application consumers in the pinned source. The
  active snippet workspace and Dashboard retain their native layout
  handling.
- Java `asciiArtPreviewFontSize` fills an unset native ASCII Art preview
  size. The importer keeps fractional values and clamps finite sizes to
  the Java range of 6 through 40. Existing ASCII Art zoom settings take
  precedence. Verify the restored preview size and zoom controls in the
  native dialog.
- Java `snippetTranslationTargetLanguage` fills an unset native choice.
  A successful snippet translation review remembers the target for the
  next dialog and across restart. Other snippet actions use their own
  prompts. Verify the imported choice in the native editor and after a
  restart.
- Java `workflowSingleLanguageEnforced` fills an unset Workflow Script
  preference. It supplies the existing language restriction in the
  generated prompt. Native choices, including an explicit off setting
  saved by earlier builds, take precedence. Verify the restored checkbox
  and its reviewed prompt on the native desktop.
  [Workflow Script import verification](PORTING-PARITY.md#december-2-java-workflow-script-language-preference)
- Java `aiSnippetAlternativeSolutionCount` fills an unset native
  Snippet Editor preference. The reviewed request asks for up to 1–10
  distinct replacement candidates and defaults to three. A candidate
  opens the existing diff review before it can replace the selected
  range. Verify the choice, discard, apply and undo workflow on native
  desktops with a configured provider.
- Java's `aiAgentPanelPlacement` and `aiAgentPanelSideWidth` fill
  individually unset Rust Agent Design preferences. Regular pane
  history can use the design default or dock at the bottom, left, or
  right. The native Settings preview reflects the preferred side width.
  Inline history and the floating, adaptive and picture-in-picture
  arrangements retain their placement behavior. The View menu exposes
  the placement choices. A native divider previews the width during
  drag and saves it at completion for the still-current pane and
  layout. Verify menu navigation, drag, and restart on native desktops.
- Java's `defaultTerminalSettings` now fills unset native terminal font,
  initial dimensions, scrollback, SSH keepalive, bold mode, timestamps,
  color and cursor fields. Explicit `terminalCursorBlink` takes precedence
  over the blink encoded in older cursor styles. The Java customization
  flag gates ANSI and selection colors, and explicit native ANSI colors
  keep their individual entries. The Java global theme selection follows
  exact built-in and restored custom IDs. The separate theme-font flag
  restores when unset, and the Java base cursor style remains effective.
  Existing native selections and custom base colors take precedence.
  Edited built-in theme definitions restore under their original IDs
  when the native preset has no saved edit. Stock definitions need no
  local override. Java image paths are retained as inactive metadata.
  Verify inherited defaults and edited presets in desktop terminal sessions.
- Java's `defaultTerminalSettings.closeWithoutConfirmation` fills an unset
  native busy-terminal close preference. The separate global
  `closeActiveTerminalWindowsWithoutConfirmation` fills the independent
  Terminal Settings option for windows, application quit and tab batches.
  Its enabled value bypasses the ordinary terminal and Close All prompts.
  Active serial sessions and hosted editors retain their existing safeguards.
  Window close and application quit now include idle connected terminals
  when the global skip option is off. A single tab, pane, and the Close
  Other Tabs and Close Tabs to the Right actions use the busy-terminal
  rule. SSH without a known prompt is treated as busy. Saved and Teamwork
  connections can override the busy-terminal preference.
  Local busy detection uses the shell's live child processes, including
  background jobs, together with observed prompt and alternate screen
  state. Windows uses the terminal's job object. macOS and Linux query
  live children of the local shell. Flatpak host shells use terminal
  activity because the host process tree is unavailable through the
  sandbox-side launcher. Application quit asks for each affected window
  before closing any terminal sessions. Cancel discards the quit
  approvals. If a previously reviewed window gains a new or reconnected
  session, it needs another review. This Mac passed two-/three-owner quit,
  standalone local Window/Tab/Pane/Close Other Tabs and Normal/compact Close All
  checks with keyboard cancellation and fresh approval. Verify the remaining
  close routes on native desktops. Normal now also passes pinned idle SSH
  Tab/Pane/Window, busy Close Tabs to the Right and dirty local Editor quit
  guards; compact Primer Light passes SSH Window/Quit cancellation and fresh
  Quit approval. Normal and compact Primer Light now also pass a real saved
  SSH replacement after prior owner approval, preserving another owner's review
  and requiring renewed approval for the replaced stream. Serial sessions,
  hosted/remote editors, other transports and design/platform variants remain
  open.
  [Current close acceptance](PORTING-PARITY.md#november-27-native-ssh-reconnect-during-quit-review)
- The global SSH encoding preference now applies at connect and
  reconnect. Saved and Teamwork connection overrides take precedence.
  Rust preserves the emulation default when no override is saved.
  Java backups apply supported encodings only if
  `terminalEncodingConfirmed` was set. Older non-default choices
  appear as suggestions in Terminal Settings and require Save. Verify
  real input and output on configured SSH connections and reconnects.
- Java's Journal AI summary and screenshot analysis switches now import into
  independent native settings. Existing native choices take precedence.
  These settings gate the corresponding workflows, including scheduled
  summaries and automatic screenshot descriptions. They retain the existing
  requirements for a configured profile, managed policy, image input and
  reviewed routes or recording consent. Verify both controls in native
  settings and with a configured provider.
- Java's `swarmSessionJournal` now restores as an inactive suggestion in
  the interactive Swarm window. Explicit adoption copies recording, closing
  summary, retention, and deduplication choices into the current draft.
  Saving defaults remains a separate action. An imported summary profile
  stays unresolved until selected in the native editor. An exact source
  match from the same backup can prefill the existing profile suggestion.
  Verify the desktop restore, adoption and recording flow with a configured
  provider.
- Interactive Swarm journals offer optional input capture for reviewed
  commands. The recorder distinguishes output from command previews and
  uses the execution backend's start signal for local, attached SSH, and
  saved SSH targets. Probes and commands stopped before dispatch are
  omitted. Persistent defaults and Java adoption both retain the input
  choice. Known secrets are masked again at publication. Verify the
  desktop workflow on a live attached and saved SSH target.
- The saved Journal note translation language now fills an unset native
  preference using the existing native language validator. The migration
  preserves a native choice and trims Java's saved text. Apple Silicon passed
  the valid/invalid, replay and precedence fixture together with 613 Journal,
  206 Scheduler and four TLS tests. Windows ARM64 application/test Clippy
  passed. [Native record](PORTING-PARITY.md#scheduler-diagram-preferences-after-pr-7).
- Complete the remaining global-field inventory. Distinguish portable
  preferences from machine paths, transient geometry/history, provider
  secrets and execution/clipboard/Control/MCP consent. Explicit native
  adoption is required where a setting would grant new authority. JVM-only
  fields and the recorded product decisions need dispositions, not automatic
  copies into unrelated native fields.
- Keep Java model-registry adoption separate from native portable-backup
  model reattachment. Standalone and split GGUF registrations preserve model
  IDs through a reviewed local selection, structural validation, stored size
  checks, and a fresh local file fingerprint. Portable registrations contain
  no historical content digest. Vision pairs publish the reviewed weights
  and projector together as a private asset directory. MLX reattachment
  validates and reviews the local data files, matches saved filenames and
  sizes, and publishes them under the original model ID. Keep source paths
  and execution approvals local.
- Toolbar restore binds new profiles and unique existing profiles with the
  same imported settings. SSH matching also checks the main and jump routes
  and excludes unavailable authentication evidence. Group buttons require
  exactly the archived direct members. The restore binds the reviewed
  connection catalogue through restart without rewriting an unchanged
  catalogue. Unresolved Java connection and group buttons can be assigned
  to a saved target in the toolbar editor, in the original slot. Review
  other ambiguous group, connection and Memory identities where their
  import workflows still require it. Preserve reported collisions and
  incomplete archive mappings. Verify the desktop workflows.
- Java Scheduler restore can also reuse unique, exact saved SSH profiles.
  The imported jobs remain disabled. Group membership must match before
  the restore binds the archive's execution order to the saved profile IDs.
  The backup preview can explicitly assign unresolved SSH references,
  including group members, to saved profiles with matching main and jump
  routes. It can also assign an archived local group to a different saved
  path when every SSH member matches uniquely. Shared groups still
  require their original Teamwork source. The reviewed catalogue is
  checked at queue time and startup. The December 4 desktop case verified
  rejection of incomplete and wrong-route alternatives and confirmed
  explicit reassignment to a renamed group with complete membership.
  A second native case verified explicit direct reassignment with an
  exact main and jump route, rejection after the reviewed catalogue
  changed, and adoption after a fresh review. The separate startup case
  verified rejection after queueing, preservation on Back and recovery
  through confirmed discard and a new review. The separate mixed-group
  check verified source identity, target order and a startup membership
  change with a registered SSH key. The Vault-password case verified
  scoped adoption and manual firing of the imported command. Verify the
  remaining imported action combinations.
  [Renamed group acceptance](PORTING-PARITY.md#december-4-java-scheduler-group-reassignment-on-arm64) · [Direct route acceptance](PORTING-PARITY.md#december-4-java-scheduler-direct-route-reassignment-on-arm64) · [Startup recovery](PORTING-PARITY.md#december-4-java-scheduler-startup-rejects-a-changed-route-on-arm64) · [Teamwork restore](PORTING-PARITY.md#december-4-java-scheduler-teamwork-group-restore-on-arm64) · [Vault-password firing](PORTING-PARITY.md#december-4-java-scheduler-teamwork-vault-password-restore-and-firing-on-arm64)
- Keep residual Java regex semantics and resource limits as a bounded audit.
  The recorded 3,251-case comparison and UTF-16/Unicode/class/backreference
  work are implemented. Confirmed content-derived legacy highlight IDs
  upgrade in place. An ambiguous source-ID collision preserves the local
  rules and links and allocates a separate deterministic ID for imported
  references. The restore preview reports the collision and the reviewed
  mapping is checked at queue time and at startup. Verify the preview in a
  native desktop session.

Read-only analysis snapshot comparisons and preserved-diagram viewing are
implemented in `src/snippet_window/analysis.rs` and
`src/snippet_analysis/model/java_history.rs`. Their remaining work is restored
desktop inspection and reference-backed handling of unsupported syntax.

The archive reader recognizes `llm/models.xml`, `llm/mlx-models.json`,
`rag/stores.json`, `snippet-analyses/`, `memory/` and `stats/`.
The Java Memory importer accepts the global document, matching global history
and archives containing only global scopes. It preserves the original bytes,
screens them with native memory validation and leaves existing files intact.
For a newly inserted, unambiguous SSH, local shell, or serial profile, it
rebinds the connection document, dated history and a mixed archive whose
scopes all match. The pending restore ties these files to the exact
connection catalogue and rechecks managed policy. Java digest state and
reference approvals are excluded.
Retained snippet history offers read-only comparison between available base,
result, accepted and checkpoint snapshots from the same apply run. The
viewer displays preserved diagrams without a native analysis flowchart
using the bounded Mermaid renderer or the original source. Verify both
workflows in a restored desktop profile. Sources are
`src/snippet_window/analysis.rs` and `src/snippet_analysis/model/java_history.rs`.
Unmapped Java skill usage already restores by exact source ID.

Canonical hashed and supported legacy IDs already map Memory documents,
history and fully matched mixed archives to exact newly imported SSH, local
shell, and serial profiles. The backup preview supports explicit assignments
to existing saved profiles of the same type. It marks verified exact matches
and offers a single explicit selection action while keeping individual choices.
Colliding Java filenames are reported and omitted. Archives use complete IDs
and require every scope to resolve uniquely. The Rust AI Memory editor lists saved SSH, local shell, and serial
profiles.

Ordinary Java Scheduler upload, download and sync retain transfer intent
in disabled drafts. In the Action editor, choose a path on this device and
adopt either a file, new folder or reviewed folder comparison for a single
saved SSH route. Native publication and approval limits apply. Java's
automatic file/folder discovery and overwrite behavior need review where
the equivalents remain open under Q1. Ordinary server archive jobs restore
as disabled exact-route drafts. One Java action with several targets splits
into one draft per mapped route, preserving all split prerequisites. Adoption reviews the helper's
source basename layout, exclusion patterns, vacant destination and optional
local path. Password ZIP requires explicit selection of a local vault entry.
A Java rsync single-directory upload can adopt its named or contents layout
and merge or mirror a reviewed existing Linux receiver. A single-directory
download can adopt those same settings for a reviewed existing local receiver.
For a direct single-target file download, ordinary and passwordless
existing-file adoption prefills the literal Java local directory and remote
basename. Newly imported grouped downloads prefill per-route folders using
the original Java display name and connection ID prefix. File and named
directory placements include the source basename at the corresponding
native destination. Paths must fit the current platform and every route
requires fresh review. Portable backup retains the receiver mode and paths, strips the
device-local proofs, and restores these replacements as disabled jobs.
A combined draft can adopt ordered mixed sources, named and contents layouts,
and the original delete option. Adopted drafts keep both the job and the
schedule disabled. Verify these implemented adoption paths in native
Scheduler windows; verify recurring protected folder workflows on deployed routes and implement any
reference-required destination contracts identified under T3/Q1/Q2.

Java Scheduler upload, download and sync with both sudo and staging selected
restore as disabled exact-route drafts. A multi-target transfer splits into
one draft per saved route, with each split job kept as a prerequisite of its
dependents. Adoption reviews both paths, selects the native sudo mode, and
configures a new file, reviewed file replacement, new folder or merge into an
existing destination folder. The job stays disabled and retains its schedule
for review. Folder schedule and dependency restrictions apply before approval.
Verify native desktop adoption on a configured route with the installed helper.

Java sudo commands, snippets and directory creation, rename, permission,
ownership, copy and recursive-delete jobs restore as disabled drafts. Commands
and snippets preserve their working directory and journal modes. File actions
and shell actions with a virtual terminal split by route, and dependencies
include all split prerequisites. Adoption checks the exact saved route, host
keys and sudo policy. Passwordless adoption can retain the virtual terminal.
Vault-backed adoption uses exec. Native file review covers paths, ownership,
permissions, copy type and exact deletion confirmation before saving the
job. Unsupported execution options and unresolved targets or
snippet definitions continue to be omitted. Verify adoption and firing on
configured native desktops in both sudo modes. See the
[Java sudo adoption checkpoint](PORTING-PARITY.md#java-scheduler-sudo-command-snippet-and-file-restore)
and `src/profile_backup/java_scheduler.rs::parse_action`.

For global settings, supported display defaults fill individually missing Rust
preferences. These include manager tabs, connection colors and split focus,
tab switching order, terminal scrollbars, workflow font size, guide zoom,
app design and animations, and remote sidebar position and width. The app
design importer accepts all 17 pinned Java IDs and their enum spellings.
The design and animation flags fill separate unset native choices. A
saved choice of Normal or enabled animations survives restore.
Verify their appearance after restart on native desktops.
Java's `guideFontScalePercent` uses the same 70–250% limits as the native
reader and fills only an unset native zoom. The general Java UI font
scale imports into the separate Appearance preferences.

Java `recentProjectPaths` and `openRecentClearedAt` fill an unset native
Open Recent preference. Compatible absolute `.kortty` paths retain their
order and appear as imported entries. The menu accesses an imported path
only when the user selects it. After opening and approving the project,
the native recent list records it as an ordinary project file. Verify the
backup review and menu interaction on native desktops.
[Open Recent migration](PORTING-PARITY.md#java-open-recent-project-history)

Coding Agents detection, notifications,
badge and panel settings restore with the same merge rules. Supported Java
menu action chords and explicit removals fill unset native keyboard overrides.
Existing native assignments and reserved key combinations take precedence.
Java's `shellIntegrationEnabled` fills the independent global setting for
automatic local startup wrappers. The connection still needs an explicit
wrapper opt-in. The global wrapper setting leaves mark handling for
already-integrated shells and SSH under the separate command-marks control.
Verify the saved-profile and Quick Connect presentation on native desktops.
Recording scope, color capture, idle pause and threshold fill unset preferences.
A fresh recording profile can restore availability after restart. Java
v2.26.0 captures replay files for either persisted format value and offers
WebM export. Recording folders and FFmpeg executables are selected locally.
Journal marker definitions and ordered rules restore additively. Custom labels,
colors and severity map to the native registry. Rules can target built-in
markers and imported custom definitions. Different definitions with the same
ID retain independent identities with their rules bound to the matching
definition. Native settings retain their automatic application preference and
existing rule order. Java regular expressions retain their text. Supported
patterns preserve Java shorthand classes, line terminators, and end-of-input
matching. Patterns outside that translation remain disabled for review.
Java toolbar layouts restore in their saved section order with icon size,
row visibility, settings shortcuts, separators, and legacy button additions.
Exact newly imported SSH, local shell and serial profiles can activate
connection shortcuts. Folder buttons require a complete match of direct
members. Existing native layouts have precedence. Unresolved buttons retain
their original targets as disabled entries. The Java Git Bash action maps
to the native Windows toolbar launcher. Remaining work covers settings
sections, shortcuts and actions
without exact native equivalents, resolution of existing or ambiguous
connection and folder references, advanced Java regex semantics, other
global fields, and native desktop acceptance. Preserve separate
interchange paths such as highlight-rule XML. See the
[Java preference checkpoint](PORTING-PARITY.md#java-window-keyboard-and-recording-preferences),
[Journal marker checkpoint](PORTING-PARITY.md#java-journal-markers-and-ordered-rules),
[toolbar checkpoint](PORTING-PARITY.md#java-toolbar-layouts-and-connection-buttons),
`src/workspace/backup_data.rs` and J `model/GlobalSettings.java`.
Favorites attach to newly inserted SSH, shell and serial profiles using exact
unique Java IDs. Exact normalized group colors apply to newly created groups.
The explicit Java default, text, coding, Agent and
security-check profile references can become inactive suggestions keyed
by imported profile provenance. Populate those Rust roles only through
explicit selection of a currently reviewed profile. The Security role is
used by snippet security review. Verify role adoption on native desktops.
The `rag/stores.json` importer now preserves portable hints keyed by exact
Java store and source IDs. Adoption creates a native store and reviews selected
sources and their resulting manifest, including filters, PDF handling and
synchronization. The user selects the embedding model and backend. Verify
these workflows in native windows and rebuild a configured Qdrant index with
the separately reviewed destination, collection and credential. A Java
Qdrant collection uses a different payload layout.
The separate `gpg-keys.xml` migration retains full fingerprints as pending
references. Reattaching a public certificate needs independent verification.
The imported Java registry preserves metadata. Native model registration and
profile mapping use separate reviews. Verify Java archive and native equivalent
backups with their respective fixture formats.

Source references are J `core/BackupManager.java` and
`app-docs/site/docs/en/features/backup.md`; R
`src/profile_backup/archive/java.rs`,
`src/profile_backup/java_migration.rs`,
`src/profile_backup/java_scheduler.rs`, and
`src/ai_manager/profiles/java_backup.rs`. Stored execution approvals,
model/file paths, provider credentials and temporary keys require their
applicable migration reviews. A remembered unlock credential belongs to
the local device and profile. A disabled imported job requires explicit
review before activation.

## Distribution, help and residual product audits

| ID | State and implemented coverage | Remaining work |
| --- | --- | --- |
| U1 | Acceptance with external release prerequisite. Manual and opt-in application checks, managed metadata feeds, native archive selection, size/SHA-256/native executable validation and reviewed download exist. Rust persists a version-specific skip or reminder and records a verified download only after publication. Automatic checks use local calendar days. Startup notices repeat on a later day and periodic notices after seven days. [Update prompt parity](PORTING-PARITY.md#november-20-application-update-prompts) | Verify the About actions and background notices on native desktops, the managed feed under P1 and the default channel against an owner-published stable release with compatible assets and digests. The public [Rust release list](https://github.com/chardonnay/korTTY_rust/releases) had no stable release on November 20. Package verification is tracked in V7. |
| U2 | Acceptance. Bundled rich manual chapters/anchors/figures, validated links, persisted zoom, Settings Help and reviewed Ask the manual with exact numbered source navigation exist. Ask the manual keeps ten distinct, masked questions. Recall fills the input for a fresh review. Java backup review includes masked `guideAskHistory` entries for available slots, and native encrypted backups carry the local history. [Manual question history](PORTING-PARITY.md#manual-question-history). Native macOS history recall/edit, keyboard approvals, compact scroll reveal, masked answers, exact sources and persisted zoom/history pass in Normal and Primer Light with a controlled loopback model. [Native Manual acceptance](PORTING-PARITY.md#november-28-native-manual-history-and-keyboard-approvals-on-macos). Java-produced history restore review, cancellation, additive startup replay and byte-identical reimport also pass on this Mac in Normal and minimum-size Primer Light. [Native Java restore acceptance](PORTING-PARITY.md#november-28-native-java-manual-history-restore-on-macos). Native +/-/0 zoom, focused-search preservation, bounds and restart persistence now pass in Normal, minimum-size Primer Light and minimum-size Nord Dark. A discovered search-focus routing defect is fixed. [Native zoom acceptance](PORTING-PARITY.md#november-28-native-manual-zoom-with-focused-search) | Verify Java restore and keyboard zoom on other desktops, remaining designs and the native equals alias on a matching keyboard layout. Physical autorepeat and configured-provider answer quality remain separate cases. The Nord Dark check covered zoom. Windows desktop history and zoom acceptance remain open. |
| U3 | Acceptance + bounded audit. Native SSH connection monitoring, worker process views and all eleven supplied effects/previews exist. Fractional effect speeds survive Java connection exchange and uniform-tab project exchange. GitHub, SkillsMP and direct Markdown provider profiles support discovery, reviewed disabled import and revision updates with local edit protection. Local skill usage is recorded, displayed, and included in encrypted profile backup. JVM heap/GC and JAR ServiceLoader mechanisms are Java-specific. | Verify native provider and Skills UI acceptance, cross-host native AI backup and restore (Java data conversion is M1), hosted/detached monitor and effect lifecycle. Java projects represent one effect per tab. Make a product decision before implementing telemetry or third-party native effect plugins. |
| U4 | Acceptance with release prerequisites. Native Windows/macOS ZIP and Linux TAR.GZ, optional Windows MSI and Linux ZIP/DEB/RPM/Pacman/Flatpak staging, and macOS DMG packaging from a prepared signed app exist. An earlier Developer ID/notarized Apple Silicon ZIP has native evidence. The installed Flatpak passes host launch and Landlock PTY tests on Fedora ARM64. | Verify clean-system install, upgrade, removal, signing, runtime dependencies and sandbox/helper paths for each format. Complete the Flatpak x86-64 checks. Repackage a fixed source snapshot per target. J release assets and `package/`. R `packaging/src/main.rs`, `packaging/src/dmg.rs`, `packaging/src/msi.rs`, `packaging/src/linux/flatpak.rs`. |

For U4, the macOS disk image command verifies a prepared app bundle's
architecture and signature and checks that the app ticket survives staging.
Apple Silicon passed read-only mounting, app copy, signatures, CLI launch,
a Seatbelt session from the copied app and image removal. A separate pass
preserved the existing staple and Gatekeeper acceptance of the historical
Developer ID app. Complete Developer ID signing, notarization, stapling and
Gatekeeper assessment for the release disk image, and regenerate its checksum.
[Native DMG checkpoint](PORTING-PARITY.md#macos-disk-image-packaging).

The December 4 DMG reused the integrated Apple Silicon ZIP bundle. A
copy from the read-only DMG passed strict signatures, private
installation, replacement of the earlier app, session restore and
removal with the profile intact. A second copy passed a pinned SSH PTY
through the packaged App Sandbox worker. The candidate still needs the
publisher signature, notarization ticket and Gatekeeper assessment.
[Installed Apple Silicon DMG](PORTING-PARITY.md#december-4-apple-silicon-installed-disk-image-preflight)

On Fedora ARM64 the native RPM reused the integrated portable application.
The installed binaries matched the portable payload. Dependency checking
identified the missing DejaVu Sans Mono font and passed after the verified
Fedora package was installed in the private root. Native Wayland startup,
upgrade from a synthetic earlier RPM, shell session restore and removal
with profile preservation passed. This run used a private package
database with scriptlets, file triggers and plugins disabled. Repeat on
the signed release candidate with normal system transaction hooks.
[Installed Fedora ARM64 RPM](PORTING-PARITY.md#december-4-fedora-arm64-installed-rpm-preflight)

The Windows ARM64 MSI reused the integrated portable binaries and
preserved all 38 ZIP payload files. The native Windows Installer
registered both shortcuts, upgraded a synthetic earlier package in the
same custom location, and removed the application without removing the
private profile. The standard interactive desktop reopened the saved
session with the installed ConPTY DLL and console host. The unsigned
preflight used quiet MSI transactions.
[Installed Windows ARM64 MSI](PORTING-PARITY.md#december-4-windows-arm64-installed-msi-preflight)

The subsequent installed Fedora RPM and Windows MSI runs each opened a
pinned SSH PTY with the packaged worker under a standard desktop user.
Fedora confirmed an active seccomp filter and the Landlock-backed worker
startup on native Wayland. Windows confirmed AppContainer and Job
membership through the live process token and kernel query. Its direct
LPAC token query returned error 87. The packaged launcher verifies LPAC
with access checks before worker startup. Repeat the installed SSH case
for both signed release candidates.
[Installed SSH isolation](PORTING-PARITY.md#december-4-fedora-and-windows-arm64-installed-ssh-isolation)

Flatpak launches ordinary local shells and configured programs through
`flatpak-spawn --host --watch-bus` with the host environment and the requested
working directory. Terminal integration stages private startup files in a
host-visible cache. Terminal file actions and attached Agent commands use a
fresh prompt directory report backed by a shared host directory. The native
Fedora ARM64 tests cover exact arguments, host environment and directory,
Bash login and prompt marks, PTY input and size, and normal and cancelled
process exits. See the [Flatpak host-shell checkpoint](PORTING-PARITY.md#flatpak-host-shell-and-local-agent-commands).

Required Landlock sessions use the runtime-contained launch path. The verified
runtime system files are opened without symlink traversal and checked on their
read-only mounts. Fedora ARM64 passed the installed desktop launch from saved
Session Security settings on Wayland and X11. The package probes verified
workspace and scratch writes, blocked profile and out-of-workspace access,
and blocked host execution. Repeat the checks on x86-64 and retain the
corresponding package evidence.
[Flatpak required isolation checkpoint](PORTING-PARITY.md#required-landlock-isolation-inside-flatpak).

Pacman uses the native Linux install tree. The ARM64 candidate passed clean
installation with disposable signature enforcement, a synthetic Rust upgrade,
desktop and CLI startup, and removal in Arch Linux ARM userspace. The SSH
server archive helper was verified separately. The same ARM64 candidate
also passed a downgrade from the signature-verified Java v2.26.0 package
with both desktop launches and preservation of the Java profile and local
policy. The shared name `kortty` and lower Rust release number require an
explicit `pacman -U` operation. Repeat acceptance on native x86-64 and verify
the Rust publisher signatures.
[Java v2.26.0 package assets](https://github.com/chardonnay/korTTY/releases/expanded_assets/v2.26.0)

U1 evidence is recorded in
[shared MLX policy and release checks](PORTING-PARITY.md#shared-mlx-update-policy-managed-download-restrictions-and-python-parameters).
Run native format checks, Clippy, tests and release staging locally on
macOS, Linux and Windows. GitHub's equivalent Native Rust CI matrix is
available on manual dispatch. The PR #7 merge passed the hosted matrix
at `e3c1760`. See [local verification](README.md#verification) and
[current evidence and distribution](#current-evidence-and-distribution).
Publisher packages and clean-system acceptance remain in V7.

## Native acceptance and release gates

Existing results close only their recorded build/platform/conditions.
Cross-compilation, loopback fixtures and emulation must be labelled as such.
External prerequisites do not turn implemented workflows into absent features.
The Step 6 checkpoint (`20261112-step6-release.md`) links
the recorded platform, package and audit evidence from its earlier snapshot.

| Gate | Remaining evidence |
| --- | --- |
| V1 | The [macOS live tab transfer](#macos-live-tab-transfer) and [Windows ARM64 pointer transfer](#windows-arm64-live-tab-transfer-by-pointer) preserved three local shell processes, split ratios, focus and scrollback while output continued. Dropping over another application kept the tab in its original window on both desktops. The macOS Move Tab chooser returned it to the original window. [Fedora ARM64](PORTING-PARITY.md#december-4-fedora-arm64-live-terminal-tab-transfer) verified the same live transfer on X11 and on native Wayland with a held press. The follow-up passed X11 and four native Wayland runs, including queued press and motion under native Rust test compilation and an immediate drag during that build. [Event-order regression](PORTING-PARITY.md#december-4-fedora-arm64-wayland-tab-transfer-with-queued-input) The integrated Fedora package also passed immediate transfer, outside drop and Move Tab on Mutter Xwayland. [Xwayland receipt](PORTING-PARITY.md#december-4-fedora-arm64-xwayland-live-tab-transfer) Native broadcast on [macOS](#macos-broadcast-input-with-a-full-pane-queue) and [Windows ARM64](#windows-arm64-broadcast-input-with-a-full-pane-queue) reached the responsive shell and reported skipped input in the blocked pane. Application Quit on [macOS](#macos-close-cancellation-and-restart-after-transfer) and [Windows ARM64](#windows-arm64-close-decisions-and-restart-after-transfer) preserves the local Editor, tab order and active terminal split across restart. The [Windows ARM64 final-window close](#windows-arm64-restart-after-closing-the-final-window) preserves the same state and covers Save, Discard and cancellation. Complete the remaining physical drag, mixed session restore, broadcast backpressure and close cancellation checks and repeat on the release candidate. Record native Wayland, native X11 and Xwayland separately. |
| V2 | Verify [GUI dialog design parity](#gui-dialog-design-parity) against Java v2.26.0 and record the visual result for each dialog in the parity record. Cover fresh profile/restart, small screen, DPI changes, large→small→large monitors, owner modality/focus, modeless re-entry, hosted/detached tools, menu/toolbar keyboard use and fullscreen/transparency. [macOS Dock reopen](PORTING-PARITY.md#december-3-apple-silicon-dock-reopen) passed with visible, minimized and closed windows. The [compact macOS Settings re-entry](PORTING-PARITY.md#december-3-apple-silicon-compact-settings-owner-reentry) raised the existing dialog and returned focus to its original owner. Preserve compositor control of Wayland placement. |
| V3 | [macOS](#macos-notification-permission-delivery-and-split-activation) verified that clicking a native Gemini banner focuses the exact inactive split in its original window. The same run verified the first permission prompt and a separate CLI-issued banner. The [macOS target lifecycle run](#macos-native-notification-target-lifecycle) covered clicks after a split moved or closed, after agent replacement, with an owner dialog open and after disabling coding-agent notifications in Settings. [macOS terminal and CLI notices](#macos-native-terminal-notifications) cover OSC 777, OSC 9, BEL, Zsh command completion and CLI requests with either field alone. The [macOS incognito run](#macos-private-tab-notification-suppression) verified suppression of the four terminal event types and a Gemini decision prompt while the same events produced clickable native banners in a regular tab. The [Windows ARM64 runs](#windows-arm64-native-notification-delivery) verified visible CLI and Gemini delivery. A live OSC 777 banner activated the exact split, and clicking a stale OSC 777 banner after closing the split preserved focus in the surviving pane without bringing the app to the foreground. The [moved-split Windows run](PORTING-PARITY.md#december-3-windows-arm64-terminal-banner-after-a-tab-move) raised the destination window and selected the original split after a native tab transfer. The [Windows coding-agent runs](PORTING-PARITY.md#december-3-windows-arm64-coding-agent-banner-activation) verified the owner-dialog action and safe dismissal after agent replacement or disabling coding-agent notifications. The [Fedora desktop runs](#linux-notification-transport-and-desktop-acceptance) verified visible delivery and exact split activation with Dunst on X11 and GNOME Shell on Wayland and Xwayland. Verify the remaining general and programmatic cases. |
| V4 | All 21 emulations exist. PETSCII matches the pinned grid and scrollback behavior in eight resize captures. Apple Silicon and Windows ARM64 verified native PETSCII height and width changes. Windows matched five ConPTY grids and retained all 23 populated rows over pinned SSH. Native Fedora X11 and Wayland each retained all 24 populated PETSCII rows and verified width reflow over SSH. The six Wyse and TeleVideo profiles preserve populated rows during resize. A pinned comparison covers native Wyse column changes and retained scroll regions. The ten ANSI profiles match the pinned SithTermFX core for the tested height-only shrink, four width reflow scenarios and the tested ANSI navigation and F1–F12 modifier matrices. The eight HP, TeleVideo and Wyse profiles match the pinned startup encoder for ordinary navigation and F1–F24, including unbound keys. Native desktop runs verified 104 legacy key events through Windows ARM64 ConPTY and 152 through a local Apple Silicon PTY. Fedora ARM64 verified 160 legacy key events each on native X11 and Wayland, including F13, F20 and F24. [Fedora legacy keys](PORTING-PARITY.md#december-4-fedora-arm64-native-legacy-key-delivery) The ten ANSI profiles have pinned printable-character captures for 18 designators. DEC cursor save and restore now preserves pending single shifts. The ten ANSI profiles also have reply comparisons for text-area, cell and grid size queries and for primary and secondary device identification. The packaged ARM64 desktops each passed 170 device-attribute and mode-query cases spanning those ten profiles. [Native ANSI replies](PORTING-PARITY.md#december-4-native-ansi-device-and-mode-replies-on-arm64) Interactive host resize applies the effective raster to the pane and transport, with captured grid replies in stream order. The native desktops verified window, cell and grid replies in all ten ANSI profiles. Raw C1 replies passed on local macOS and Fedora PTYs and over pinned SSH on Windows. The Windows ConPTY encoding fix awaits native package verification. [Window and C1 transport checks](PORTING-PARITY.md#december-4-native-ansi-window-reports-and-eight-bit-controls-on-arm64) · [Packaged ConPTY acceptance](#windows-arm64-conpty-encoding) Xterm and DEC conformance level 3 and above now report the supported live ANSI and private modes. The HP 700/92 ANSI parser now applies only the first private-mode parameter for cursor visibility and autowrap, matching the pinned reference. Apple Silicon and Windows ARM64 passed native desktop key delivery to a private PTY for three cursor and keypad mode combinations. The Windows ARM64 development ZIP passed all 60 local Xterm and VT520 Return and Backspace checks using the bundled ConPTY backend. The native sandbox and system fallback were verified separately. Complete the remaining native GUI, key, reply, charset, mode, resize and supported Scheduler comparisons per profile. Use an isolated SithTermFX v1.2.7 at `8b02de38b7c6` for further captures. Windows ARM64 verified bell delivery at the active render endpoint. Fedora ARM64 verified delivery at the X11 server and Wayland compositor. Physical speaker output remains open. Retain documented Wyse differences. Tests on real TN3270/TN5250 and HP systems and physical serial break/modem/flow control remain user-deferred. [Height and history replay](#terminal-height-and-history-replay) · [Width reflow replay](#terminal-width-reflow-replay) · [ANSI keypad arrow modifiers](#ansi-keypad-arrow-modifiers) · [Home and End](#ansi-home-and-end-keypad-modes) · [Navigation and function keys](#ansi-navigation-and-function-key-modifiers) · [HP, TeleVideo and Wyse keys](#legacy-navigation-and-function-keys) · [Graphic sets and single shifts](#ansi-graphic-sets-and-single-shifts) · [Window and device query replies](#ansi-window-and-device-query-replies) · [Host grid resize](#ansi-host-grid-resize) · [ANSI and DEC mode reports](#ansi-and-dec-mode-reports) · [ANSI mouse input reports](#ansi-mouse-input-reports) · [PETSCII resize](#petscii-grid-resize) · [HP 700/92 private modes](#hp-70092-ansi-private-modes) · [Wyse and TeleVideo resize](#wyse-and-televideo-grid-resize) · [macOS desktop key delivery](#macos-desktop-key-delivery-to-a-native-pty) · [Windows desktop key delivery](#windows-arm64-desktop-key-delivery) · [Windows audio endpoint](#windows-arm64-terminal-bell) · [Fedora bell delivery](PORTING-PARITY.md#december-2-fedora-arm64-portable-package-and-terminal-bell) |
| V5 | Verify configured AI and web providers, signed runtimes, Qdrant recovery with macOS native trust and against configured deployments, outstanding hosted and detached AI Manager sections, editor source jumps after edits, and retained analyses after restart. Apple Silicon, Fedora X11 and native Wayland, and Windows ARM64 verified source jumps and full-scene SVG/PNG exports after zoom across seven diagram families. Carry these checks into the fixed candidate. Apple Silicon, Fedora X11/Wayland and Windows ARM64 verified combined PDF output, destination selection and restart. Include the outstanding A/B/S/J consent and cancellation cases. [Verified native outline jumps](#native-outline-jumps-after-edits) · [Diagram zoom and exports](#native-diagram-zoom-source-links-and-full-scene-exports) · [PDF destination and restart](#native-destination-selection-and-restart) |
| V6 | The separate SSH source review led to two transport fixes with native wire regressions. Apple Silicon passed the packaged App Sandbox, changed pin, tampered helper, approved tunnel, cancellation and jump fixtures. Resolve the recorded `crypto-bigint` and OpenPGP RSA findings after refreshing the dependency audit, obtain external independent review, and complete native Windows x64 and macOS Intel packaged isolation. Keep the SFTP external replacement race as a separate hardening risk. See the [SSH audit record](PORTING-PARITY.md#native-apple-silicon-release-acceptance). |
| V7 | Merged PR #45 passed formatting, strict workspace Clippy, functional and documentation suites locally on the three ARM64 hosts. The December 4 snapshot with the integrated follow-up fixes passed the same checks and both live SSH cases on each host. The December 4 local release packages passed portable startup, replacement, removal, profile preservation and a sandboxed SSH shell on all three ARM64 hosts. Fedora passed on X11 and native Wayland. Windows loaded its bundled console in a standard session. The release candidate needs full native suites, both live SSH cases and packages from one fixed commit. Verify clean install, upgrade, removal, package isolation and signatures, plus notarization, stapling and Gatekeeper on macOS. Apple Silicon, Fedora X11 and Windows ARM64 measured startup, idle memory and p95 input latency against the published Java v2.26.0 packages. The Mac used 5,120 × 2,160. Fedora used native Java ARM64. Windows used Java x64 under emulation and native Rust ARM64. Repeat the same-host measurements on the frozen release candidate, including the maximized Mac window at 5,120 × 2,880. [Apple Silicon benchmark](#november-30-apple-silicon-release-preflight) · [Fedora X11 benchmark](PORTING-PARITY.md#december-4-fedora-arm64-packaged-startup-memory-and-terminal-latency) · [Windows benchmark](PORTING-PARITY.md#december-4-windows-arm64-packaged-startup-memory-and-terminal-latency) · [Workspace and live checks](PORTING-PARITY.md#december-3-native-arm64-workspace-and-live-ssh-follow-up) · [Three ARM64 release-package preflights](PORTING-PARITY.md#december-4-local-arm64-release-package-preflight) · [Apple Silicon package](#november-30-apple-silicon-release-preflight) · [Windows ARM64 package](#december-1-windows-arm64-ai-manager-and-editor-recheck) · [Fedora ARM64 package](PORTING-PARITY.md#december-2-fedora-arm64-portable-package-and-terminal-bell) |

#### macOS live tab transfer

The November 30 Apple Silicon desktop restored two test windows. The source
tab contained three local shells in two nested splits at ratios 0.43 and 0.62,
with the first pane focused. Dragging its title to the destination while a
separate test application covered the drop point left the tab, shell
processes and focused pane in the source window.

After the cover closed, a second pointer drag moved the live tab to the
destination's content area. The destination gained focus and the tab kept
its identity, shell PIDs and both split ratios. The original shell continued
emitting numbered markers during the move. Its earlier marker remained
in scrollback after leaving the visible grid. Its shell variable survived,
and both secondary shells answered further input.

The command palette opened the Move Tab chooser. Selecting the original
window moved the same tab back with all three process IDs, both ratios,
the original focused pane and retained scrollback. The native PTY
regressions for live transfer and broadcast backpressure both passed.
All five fixture shells, the cover and the application exited. The run
directories and development outputs were removed.
[Desktop transfer and cleanup](target/verification/20261130-macos-live-tab-transfer/verified-desktop.json) · [PTY regressions](target/verification/20261130-macos-live-tab-transfer/macos-pty-tests.log) · [Executable checksums](target/verification/20261130-macos-live-tab-transfer/executables.sha256)

#### macOS close cancellation and restart after transfer

The November 30 Apple Silicon desktop moved a split terminal tab into a
window with a local Editor tab. Closing the native window prompted for the
unsaved draft. On the baseline, Escape kept the draft and the terminal
sessions, but subsequent keystrokes did not reach the document. Canceling
the review now focuses the text editor. The patched desktop run typed
again without clicking the editor, left the on-disk bytes unchanged until
explicit Save, and kept all three original shells. Five focused close
review and hosted Editor tests passed.
[Baseline](target/verification/20261130-macos-live-tab-restore/baseline-focus.json) · [Native close review](target/verification/20261130-macos-live-tab-restore/close-review.png) · [Focus tests](target/verification/20261130-macos-live-tab-restore/macos-focus-tests.log)

The first native Quit run used a private macOS development bundle. The two
windows reopened automatically from the clean snapshot, with the moved
terminal selected in its destination and all three new shells responding.
The live snapshot included the Editor tab. The final snapshot and reopened
window omitted it because hosted-tool shutdown removed it before capture.
[Restart and cleanup](target/verification/20261130-macos-live-tab-restore/verified-desktop.json) · [Live layout](target/verification/20261130-macos-live-tab-restore/before-quit-layout.json) · [Final layout](target/verification/20261130-macos-live-tab-restore/after-quit-layout.json)

Quit now keeps eligible file tabs through final session capture after the
close reviews. A later Apple Silicon development bundle repeated the
pointer transfer and native Command-Q with a saved file, Save and close,
and Discard and close. Every clean snapshot retained the local Editor in
its destination window and tab order. The terminal stayed active across
restart, with both split ratios and the original focused split. The
reopened Editor displayed the saved contents or the unchanged original
after Discard. Escape during Quit kept the draft, left the file unchanged
and let the same shells continue. A new Command-Q opened a fresh review.
The application and all private shell processes exited after each case.
[Regular Quit](target/verification/20261130-macos-file-tab-quit-restore/clean/desktop-result.json) · [Cancel and Save](target/verification/20261130-macos-file-tab-quit-restore/save/desktop-result.json) · [Discard](target/verification/20261130-macos-file-tab-quit-restore/discard/desktop-result.json) · [Restored Editor](target/verification/20261130-macos-file-tab-quit-restore/save/restored-editor.png) · [Source checksums](target/verification/20261130-macos-file-tab-quit-restore/quit-source.sha256)

On Apple Silicon, 26 focused Rust tests and strict application Clippy
passed. The new regression checks automatic reopening, the active tab,
the complete saved layout and the exact file bytes for each decision.
The recorded full Windows ARM64 run predates this Quit change. A separate
desktop run covers the changed shutdown path on Windows ARM64.
[Focused tests](target/verification/20261130-macos-file-tab-quit-restore/macos-focused.log) · [Clippy](target/verification/20261130-macos-file-tab-quit-restore/macos-clippy.log) · [Regression](src/workspace/session_restore/tests.rs)

#### Windows ARM64 close decisions and restart after transfer

On Windows build 26300, the earlier verified ARM64 portable ZIP reproduced
the session-loss bug. The live snapshot included the local Editor beside
the moved terminal. After Ctrl+Shift+Q exited successfully, the clean
snapshot omitted the Editor. Both test windows used a private profile in
the interactive desktop session with a limited user token.
[Baseline result](target/verification/20261130-windows-arm64-file-tab-quit-restore/calibration/desktop-result.json) · [Baseline live snapshot](target/verification/20261130-windows-arm64-file-tab-quit-restore/calibration/before-quit-layout.json) · [Baseline clean snapshot](target/verification/20261130-windows-arm64-file-tab-quit-restore/calibration/after-quit-layout.json)

A native Rust 1.100.1 development build from the matching source archive
passed regular Quit and automatic restart after the pointer transfer. The
clean snapshot kept the Editor in the same window and tab order. The
transferred terminal remained active with its original focused split and
both ratios. All three new ConPTY shells responded after restarting. The
reopened Editor displayed the saved document and saved an appended marker
to the same file with the exact expected bytes.
[Source archive](target/verification/20261130-windows-arm64-file-tab-quit-restore/source.json) · [Development build](target/verification/20261130-windows-arm64-file-tab-quit-restore/build-result.json) · [Regular Quit](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-clean/desktop-result.json) · [Reopened Editor](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-clean/restored-editor.png)

After a second live transfer, Escape during Quit dismissed the review,
kept the original file and processes, and restored keyboard focus to the
draft. Further typing reached the Editor without a pointer click. A fresh
Quit asked again. Save and close wrote the complete draft and the Editor
reopened it. The discard setup reached its pointer-transfer timeout twice.
The discard decision was exercised in a seeded copy of the same mixed
layout. Discard and close kept the original file bytes, the full tab order,
the active terminal and both split ratios across automatic restart.
[Cancel and Save](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-save/desktop-result.json) · [Discard](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-discard/desktop-result.json) · [Pointer retry](target/verification/20261130-windows-arm64-file-tab-quit-restore/discard-pointer-retry.json)

That development executable still lost the saved Editor when Alt+F4 closed
the last native window. The clean snapshot kept the two terminal tabs and
dropped the Editor that was present before close. The window-close preflight
removed the hosted file before capturing the session.
[Last-window result](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-lastwindow/desktop-result.json) · [Layout before close](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-lastwindow/before-quit-layout.json) · [Clean layout](target/verification/20261130-windows-arm64-file-tab-quit-restore/evidence-lastwindow/after-quit-layout.json)

All fixture shells and applications exited. The desktop tasks and private
guest directory were removed after cleaning the development build.
[Cleanup receipt](target/verification/20261130-windows-arm64-file-tab-quit-restore/windows-cleanup.json)

#### Windows ARM64 restart after closing the final window

Window close now keeps approved file tabs through the final native
placement check and session capture. Close reviews can temporarily select
the Editor. On successful close, the captured selection returns to the
previous tab if the review still owns the selection.

The native Windows ARM64 run closed the first window, then used Alt+F4 on
the remaining mixed window. All three cases passed. Regular close, Save
and close, and Discard and close kept the Editor, tab order, active split,
and both split ratios across automatic restart. The reopened Editor loaded
the exact saved or original file bytes, and the three new shells in the
split responded. Escape during close kept the draft and the four remaining
shells. Typing continued without a new click, and a fresh Alt+F4 required
a new decision. Closing again with the clean Editor selected also saved
that selection. The fixture started from a seeded mixed layout.
[Source archive](target/verification/20261130-windows-arm64-final-window-recovery/source.json) · [Native suite](target/verification/20261130-windows-arm64-final-window-recovery/desktop-result.json) · [Regular close](target/verification/20261130-windows-arm64-final-window-recovery/evidence-clean/desktop-result.json) · [Cancel and Save](target/verification/20261130-windows-arm64-final-window-recovery/evidence-save/desktop-result.json) · [Discard](target/verification/20261130-windows-arm64-final-window-recovery/evidence-discard/desktop-result.json)

On Apple Silicon, 34 focused Rust tests and strict application Clippy
passed. The regression checks application Quit and last-window close,
including the full saved layout and the exact file bytes for each decision.
[Focused tests](target/verification/20261130-windows-arm64-final-window-recovery/macos-focused.log) · [Clippy](target/verification/20261130-windows-arm64-final-window-recovery/macos-clippy.log) · [Regression](src/workspace/session_restore/tests.rs)

A direct run of the Apple Silicon application harness reported 4,796
passes, one failure and 217 ignored tests. The Journal CLI fixture changes
its home directory and needs the absolute Rust compiler path when the
harness is started directly. Its isolated rerun with that path passed.
Windows removed the test task, private profile and development build.
[Application tests](target/verification/20261130-windows-arm64-final-window-recovery/macos-application.log) · [Journal CLI rerun](target/verification/20261130-windows-arm64-final-window-recovery/macos-journal-question-with-rustc.log) · [Windows cleanup](target/verification/20261130-windows-arm64-final-window-recovery/windows-cleanup.json)

#### macOS broadcast input with a full pane queue

The November 30 Apple Silicon desktop opened a split with two local PTYs
and enabled broadcast through the command palette. The fixture stopped
reading input in the first pane and filled its bounded queue with disposable
data. Native keyboard input executed the test command in the second pane
on the original shell process. The footer reported that input was skipped
in one pane because the terminal input queue was full. Both shells and the
test application exited.
[Native broadcast result](target/verification/20261130-macos-broadcast-backpressure/verified-desktop.json) · [Queue warning and second-pane output](target/verification/20261130-macos-broadcast-backpressure/broadcast-notice.png)

#### Windows ARM64 broadcast input with a full pane queue

On Windows build 26300, the native ARM64 development build opened two
PowerShell panes in one tab. The command palette enabled broadcast, and the
native tab strip showed its broadcast indicator. The first pane had its own
ConPTY host, identified before opening the second pane. A sleeping shell
alone accepted all 112 pressure batches in calibration. Pausing the first
test-owned console host gave reproducible backpressure. The fixture accepted
67 batches of 32 KiB before the first pane reported a full input queue.

Native keyboard input executed the marker command in the focused pane on
its original shell. The paused pane did not execute it, and its queue still
returned Busy after the command. The footer reported input skipped in one
pane because its terminal input queue was full. The fixture resumed the
console before quitting. Both shells, both console hosts and the application
exited, and Windows removed the private run and desktop tasks.
[Source archive](target/verification/20261130-windows-arm64-broadcast-backpressure/source.json) · [Native desktop result](target/verification/20261130-windows-arm64-broadcast-backpressure/desktop-result.json) · [Queue warning and responsive pane](target/verification/20261130-windows-arm64-broadcast-backpressure/desktop-evidence/broadcast-notice.png) · [No-reader calibration](target/verification/20261130-windows-arm64-broadcast-backpressure/calibration-no-reader/desktop-result.json) · [Cleanup](target/verification/20261130-windows-arm64-broadcast-backpressure/windows-cleanup.json)

#### macOS notification permission, delivery and split activation

On Apple Silicon macOS 27.2.1 (26B131), a private ad hoc signed development
bundle under the user's Applications folder displayed the native permission
prompt. Selecting Allow from its Options menu granted permission to that
bundle. A separate CLI-issued notice appeared as a native banner and macOS
recorded a click on its contents. Two earlier temporary-directory test
bundles were rejected by the system notification service.

A private Gemini CLI replay reached its approval prompt in the inactive
second split while another test application held the foreground. Clicking
the Notification Center banner brought the original window forward and
focused that exact split. Both windows retained their shell processes and
stream generations, and the Gemini agent instance stayed the same. The
application, shells and replay exited, and the test bundle was unregistered
and removed.
[Build hashes](target/verification/20261130-macos-coding-agent-notifications/executables.sha256) · [Desktop result](target/verification/20261130-macos-coding-agent-notifications/desktop-result.json) · [Gemini banner](target/verification/20261130-macos-coding-agent-notifications/gemini-banner.png) · [Native notification log](target/verification/20261130-macos-coding-agent-notifications/native-notifications.log)

#### macOS native notification target lifecycle

On Apple Silicon macOS 27.2.1 (26B131), a private Gemini CLI replay produced
a native decision banner for the inactive second split. The fixture closed
the split after the banner was visible. Clicking the banner brought the
application forward through macOS. The closed pane stayed absent, and the
surviving panes kept their selected tabs, split focus, shell processes and
stream generations.

A separate run displayed the banner before dragging the live split tab to
another window. Before the click, the original window was in front with a
different tab selected, and the destination window had its original tab
selected. Clicking the banner raised the destination, selected the moved
tab and focused its second split. The shell PIDs, tab ID, pane ID, stream
generation and Gemini instance survived the transfer.

A third run replaced the blocked Gemini process with an idle instance in
the same shell and split after the first instance's banner appeared. macOS
delivered the click for the first instance. The replacement stayed idle,
and the split stayed inactive.

With Quick Connect open for the target window, clicking the banner raised
that same dialog. The terminal tabs and splits kept their prior selection.

A fifth run disabled coding-agent notifications in Messaging Settings
after the banner appeared. The application saved the setting and closed
Settings before the click. macOS dispatched the old banner's click, and
the target split and existing tab selection stayed unchanged. Each run
matched the clicked Notification Center record with its display log, and
the fixtures and their processes exited cleanly.
[Verified results](target/verification/20261130-macos-notification-target-lifecycle/verified-results.json) · [Closed-split result](target/verification/20261130-macos-notification-target-lifecycle/closed/desktop-result.json) · [Moved-split result](target/verification/20261130-macos-notification-target-lifecycle/moved/desktop-result.json) · [Replaced-agent result](target/verification/20261130-macos-notification-target-lifecycle/stale/desktop-result.json) · [Owner dialog result](target/verification/20261130-macos-notification-target-lifecycle/modal/desktop-result.json) · [Revoked setting result](target/verification/20261130-macos-notification-target-lifecycle/revoked/desktop-result.json) · [Native notification log](target/verification/20261130-macos-notification-target-lifecycle/native-notifications.log) · [Executable checksums](target/verification/20261130-macos-notification-target-lifecycle/executables.sha256)

#### macOS native terminal notifications

On Apple Silicon macOS 27.2.1 (26B131), an isolated local Zsh PTY emitted
OSC 777, OSC 9 and BEL while a separate test application held the
foreground. Each banner appeared in Notification Center. Clicking it
focused the original window and its previously inactive second split.
The three local shells, tab identities and stream generations survived.
Two successive OSC 777 writes in the same pane produced a single native
request and banner. The terminal readback confirmed that execution
continued after both writes. Notification Center logged the click on each
matching banner ID.

A follow-up sourced the shipped Zsh integration from the private shell
configuration. With a one-second threshold, a two-second command returned
exit status 1 and displayed a completion banner. Clicking it selected the
original inactive split. A shorter command finished in the background
without submitting a native notice. OSC 777 output in an inactive sibling
of the foreground tab also produced no native request. Each suppression
check confirmed the terminal output before checking the system log.

A separate private bundle used the Control CLI with a title alone and with
a body alone. Both requests produced visible native banners and a system
response to the click. The application returned to the foreground with
its terminal selection and shell identities unchanged. The three private
bundles were unregistered, and all fixture processes exited.
[Verified results](target/verification/20261130-macos-terminal-notifications/verified-results.json) · [OSC and BEL results](target/verification/20261130-macos-terminal-notifications/desktop-result.json) · [Zsh and suppression results](target/verification/20261130-macos-terminal-notifications/follow-up/desktop-result.json) · [Single-field CLI results](target/verification/20261130-macos-terminal-notifications/cli-fields/desktop-result.json) · [Native system events](target/verification/20261130-macos-terminal-notifications/verified-system-events.log) · [Executable checksums](target/verification/20261130-macos-terminal-notifications/executables.sha256)

#### macOS private-tab notification suppression

On Apple Silicon macOS 27.2.1 (26B131), the Command Palette opened an
incognito local shell beside a regular tab in the same window. A separate
fixture application held native foreground focus while the private tab was
inactive. The private PTY received OSC 777, OSC 9 and BEL and finished a
two-second command with exit status 1. The application also recognized the
synthetic Gemini CLI approval prompt and reported the blocked state.
The macOS notification log recorded zero requests and zero banners for
the fixture bundle throughout the private cases.

The same five events delivered visible banners from the regular tab in
the same run. Each click focused its original second split and preserved
the shell, tab and stream identities. Both shells sourced the shipped Zsh
integration from a disposable profile for the command-completion check.
The fixture processes exited and the temporary application was unregistered.
[Verified cases](target/verification/20261130-macos-private-notifications/verified-results.json) · [Desktop record](target/verification/20261130-macos-private-notifications/desktop-result.json) · [Native system events](target/verification/20261130-macos-private-notifications/independent-native-events.log) · [Regular-tab Gemini banner](target/verification/20261130-macos-private-notifications/gemini-banner.png) · [Executable checksums](target/verification/20261130-macos-private-notifications/executables.sha256)

#### Windows ARM64 native notification delivery

On Windows build 26300, the native ARM64 development build ran in an
interactive console session with a limited user token. A private Control CLI
notice returned supported native submission and appeared in the Windows
shell. A separate Gemini replay produced the visible decision banner from
an inactive second split and showed the expected tab marker. The recorded
tests use the banner's on-screen contents and native shell window to verify
delivery. The delivery run reached its foreground check with a different
window active, and repeated decision runs timed out observing the banner
after the agent reached its approval prompt. Native click routing after
target changes remains open on this build.
[Build receipt](target/verification/20261130-windows-notification-target-lifecycle/build.json) · [Visible Gemini banner](target/verification/20261130-windows-notification-target-lifecycle/gemini-banner.png) · [Delivery and rerun results](target/verification/20261130-windows-notification-target-lifecycle/verification.json)

A December 3 Windows ARM64 run reused the archive-test build under a
standard desktop token. An OSC 777 notification from an inactive split
appeared while an independent window held Windows foreground focus.
A native pointer click returned foreground focus to the app and
selected the exact second split. Both shell PIDs and stream generations
survived. A separate run closed the second split with its banner still
visible. Clicking the stale banner kept the closed split absent and
preserved the surviving pane's selection and shell.
[Windows native split activation](PORTING-PARITY.md#december-3-windows-arm64-terminal-banner-activation)

With two native windows, the fixture moved the live tab and clicked the
same identified OSC 777 banner. The click raised the destination window
and focused the original inactive split. All four shell PIDs and stream
generations survived. [Moved-split verification](PORTING-PARITY.md#december-3-windows-arm64-terminal-banner-after-a-tab-move)

Three later runs used the same Windows executable to present a Gemini
approval banner. Clicking with Quick Connect open raised the same owned
dialog and preserved the pending approval. After replacing the original
agent, clicking its banner left the new agent idle in the same split.
After disabling coding-agent notifications in Messaging and saving, the
shell dismissed the existing banner on click while korTTY remained in
the background. The active tabs, focus and shell identities stayed intact
in all three runs. [Coding-agent lifecycle verification](PORTING-PARITY.md#december-3-windows-arm64-coding-agent-banner-activation)

#### Linux notification transport and desktop acceptance

Earlier Fedora ARM64 fixtures verified the FreeDesktop notification request
and click routing through a private test service. Native Sway used a real
activation token. Its smart policy focused the intended app and pane, and
its default urgent policy left focus to the compositor's urgency handling.
Xvfb with Openbox raised the owning X11 window and selected the hidden tab
when the test service supplied the default action. The app rejected a
foreign sender and a repeated action.

The December 3 Fedora runs used Openbox with Dunst 1.13.2 on X11 and
GNOME Shell 50.6 with native Wayland and Xwayland. A separate application held the
foreground before an OSC 777 event from the inactive second split.
Both notification services displayed the terminal banner. Clicking it
returned focus to the owning window and selected its original split.
Both shell processes, the tab and the stream generations survived.
GNOME Shell issued an activation token, and the app submitted it for
the target Wayland surface. Mutter also honored the X11 client's focus
request under Xwayland. All three runs reused the local archive-test
build and exited normally.
[Fedora native notification receipts](PORTING-PARITY.md#december-3-fedora-native-notification-banner-activation) · [Earlier Fedora test-service evidence](PORTING-PARITY.md#ai-chat-terminal-actions-and-batch-report-progress)

#### ARM64 Qdrant index recovery

Apple Silicon, Fedora ARM64 on X11 and Wayland, and Windows ARM64
rebuilt and searched strict Qdrant 1.18.2 collections over authenticated
loopback. A rebuild while the service was stopped preserved the local index.
Restarting Qdrant restored access to the previous passage. After a source
edit, another rebuild published the new generation, retired the old one
and returned the changed passage. Apple Silicon, native Wayland and Windows
ARM64 also reopened the app and searched the replacement generation after
renewed consent without reindexing. These tests used local embedding
fixtures. The Windows run reused the native ARM64 korTTY build and ran the
upstream Windows x64 Qdrant service under emulation.
[Fedora X11 evidence](PORTING-PARITY.md#december-3-fedora-arm64-qdrant-recovery-in-ai-manager) · [Apple Silicon and Fedora Wayland evidence](PORTING-PARITY.md#december-3-apple-silicon-and-fedora-wayland-qdrant-index-restart) · [Windows ARM64 evidence](PORTING-PARITY.md#december-3-windows-arm64-qdrant-index-restart)

Apple Silicon, Fedora ARM64 native Wayland and Windows ARM64 created a
typed Qdrant API key in the desktop Vault, applied it through the two AI
Manager Save actions, and verified a successful rebuild and search with
no environment key. On restart the saved index remained intact. A search
while the Vault was locked showed the unlock message and sent no embedding
request. Unlock and fresh consent searched the original index. The Mac
follow-up reproduced the covered Review files window on the PR #45 build.
The AppKit fix kept that window above the detached AI Manager after a
click on the owner at normal and compact sizes. Adding a reviewed source
still required a separate Save. Cancel and Escape preserved the saved
configuration.
[Apple Silicon Vault and restart](PORTING-PARITY.md#december-3-apple-silicon-qdrant-vault-key-picker-and-restart) · [Fedora and Windows Vault and restart](PORTING-PARITY.md#december-3-fedora-and-windows-arm64-qdrant-vault-key-picker-and-restart) · [AppKit owner ordering](PORTING-PARITY.md#december-3-macos-nested-ai-manager-file-review) · [Native gates](#native-acceptance-and-release-gates)

Fedora ARM64 native Wayland also exercised HTTPS directly against the real
Qdrant REST API. An unknown CA blocked publication. A certificate signed by
the trusted CA for a different endpoint identity blocked rebuild and search
and preserved the original index. The test CA was loaded through
`SSL_CERT_FILE` in the fixture application processes. Restoring the valid
certificate recovered search, and the edited source replaced the old
generation. The next application process reopened the replacement index
and required fresh consent.
[Fedora ARM64 HTTPS evidence](PORTING-PARITY.md#december-3-fedora-arm64-qdrant-https-trust-and-recovery)

Apple Silicon verified rejection of the real TLS endpoint with the
platform trust configuration. A separate application process with
`SSL_CERT_FILE` pointing to the fixture CA also rejected the endpoint.
Both rebuild attempts left the remote collection and local snapshot store
empty. Use a configured macOS trust anchor or an endpoint already trusted
by the platform for the remaining identity and recovery cases.
[Apple Silicon HTTPS evidence](PORTING-PARITY.md#december-3-apple-silicon-qdrant-https-rejection)

Windows ARM64 repeated the native HTTPS lifecycle with two exact test
leaf certificates in the Windows user trust store. The untrusted leaf
blocked the first rebuild. When trusted, the configured endpoint rebuilt
and searched the index. The trusted certificate with the wrong identity
blocked rebuild and search and preserved the snapshot and remote point.
Restoring the matching leaf recovered search. The source edit replaced the
old generation, and fresh consent after restart searched the replacement
without reindexing. All three app processes exited normally, and the
fixture removed both trust entries. A configured deployment still needs
its acceptance check.
[Windows ARM64 HTTPS evidence](PORTING-PARITY.md#december-3-windows-arm64-qdrant-https-trust-and-recovery)

#### Windows ARM64 live tab transfer by pointer

The November 30 native development build opened two test windows in a
standard Windows ARM64 desktop session. The source contained three
ConPTY PowerShell processes in two nested splits. The ratios were 0.43
and 0.62, with the original pane focused. Dragging the tab over a separate
application covering the destination kept it in the source window.

After the cover closed, a second pointer drag moved the same tab into
the other window's content area. The destination gained native focus.
All three process IDs, both split ratios and the original focused pane
were preserved. Numbered PowerShell output continued through the move.
An earlier marker remained in scrollback, the original shell retained
its variable, and both secondary shells answered further input.
Windows removed the test task, private profile and development outputs.
[Native pointer transfer](target/verification/20261130-windows-arm64-live-tab-transfer/verified-desktop.json) · [Destination after the move](target/verification/20261130-windows-arm64-live-tab-transfer/destination-after-drag.png) · [ARM64 build](target/verification/20261130-windows-arm64-live-tab-transfer/windows-result.json)

#### Terminal height and history replay

When the grid shrank from six rows to four at the same width, Rust lost
populated rows below the cursor. The primary ANSI screen now trims the blank
suffix below the cursor and moves the remaining displaced top rows into
scrollback. The paired replay uses both a blank and a populated bottom row.
It verifies the screen, history and cursor for Xterm, six DEC VT profiles,
Sun CDE, SCO ANSI and DEC CTERM. Rust repeats every case with whole input,
seven-byte blocks and single bytes.

Growing the screen again reveals a difference. Rust restores recent live
history into the grid. SithTermFX keeps those rows in history and appends
blank rows. Each replay checks its implementation's growth behavior. The
terminal resize patches follow the recorded Windows ARM64 snapshot.

On Apple Silicon, an isolated archive of SithTermFX v1.2.7 passed 71
reference and upstream buffer-resize tests. The Rust terminal crate passed
281 tests, formatting and strict Clippy.
[Source and test summary](target/verification/20261130-terminal-reference/verified-results.json) · [Rust failure before the fix](target/verification/20261130-terminal-reference/rust-height-before.log) · [Rust tests](target/verification/20261130-terminal-reference/rust-height-after.log) · [Java tests](target/verification/20261130-terminal-reference/java-height.log)

#### Terminal width reflow replay

The primary ANSI reflow used to discard rows that fell below the viewport
after it had reached the cursor. It now retains later content, shifts older
rows into scrollback, and preserves blank rows between populated rows. It
discards trailing blank overflow. If the cursor falls before the new viewport,
the new first row receives the cursor. The streaming reflow still keeps at
most one full screen of expanded visible rows.

Four paired cases cover width-only narrowing, narrowing and widening with
height reduction, and a narrow resize with a blank suffix. They compare
screen text, history and cursor on the ten ANSI profiles. Rust repeats the
inputs whole, in seven-byte blocks and one byte at a time. The new Rust replay
failed before the fix. The full terminal suite then passed 282 tests on Apple
Silicon. Formatting and strict Clippy passed. The isolated SithTermFX v1.2.7
archive passed 72 reference and upstream buffer-resize tests. Further resize
cases and native desktop acceptance remain in V4.
[Shared cases](crates/terminal/tests/fixtures/sithtermfx/ansi-width-resize.tsv) · [Verification record](target/verification/20261130-terminal-width-reflow/verified-results.json) · [Rust failure before the fix](target/verification/20261130-terminal-width-reflow/rust-before.log) · [Rust tests](target/verification/20261130-terminal-width-reflow/rust-after.log) · [Java tests](target/verification/20261130-terminal-width-reflow/java-width.log)

#### ANSI keypad arrow modifiers

Shift and Control now preserve the ANSI keypad arrow sequence chosen by
DECKPAM or DECKPNM. Alt adds one escape byte before the sequence. Ordinary
cursor mode is independent. The new Rust case failed before the correction
because modified keypad arrows fell through to ordinary key handling.

The pinned Java encoder verified 3,840 combinations across the ten ANSI
profiles and three platform configurations. The Rust terminal replay verified
2,176 combinations on Apple Silicon, including the seven profiles supporting
eight-bit controls. All 283 Rust terminal tests and 73 Java reference and
buffer-resize tests passed. Formatting and strict Clippy passed. Physical
keypad input and the remaining ordinary key comparisons remain in V4.
[Source and test summary](target/verification/20261130-terminal-keypad-modifiers/verified-results.json) · [Failure before the correction](target/verification/20261130-terminal-keypad-modifiers/rust-before.log) · [Rust tests](target/verification/20261130-terminal-keypad-modifiers/rust-after.log) · [Java tests](target/verification/20261130-terminal-keypad-modifiers/java-keypad.log)

#### ANSI Home and End keypad modes

Home and End start with their profile's navigation sequences. DEC VT220
through VT520 and CTERM begin with CSI 1~ and CSI 4~. DECKPAM selects SS3 H
and SS3 F. DECKPNM selects CSI H and CSI F. Ordinary cursor mode changes
leave that selection in place. Shift and Control produce CSI modifier
parameters, and Alt adds an escape prefix. The application input route
uses the terminal profile's encoded sequence.

The Java check verified 2,400 encoder cases and 60 emulator-dispatched
key sequences at SithTermFX v1.2.7. The Rust core replay passed 1,360 cases
on Apple Silicon, including the supported eight-bit forms. The full terminal
suite passed 284 tests each on Apple Silicon and native Windows ARM64. The
Windows run covered the terminal crate using the existing SSH account and
removed its private run directory. The pinned Java suite passed 74 tests.
[Rust failure before the correction](target/verification/20261130-terminal-home-end/rust-before.log) · [Rust terminal tests](target/verification/20261130-terminal-home-end/rust-after.log) · [Java tests](target/verification/20261130-terminal-home-end/java-home-end.log) · [Windows terminal tests](target/verification/20261130-terminal-home-end/windows-tests.log) · [Windows cleanup](target/verification/20261130-terminal-home-end/windows-cleanup.json)

The same source passed the full Apple Silicon workspace suite with **5,472
passed, 0 failed and 247 ignored** across 77 harnesses. The application input
test verified Home and End in all three selection states with the ordinary
cursor mode set independently. Documentation tests passed with one test in
15 harnesses. Formatting and strict workspace Clippy passed. The two
documentation additions after source capture preserved the tested code.
[Verification summary](target/verification/20261130-terminal-home-end/verified-results.json) · [Tested source](target/verification/20261130-terminal-home-end/workspace-source.json) · [macOS workspace log](target/verification/20261130-terminal-home-end/macos-workspace-tests.log)

#### ANSI navigation and function key modifiers

The ten ANSI profiles now encode ordinary arrows, Insert, Delete, Page Up,
Page Down and F1–F12 in the terminal core. The sequences follow the active
profile and cursor mode. Shift and Control use CSI modifier parameters.
Alt prefixes the profile's base sequence with Escape, with exact platform
bindings for Left and Right. On macOS, Alt with a horizontal arrow sends
the shell word-motion sequence. The Windows and Linux encoder layouts use
CSI parameters for Alt or Control with a horizontal arrow. The SCO ANSI
and Sun CDE function-key sequences retain their profile-specific forms.

The pinned SithTermFX encoder passed 9,600 isolated chord cases across its
three platform configurations. Both native Rust runs passed 5,440 cases,
including seven-bit and supported eight-bit controls. All 285 terminal
tests passed on Apple Silicon and Windows ARM64. Formatting and strict
terminal Clippy passed on Apple Silicon. The pinned Java suite passed 75
tests. The Windows SSH run removed its private source and test directory.
The macOS desktop follow-up below covers delivery to a native PTY.
[Verification summary](target/verification/20261130-ansi-navigation-functions/verified-results.json) · [Failure before the correction](target/verification/20261130-ansi-navigation-functions/rust-before.log) · [Apple Silicon tests](target/verification/20261130-ansi-navigation-functions/rust-after.log) · [Windows ARM64 tests](target/verification/20261130-ansi-navigation-functions/windows-tests.log) · [Java tests](target/verification/20261130-ansi-navigation-functions/java-keys.log)

#### ANSI Return and Backspace

The ANSI terminal core now applies host-selected newline mode to plain and
modified Return. Return sends CR LF while ANSI mode 20 is set and CR after
the host clears it. Backspace sends DEL. DEC mode 1039 controls the Alt
prefix for Return, and Alt+Backspace always sends ESC DEL.

The pinned SithTermFX replay checked 800 key encodings across ten ANSI
profiles, five host states and eight modifier combinations for both keys.
The same byte matrix passed on Apple Silicon, Fedora ARM64 and Windows
ARM64. The Apple Silicon desktop, Fedora X11 and Fedora native Wayland
each delivered all 60 observed key sequences to a private raw PTY for
Xterm and VT520. Windows ARM64 delivered the same 60 sequences over SSH.
[Verification record](PORTING-PARITY.md#december-3-ansi-return-and-backspace) · [Shared byte fixture](crates/terminal/tests/fixtures/sithtermfx/ansi-newline-keys.tsv)

The original Windows ARM64 local desktop matched 48 of 60 sequences. Its
system ConPTY removed ANSI mode 20 from console output before the terminal
could apply it. On the same host, Microsoft's ConPTY redistributable
preserved all nine tested output sequences, including both mode 20
requests. Both backends passed 45 raw input checks, a resize request and
the `cmd.exe` and Windows PowerShell command checks. Windows release
staging now includes the verified redistributable. The native packaged
desktop matched all 60 Xterm and VT520 key sequences using the bundled
host. A one-byte change in a private copy of that host triggered the
system fallback and reproduced the expected Windows newline-mode limit.
The system fallback also handles missing components and failed bundled
console creation. The native Windows ARM64 sandbox regression also
passed with the bundled console, including a restricted custom command,
its descendant and Ctrl+C in `cmd.exe`.
[Backend comparison](PORTING-PARITY.md#december-3-windows-conpty-backend-comparison) · [Original Windows calibration](target/verification/ansi-newline-desktop/windows-conpty-calibration.json)

#### ANSI numeric keypad equals

The ANSI encoder now uses the documented Xterm application-keypad
sequence for the keypad equals key. DECKPAM selects SS3 X, and DECKPNM
restores the literal equals sign. The main keyboard equals key remains
literal in both modes. The terminal regression also checks the six
other operators and eight-bit SS3 on VT220.

The native XTerm binary on Fedora reproduced all six expected byte
sequences. Apple Silicon, Fedora ARM64 and Windows ARM64 each passed
306 terminal tests, 16 application input tests and strict terminal
Clippy. The remaining physical keypad and desktop delivery checks
retain their V4 scope.
[Verification record](PORTING-PARITY.md#december-3-ansi-numeric-keypad-equals)

#### ANSI Backarrow Key Mode

Xterm, VT420 and VT520 now accept DECBKM. With mode 67 set, Backspace
sends BS. Resetting the mode restores DEL. A soft terminal reset keeps
the selection and a hard reset restores DEL. Supported mode reports
return the live setting using the session's active C1 encoding.

The pinned Java core sent DEL in all 30 cases across ten ANSI profiles.
The Rust behavior follows the DEC references and the native Fedora XTerm
411 capture. Apple Silicon, Fedora ARM64 and Windows ARM64 each passed
308 terminal tests, 17 application input tests, formatting and strict
terminal Clippy with one build from the common source snapshot.
[Backarrow mode verification](PORTING-PARITY.md#december-3-ansi-backarrow-key-mode)

#### ANSI graphic sets and single shifts

The pinned SithTermFX core recorded all 95 printable ASCII positions after
each of 18 graphic-set designators on all ten ANSI profiles. Fifteen
designators agree. Rust follows the DEC table for the Finnish Ö at the
reverse-solidus position, where Java renders Ô, and for the French Canadian
`9` alias, where Java renders ASCII. The capture retains the Java values.
[Designation capture](crates/terminal/tests/fixtures/sithtermfx/ansi-charset-designations.tsv) · [DEC VT330/340 Programmer Pocket Guide](https://vt100.net/dec/ek-vt3xx-hr-002.pdf)

Seven cases on the eight ANSI profiles with four graphic sets compare locking
shifts, single shifts and saved designations. Rust now saves the pending
SS2 or SS3 with the cursor and restores it for the next character. Restoring
a save without a shift clears any later shift. Restoring before a save also
reestablishes the default right-hand DEC Supplemental mapping. The Java
capture shows that its save consumes a pending shift and stores its
temporary left-hand mapping. Rust follows DEC's cursor-state rules in
these cases and still gates single shifts after an explicit VT100 downgrade.
[Shift capture](crates/terminal/tests/fixtures/sithtermfx/ansi-single-shifts.tsv) · [DEC VT520/VT525 Programmer Information](https://vt100.net/dec/ek-vt520-rm.pdf)

The full pinned Java core passed 361 tests. Apple Silicon and Windows ARM64
each passed all 289 Rust terminal tests and strict terminal Clippy. Rust
replayed the captures whole, in seven-byte blocks and byte by byte.
Workspace formatting passed. The first Windows run flagged the new
test's hex decoder in Clippy. The repeat verified the corrected test
against the same production source and removed the private Windows run
directory.
[Verification summary](target/verification/20261130-ansi-character-sets/verified-results.json) · [Failing Rust baseline](target/verification/20261130-ansi-character-sets/rust-before.log) · [Java tests](target/verification/20261130-ansi-character-sets/java-full.log) · [Apple Silicon tests](target/verification/20261130-ansi-character-sets/rust-after.log) · [Windows ARM64 tests](target/verification/20261130-ansi-character-sets/windows-tests.log) · [Windows cleanup](target/verification/20261130-ansi-character-sets/windows-cleanup.json)

#### ANSI window and device query replies

The pinned SithTermFX core and Rust compared seven window-report streams and
eleven device-attribute requests on all ten ANSI profiles. The window reports
use the first numeric parameter, including after empty fields. An explicit
zero remains the first number. Primary and secondary attributes answer with
the profile identity when the first number is zero or omitted. Java also
answers nonzero primary requests. Rust retains the DEC request rule and
checks the default and explicit-zero forms separately.
[Window capture](crates/terminal/tests/fixtures/sithtermfx/ansi-window-queries.tsv) · [Device capture](crates/terminal/tests/fixtures/sithtermfx/ansi-attribute-queries.tsv) · [DEC VT520/VT525 Programmer Information](https://vt100.net/dec/ek-vt520-rm.pdf)

An unchanged grid retains the measured pixel area. After a grid change the
previous area no longer answers `CSI 14 t`. The cell size and current grid
remain available, and the next measurement restores the physical area
report. The current renderer supplies the physical area directly so the
answer preserves rounding at fractional scale. VT220 also passes combined
window and identity requests with eight-bit controls.

Apple Silicon and Windows ARM64 each passed 293 terminal tests and strict
terminal Clippy. The full pinned Java core passed 363 tests. The Rust replay
used complete streams, seven-byte blocks and individual bytes. Workspace
formatting passed, and both platforms removed the private build and test
outputs.
[Verification summary](target/verification/20261130-ansi-status-queries/verified-results.json) · [Failing Rust baseline](target/verification/20261130-ansi-status-queries/rust-before.log) · [Java tests](target/verification/20261130-ansi-status-queries/java-full.log) · [Apple Silicon tests](target/verification/20261130-ansi-status-queries/rust-after.log) · [Windows ARM64 tests](target/verification/20261130-ansi-status-queries/windows-tests.log) · [Windows cleanup](target/verification/20261130-ansi-status-queries/windows-cleanup.json)

The December 4 packaged desktops replayed the eleven device-attribute
requests for each ANSI profile through a real local PTY, including the
silent explicit-nonzero cases. All ten profiles also reported their
measured raster, cell size and grid. The same-stream reply after a grid
change reported the new grid and retained cell size. A later request
reported the remeasured pixel area. Carry these checks into the candidate.
[Native ANSI replies](PORTING-PARITY.md#december-4-native-ansi-device-and-mode-replies-on-arm64) · [Native raster comparison](PORTING-PARITY.md#december-4-native-ansi-window-reports-and-eight-bit-controls-on-arm64)

#### ANSI and DEC mode reports

The pinned SithTermFX core replayed six mode-query streams on all ten ANSI
profiles. It returned a reply only for clipboard mode 5522. Rust now
answers ANSI and DEC private mode requests on Xterm and at DEC conformance
level 3 or higher. The replies report live insert, newline, cursor, screen,
keypad and bracketed-paste state. Level-dependent national and left/right
margin modes report their state when available. An unrecognized numeric
mode reports 0. The previous mouse and clipboard reports stay available
on the older profiles, and strict filtering still suppresses the private
clipboard query even after leading empty fields.
[Mode query fixture](crates/terminal/tests/fixtures/sithtermfx/ansi-mode-queries.tsv) · [DEC mode reports](https://vt100.net/dec/ek-vt520-rm.pdf) · [XTerm control sequences](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html)

The Rust replays check factory state, mode changes, aliases and reset in
complete streams, seven-byte blocks and individual bytes. VT420 also
checked eight-bit replies, read-only queries and a downgrade and return
to its native conformance level. Apple Silicon and Windows ARM64 each
passed 295 terminal tests and strict terminal Clippy. Workspace formatting
passed. The full pinned Java core passed 364 tests. The private Windows
source and build directory was removed.
[Verification summary](target/verification/20261130-ansi-mode-queries/verified-results.json) · [Failing Rust baseline](target/verification/20261130-ansi-mode-queries/rust-before.log) · [Java tests](target/verification/20261130-ansi-mode-queries/java-full.log) · [Apple Silicon tests](target/verification/20261130-ansi-mode-queries/rust-after.log) · [Windows ARM64 tests](target/verification/20261130-ansi-mode-queries/windows-tests.log) · [Windows cleanup](target/verification/20261130-ansi-mode-queries/windows-cleanup.json)

The six pinned mode streams also passed on each packaged desktop for
all ten ANSI profiles. Desktop sessions enable OSC 5522 and report
the reset paste-event state after a terminal reset. The isolated core
fixture leaves the protocol unavailable. The seven eight-bit profiles
passed device and geometry replies, seven-bit return and DEC
conformance downgrade on the native Unix PTYs and Windows over SSH.
VT420 and VT520 also passed the eight-bit Backarrow Key Mode replies.
Verify the encoding fix on packaged Windows ConPTY. Retain strict escape
filtering in the native regression set.
[Native ANSI replies](PORTING-PARITY.md#december-4-native-ansi-device-and-mode-replies-on-arm64) · [Eight-bit controls](PORTING-PARITY.md#december-4-native-ansi-window-reports-and-eight-bit-controls-on-arm64) · [Windows ConPTY acceptance](#windows-arm64-conpty-encoding)

#### ANSI mouse input reports

The pinned Java core recorded 408 mouse input cases per ANSI profile.
The Rust replay covered all ten ANSI profiles at three host-input chunk
sizes. It matched 387 captured results per profile. In the 21 deliberate
differences, Rust retains the xterm motion bit and modifiers for motion
with no button held and suppresses coordinates beyond the classic and
UTF-8 encodings' limits. All three local ARM64 hosts passed the 309
terminal tests, including the new protocol replay.
[Mouse fixture](crates/terminal/tests/fixtures/sithtermfx/ansi-mouse-reports.tsv) · [Native results](PORTING-PARITY.md#december-4-ansi-mouse-report-reference)

The corrected Fedora ARM64 desktop delivered exactly one SGR report per
legacy wheel detent for each of the four directions on X11. Native
Wayland verified one smooth-scroll report with the same executable.
The X11 desktop also verified normal and modified clicks, dragging,
unheld motion, pixel positions and disabled tracking.
[Desktop result](target/verification/terminal-mouse-reference-20261204/fedora-fix/result.json) · [Verification summary](target/verification/terminal-mouse-reference-20261204/verified.json)

A follow-up on Fedora ARM64 used an isolated rootful Xwayland server.
The older archive reported both halves of each of the four legacy wheel
button events. The corrected application reported each press once and
ignored the release. Click, drag, motion and pixel reports also passed.

A rootless GNOME Shell / Mutter Xwayland session confirmed the same
four-direction fix against the integrated archive. Both builds reported
one SGR event for each discrete scroll step delivered by Mutter. The
corrected build also passed normal click, pixel motion and suppression
when mouse tracking was disabled.
[Both Xwayland comparisons](PORTING-PARITY.md#december-4-fedora-xwayland-terminal-wheel-reports)

#### ANSI Alt escape mode

The ten ANSI profiles honor the host's private mode 1039 for named keys.
The pinned SithTermFX stream parser and profile encoder supply 1,000
captured results across factory state, disable, enable, RIS and DECSTR.
Disabling the mode sends numbered modifiers for function and editing keys,
removes the extra Escape from keypad arrows and sends Enter as a carriage
return. Ordinary cursor keys and Backspace retain their profile bindings.
RIS and DECSTR preserve the negotiated setting. A native VT420 fixture
checks the mode report and key bytes with eight-bit controls.
[Pinned mode parser](https://github.com/chardonnay/SithTermFX/blob/8b02de38b7c6396f1af2558b0b00477cfb9a2871/sithtermfx-core/src/main/java/com/sithtermfx/core/emulator/SithEmulator.java#L753-L758) · [Pinned key encoder](https://github.com/chardonnay/SithTermFX/blob/8b02de38b7c6396f1af2558b0b00477cfb9a2871/sithtermfx-core/src/main/java/com/sithtermfx/core/TerminalKeyEncoder.java#L116-L161) · [Recorded key bytes](crates/terminal/tests/fixtures/sithtermfx/ansi-alt-escape.tsv)

The Apple Silicon desktop verified the new state through the normal key
input route. A local PTY received the default Alt+F5 sequence, the numbered
modifier after disabling 1039, the restored escape-prefixed sequence
after enabling it and the cursor binding while the setting was disabled.
Fedora ARM64 verified 50 exact native PTY byte sequences each on X11
and native Wayland. Windows ARM64 matched the same 50 sequences in a
standard-user desktop session with the bundled ConPTY components.
Both integrated packages exercised Xterm and VT520, including hard
and soft resets with the Alt-prefix mode disabled. Repeat the focused
checks on the fixed release candidate.
[Native and cross-platform evidence](PORTING-PARITY.md#december-2-ansi-alt-escape-mode)
[Fedora and Windows packaged acceptance](PORTING-PARITY.md#december-4-native-desktop-alt-escape-mode)

#### ANSI host grid resize

The ten ANSI profiles accept `CSI 8;rows;columns t` from an interactive
stream. The parser applies the new dimensions before answering a following
`CSI 18 t`. Omitted or zero dimensions use the current size. The pane owns
the upper limit and applies the measured grid again after a layout change.
The session sends the effective size to the local PTY or remote SSH
channel and publishes it for rendering and recording. Mouse reports and
selection starts use the visible text grid. Scheduler jobs and replay keep
their configured geometry.
[Pinned window operations](https://github.com/chardonnay/SithTermFX/blob/8b02de38b7c6396f1af2558b0b00477cfb9a2871/sithtermfx-core/src/main/java/com/sithtermfx/core/emulator/SithEmulator.java#L559-L582) · [Recorded resize and reply bytes](crates/terminal/tests/fixtures/sithtermfx/ansi-remote-resize.tsv) · [Verification](PORTING-PARITY.md#december-2-ansi-host-grid-resize)

Fedora ARM64 verified the host resize and a subsequent native window
resize under X11 and Wayland. The Windows ARM64 desktop matched the host
resize and pixel report over live SSH. After a native window size
change, the terminal and remote PTY agreed on the fresh raster. A later
oversized request used the new pane cap.
[Fedora desktop checks](PORTING-PARITY.md#december-2-native-ansi-and-petscii-resize) · [Visible Windows check](PORTING-PARITY.md#december-2-windows-visible-ansi-resize)

#### HP 700/92 ANSI private modes

The HP 700/92 now uses the first parameter of a DEC private set or reset
sequence in ANSI mode. In the pinned reference, `CSI ? 7;25 l` disables
autowrap while the cursor stays visible. `CSI ? 25;7 l` hides the cursor
while autowrap stays enabled. An omitted or unsupported first parameter
leaves both modes unchanged. Hosts can set or reset both modes by sending
two sequences.

The ten captures verify cursor visibility, text at the right margin and
the exact cursor position reply. Rust replays each stream whole, in
seven-byte chunks and byte by byte. The baseline hid the cursor in the
first capture and failed the comparison. Apple Silicon and Windows ARM64
passed all 298 Rust terminal tests and strict terminal Clippy with the fix.
Workspace formatting and all 383 pinned Java core tests passed.
[Verification summary](target/verification/20261130-hp70092-private-modes/verified-results.json) · [Failing baseline](target/verification/20261130-hp70092-private-modes/macos-baseline.log) · [Pinned capture](crates/terminal/tests/fixtures/hp/hp70092-private-modes.after.txt) · [Windows cleanup](target/verification/20261130-hp70092-private-modes/windows-cleanup.json)

A follow-up verified the ANSI parameter limit with 16, 17 and 20
parameters and with omitted values beyond the limit. The parser executes
the retained prefix and consumes the tail. The fixture checks the bold and
foreground attributes, the following reset and the cursor position reply.
[HP ANSI parameter verification](PORTING-PARITY.md#december-2-hp-70092-ansi-parameters)

A second follow-up matches the pinned parser's numeric range and use of
the question mark. It preserves the first-parameter rule for private
mode changes and verifies that status requests get their normal replies.
The fixture also checks absolute addressing and the overflow defaults
for movement and erasure.
[HP ANSI parser verification](PORTING-PARITY.md#december-2-hp-70092-ansi-parser-and-status-replies)

#### Wyse and TeleVideo grid resize

The pinned SithTermFX comparison covers 33 cases across all three Wyse
and all three TeleVideo profiles. It records the visible rows, scrollback
order and cursor after changing the height, narrowing or widening the
grid, and changing the width while an application scroll region is active.
Rust now preserves populated rows below the cursor and moves displaced
rows into scrollback. The ordinary resize keeps valid vertical margins.
The WY-160 and TVI920/925 captures confirm that the next line feed stays
within those margins after a width change.

Native Wyse 80/132-column commands use the same content-preserving
reflow. The pinned widening capture omits the first glyph after the
old wrap boundary. The Rust fixture keeps the complete 110-character
input on the widened line for all three Wyse profiles. The capture
retains the Java output.
[Resize streams](crates/terminal/tests/fixtures/sithtermfx/legacy-resize.tsv) · [Pinned Java capture](crates/terminal/tests/fixtures/sithtermfx/legacy-resize.expected.txt) · [Rust widening expectation](crates/terminal/tests/fixtures/sithtermfx/legacy-resize-rust.expected.txt)

Apple Silicon and Windows ARM64 each passed 296 terminal tests and
strict terminal Clippy. Workspace formatting passed. The pinned Java
core passed 381 tests, including the HP, TeleVideo and Wyse reference
suites. The Rust resize fixtures ran whole, in seven-byte chunks and
byte by byte. The private Windows run directory was removed.
[Verification summary](target/verification/20261130-legacy-terminal-resize/verified-results.json) · [Failing Rust baseline](target/verification/20261130-legacy-terminal-resize/rust-before.log) · [Java tests](target/verification/20261130-legacy-terminal-resize/java-full.log) · [Apple Silicon tests](target/verification/20261130-legacy-terminal-resize/rust-after.log) · [Windows ARM64 tests](target/verification/20261130-legacy-terminal-resize/windows-tests.log) · [Windows cleanup](target/verification/20261130-legacy-terminal-resize/windows-cleanup.json)

#### PETSCII grid resize

PETSCII now preserves populated rows when the display shrinks with the
cursor above the lower rows. It collapses the empty suffix and moves
displaced top rows into scrollback. At the same width, growing the display
appends blank rows and keeps existing scrollback in place. The pinned
SithTermFX capture also checks width reflow up to 80 columns, a pending
right-margin wrap, simultaneous width and height changes, and text written
after resizing in the lowercase and reverse-video modes.

The baseline dropped the bottom two rows of the populated screen after
the cursor moved up. A shrink-only correction exposed the existing
pullback from scrollback during height growth. Both differences are
covered by the eight fixtures. Apple Silicon and Windows ARM64 each passed
299 terminal tests and strict terminal Clippy. The pinned Java core passed
all 385 tests.
[Resize inputs](crates/terminal/tests/fixtures/petscii/resize.tsv) · [Pinned capture](crates/terminal/tests/fixtures/petscii/resize.expected.txt) · [Verification summary](target/verification/20261130-petscii-resize/verified-results.json) · [Shrink baseline](target/verification/20261130-petscii-resize/macos-baseline.log) · [Growth baseline](target/verification/20261130-petscii-resize/macos-shrink-only.log) · [Windows cleanup](target/verification/20261130-petscii-resize/windows-cleanup.json)

The Apple Silicon desktop resized a restored PETSCII pane from 97 × 19 to
97 × 14 cells and back. All 19 populated rows survived. The five displaced
top rows stayed in scrollback after growth, and the grid gained five
blank rows. New bytes continued at the expected cursor position after
each change. At 66 × 19 cells, an existing lowercase line reflowed and
accepted more text. The bytes survived a further height change to 66 × 16
and the return to 97 × 19.

The driver resized the actual window through the macOS Accessibility
API. The private PTY's grid measurements matched the viewport and scrollback
read through the Control API. The copied debug build required a disposable
profile at startup. All application and PTY processes exited and the private
profile and development outputs were removed.
[Apple Silicon desktop checks](target/verification/20261130-macos-petscii-resize/verified-desktop.json) · [Per-stage measurements](target/verification/20261130-macos-petscii-resize/desktop-result.json) · [Source recheck](target/verification/20261130-macos-petscii-resize/source-recheck.json) · [Build cleanup](target/verification/20261130-macos-petscii-resize/clean-dev.log)

The native Windows ARM64 static-CRT release passed five local ConPTY stages
and thirteen stages over a private SSH connection with a pinned host key.
The foreground terminal's height change reduced the ConPTY grid from 98 × 21
to 98 × 15. Narrowing reached 69 × 18 and restoring recovered 98 × 21. The
local console and Control API agreed on every measured grid. ConPTY transports
UTF-8 and VT sequences, so the SSH check supplied the original PETSCII bytes.

The SSH pane changed from 105 × 23 to 105 × 16 and back. The prior portable
build lost `R017` through `R023` when it shrank. The current build retained
all 23 populated rows, moved seven top rows to scrollback, and added seven
blank rows on growth. New bytes went to the expected cursor position after
each height change. The wrapped lowercase text reflowed at 74 × 20, accepted
new text there and survived restoration to 105 × 23. The peer's PTY recorded
the same grid at every fixture command. Both desktop processes ran with a
limited token. The temporary Windows tasks, profiles, release output and
private SSH fixture were removed.
[Windows desktop checks](target/verification/20261130-windows-petscii-resize/verified-desktop.json) · [Per-stage measurements](target/verification/20261130-windows-petscii-resize/attempt-1.json) · [Prior build row loss](target/verification/20261130-windows-petscii-resize/baseline-7-failed-ssh-shortened.json) · [SSH peer measurements](target/verification/20261130-windows-petscii-resize/ssh-peer-result.json) · [Source recheck](target/verification/20261130-windows-petscii-resize/source-recheck.json) · [Windows cleanup](target/verification/20261130-windows-petscii-resize/windows-cleanup.json)

Both Fedora ARM64 desktop backends retained all 24 populated PETSCII rows
when the viewport shrank. X11 moved seven rows into scrollback and
Wayland moved four. Growing appended blank rows and left displaced text
in scrollback. Both backends retained a wrapped digit stream when
narrowing and widening, and displayed new text at the cursor. The
separate OpenSSH peer recorded the measured grid after native changes.
[Fedora X11 results](target/verification/fedora-v4-workspace/evidence/desktop.json) · [Fedora Wayland results](target/verification/fedora-v4-workspace/wayland-evidence/desktop.json)

#### Legacy navigation and function keys

The eight HP, TeleVideo and Wyse profiles match the pinned SithTermFX v1.2.7
startup encoder for ordinary arrows, Home, End, Insert, Delete, Page Up,
Page Down, Enter, Tab, Backspace and F1–F24. The capture includes unbound
function keys and every Shift, Alt and Control combination. It covers the
HP 700/92 shifted softkeys, the Wyse 60 and 160 extended function keys,
and the inherited ANSI navigation bindings on the TeleVideo 910. The
Java encoder checked 7,104 combinations across its three platform
configurations. Its only platform differences in this capture were the
horizontal arrow bindings. Each native Rust run checked 2,368 combinations.

Apple Silicon and Windows ARM64 each passed all 297 Rust terminal tests
and strict terminal Clippy. Workspace formatting passed. The pinned Java
core passed all 382 tests. The existing keypad arrow cases cover that
separate input route.
[Pinned capture](crates/terminal/tests/fixtures/sithtermfx/legacy-navigation-keys.tsv) · [Verification summary](target/verification/20261130-legacy-navigation-keys/verified-results.json) · [Java tests](target/verification/20261130-legacy-navigation-keys/java-full.log) · [Apple Silicon tests](target/verification/20261130-legacy-navigation-keys/macos-tests.log) · [Windows ARM64 tests](target/verification/20261130-legacy-navigation-keys/windows-tests.log)

The native Windows ARM64 desktop sent 104 synthetic key events to the
eight profiles with one private shell per profile. ConPTY recorded all 84
expected byte sequences. Shift+Page Up stayed in the desktop scrollback on
all eight profiles. F13 and F24 produced no bytes on the six profiles
without those bindings. Both Wyse profiles with extended function keys
sent their expected sequences. The application binary matched the verified
portable release, and the source recheck found only test, fixture and plan
changes after that build.

An initial virtual-key-only Up event took the keypad route. A direct
ConPTY check preserved all 20 supplied sequences, including HP Up
(`ESC A`). Resending navigation with explicit extended scan codes
exercised the main keyboard route. The completed run verified the foreground
owner and PTY `TERM` for each profile. All private application and recorder
processes exited, and Windows removed the scheduled task and temporary
directories.
[Desktop checks](target/verification/20261130-legacy-navigation-keys/verified-desktop.json) · [ConPTY calibration](target/verification/20261130-legacy-navigation-keys/calibration/observed.tsv) · [Source recheck](target/verification/20261130-legacy-navigation-keys/desktop-source-recheck.json) · [Windows cleanup](target/verification/20261130-legacy-navigation-keys/desktop-cleanup.json)

The Apple Silicon desktop sent 152 synthetic key events across the same
eight profiles, with 19 events per profile. The private PTYs recorded all
132 expected byte sequences, including Option word movement, Home and End,
HP 700/92 shifted softkeys, and F13 and F20 on the Wyse 60 and 160.
Shift+Page Up produced no PTY bytes on all eight profiles, and F13 and
F20 produced no bytes on the six profiles without those bindings.

The debug build used a source copy with a startup guard that required a
disposable profile. The copied keyboard, terminal and session sources
matched the worktree. The driver verified the foreground process and PTY
`TERM` for each profile. All eight applications quit with status 0,
the recorders exited, and the run directory and development build outputs
were removed.
[Apple Silicon desktop checks](target/verification/20261130-macos-legacy-navigation-keys/verified-desktop.json) · [Per-key receipts](target/verification/20261130-macos-legacy-navigation-keys/key-observations.json) · [Source recheck](target/verification/20261130-macos-legacy-navigation-keys/source-recheck.json) · [Build cleanup](target/verification/20261130-macos-legacy-navigation-keys/clean-dev.log)

Fedora ARM64 exercised the same eight legacy profiles on X11 and native
Wayland, adding F24 to the Apple Silicon chord set. Each backend sent
160 native keyboard events and recorded all 134 expected PTY byte sequences.
Eighteen unbound function keys and eight Shift+Page Up chords produced no
PTY bytes per backend. The private Wayland keymap exposed F13 and F20 as
function keys. Both backends reused the same packaged executable. Physical
keyboard input remains open.
[Fedora legacy key delivery](PORTING-PARITY.md#december-4-fedora-arm64-native-legacy-key-delivery)

#### macOS desktop key delivery to a native PTY

An Apple Silicon desktop run sent 33 synthetic macOS keyboard events to the
test window across three independent cursor and keypad mode combinations.
A status query and reply confirmed each mode change before input. The raw
local PTY received all 30 expected byte sequences. The cases included Home,
End, arrows, Alt word movement, Alt+F1, Control+F5, Control+Shift+Page Up
and Control+Alt+Delete. Shift+Page Up stayed on the desktop input route and
produced no PTY bytes in all three modes.

The copied build added only a startup guard bound to the disposable profile.
The keyboard, terminal and session code matched the worktree. Two shorter
startup attempts ended before AppKit reported the window. The later attempt
waited for readiness and ran the complete matrix. The application quit with
status 0, the PTY exited, and the private run directory was removed.
Physical keyboard input and native Linux desktop delivery remain in V4.
[Verification summary](target/verification/20261130-native-terminal-key-delivery/verified-results.json) · [Key receipts](target/verification/20261130-native-terminal-key-delivery/key-observations.json) · [Raw PTY bytes](target/verification/20261130-native-terminal-key-delivery/pty-bytes.bin) · [Source and guard scope](target/verification/20261130-native-terminal-key-delivery/source.json)

#### Windows ARM64 desktop key delivery

On Windows 11 ARM64 build 26300, the unchanged application snapshot
passed a native static-CRT MSVC release build. The test launched that
executable with an interactive standard token and restored a private
xterm-256color local session. It sent 33 synthetic Windows keyboard chords
across three cursor and keypad mode combinations. The private ConPTY
recorded all 30 expected byte sequences. Shift+Page Up produced no PTY bytes
in each mode. The two setup attempts exposed activation and retained focus
in the desktop driver. The completed attempt verified the foreground window
owner before sending each chord and restored focus once.

An independent ConPTY host forwarded all three mode requests. It delivered
30 escape sequences and three text controls byte-for-byte to the same
fixture. The application and the ConPTY child exited with status 0. Cargo
development and release cleanup succeeded, and the scheduled task, copied
source, test profile and run directory were removed.
[Verification summary](target/verification/20261130-windows-native-terminal-keys/verified-results.json) · [Native build](target/verification/20261130-windows-native-terminal-keys/build-result.json) · [Key receipts](target/verification/20261130-windows-native-terminal-keys/desktop/keys.json) · [Raw ConPTY bytes](target/verification/20261130-windows-native-terminal-keys/desktop/pty-bytes.bin) · [Calibration](target/verification/20261130-windows-native-terminal-keys/calibration-calibration.json) · [Cleanup](target/verification/20261130-windows-native-terminal-keys/cleanup.json)

The development and first release attempts stopped on missing Rust dependency
metadata. A serial release retry stopped on allocation failure. Identifying
and terminating a stalled monitor from a completed Windows test freed the VM
for the successful retry. The monitor held 53,528 MiB of private memory.
[Serial build log](target/verification/20261130-windows-native-terminal-keys/serial-release-build.log) · [Monitor cleanup](target/verification/20261130-windows-native-terminal-keys/monitor-cleanup.json)

#### Windows ARM64 terminal bell

The verified November 30 Windows ARM64 portable executable ran in a private
xterm-256color ConPTY session with a standard interactive token. Two idle
windows, a single BEL and a three-BEL burst before opt-in all had peak level
zero. The test enabled **View › Audible Bell** and confirmed its check mark.
Two single BELs and one burst then produced the same normalized endpoint
peak of 0.34567 as the direct Windows Default Beep control. An OSC title
update terminated by BEL changed the tab title without producing sound.
After the menu disabled the bell, both a single BEL and a burst again
measured zero. A second direct control still produced the original peak.
[Verification summary](target/verification/20261130-windows-arm64-audible-bell/verified-results.json) · [Menu unchecked](target/verification/20261130-windows-arm64-audible-bell/capture-2.png) · [Menu checked](target/verification/20261130-windows-arm64-audible-bell/capture-10.png) · [OSC measurement](target/verification/20261130-windows-arm64-audible-bell/reply-6.json)

The first run missed the second toggle because the driver clicked before
the pointer movement settled. The repeat waited for the new position before
each click. Measurements retained only peak levels and timing. Windows
reports render endpoint peaks before endpoint attenuation, and the VM's
endpoint stayed muted at its existing volume. This verifies the Windows
audio route through the endpoint. Physical speaker output remains open.
Fedora verified the corresponding X11 server and Wayland compositor paths.
Both Windows processes exited with status 0, and the
scheduled task, extracted executable and private profile were removed.
[Windows endpoint metering](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudiometerinformation) · [Process result](target/verification/20261130-windows-arm64-audible-bell/result.json) · [Cleanup](target/verification/20261130-windows-arm64-audible-bell/cleanup.json)
[Fedora bell verification](PORTING-PARITY.md#december-2-fedora-arm64-portable-package-and-terminal-bell)

Forwarding currently permits thirteen concurrent streams and four remote listener
registrations per SSH connection. Establish a reference workload before raising
these bounds. The broad HP hardware statement likewise needs an opcode/device
comparison before a new implementation ticket.

Native Wayland desktop drops use a surface-scoped `text/uri-list` Copy offer
through the existing clipboard worker. The app resolves the compositor drop
coordinates in the current SFTP window, including scrolled folder rows. The
offer is finished after the local copy or server upload queue accepts the
validated selection. Fedora ARM64 verified the native GTK-to-Iced handshake
and app-side destination and generation tests. The native Nautilus runs
used a pinned OpenSSH peer and verified drops into the current directory
and onto a scrolled folder row in both panes, in the hosted tab and
the detached window. Repeat the checks on the final candidate.
[Protocol checkpoint](PORTING-PARITY.md#incoming-wayland-file-drops-in-sftp) · [Native SFTP uploads](PORTING-PARITY.md#december-4-fedora-arm64-nautilus-drops-into-sftp) · [Native local copies](PORTING-PARITY.md#december-4-fedora-arm64-nautilus-drops-into-the-sftp-local-pane)

The V6 follow-up traces the remaining private operations to Sunset's SSH
NIST ECDSA adapters and rPGP's RSA decryption and ECDH/X448 operations.
The 2026-11-15 lockfile and offline dependency-tree check found
`crypto-bigint 0.5.5`,
`elliptic-curve 0.13.8` and OpenPGP `pgp 0.21.0` with `rsa 0.9.10`.
The advisory check on 2026-11-15 identified the fixed versions as
`crypto-bigint >=0.7.6` and `rsa >=0.10.0`. SSH's separate `rsa 0.10.0`
provider is already corrected.
[Bigint advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html),
[RSA advisory](https://rustsec.org/advisories/RUSTSEC-2023-0071.html).
At that review, the upstream
[RustCrypto migration](https://github.com/rpgp/rpgp/pull/573) was open.
The published rPGP 0.21.1 manifest uses RSA 0.9.10
and the same elliptic-curve generation.
[rPGP 0.21.1 dependency manifest](https://github.com/rpgp/rpgp/blob/v0.21.1/Cargo.toml)
Evaluate the NIST curve migration separately against the existing
cryptography constraints and all private-key and route fixtures. Review
OpenPGP decryption blinding and legacy backup restore before adopting a
new provider.

The previously recorded Windows ARM64 dependency tree confirms the affected NIST
generation is active through Sunset even when inspecting `kortty-ssh` alone.
OpenPGP and the application's direct RSA dependency select `rsa 0.9.10`
in that record. The 2026-11-24 inspection of [Cargo.lock](Cargo.lock) confirmed
`crypto-bigint 0.5.5`, `elliptic-curve 0.13.8`, `pgp 0.21.0` and `rsa 0.9.10`,
alongside the newer SSH RSA dependencies. Refresh the advisory database
and inspect the dependency paths for each target before choosing a fix.
The independent external SSH review remains open.

The recorded SSH-only dependency tree resolved the old private NIST operations
through Sunset's `ecdsa_portable` and `p256_portable`, `p384_portable` and
`p521_portable` adapters. The active `ssh-key` ECDSA feature parses key
representations. The stable RustCrypto curve generation reaches patched
`crypto-bigint` through `elliptic-curve 0.14`, with `ctutils` and `cmov`.
`cmov 0.5.4` selects the AArch64/x86-64 assembly backends without a portable
Cargo switch. The existing exception in [HANDOFF.md](HANDOFF.md) covers the
RSA provider. The ECDSA use requires an explicit scope decision or a
separately verified backend. Keep the existing encrypted OpenSSH and PKCS#8
key parsing behavior and verify all three curve algorithms over the wire.
[RustCrypto elliptic-curve manifest](https://github.com/RustCrypto/traits/blob/elliptic-curve-v0.14.3/elliptic-curve/Cargo.toml).
[RustCrypto cmov backends](https://github.com/RustCrypto/utils/blob/cmov-v0.5.4/cmov/src/backends.rs).

The November 28 read-only refresh confirms that both named advisories remain
open. The lockfile matches its recorded HEAD and still contains affected
crypto-bigint 0.5.5 and rsa 0.9.10 beside the corrected SSH RSA generation.
The latest published pgp 0.21.1 still requires the old RSA, NIST and cx448
versions; its RSA decrypt path, like the locked 0.21.0 path, calls the RSA
method without a blinding RNG. The application's reviewed OpenPGP document
import reaches that private operation. A patch-version update therefore does
not close either alert. The upstream migration PR remains open and unmerged.

The current elliptic-curve 0.14.3 release requires crypto-bigint 0.7.8 or later.
The inspected patched bigint/ctutils/cmov chain still selects assembly on
normal AArch64 and x86-64 builds, with no Cargo feature for a portable backend.
Keep the existing SSH-RSA-only exception unchanged. Qualify a separately
verified backend/backport or obtain the explicit scope decision before a
migration that expands assembly use. Static lock paths through optional
ssh-key RSA/curve features are not proof that those backends are active in
the selected desktop feature set. No package-manager resolution, target build,
full advisory scan, timing test or fix is claimed by this read-only refresh.
The refresh occurred during the Windows testing pause.
[Current dependency copies, source evidence and upgrade blockers](PORTING-PARITY.md#november-28-read-only-cryptography-dependency-and-upstream-refresh)

The November 30 read-only refresh compared the modified [Cargo.lock](Cargo.lock)
at SHA-256 `27bc18fb00dd3c84948f87eaffc3fd36fbc850c84ac088a01e1a6a5cafa334b4`
with `6bc071cd05fa`. Both resolve the same copies for these alerts. Registry
`crypto-bigint 0.5.5` still enters via `elliptic-curve 0.13.8` in the
Sunset and OpenPGP graph and via OpenPGP's `cx448 0.1.1`. Registry
`rsa 0.9.10` still enters via the application manifest and `pgp 0.21.0`.
Sunset's separate RSA provider uses the patched `rsa 0.10.0` and
`crypto-bigint 0.7.11`. The published rPGP 0.21.1 manifest still specifies
RSA 0.9.10, and its migration PR is open. These two alerts still require
parent or implementation changes before release qualification.
[Bigint advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html) · [RSA advisory](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) · [rPGP 0.21.1 manifest](https://github.com/rpgp/rpgp/blob/v0.21.1/Cargo.toml) · [Migration PR](https://github.com/rpgp/rpgp/pull/573)

The December 2 preflight on `5e1f817` confirmed both older versions in the
normal application dependency tree. rPGP still lists v0.21.1 as its latest
release and its RSA migration PR remains open. This Mac reported no usable
code-signing identity in its current keychain search list. Record an
available Developer ID signing environment before starting the final
notarization run. [Release preflight](target/verification/porting-native-auth-runtime/release-preflight.txt)

The December 3 read-only refresh checked the same lockfile at SHA-256
`630e12f5cb4592a42f656768525302ec40d9d9a8b047019488d115a68a40cbb4`.
Both advisories still match the active dependency generations. The latest
rPGP release is v0.21.1. The updated migration branch now declares RSA 0.10,
`crypto-bigint` 0.7.11 and elliptic-curve 0.14. It remains an open PR, and
the proposed generation reaches `cmov` on ARM64. OpenPGP and Sunset's
separate NIST ECDSA adapters both still need a backend that meets the agreed
cryptography scope and native interoperability checks.
[Read-only dependency report](target/verification/three-arm64-integration-20261203/december-3-read-only-cryptography-recheck.json) · [rPGP migration](https://github.com/rpgp/rpgp/pull/573)

The same lockfile resolves `curve25519-dalek 4.1.3` through `ed25519-dalek`,
`x25519-dalek` and `pgp`. RUSTSEC-2026-0620 matches the version and requires
the x86-64 AVX-512 backend. The locked crate compiles that backend only with
nightly on x86-64. The repository CI and Windows release script select stable
Rust, and ARM64 is outside the advisory's affected architecture. Record the
actual compiler and backend flags for each fixed-revision x86-64 package to
confirm the disposition for the binaries. The existing OpenPGP parent
constraints still need review before a `curve25519-dalek` 5.x upgrade.
[Curve25519 advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) · [Locked backend source](https://github.com/dalek-cryptography/curve25519-dalek/blob/curve25519-4.1.3/curve25519-dalek/src/backend/mod.rs) · [CI](.github/workflows/ci.yml) · [Windows release script](scripts/release-windows.ps1)

The November 30 RustSec inventory compared 716 registry package entries to
database revision `05e4504a7e15`. A second matcher using the locked
`semver 1.0.28` reproduced all 20 version matches across 147 package and
advisory comparisons. Four matches are vulnerability records, ten are
unsoundness records and six are maintenance notices. The inventory covers
lockfile versions. Runtime use and platform conditions require their own
evidence.
[Lockfile inventory](target/verification/20261130-rustsec-lockfile-refresh/lockfile-rustsec.json) · [Semver cross-check](target/verification/20261130-rustsec-lockfile-refresh/semver-check.log)

RUSTSEC-2026-0592 was a `url 2.5.8` match. The JSON Schema companion
retriever passed a document reference to `Url::origin()` before enforcing
its length limit, and the Hugging Face downloader checked redirect origins
before validating their scheme. Both dependency declarations now require
`url 2.5.9`. The lockfile also selects its required `form_urlencoded 1.2.3`.
The two call sites enforce HTTP or HTTPS before checking origin, and the
schema retriever applies its existing length limit before parsing. The
locked target graphs select the patched version for macOS, Windows and
Linux on both ARM64 and x86-64. The same RustSec database revision now
returns 19 version matches, with only the `url` alert removed.
[URL advisory](https://rustsec.org/advisories/RUSTSEC-2026-0592.html) · [Schema retriever](src/snippets/json_schema/related.rs#L91) · [Hub redirect check](src/local_ai/managed_models/huggingface.rs#L679) · [Registry checksums and source digests](target/verification/20261130-rustsec-url-fix/sources.json) · [RustSec recheck](target/verification/20261130-rustsec-url-fix/rustsec-recheck.json)

Apple Silicon passed five JSON Schema tests, 45 Hugging Face tests and three
windowing tests. The cases covered a related schema through save and reopen,
same-origin Hub metadata and artifact requests, the allowed CDN and rejection
of unsupported redirect schemes. The four-thread application suite recorded
4,792 passed, zero failed and 217 ignored. Formatting and strict Clippy for
the application and windowing targets passed. The Windows and Linux checks
above are locked dependency graphs for the changed version.
[Schema tests](target/verification/20261130-rustsec-url-fix/schema-tests.log) · [Hub tests](target/verification/20261130-rustsec-url-fix/hub-tests.log) · [Windowing tests](target/verification/20261130-rustsec-url-fix/windowing-tests.log) · [Application tests](target/verification/20261130-rustsec-url-fix/application-tests.log) · [Clippy](target/verification/20261130-rustsec-url-fix/clippy.log)

The local Sunset manifest now requires `heapless 0.9.4` and the lockfile
resolves only that version. The crate archive matches the locked checksum.
The version recheck against the same RustSec database removed all nine
`heapless` records, RUSTSEC-2026-0574 through RUSTSEC-2026-0582, bringing
the inventory from 19 to 10 matches. The six ARM64 and x86-64 target graphs
for macOS, Windows and Linux select `heapless 0.9.4` through Sunset.
[Sunset dependency](vendor/sunset/Cargo.toml#L140) · [RustSec recheck](target/verification/20261130-heapless-ssh-fix/rustsec-recheck.json) · [First advisory](https://rustsec.org/advisories/RUSTSEC-2026-0574.html) · [Last advisory](https://rustsec.org/advisories/RUSTSEC-2026-0582.html)

On Apple Silicon and native Windows ARM64, all 51 SSH library tests and
four key-file tests passed. The Windows run used a limited token and a
private fixture directory. Apple Silicon also passed six real loopback
OpenSSH cases with each of the classic and hybrid exchange profiles,
covering keepalive, SFTP leases, PTY exec, direct channels, jumps and remote
forwarding. Two separate OpenSSH SFTP tests, formatting and strict Clippy
for the SSH library and key-file target passed. Both native runs removed
their development artifacts, and Windows removed its task and staging copy.
[Source and lock digests](target/verification/20261130-heapless-ssh-fix/source.json) · [Windows tests](target/verification/20261130-heapless-ssh-fix/windows-tests.log) · [Classic OpenSSH](target/verification/20261130-heapless-ssh-fix/macos-openssh-classic.log) · [Hybrid OpenSSH](target/verification/20261130-heapless-ssh-fix/macos-openssh-hybrid.log) · [SFTP](target/verification/20261130-heapless-ssh-fix/macos-sftp.log) · [Clippy](target/verification/20261130-heapless-ssh-fix/macos-clippy.log) · [Windows cleanup](target/verification/20261130-heapless-ssh-fix/windows-cleanup.json)

RUSTSEC-2026-0253 remains in the lockfile inventory for `lru 0.16.4`,
resolved through Cryoglyph's 0.16 requirement. The checked build graphs
leave both crates inactive on macOS, Windows and Linux on ARM64 and x86-64,
with both default and all workspace features. This disposition covers the
inspected build graphs. Review it if a packaging change enables the renderer
that uses Cryoglyph.
[LRU advisory](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) · [Target and feature check](target/verification/20261130-heapless-ssh-fix/lru-target-graphs.log)


## Maintenance and completion

For each work package, trace the pinned action, defaults, persistence and policy
into the native UI and execution route. Implement the connected flow, add focused
regression/failure checks and run the applicable native acceptance. Record the
source snapshot, binary/package hashes, platform/architecture/window system,
steps, result and remaining limitation in PORTING-PARITY.

Preserve the existing Connection Manager map, Teamwork, saved local profiles,
designs, signed runtime lifecycle, automatic knowledge refresh, journal summaries,
snippet recovery/PDF, serial library, durable SFTP recovery, scheduler journals,
recording exchange and manual/updater implementations. Their specific remaining
cases are listed above.

Follow [AGENTS.md](AGENTS.md) for shared Cargo targets, private test profiles,
scratch/process cleanup and keeping the latest verified packages/checksums.
Record verification cleanup and package promotion in the current checkpoint;
pending build or package work must not be reported as completed cleanup.

The port is complete only after in-scope implementation gaps are closed,
remaining audits have an explicit disposition and the native/interoperability/
security/performance gates have evidence. Deferred hardware and unavailable
release/provider prerequisites must remain visible until accepted or explicitly
removed from scope.
