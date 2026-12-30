import AlertTriangle from "@appica/icons-react/icons/system/alert-triangle";
import Calendar from "@appica/icons-react/icons/system/calendar";
import Gamepad from "@appica/icons-react/icons/devices/device-gamepad-2";
import GamepadFilled from "@appica/icons-react/icons/devices/device-gamepad-2-filled";
import Grid from "@appica/icons-react/icons/design/layout-grid";
import GridFilled from "@appica/icons-react/icons/design/layout-grid-filled";
import Help from "@appica/icons-react/icons/system/help";
import Left from "@appica/icons-react/icons/arrows/chevron-left";
import Lock from "@appica/icons-react/icons/system/lock";
import Maximize from "@appica/icons-react/icons/shapes/square";
import Minus from "@appica/icons-react/icons/math/minus";
import Moon from "@appica/icons-react/icons/weather/moon";
import Open from "@appica/icons-react/icons/arrows/arrow-up-right";
import PauseFilled from "@appica/icons-react/icons/media/player-pause-filled";
import PlayFilled from "@appica/icons-react/icons/media/player-play-filled";
import Plus from "@appica/icons-react/icons/math/plus";
import Radar from "@appica/icons-react/icons/map-and-travel/radar";
import Restore from "@appica/icons-react/icons/shapes/squares";
import Right from "@appica/icons-react/icons/arrows/chevron-right";
import Stack from "@appica/icons-react/icons/design/stack-2";
import Close from "@appica/icons-react/icons/system/x";

/** Each one by its own path, so that only these reach the build. */
const ICONS = {
  alert: AlertTriangle,
  calendar: Calendar,
  close: Close,
  gamepad: Gamepad,
  gamepadFilled: GamepadFilled,
  grid: Grid,
  gridFilled: GridFilled,
  help: Help,
  left: Left,
  lock: Lock,
  maximize: Maximize,
  minimize: Minus,
  moon: Moon,
  open: Open,
  pauseFilled: PauseFilled,
  playFilled: PlayFilled,
  plus: Plus,
  radar: Radar,
  restore: Restore,
  right: Right,
  sessions: Stack,
};

export type IconName = keyof typeof ICONS;

/** Decorative: the words beside it, or the label of its button, say it all. */
export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  const Drawing = ICONS[name];
  // The filled ones have no outline: a stroke would thicken them.
  return name.endsWith("Filled") ? (
    <Drawing size={size} />
  ) : (
    // The same thickness on the screen, whatever the size.
    <Drawing size={size} strokeWidth={(1.5 * 24) / size} />
  );
}
