# Tailwind CSS, shadcn/ui & Lucide Reference

Use this reference when building UIs with **Tailwind CSS**, **shadcn/ui** (Radix / Base UI primitives), and **Lucide (`lucide.dev`)** icons.

## 1. Establish the Design-Language Contract First
Before writing JSX, lock these 5 decisions once and obey them across every screen:
1. **Container & Grid**: App shell width (`max-w-7xl` / `max-w-6xl`), reading width (`max-w-prose`), gutter (`px-4 sm:px-6 lg:px-8`), column gaps (`gap-4` dense, `gap-6` standard, `gap-8` editorial).
2. **Surface Ramp**: Use semantic tokens exclusively — `bg-background` (page), `bg-card` (elevated container), `bg-muted` (recessed wells, table headers, subtle pills), `border-border` (hairlines), `text-foreground` (primary ink), `text-muted-foreground` (secondary ink), `bg-primary text-primary-foreground` (single primary action).
3. **Nested Radius Math**: Keep radii concentric (`innerRadius = outerRadius - padding`).
   - Outer `rounded-xl` (12px) with `p-2` (8px) → inner `rounded-md` (6px) or `rounded-sm` (4px).
   - Outer `rounded-2xl` (16px) with `p-4` (16px) → inner `rounded-lg` (8px).
   - Never put a sharp `rounded-none` box inside a `rounded-2xl` card or a larger radius inside a smaller one.
4. **Type & Data Discipline**: `tracking-tight text-balance` on display headings (`text-3xl+`), `tabular-nums` on every metric, badge count, price, and table column, `min-w-0 truncate` on flex/grid text cells.
5. **No Ad-Hoc Palette Drift**: Never mix raw Tailwind palette colors (`bg-slate-900`, `text-gray-500`, `border-zinc-700`) with semantic tokens (`bg-card`, `text-muted-foreground`, `border-border`). Pick semantic tokens so light/dark themes stay unified everywhere.

## 2. Tailwind CSS v4 Hygiene
- Target **Tailwind CSS v4** (`@import "tailwindcss";` in CSS — do **not** create legacy `tailwind.config.js` files or v3 `@tailwind base/components/utilities` directives unless modifying an existing v3 repo).
- Define design tokens in CSS and map them via `@theme inline { --color-background: var(--background); --color-card: var(--card); --color-primary: var(--primary); ... }` so every utility class (`bg-card`, `text-muted-foreground`, `border-border`) stays theme-aware automatically.
- Always merge conditional classes through the project's `cn()` helper (`clsx` + `tailwind-merge`) so later props override earlier classes cleanly instead of producing conflicting utilities.
- Avoid arbitrary pixel brackets (`p-[13px]`, `text-[15px]`, `w-[347px]`) unless matching a strict external spec — stay on the standard 4px scale (`1`, `2`, `3`, `4`, `6`, `8`, `12`, `16`).
- Style interactive states consistently: `transition-colors duration-150`, `focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2`, `disabled:pointer-events-none disabled:opacity-50`.

## 3. shadcn/ui Component Composition
- **Inspect `components/ui/` first** and reuse existing primitives (`Button`, `Card`, `Dialog`, `Sheet`, `Tabs`, `Table`, `Badge`, `Input`, `Label`, `Select`, `DropdownMenu`, `Tooltip`, `Separator`, `Skeleton`) instead of rebuilding modals, popovers, or selects from raw `<div>`s.
- **Extend via `cva` variants, not call-site class soup**: If a variant is needed more than twice (e.g., `size="xs"` or `variant="subtle"`), add it to the component's `cva(...)` definition in `components/ui/` rather than repeating 10 override classes everywhere.
- **Use `asChild` properly**: Render links styled as buttons with `<Button asChild><Link href="/settings">Settings</Link></Button>` — never nest `<button>` inside `<a>` or vice versa.
- **Preserve Radix accessibility**: Always include `DialogTitle` (use `sr-only` if visually hidden) and `DialogDescription` inside `DialogContent`; pair every `Input` with a `Label` (`htmlFor`/`id`); wrap `Tooltip` cleanly under `TooltipProvider`.
- **Keep one visual action hierarchy**: At most one `variant="default"` (primary) `Button` per section/dialog; pair with `variant="outline"` or `variant="ghost"` for secondary actions and `variant="destructive"` strictly for irreversible actions.

## 4. Lucide (`lucide.dev` / `lucide-react`) Icon Discipline
- Use **Lucide exclusively** (never mix Lucide with Heroicons, Font Awesome, or emoji icons in the same interface).
- **Lock one size & stroke scale app-wide**:
  - Inside `Badge` or dense metadata: `size-3.5 shrink-0 stroke-[1.75]`
  - Inside `Button`, `Input`, `DropdownMenuItem`, or inline text: `size-4 shrink-0 stroke-[1.75]`
  - Section headers, sidebar nav, empty states: `size-5 shrink-0 stroke-[1.75]`
- **Spacing**: Pair icons with labels using `gap-2` (or `gap-1.5` in compact controls), never ad-hoc margins on one side.
- **Accessibility**:
  - Icon beside visible text → `aria-hidden="true"`.
  - Icon-only button → `<Button size="icon" variant="ghost" aria-label="Close panel"><X className="size-4" aria-hidden="true" /></Button>`.
- **Never hallucinate icon names**: Verify exact icon exports exist in `lucide-react` (or check installed types) — e.g., `ChevronRight`, `ArrowUpRight`, `Search`, `SlidersHorizontal`, `Check`, `X`, `Loader2` (with `animate-spin` strictly for active loading).
