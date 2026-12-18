// Keeps the keyboard focus on the screen when the control that has it goes
// away (S010-N4): Cancel becomes Retry, Stop reading and Clear files
// disappear when there is nothing left for them. The core's answer and the
// notice that changes the screen come apart in time, so the page watches
// the screen and moves the focus to a stable neighbour when, and only when,
// the pressed control has left it and the focus fell to the page.

/** A pressed control that may go away is only waited for this long. */
const PATIENCE_MS = 5000;

type Waiting = { from: HTMLElement; targets: (() => HTMLElement | null)[]; at: number };

let pending: Waiting | null = null;

/** The control just pressed may go away; these are where the focus goes then. */
export function expectFocusLoss(from: EventTarget | null, ...targets: (() => HTMLElement | null)[]): void {
  pending = from instanceof HTMLElement ? { from, targets, at: Date.now() } : null;
}

/** The first element of the page that matches a selector. */
export const first =
  (selector: string): (() => HTMLElement | null) =>
  () =>
    document.querySelector<HTMLElement>(selector);

/** An attachment of the screen: watches it for the loss of the focus. */
export function restoreFocus(root: HTMLElement): () => void {
  const check = () => {
    if (!pending || pending.from.isConnected) return;
    const { targets, at } = pending;
    pending = null;
    if (Date.now() - at > PATIENCE_MS) return;
    // Focus that was moved on purpose, to somewhere in the page, stays.
    if (document.activeElement && document.activeElement !== document.body) return;
    for (const target of targets) {
      const element = target();
      if (element) {
        element.focus();
        return;
      }
    }
  };
  // The user moved the focus: what was expected no longer matters.
  const moved = (event: FocusEvent) => {
    if (pending && event.target !== pending.from) pending = null;
  };
  const observer = new MutationObserver(check);
  observer.observe(root, { childList: true, subtree: true });
  document.addEventListener('focusin', moved);
  return () => {
    observer.disconnect();
    document.removeEventListener('focusin', moved);
    pending = null;
  };
}
