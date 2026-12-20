// The Raspberry X logo. The full logo is the RX mark with "LAUNCHER" next
// to it; the mark alone is used where that doesn't fit. The app icon
// (window, taskbar, tray, installer) is made by tools/make_icons.py.
import mark from "../assets/brand/mark.svg";
import wordmark from "../assets/brand/wordmark.svg";

const NAME = "Raspberry X Launcher";
// The file's own size: its letters are drawn on whole pixels, so it is sharpest
// when not scaled.
const WORD_SIZE = { width: 183, height: 37 };
const MARK_RATIO = 1447.4 / 1218.7;

/** RX mark + LAUNCHER. */
export function Wordmark({ className = "" }: { className?: string }) {
  return (
    <img
      src={wordmark}
      {...WORD_SIZE}
      alt={NAME}
      className={`wordmark ${className}`}
      draggable={false}
      decoding="async"
    />
  );
}

/** The RX mark on its own (collapsed sidebar). */
export function LogoMark({ height, className = "" }: { height: number; className?: string }) {
  return (
    <img
      src={mark}
      height={height}
      width={Math.round(height * MARK_RATIO)}
      alt={NAME}
      className={`logo-mark ${className}`}
      draggable={false}
    />
  );
}
