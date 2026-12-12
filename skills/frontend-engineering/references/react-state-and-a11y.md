# React State and Accessibility Patterns

Do/Don't code for the state, accessibility, and security rules in `SKILL.md`.
Examples use React and TypeScript. The same ideas apply in Vue, Svelte, Solid, and plain JS.

## Derive, don't mirror

```tsx
// Don't: copied state goes stale and costs an extra render.
const [visible, setVisible] = useState<Item[]>([]);
useEffect(() => { setVisible(items.filter((i) => i.name.includes(query))); }, [items, query]);

// Do: compute during render. Add useMemo only if profiling shows it is slow.
const visible = items.filter((i) => i.name.includes(query));
```

- A value you can compute from props or other state is not state.
- To reset a component when its subject changes, give it a key: `<Editor key={docId} />`. Do not reset with an effect.
- Respond to a user action inside its event handler, not in an effect that watches state.

## Async status and abort-safe fetch

```tsx
type Async<T> =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "error"; message: string }
  | { status: "ready"; data: T };

function useUser(id: string): Async<User> {
  const [state, setState] = useState<Async<User>>({ status: "idle" });
  useEffect(() => {
    const ctrl = new AbortController();
    setState({ status: "loading" });
    (async () => {
      try {
        const res = await fetch(`/api/users/${encodeURIComponent(id)}`, { signal: ctrl.signal });
        if (!res.ok) throw new Error(`Request failed (${res.status})`);
        const data = parseUser(await res.json()); // validate at the boundary, no `as` cast
        if (!ctrl.signal.aborted) setState({ status: "ready", data });
      } catch {
        if (ctrl.signal.aborted) return; // stale request: ignore it
        setState({ status: "error", message: "Could not load the user. Try again." });
      }
    })();
    return () => ctrl.abort(); // runs when id changes or the component unmounts
  }, [id]);
  return state;
}
```

Render every status. `fetch` does not reject on HTTP errors, so always check `res.ok`.

```tsx
switch (state.status) {
  case "idle":
  case "loading": return <p role="status">Loading user…</p>;
  case "error":   return <p role="alert">{state.message} <button onClick={retry}>Retry</button></p>;
  case "ready":   return state.data.posts.length === 0 ? <EmptyPosts /> : <PostList posts={state.data.posts} />;
}
```

## Form fields

```tsx
const id = useId();
<label htmlFor={id}>Email</label>
<input id={id} name="email" type="email" autoComplete="email" required
  aria-invalid={error ? true : undefined}
  aria-describedby={error ? `${id}-error` : undefined} />
{error && <p id={`${id}-error`} role="alert">{error}</p>}
```

- Use a real `<form onSubmit>` so Enter submits. Set `type="button"` on buttons that do not submit.
- Keep submit enabled and validate on submit. Show the error beside its field and clear it when the user edits that field.
- While submitting: disable the button, keep its label visible, and ignore repeat submits.
- Set the right `type`, `inputMode`, and `autoComplete` so mobile keyboards and autofill work.

## Dialogs

```tsx
function ConfirmDialog({ open, onClose, onConfirm }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal(); // focus trap, Escape, and backdrop for free
    if (!open && dialog.open) dialog.close();     // focus returns to the trigger
  }, [open]);
  return (
    <dialog ref={ref} onClose={onClose} aria-labelledby={titleId}>
      <h2 id={titleId}>Delete project?</h2>
      <p>This removes all 12 files and cannot be undone.</p>
      <form method="dialog">
        <button>Cancel</button> {/* method="dialog" closes it, which fires onClose once */}
        <button type="button" onClick={onConfirm}>Delete project</button>
      </form>
    </dialog>
  );
}
```

Don't build a modal from a `<div>` with a click handler. If the project has a dialog component (Radix, Headless UI, shadcn), use that.

## Buttons, toggles, and disclosure

```tsx
// Don't: not focusable, no keyboard support, no role.
<div className="btn" onClick={save}>Save</div>

// Do
<button type="button" onClick={save}>Save changes</button>
<button type="button" aria-pressed={bold} onClick={toggleBold}>Bold</button>
<button type="button" aria-expanded={open} aria-controls={panelId} onClick={toggle}>Filters</button>
<div id={panelId} hidden={!open}>…</div>
<button type="button" aria-label="Close" onClick={close}><XIcon aria-hidden="true" /></button>
```

- Tabs: use the project's tab component. Otherwise `role="tablist"`, `role="tab"` with `aria-selected`, `role="tabpanel"`, and arrow keys moving between tabs.
- A link navigates, a button acts. Do not style an `<a>` without `href` as a button.
- Announce results the user cannot see change: `<p role="status">{message}</p>`. Keep that element mounted and change only its text.

## Safe links and safe text

```ts
const SAFE_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

export function safeHref(raw: string): string | undefined {
  try {
    const url = new URL(raw, window.location.origin); // relative URLs resolve to this site
    return SAFE_PROTOCOLS.has(url.protocol) ? url.href : undefined;
  } catch {
    return undefined;
  }
}
```

```tsx
const href = safeHref(user.website);
{href ? <a href={href} target="_blank" rel="noopener noreferrer">{user.website}</a> : <span>{user.website}</span>}
```

```js
// Don't: any markup in comment.body runs as HTML.
list.innerHTML += `<li>${comment.body}</li>`;

// Do: build nodes, set text.
const li = document.createElement("li");
li.textContent = comment.body;
list.append(li);
```

## Plain JS: one state object, one render function

```js
let state = { status: "idle", items: [] };
let ctrl;

function setState(next) { state = next; render(); }

async function search(query) {
  ctrl?.abort();                       // cancel the previous request
  const mine = (ctrl = new AbortController());
  setState({ status: "loading", items: state.items });
  try {
    const res = await fetch(`/api/search?q=${encodeURIComponent(query)}`, { signal: mine.signal });
    if (!res.ok) throw new Error(`Request failed (${res.status})`);
    const items = await res.json();
    if (!mine.signal.aborted) setState({ status: "ready", items });
  } catch {
    if (!mine.signal.aborted) setState({ status: "error", items: [] });
  }
}

function render() {
  resultsEl.setAttribute("aria-busy", String(state.status === "loading"));
  errorEl.hidden = state.status !== "error";
  emptyEl.hidden = !(state.status === "ready" && state.items.length === 0);
  listEl.replaceChildren(...state.items.map((item) => {
    const li = document.createElement("li");
    li.textContent = item.title;
    return li;
  }));
}
```

- The DOM is output only. Never read state back from class names or text content.
- Put the script after the elements it queries, or use `defer`. Check that every queried element exists.
- Attach one listener on a stable parent (event delegation) instead of re-adding listeners after each render.
