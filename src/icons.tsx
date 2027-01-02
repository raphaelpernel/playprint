import ArrowLeft from "@appica/icons-react/icons/arrows/arrow-left";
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
import Power from "@appica/icons-react/icons/devices/power";
import RadarOff from "@appica/icons-react/icons/map-and-travel/radar-off";
import Settings from "@appica/icons-react/icons/system/settings";
import SettingsFilled from "@appica/icons-react/icons/system/settings-filled";
import User from "@appica/icons-react/icons/system/user";
import Radar from "@appica/icons-react/icons/map-and-travel/radar";
import Restore from "@appica/icons-react/icons/shapes/squares";
import Rewind from "@appica/icons-react/icons/media/player-track-prev";
import RewindFilled from "@appica/icons-react/icons/media/player-track-prev-filled";
import Right from "@appica/icons-react/icons/arrows/chevron-right";
import Stack from "@appica/icons-react/icons/design/stack-2";
import Check from "@appica/icons-react/icons/system/check";
import Clock from "@appica/icons-react/icons/system/clock";
import Desktop from "@appica/icons-react/icons/devices/device-desktop";
import Dots from "@appica/icons-react/icons/system/dots";
import Down from "@appica/icons-react/icons/arrows/chevron-down";
import Eye from "@appica/icons-react/icons/system/eye";
import EyeOff from "@appica/icons-react/icons/system/eye-off";
import File from "@appica/icons-react/icons/document/file-code";
import Filter from "@appica/icons-react/icons/system/filter-2";
import Info from "@appica/icons-react/icons/system/info-circle";
import Pencil from "@appica/icons-react/icons/text-editing/pencil";
import Photo from "@appica/icons-react/icons/media/photo";
import Refresh from "@appica/icons-react/icons/arrows/refresh";
import Search from "@appica/icons-react/icons/system/search";
import Sort from "@appica/icons-react/icons/system/sort-descending";
import Trash from "@appica/icons-react/icons/system/trash";
import Undo from "@appica/icons-react/icons/arrows/arrow-back-up";
import Window from "@appica/icons-react/icons/buildings/window";
import Copy from "@appica/icons-react/icons/document/clipboard-copy";
import Save from "@appica/icons-react/icons/devices/device-floppy";
import Share from "@appica/icons-react/icons/arrows/share-3";
import Close from "@appica/icons-react/icons/system/x";

/** Each one by its own path, so that only these reach the build. */
const ICONS = {
  alert: AlertTriangle,
  back: ArrowLeft,
  check: Check,
  clock: Clock,
  desktop: Desktop,
  dots: Dots,
  down: Down,
  eye: Eye,
  eyeOff: EyeOff,
  file: File,
  filter: Filter,
  info: Info,
  pencil: Pencil,
  photo: Photo,
  refresh: Refresh,
  search: Search,
  sort: Sort,
  trash: Trash,
  undo: Undo,
  window: Window,
  calendar: Calendar,
  close: Close,
  copy: Copy,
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
  power: Power,
  radar: Radar,
  radarOff: RadarOff,
  restore: Restore,
  rewind: Rewind,
  rewindFilled: RewindFilled,
  right: Right,
  save: Save,
  sessions: Stack,
  settings: Settings,
  settingsFilled: SettingsFilled,
  share: Share,
  user: User,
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
