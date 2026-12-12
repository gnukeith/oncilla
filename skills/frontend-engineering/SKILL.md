---
name: frontend-engineering
description: High-craft frontend design and engineering standards - visual hierarchy, typography, spacing, restrained color, responsive layout, clean state modeling, accessibility, XSS safety, and runtime verification. Load when building, restyling, or refactoring any web UI - pages, landing pages, dashboards, apps, React/Vue/Svelte/Solid components, CSS, charts, or interactive visuals.
---

# Frontend Engineering

Build UIs that look deliberately designed and behave correctly in every state.
Every rule here is a default. An existing project design system or an explicit user request overrides it.

## Workflow (follow in order)

1. **Inspect.** Read `package.json`, the styling setup (Tailwind version, theme file, CSS variables), and 1-2 existing components. Reuse the project's tokens, components, and icon set. Never add a second CSS framework or UI kit.
2. **Name the job.** Write one sentence: who uses this screen, and what must they see or do first. That one thing gets the most visual weight. Everything else is quieter.
3. **Pick one direction.** With no design system, state the look in one sentence (example: "calm editorial, warm neutrals, one green accent") and define tokens before any component. Read `references/visual-craft.md` for starter tokens.
4. **Build in layers.** Semantic HTML with real content, then every state (loading, empty, error, ready), then layout and spacing, then color, then motion last.
5. **Verify.** Run the verification loop at the bottom. Do not report done before it passes.

## Visual craft

**Hierarchy**
- One dominant element per screen or section. One filled primary button per view; other actions are outline or text buttons.
- Build hierarchy with size, weight, and spacing first, color last. If everything is bold or colored, nothing stands out.
- Three text levels are enough: primary text, muted secondary text, and one accent for interactive things.

**Typography**
- At most 2 font families and 3 weights (400, 500 or 600, plus one heavier display weight if needed).
- Use only this size scale: 12, 14, 16, 20, 24, 32, 48, 64 px. Body is 16px (14px in dense app UI). Never below 12px.
- Line height 1.5 for body, 1.1-1.25 for headings. Limit prose width to `65ch`.
- Headings of 32px and up: `letter-spacing: -0.02em` and `text-wrap: balance`. Numbers in tables and stats: `font-variant-numeric: tabular-nums`.
- Sentence case for headings, labels, and buttons. No decorative all-caps. No emoji as icons.

**Spacing and layout**
- Use only this spacing scale: 4, 8, 12, 16, 24, 32, 48, 64, 96 px. No arbitrary values such as 13px or 22px.
- Space inside a group is smaller than space between groups: 8-12 inside, 24-32 between groups, 64-96 between page sections.
- Align to shared edges. Left-align text; center only a short hero headline.
- Peer items (cards, columns, stats) share the same padding, radius, and internal order.
- Group with spacing and dividers first. Use a card only for a discrete bounded object. Never nest cards.

**Color and surfaces**
- About 90% neutrals (background, surface, border, text, muted text) plus one accent hue.
- The accent has these jobs only: primary action, links, selected state, focus ring.
- Red, amber, and green mean error, warning, and success. Never use them as decoration or for arbitrary categories.
- All colors come from tokens (CSS variables or the theme). No hardcoded hex inside components. Support dark mode when the project does.
- Contrast: body text at least 4.5:1; large text, icons, and input borders at least 3:1.
- Depth: a 1px border or one soft shadow, not both. One radius scale (example: 6, 10, 16) used everywhere, with concentric nested radii (`inner = outer - padding`).

## Banned by default (AI-slop tells)

Use these only when the user asks for that exact look:
- Purple, indigo, or pink gradients; gradient text; neon glow; glassmorphism and `backdrop-filter` panels; blurred color blobs.
- Emoji or sparkle icons as bullets, icons, or badges.
- The automatic landing page: centered hero, three identical icon cards, generic call to action.
- A colored left border on a rounded card. Every block wrapped in a card. Every card lifting and scaling on hover.
- Invented content: fake stats, fake testimonials, fake customer logos, lorem ipsum, filler metrics.
- Unrequested chrome: search bars, filter toolbars, notification bells, avatars, sidebars of dead links, buttons that do nothing.
- Entrance animations on everything, infinite pulsing or floating, scroll-jacking, parallax.

## Content and first paint

- The first paint is useful with no hover, click, or setup: real content, a sensible default selection, key values visible.
- Every visible control works. If it is not wired, remove it.
- Use the user's real data and copy. If content is missing, write specific realistic copy and say so in your final message. Never present invented numbers as facts.
- Buttons start with a verb and use 1-3 words ("Save changes"). An error says what happened and what to do next. An empty state says what will appear here and offers the next action.
- Format numbers and dates with `Intl.NumberFormat` and `Intl.DateTimeFormat`. Never show a raw float.

## Responsive and overflow safety

- Mobile-first. The layout works from 320px to wide desktop with no horizontal page scroll.
- Flex or grid children that hold text get `min-width: 0` (Tailwind `min-w-0`). Grid tracks use `minmax(0, 1fr)`. Long strings get `overflow-wrap: anywhere` or truncation.
- Fluid sizing with `clamp()`: `font-size: clamp(2rem, 5vw + 1rem, 3.5rem)`; `padding-block: clamp(3rem, 8vw, 6rem)`.
- Self-wrapping grid: `grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr))`.
- Stack before content clips or overlaps. Wide table: drop optional columns first, then wrap the table in an `overflow-x: auto` container.
- Reserve space for media and async content (`aspect-ratio`, `width` and `height` attributes, skeletons of the final size) to prevent layout shift.
- Full-height layouts use `100dvh`, not `100vh`. Touch targets are at least 44x44px.

## State and data

- Derive during render. Never copy props or computed values into `useState` plus `useEffect`.
- Effects are only for syncing with something outside the UI: network, subscriptions, timers, browser APIs. User actions are handled in event handlers.
- Model async work as one status value, `idle | loading | error | ready`, not separate `isLoading`, `isError`, and `data` flags. Render all four, plus the empty `ready` case.
- Race safety: one `AbortController` per request, abort it in cleanup or before the next request, and ignore aborted results. An old response must never overwrite a newer one.
- Keep state as local as possible. Put shareable state (tab, filter, page) in the URL. No global store for one form or modal.
- List keys come from data ids, never the array index when items can reorder.
- If the project has a data library (TanStack Query, SWR, route loaders), use it instead of hand-written fetch effects.

## Semantics and accessibility

- Native elements: `<button>` for actions, `<a href>` for navigation, `<label>` for every input, `<dialog>` for modals, `<table>` for tabular data. Never a clickable `<div>` or `<span>`.
- Landmarks (`header`, `nav`, `main`, `footer`), one `<h1>`, heading levels in order.
- Keyboard: every control reachable with Tab in visual order, Enter or Space activates, Escape closes overlays, focus moves into a dialog and returns to its trigger on close.
- Visible focus: `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }`. Never remove an outline without a replacement.
- Icon-only buttons need `aria-label`. Decorative icons get `aria-hidden="true"`. Images need a real `alt`, or `alt=""` when decorative.
- Never signal meaning with color alone; pair it with text, an icon, or shape.
- Announce async results with `role="status"`. Link field errors with `aria-describedby` and `aria-invalid`.
- Prefer native HTML to ARIA. Wrong ARIA is worse than none.

## Motion

- Motion explains a state change. It is never decoration. Use 150-250ms with ease-out.
- Animate only `transform` and `opacity`. Never width, height, margin, top, or left.
- Motion is finite. No infinite loops except a loading spinner.
- Put animations and transitions inside `@media (prefers-reduced-motion: no-preference) { ... }` so reduced-motion users get none.

## Security

- Never put untrusted text into `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `dangerouslySetInnerHTML`, `v-html`, or `{@html}`. Use `textContent` or framework text interpolation. If HTML must be rendered, sanitize it first with the project's sanitizer (DOMPurify).
- Validate any URL from data before using it in `href` or `src`: parse with `new URL()` and allow only `http:`, `https:`, and `mailto:`. Reject `javascript:` and `data:`.
- `target="_blank"` links get `rel="noopener noreferrer"`. No secrets or private API keys in client code.

## Verification loop (mandatory)

1. **Static checks.** Run the project's own scripts from `package.json`: typecheck, lint, build, tests. For a standalone file, run `node --check file.js` and confirm every id, class, and function referenced from JS or CSS exists in the HTML. Fix and re-run until clean.
2. **States.** For each interactive component, check loading, empty, error, ready, very long text and large numbers, disabled, and keyboard-only use (Tab, Enter, Escape, visible focus). Use a browser tool (Playwright or a devtools MCP) if one is available; otherwise trace each state through the code by hand.
3. **Viewports.** Check 320px, 768px, and 1280px: no horizontal scroll, no clipped or overlapping text.
4. **Slop pass.** Re-read the banned list and delete every match. Remove unwired controls, invented data, unused CSS and imports, and `console.log`.
5. **Report honestly.** State which checks ran in a browser and which you only reasoned from code. Never claim a check you did not run.

## References (read only what the task needs)

Paths are relative to this skill's directory.
- `references/visual-craft.md` - starter design tokens, layout recipes (landing page, dashboard, app screen), component details, chart and SVG rules. Read it for new UIs, restyling, dashboards, charts, or visuals.
- `references/tailwind-shadcn-lucide.md` - design-language contract, concentric radius math, Tailwind v4 (`@theme inline`) & `cn()` discipline, shadcn/ui primitive composition, and Lucide (`lucide.dev`) icon sizing/a11y rules. Read it whenever using Tailwind, shadcn/ui, or Lucide.
- `references/react-state-and-a11y.md` - Do/Don't code for derived state, async status, abort-safe fetch, forms, dialogs, safe links, and plain-JS state. Read it when writing stateful or interactive components.
