// The app's icons, from Lucide (lucide.dev, ISC licence; the two gender symbols are drawn here in its style), bundled with the app so it works offline.
// Each export keeps the size and thin stroke the app's design uses; screens import these names only.

import type { ReactNode } from "react";
import {
  Check,
  Minus,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Bookmark,
  Briefcase,
  EyeOff,
  PanelLeftClose,
  Pin,
  Plus,
  Pencil,
  ListPlus,
  RotateCcw,
  Scale,
  Columns3,
  Coffee,
  Copy,
  Database,
  CircleHelp,
  Palette,
  GripVertical,
  History,
  Info,
  RefreshCw,
  Search,
  Rows3,
  Settings,
  Shield,
  Shirt,
  Star,
  SlidersHorizontal,
  Trash2,
  UserRound,
  Users,
  X,
  Cross,
  type LucideIcon,
} from "lucide-react";

const icon = (Glyph: LucideIcon, size: number) => () => <Glyph size={size} strokeWidth={1.8} aria-hidden="true" />;

/** The medical cross beside an injured player's name (filled, in the colour of its stage). */
export function InjuryIcon({ size = 13 }: { size?: number }) {
  return <Cross size={size} strokeWidth={1.8} fill="currentColor" aria-hidden="true" />;
}

export const PlayersIcon = icon(Users, 18);
export const StaffIcon = icon(Briefcase, 18);
export const ClubsIcon = icon(Shield, 18);
export const SquadIcon = icon(Shirt, 18);
/** The Squad screen's no-club panel: the Squad tab's shirt, large, with a slash through it. */
export function NoClubIcon({ size = 56 }: { size?: number }) {
  return (
    <Shirt size={size} strokeWidth={1.4} aria-hidden="true">
      <line x1="2" y1="2" x2="22" y2="22" />
    </Shirt>
  );
}
/** The neutral silhouette shown where a person has no photo. */
export const SilhouetteIcon = icon(UserRound, 56);
/** The same silhouette, small: a pitch token's placeholder when a player has no photo. */
export const TokenSilhouetteIcon = icon(UserRound, 26);
export const DatabaseIcon = icon(Database, 18);
export const RefreshIcon = icon(RefreshCw, 16);
export const SearchIcon = icon(Search, 16);
/** Sort direction in a table heading. */
export const SortDownIcon = icon(ArrowDown, 12);
export const SortUpIcon = icon(ArrowUp, 12);
export const ColumnsIcon = icon(Columns3, 16);
/** Saved views: the filters, sort and columns kept under a name. */
export const ViewsIcon = icon(Bookmark, 16);
export const DensityIcon = icon(Rows3, 16);
export const CloseIcon = icon(X, 16);
/** Copy a value to the clipboard, and the tick that replaces it for a moment once it has been copied. */
export const CopyIcon = icon(Copy, 15);
export const CopiedIcon = icon(Check, 15);
/** The icons in front of the items of a column heading's right-click menu. */
export const AddItemIcon = icon(Plus, 14);
export const HideItemIcon = icon(EyeOff, 14);
export const ResetItemIcon = icon(RotateCcw, 14);
/** The small plus on a filter chip that offers the field as a column. */
export const PlusIcon = icon(Plus, 12);
export const MinusIcon = icon(Minus, 12);
/** The small cross at the end of a box that empties it. */
export const ClearIcon = icon(X, 12);
export const SlidersIcon = icon(SlidersHorizontal, 16);
/** Paging: first, previous, next and last page. */
export const PageFirstIcon = icon(ChevronsLeft, 16);
export const PagePrevIcon = icon(ChevronLeft, 16);
export const PageNextIcon = icon(ChevronRight, 16);
export const PageLastIcon = icon(ChevronsRight, 16);
/** The grip on a row that can be dragged to a new place. */
export const GripIcon = icon(GripVertical, 14);
/** In the grip's place on the row that cannot be moved (the pinned Name column). */
export const PinItemIcon = icon(Pin, 14);
/** A pin that can be filled when active (e.g. Compare's baseline player). */
export function PinIcon({ filled = false, size = 14 }: { filled?: boolean; size?: number }) {
  return <Pin size={size} strokeWidth={1.8} fill={filled ? "currentColor" : "none"} aria-hidden="true" />;
}
export const CollapseIcon = icon(PanelLeftClose, 16);
export const ChevronDownIcon = icon(ChevronDown, 14);
export const CheckIcon = icon(Check, 14);
export const ChevronIcon = icon(ChevronRight, 14);
/** A clock with an arrow curving back: "recent". */
export const HistoryIcon = icon(History, 14);
export const InfoIcon = icon(Info, 14);
export const TrashIcon = icon(Trash2, 12);
export const BackIcon = icon(ArrowLeft, 16);
export const ArrowRightIcon = icon(ArrowRight, 14);
export const SettingsIcon = icon(Settings, 18);
// the Settings dialog's pages
export const GeneralPageIcon = icon(SlidersHorizontal, 16);
export const AppearancePageIcon = icon(Palette, 16);
export const HelpPageIcon = icon(CircleHelp, 16);
export const SupportIcon = icon(Coffee, 16);
/** The compare tray's button beside the star: a pair of scales, for weighing people against each other. */
export function CompareIcon({ size = 15 }: { size?: number }) {
  return <Scale size={size} strokeWidth={1.8} aria-hidden="true" />;
}
/** The shortlist star: filled when the person is on a list. */
export function StarIcon({ filled = false, size = 15 }: { filled?: boolean; size?: number }) {
  return <Star size={size} strokeWidth={1.8} fill={filled ? "currentColor" : "none"} aria-hidden="true" />;
}
/** "New list" in the shortlist menu. */
export const NewListIcon = icon(ListPlus, 14);
/** One size for the icons of a shortlist row (rename, make default, delete) and the default list's pin, so they match.
 *  16 is what an icon button draws its icon at, whatever size it is given (the button style sets it). */
const ROW_ICON = 16;
/** Rename a shortlist. */
export const RenameIcon = icon(Pencil, ROW_ICON);
/** "Make this list the default" on a shortlist (an outline pin: the action). */
export const DefaultListIcon = icon(Pin, ROW_ICON);
/** Delete a shortlist (the shared TrashIcon is smaller, for the search history and the Views menu). */
export const RowTrashIcon = icon(Trash2, ROW_ICON);
/** The mark on the default list (a filled pin: the state). */
export function DefaultMarkIcon({ size = ROW_ICON }: { size?: number }) {
  return <Pin size={size} strokeWidth={1.8} fill="currentColor" aria-hidden="true" />;
}

// The gender symbols, drawn here in Lucide's style (24 grid, round strokes) because the installed Lucide has none.
const symbol = (children: ReactNode) => (
  <svg width={14} height={14} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {children}
  </svg>
);
/** Mars: a ring with an arrow to the upper right. */
export const MaleIcon = () =>
  symbol(
    <>
      <path d="M16 3h5v5" />
      <path d="m21 3-6.75 6.75" />
      <circle cx="10" cy="14" r="6" />
    </>,
  );
/** Venus: a ring on a small cross. */
export const FemaleIcon = () =>
  symbol(
    <>
      <path d="M12 15v7" />
      <path d="M9 19h6" />
      <circle cx="12" cy="9" r="6" />
    </>,
  );
