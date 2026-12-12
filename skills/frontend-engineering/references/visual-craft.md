# Visual Craft Reference

Concrete tokens, layouts, component details, and chart rules for the rules in `SKILL.md`.
If the project already has a design system, use it and skip the starter tokens.

## Starter tokens (copy, then set `--hue` and `--tint`)

Contrast-checked for light and dark at any hue. `light-dark()` follows the OS theme.

```css
:root {
  color-scheme: light dark;
  --hue: 200;            /* accent hue: pick from the brand or subject. Avoid 270-310 (purple) unless asked. */
  --tint: var(--hue);    /* neutral tint: 60-80 gives warm grays, 240-260 gives cool grays */

  --bg:            light-dark(oklch(0.985 0.003 var(--tint)), oklch(0.16 0.006 var(--tint)));
  --surface:       light-dark(oklch(1 0 0),                   oklch(0.205 0.008 var(--tint)));
  --sunken:        light-dark(oklch(0.955 0.005 var(--tint)), oklch(0.13 0.006 var(--tint)));
  --border:        light-dark(oklch(0.90 0.006 var(--tint)),  oklch(0.30 0.010 var(--tint)));
  --border-strong: light-dark(oklch(0.62 0.012 var(--tint)),  oklch(0.55 0.012 var(--tint)));
  --text:          light-dark(oklch(0.21 0.012 var(--tint)),  oklch(0.95 0.005 var(--tint)));
  --text-muted:    light-dark(oklch(0.47 0.012 var(--tint)),  oklch(0.72 0.010 var(--tint)));
  --accent:        light-dark(oklch(0.47 0.14 var(--hue)),    oklch(0.78 0.12 var(--hue)));
  --on-accent:     light-dark(oklch(0.99 0 0),                oklch(0.16 0.006 var(--tint)));
  --accent-soft:   color-mix(in oklch, var(--accent) 12%, var(--bg));
  --danger:        light-dark(oklch(0.52 0.19 27),  oklch(0.74 0.15 27));
  --warning:       light-dark(oklch(0.50 0.11 75),  oklch(0.80 0.12 75));
  --success:       light-dark(oklch(0.48 0.12 150), oklch(0.76 0.13 150));

  --font-sans: ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
  --font-serif: ui-serif, Georgia, "Times New Roman", serif;
  --font-mono: ui-monospace, "SF Mono", "Cascadia Code", Menlo, Consolas, monospace;
  --radius-sm: 6px; --radius-md: 10px; --radius-lg: 16px;
  --shadow: 0 1px 2px oklch(0 0 0 / 0.06), 0 4px 16px oklch(0 0 0 / 0.06);
}
:root[data-theme="light"] { color-scheme: light; }  /* optional manual theme switch */
:root[data-theme="dark"]  { color-scheme: dark; }

*, *::before, *::after { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font: 400 1rem/1.5 var(--font-sans); }
h1, h2, h3 { margin: 0; font-weight: 600; line-height: 1.15; text-wrap: balance; }
img, svg, video { display: block; max-width: 100%; }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
```

Token jobs: `--bg` page, `--surface` cards and inputs, `--sunken` wells and table headers, `--border` dividers, `--border-strong` input outlines, `--accent` primary action, links, selection, `--accent-soft` selected rows and badges.

Tailwind v4: map tokens in CSS with `@import "tailwindcss";` and `@theme inline { --color-surface: var(--surface); --color-accent: var(--accent); }` (gives `bg-surface text-accent` without any legacy `tailwind.config.js`).

## Pick a direction

Choose one row and apply all of its levers. Mixing rows produces generic output.

| Direction | Fits | Levers |
| :--- | :--- | :--- |
| Editorial | marketing, docs, content | Serif display headings, 64-96px section gaps, warm `--tint` (60-80), hairline rules instead of cards, radius 2-4px, no shadows |
| Technical | dev tools, dashboards, admin | 14px body, mono for numbers and ids, tight 8-16px spacing, cool `--tint` (250), borders not shadows, radius 4-6px |
| Friendly | consumer apps, onboarding | 16-18px body, radius 12-16px, one soft shadow, saturated accent, large controls (48px) |
| Stark | portfolios, product showcases | Near-monochrome, accent only on the primary action, 48-64px display type, radius 0, strong grid alignment |

## Layout recipes

Page container: `max-width: 72rem; margin-inline: auto; padding-inline: clamp(1rem, 4vw, 2rem);`

**Landing page**
- Order: nav (logo, 2-4 links, one button), hero, product visual or proof, 2-4 feature sections, final call to action, footer.
- Hero: headline of 10 words or fewer naming the concrete benefit, one sentence of support, one primary button and at most one secondary.
- Show a real product visual: a working component, screenshot, code sample, or diagram. Never abstract blobs or stock illustration.
- Vary section shapes: text beside a visual, a full-width visual, a comparison table, one large quote. Do not repeat a three-card grid.
- A left-aligned hero with the visual on the right (stacked on mobile) reads as more designed than everything centered.

**Dashboard**
- Order: title with time range, 2-4 KPI stats, one dominant chart, then supporting detail (a table or two smaller charts).
- KPI stat: muted 14px label, 24-32px value with `tabular-nums`, optional change as text ("+4.2% vs last week"). No icon, no sparkline unless asked.
- Show only metrics the data supports. Do not add tiles to fill a row.
- Charts sit on the page or in one plain surface. Use a table when users compare exact values.

**App screen and forms**
- One navigation pattern: sidebar (240-280px, becomes a top bar or drawer below 768px) or top nav. Not both.
- Forms: one column, labels above inputs, `max-width: 36rem`, 24px between field groups, primary action last. Separate destructive actions and confirm them.
- Lists: rows with dividers, not one card per item. Row = primary text, muted secondary text, right-aligned meta or action.

## Component details

- **Button**: heights 32, 40, 48px; inline padding 12, 16, 20px; weight 500; `--radius-md`. Primary = `--accent` fill with `--on-accent` text. Hover = `color-mix(in oklch, var(--accent) 88%, black)`. Style all states: hover, active, focus-visible, disabled, loading (keep the width, add `aria-busy="true"`).
- **Input**: 40px high, 1px `--border-strong`, `--radius-sm`, `--surface` fill. Error = `--danger` border plus a text message below. A placeholder is not a label.
- **Card**: `--surface`, 1px `--border`, `--radius-lg`, 16-24px padding. Add `--shadow` only if there is no border.
- **Table**: header 12-14px muted weight 500 on `--sunken`; cell padding 12px 16px; bottom borders only; numbers right-aligned with `tabular-nums`.
- **Badge**: 12px weight 500, padding 2px 8px, full radius, `--accent-soft` fill. It always contains text.
- **Icons**: one icon set (the project's, else inline SVG with `stroke="currentColor"`), 16-20px inline, one stroke width.
- **Skeleton**: same size as the final content, `--sunken` fill.

## Charts

Use the project's chart library if one is installed. For a simple chart with none, write inline SVG.

**Choose the form**
- One value: a stat, not a one-bar chart. One value against a limit: a meter or progress bar, not a two-slice pie.
- Compare categories: bars (horizontal and sorted descending when ranked). Over time: line. Distribution: histogram. Correlation: scatter.
- Part of a whole: stacked bar before donut; never a pie with more than 5 slices. More than 7 categories: table or small multiples.
- Never a dual axis, 3D, or the same data drawn twice.

**Rules**
- Use source values, labels, units, and order exactly. Never invent, smooth, or interpolate points. Label estimates and derived values.
- Bar axes start at zero. Bars are at most 32px thick. Axis titles include units ("duration (s)").
- Axes, grid lines, and labels are neutral and thin. Color goes on the data marks only.
- One series uses `--accent`. Several series take colors in fixed order, at most 6, and a category keeps its color in every view.
- Series palette (3:1 on `--bg` and `--surface`): `light-dark(oklch(0.58 0.15 H), oklch(0.74 0.13 H))` with H = 250, 45, 160, 330, 95 in that order.
- Label up to 4 series directly at the line end; otherwise use one legend. Never both.
- Compact ticks: `new Intl.NumberFormat(undefined, { notation: "compact" })`. Fewer ticks at narrow widths; text never below 11px.
- Accessible: `role="img"` plus an `aria-label` stating the takeaway. Key values are visible or in a table, not hover-only.

## SVG and diagrams

- Set `viewBox` and style `width: 100%; height: auto`. Never a fixed pixel width.
- Use `currentColor` and token variables for stroke and fill so both themes work.
- Add `vector-effect="non-scaling-stroke"` so lines keep their width when scaled.
- SVG text does not wrap and scales with the viewBox. Keep labels short. For a full-width chart, measure the container with `ResizeObserver` and redraw.
- Decorative SVG: `aria-hidden="true"`. Meaningful SVG: `role="img"` with a `<title>`.
- Diagrams: size each node to its text plus 24px padding; at most 4 nodes per row; connectors stop at node edges and never cross text; structure is neutral; at most 2 non-neutral hues, each with one meaning.
