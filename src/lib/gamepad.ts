// Controller mode: navigate Raspberry X with a controller (PlayStation, Xbox,
// Nintendo and others) through the browser Gamepad API (no extra dependency).
// Buttons are numbered by their place, so every brand works the same.
//
// Cost: nothing while the setting is off (no listeners at all). While it is on,
// the controller is read once per frame only while a controller is connected,
// the window is visible and Raspberry X has focus; otherwise the loop stops.

const BTN = { A: 0, B: 1, X: 2, Y: 3, LB: 4, RB: 5, MENU: 9, UP: 12, DOWN: 13, LEFT: 14, RIGHT: 15 } as const;

/** Whose button names to show. "any": no controller was used yet. */
export type PadKind = "any" | "playstation" | "xbox" | "nintendo";
export type PadButton = "A" | "B" | "X" | "Y" | "LB" | "RB" | "MENU";

/** What is printed on the buttons, by their place on an Xbox controller. */
const NAMES: Record<Exclude<PadKind, "any">, Record<PadButton, string>> = {
  playstation: { A: "✕", B: "○", X: "□", Y: "△", LB: "L1", RB: "R1", MENU: "Options" },
  xbox: { A: "A", B: "B", X: "X", Y: "Y", LB: "LB", RB: "RB", MENU: "☰" },
  nintendo: { A: "B", B: "A", X: "Y", Y: "X", LB: "L", RB: "R", MENU: "+" },
};

export function padButton(kind: PadKind, b: PadButton): string {
  return kind === "any" ? `${NAMES.playstation[b]} / ${NAMES.xbox[b]}` : NAMES[kind][b];
}

/** The two buttons that change the page. */
export function padPages(kind: PadKind): string {
  const pair = (k: Exclude<PadKind, "any">) => `${NAMES[k].LB} ${NAMES[k].RB}`;
  return kind === "any" ? `${pair("playstation")} / ${pair("xbox")}` : pair(kind);
}

/** The brand from the controller's id, e.g. "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)". */
export function padKind(id: string): PadKind {
  const s = id.toLowerCase();
  if (/054c|dualsense|dualshock|playstation/.test(s)) return "playstation";
  if (/057e|nintendo|joy-con/.test(s)) return "nintendo";
  return "xbox";
}

type Dir = "up" | "down" | "left" | "right";

export interface PadHandlers {
  /** B with nothing open to close. */
  back: () => void;
  /** LB / RB. */
  page: (step: -1 | 1) => void;
  /** Menu button. */
  search: () => void;
  /** Controller used or put away: show or hide the button hints. */
  active: (on: boolean) => void;
  /** Another kind of controller is used now. */
  kind: (kind: PadKind) => void;
}

let handlers: PadHandlers | null = null;
let frame = 0;
let enabled = false;
let lastInput = 0;
let shownActive = false;
let shownKind: PadKind = "any";
/** Slot of the controller that was used last. */
let current = -1;
const pressed = new Set<number>();
let held: { dir: Dir; next: number } | null = null;

const FOCUSABLE = 'button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex="0"], [role="button"]';

function layer(): ParentNode {
  // Dialogs and menus capture navigation.
  const tops = document.querySelectorAll(".menu, .modal, [role=dialog]");
  return (tops[tops.length - 1] as HTMLElement | undefined) ?? document;
}

function visible(e: HTMLElement) {
  const r = e.getBoundingClientRect();
  if (r.width < 2 || r.height < 2) return false;
  const cs = getComputedStyle(e);
  return cs.visibility !== "hidden" && cs.display !== "none";
}

function center(r: DOMRect) {
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}

/** An open dropdown (Select): it is driven with its own keys. */
function openSelect(): HTMLElement | null {
  const e = document.activeElement as HTMLElement | null;
  return e?.classList.contains("select") && e.getAttribute("aria-expanded") === "true" ? e : null;
}

/** Move focus to the nearest item in a direction. */
function move(dir: Dir) {
  if (openSelect()) {
    // Up and down walk through the options; left and right do nothing.
    if (dir === "up" || dir === "down") key(dir === "up" ? "ArrowUp" : "ArrowDown");
    return;
  }
  const items = Array.from(layer().querySelectorAll<HTMLElement>(FOCUSABLE)).filter(visible);
  if (!items.length) return;
  const cur = document.activeElement as HTMLElement | null;
  if (!cur || cur === document.body || !items.includes(cur)) {
    items[0].focus();
    return;
  }
  const a = center(cur.getBoundingClientRect());
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const e of items) {
    if (e === cur || e.contains(cur) || cur.contains(e)) continue;
    const b = center(e.getBoundingClientRect());
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const main = dir === "left" ? -dx : dir === "right" ? dx : dir === "up" ? -dy : dy;
    const cross = dir === "left" || dir === "right" ? Math.abs(dy) : Math.abs(dx);
    if (main <= 4) continue;
    const score = main + cross * 2.5;
    if (score < bestScore) {
      bestScore = score;
      best = e;
    }
  }
  if (best) {
    best.focus({ preventScroll: true });
    best.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

function focused(): HTMLElement | null {
  const e = document.activeElement as HTMLElement | null;
  return e && e !== document.body ? e : null;
}

function key(name: string) {
  (focused() ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));
}

function onPress(b: number) {
  const h = handlers;
  if (!h) return;
  switch (b) {
    case BTN.A: {
      const e = focused();
      if (openSelect()) key("Enter"); // choose the highlighted option
      else if (e) e.click();
      else move("down");
      break;
    }
    case BTN.B:
      if (openSelect() || document.querySelector(".menu, .modal, [role=dialog]")) key("Escape");
      else h.back();
      break;
    case BTN.Y: {
      const card = focused()?.closest<HTMLElement>("[data-game-id]");
      card?.querySelector<HTMLButtonElement>(".play-btn:not(:disabled)")?.click();
      break;
    }
    case BTN.X: {
      const card = focused()?.closest<HTMLElement>("[data-game-id]");
      // Found by class: the labels are translated.
      card?.querySelector<HTMLButtonElement>(".game-more")?.click();
      break;
    }
    case BTN.LB:
      h.page(-1);
      break;
    case BTN.RB:
      h.page(1);
      break;
    case BTN.MENU:
      h.search();
      break;
  }
}

/** Older controllers without a known layout report the D-pad as one axis: 8 steps, clockwise from up. */
function readHat(p: Gamepad): Dir | null {
  const v = p.axes[9];
  if (p.mapping === "standard" || v === undefined || v < -1.01 || v > 1.01) return null;
  const step = Math.round((v + 1) * 3.5);
  return step === 0 ? "up" : step === 2 ? "right" : step === 4 ? "down" : step === 6 ? "left" : null;
}

function readDir(p: Gamepad): Dir | null {
  const ax = p.axes[0] ?? 0;
  const ay = p.axes[1] ?? 0;
  if (p.buttons[BTN.UP]?.pressed || ay < -0.6) return "up";
  if (p.buttons[BTN.DOWN]?.pressed || ay > 0.6) return "down";
  if (p.buttons[BTN.LEFT]?.pressed || ax < -0.6) return "left";
  if (p.buttons[BTN.RIGHT]?.pressed || ax > 0.6) return "right";
  return readHat(p);
}

/** The controller in use. Another one takes over when one of its buttons is pressed. */
function pickPad(): Gamepad | undefined {
  const pads = navigator.getGamepads().filter((p): p is Gamepad => !!p && p.connected);
  const last = pads.find((p) => p.index === current);
  const busy = (p: Gamepad) => p.buttons.some((b) => b.pressed);
  const p = last && busy(last) ? last : (pads.find(busy) ?? last ?? pads[0]);
  if (p && p.index !== current) {
    current = p.index;
    pressed.clear();
    held = null;
  }
  const kind = p ? padKind(p.id) : "any";
  if (p && kind !== shownKind) {
    shownKind = kind;
    handlers?.kind(kind);
  }
  return p;
}

function setActive(on: boolean) {
  if (on === shownActive) return;
  shownActive = on;
  document.documentElement.classList.toggle("pad-active", on);
  handlers?.active(on);
}

function loop(now: number) {
  frame = 0;
  if (!shouldRun()) return;
  // Schedule the next frame first, so an error in one press can't stop the
  // controller until Raspberry X is refocused.
  frame = requestAnimationFrame(loop);
  const p = pickPad();
  if (p) {
    for (const b of [BTN.A, BTN.B, BTN.X, BTN.Y, BTN.LB, BTN.RB, BTN.MENU]) {
      const down = !!p.buttons[b]?.pressed;
      if (down && !pressed.has(b)) {
        pressed.add(b);
        lastInput = now;
        setActive(true);
        onPress(b);
      } else if (!down) pressed.delete(b);
    }
    const dir = readDir(p);
    if (dir) {
      lastInput = now;
      setActive(true);
      if (!held || held.dir !== dir) {
        held = { dir, next: now + 380 };
        move(dir);
      } else if (now >= held.next) {
        held.next = now + 120;
        move(dir);
      }
    } else held = null;
  }
  // Mouse or keyboard took over: hide the hints after a while.
  if (shownActive && now - lastInput > 20000) setActive(false);
}

function anyPad() {
  return navigator.getGamepads().some((p) => !!p && p.connected);
}

function shouldRun() {
  return enabled && document.visibilityState === "visible" && document.hasFocus() && anyPad();
}

function sync() {
  if (shouldRun()) {
    if (!frame) frame = requestAnimationFrame(loop);
  } else {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    pressed.clear();
    held = null;
    if (!enabled || !anyPad()) setActive(false);
  }
}

const EVENTS: [EventTarget, string][] = [
  [window, "gamepadconnected"],
  [window, "gamepaddisconnected"],
  [window, "focus"],
  [window, "blur"],
  [document, "visibilitychange"],
];

/** Turn controller mode on or off. */
export function setControllerMode(on: boolean, h: PadHandlers) {
  handlers = h;
  if (on === enabled) return;
  enabled = on;
  for (const [t, e] of EVENTS) {
    if (on) t.addEventListener(e, sync);
    else t.removeEventListener(e, sync);
  }
  sync();
}
