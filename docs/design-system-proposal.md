# OpenCodex design system proposal

**Status:** Initial visual direction accepted after native Windows gallery review. Values remain adjustable as interaction, accessibility, and performance evidence arrives.  
**Source snapshot:** Lattice `babb20b35049dc4320777713ceb3dcf7ed24d975` (main, inspected 2026-12-09).  
**Product baseline:** the official Codex desktop app supplies workflows, navigation, and behavior. Lattice supplies the primary visual design-system reference. OpenCodex will not adopt Lattice's writing layout or features.

## What Lattice actually does

Lattice's [design-system guide](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/docs/design-system.md) and [exported design package](https://github.com/lattice-writer/lattice/tree/babb20b35049dc4320777713ceb3dcf7ed24d975/design-system) describe a Paper source of truth, an exported `tokens.json`/`tokens.css`/`DESIGN.md`, and a drift check against the shipping Tauri CSS. Its [GPUI preview](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/README.md) generates Rust tokens from that JSON. A central `Palette` resolves appearance, tint, and accent; a global theme applies it to GPUI Kit and editor themes. Type roles, elevation, interaction states, and components consume that theme rather than choosing colors locally. See [palette.rs](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/palette.rs), [theme.rs](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/theme.rs), and [components](https://github.com/lattice-writer/lattice/tree/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/components).

The visual grammar is compact chrome around more comfortable content; a neutral ground, sheet, and lifted surface; two text inks; one interaction accent; a distinct keyboard focus color; restrained status color; small line icons; and consistent geometry. Lattice uses 28/32 px control heights, 4/6/10/14 px radii, a 2 px spacing grid with most layout on 4 px steps, and type roles rather than arbitrary font sizes. It gives menus and dialogs their own elevation and has explicit hover, pressed, selected, focused, and disabled treatments. Its polished motion and custom scrollbar are real GPUI implementations, not just screenshot styling; they are optional techniques for OpenCodex because of our performance goal. See [DESIGN.md](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/design-system/DESIGN.md), [button.rs](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/components/button.rs), [field.rs](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/components/field.rs), and [scrollbar.rs](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/src/scrollbar.rs).

## Proposed OpenCodex foundations

This is a **semantic design**, with provisional measurements and colors to review in actual Windows rendering. It is not a request to copy Lattice's token file or GPUI implementation.

### Tokens and ownership

Keep one Rust `ui::design` owner with: `palette` (raw light/dark values), `tokens` (semantic color, geometry, typography, icon, and state roles), `theme` (resolved appearance and system changes), and `components` (small reusable GPUI controls). Feature views depend on semantic roles and components, never raw palette values. Add a token when a value is shared or expresses policy; permit one-off geometry when genuinely local. Avoid a second general-purpose theme engine or generated code until it removes real duplication.

The initial theme is neutral Graphite in system light/dark mode. Users can explicitly choose light or dark. Accent presets and tinted neutral themes are later options, once the default themes and contrast are verified. A theme switch resolves a complete immutable palette and updates visible views; it must not rebuild conversation data or restart App Server.

| Semantic role | Light proposal | Dark proposal | Use |
| --- | --- | --- | --- |
| `window` | `#F7F7F6` | `#171718` | Background behind the work area |
| `chrome` | `#EFEFF0` | `#131315` | Navigation and outer controls |
| `titlebar` | `#F6F6F7` | `#1B1B1D` | Native window chrome treatment |
| `content` | `#FAFAFA` | `#1F1F22` | Conversation and code surfaces |
| `panel` | `#FAFAFA` | `#1A1A1C` | Sidebars and docked panels |
| `raised` | `#FFFFFF` | `#252528` | Menus, dialogs, tool cards |
| `text.primary` | `#242426` | `#E9E9E7` | Main labels and body |
| `text.secondary` | `#5F5F64` | `#A0A0A7` | Metadata and secondary labels |
| `focus` | `#3B5BD6` | `#7F97FF` | Keyboard focus only |

These values follow Lattice's [exported color tokens](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/design-system/tokens.json) as a visual starting point. OpenCodex owns its final palette. Borders use separate `border.subtle` and `border.strong` roles, roughly 9% and 14% dark ink in light mode, 7.5% and 12% white in dark mode. A neutral action accent uses `#303033` light / `#E7E7E4` dark. Status roles are success, warning, danger, and information, with soft surfaces derived from their own color. Status color never substitutes for secondary text.

### Typography

Use a single sans interface family, a monospace code family, and at most one restrained display face. Proposed open-font stack: **Inter** for UI, **Ioskeley Mono** for code, and optionally **Instrument Serif** for major empty-state or dialog titles. On Windows, Segoe UI and Consolas remain fallbacks; multilingual fallback must be checked in GPUI. Do not use Lattice's private Timeless fonts. Bundle only the faces and weights we actually use, after inspecting their OFL notices and binary size. If the display face makes Codex screens feel ornamental, use Inter for titles too.

| Role | Proposed size / line height | Use |
| --- | --- | --- |
| Display | 30 / 36, regular | Rare welcome or empty-state title |
| Title | 18 / 24, regular or semibold | Dialog and major page title |
| Subtitle | 13 / 18, semibold | Panel and group heading |
| Body | 13 / 20, regular | Conversation controls and ordinary UI copy |
| Reading | 14 / 22, regular | Conversation message body |
| Caption | 12 / 16, regular | Metadata, timestamps, paths |
| Micro | 11 / 14, medium | Short counters only; never long text |
| Code | 12 / 18, mono | Code blocks, diffs, tool output |

This follows Lattice's [typography roles](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/docs/design-system.md#typography-roles), with a more comfortable reading role for chat. Do not scale every text role together for dense chrome; conversation content and input must stay readable. Check Windows font metrics, DPI scaling, wrapping, selection, and IME input in the GPUI proof.

### Space, surfaces, and density

Use a 2 px spacing base; layout gaps primarily 4, 8, 12, 16, 24, and 32 px. Use 2 and 6 px only for internal control adjustments. Compact controls are 28 px high; regular controls are 32 px. Menus and dense navigation use compact height, while the composer and dialogs may use regular height or grow with content. A visible icon may be 12, 14, or 16 px, but a clickable target is at least 24 px. Use 4 px radius for chips, 6 px for interactive controls, 10 px for cards/menus/panels, and 14 px for dialogs. Nested corners should remain visually concentric.

Surface hierarchy: window → chrome/side panels → conversation content → raised cards/overlays. Use subtle hairline dividers to explain ownership; avoid outlining every item. Cards should group meaningful units such as a tool invocation or approval request, rather than wrap every message. Shadows are reserved for overlays and a few raised controls. Default windows and panels remain opaque; no blur, acrylic, or backdrop effect is needed for the first release.

## Proposed reusable components

Build only components that have multiple real callers or encapsulate significant interaction policy. Initial shared controls: `Button`, `IconButton`, `TextField`/`SearchField`, `Card`, `Menu`, `Popover`, `Dialog`, `Tooltip`, `PanelHeader`, `Divider`, and a scroll container or scrollbar adapter. A component controls its visual states, focus behavior, and accessible label contract; feature views supply content and actions. `ConversationMessage`, `CodeBlock`, and `ToolExecutionCard` are feature-level patterns built from these primitives. We should inspect any GPUI component library's Windows behavior, dependency footprint, and accessibility before adopting it; Lattice's patched GPUI Kit is not a default dependency.

| Component | Proposed treatment |
| --- | --- |
| Buttons | One primary action per dialog; neutral secondary default; tinted lead action; ghost for low emphasis; danger wash for destructive action. 28/32 px sizes, 6 px radius. |
| Cards | 10 px radius, content or raised surface according to meaning, one border or elevation edge, no gratuitous shadow. |
| Fields | Content-colored fill, subtle 1 px edge, stronger hover/focus edge, explicit invalid and disabled states. Composer is a specialized multiline field with the same tokens. |
| Icons | Consistent line set, 14 px in chrome, 16 px in regular controls, 12 px beside metadata. Secondary ink at rest; primary when active; status color only when semantic. |
| Menus/popovers | Raised surface, 10 px outer radius, 6 px item radius, anchored to trigger, keyboard navigation and stable focus return. Submenus only where needed. |
| Dialogs | 14 px radius, clear title/body/action hierarchy, focus containment and Escape behavior. Approval dialogs must expose the exact operation and available responses from Codex. |
| Tooltips | Short label and shortcut; never the only way to learn a required action. Appear after a delay, and do not obscure focused content. |
| Scrollbars | Prefer GPUI/native behavior first. A quiet overlay scrollbar is an optional polish step only if it preserves keyboard, touchpad, and drag use without steady CPU or redraw cost. |

### Interaction states

Use one state contract across components: hover is a subtle fill, pressed is stronger, selected adds a persistent fill and primary text, active/current is stronger than selected, and disabled remains visible but cannot be activated. Keyboard focus uses one 2 px ring at a 2 px offset; pointer focus does not show it. Text fields use a strengthened border and caret instead of a second ring. Invalid state uses danger only at the field boundary and in the error text. Open menu triggers keep an explicit open state. Do not rely on color alone for selected or error meaning. Reduced-motion and Windows high-contrast behavior are part of the component contract.

Lattice's exact hover animation and sliding selection plate are not initial requirements. The first implementation can use immediate state changes or short fades; any animation must stop under reduced motion and must not animate layout or streamed text. Avoid continuous timers for idle controls.

## Codex-specific patterns

The official Codex app remains the behavioral reference for these patterns; the visual treatment below is OpenCodex's proposal.

- **Messages:** comfortable 14/22 reading text on the content surface, clear user/assistant identity and grouping through spacing and restrained surface contrast. Do not nest every assistant paragraph in a card. Keep timestamps, model, and token metadata at caption size and secondary ink. Streaming updates should alter only affected content, with stable scroll position.
- **Composer:** a multiline field with a deliberate focus state, visible attachment chips, model/reasoning/sandbox controls, and a send/stop action with unmistakable state. The supported App Server contract determines which controls exist and when they are enabled.
- **Code blocks:** mono 12/18, dedicated code surface, language/header row, copy control, horizontal scrolling for long lines, and syntax colors with checked contrast. Cap rendering work for long output; preserve full data via the authoritative conversation rather than rendering it all at once.
- **Tool execution cards:** compact header showing tool identity and running/succeeded/failed/approval state; optional duration and concise summary; expandable output/diff. Use status icon and text together. Large output is collapsed or virtualized. Approval controls are prominent and preserve the precise Codex choices.
- **Dividers and panels:** hairline dividers between major regions and within lists when needed. Navigation, conversation, and usage panes share a coherent surface ladder without importing Lattice's writing workspace layout.

## Performance and verification constraints

The design system is a means to reduce duplicate styling and redraw work, not a separate rendering engine. Resolve colors once per appearance change; avoid per-message theme computation. Reuse a small number of SVG assets and font faces. Keep long conversation lists and large tool output bounded through virtualization or incremental rendering based on measured workloads. No blur, translucent panel layers, looping animation, per-row animation controllers, or constant polling for visual effects in the initial UI. Compare RAM, CPU, disk footprint, and interaction/stream latency with the official Codex desktop app under the same workload.

Before approving implementation, inspect rendered light/dark component samples at common Windows DPI scales and keyboard navigation, then measure idle CPU and memory, theme-switch cost, long-history scroll latency, and streaming redraw latency. Do not claim Lattice's macOS appearance or its patched GPUI behavior automatically transfers to Windows.

## License boundary

The repository root [LICENSE](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/LICENSE) is Apache-2.0, but Lattice's [NOTICE](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/NOTICE) and [GPUI README](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/README.md#license) explicitly place the GPUI preview under GPL-3.0-or-later and its Trellis port under a separate non-commercial license; the README identifies a conflict for distributing their combined binary. **Do not copy or depend on the preview's app, `lattice-ui`, Trellis, or patched crates as a shortcut.** Studying their architecture and visual behavior is useful; any source reuse needs a separate license and dependency review.

Lattice documents Inter, Instrument Serif, and Ioskeley Mono as OFL fonts in its [font sources and notices](https://github.com/lattice-writer/lattice/tree/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/assets/fonts); obtain any chosen fonts from their original projects and include their notices. Timeless has a separate restricted distribution route and is excluded. Lucide assets carry ISC and, for some Feather-derived icons, MIT notices in [Lattice's icon license](https://github.com/lattice-writer/lattice/blob/babb20b35049dc4320777713ceb3dcf7ed24d975/gpui/crates/lattice-ui/assets/LICENSE-LUCIDE); obtain selected icons from Lucide directly, retain notices, and avoid bundling its whole set unnecessarily. No fonts, icons, or code are being copied into OpenCodex by this proposal.

## Review decisions

1. Review the neutral Graphite light/dark direction and the semantic surface ladder, or identify a desired change.
2. Choose whether the restrained serif title voice belongs in OpenCodex; Inter-only titles are the simpler option.
3. Review the proposed density: 28 px compact controls, 32 px regular controls, and 14/22 conversation reading text.
4. Review the initial component scope and the policy of measuring visual effects before adding them.

The native Rust/GPUI gallery was built with GPUI 0.3.0, Inter, and Ioskeley Mono. The user reviewed the rendered direction and said it looks good before application screens. The gallery currently uses visual field samples and menu/dialog previews; production text editing, focus behavior, accessibility, and overlay placement still require implementation and verification. The accepted direction is recorded in `PROJECT.md`.
