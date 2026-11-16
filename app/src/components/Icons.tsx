// The app's icons, all from Lucide (lucide.dev, ISC licence), bundled with the app so it works offline.
// Each export keeps the size and thin stroke the app's design uses; screens import these names only.

import {
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  Bookmark,
  Briefcase,
  EyeOff,
  PanelLeftClose,
  Pin,
  Plus,
  RotateCcw,
  Columns3,
  Copy,
  Database,
  GripVertical,
  History,
  Info,
  RefreshCw,
  Search,
  Rows3,
  Settings,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  UserRound,
  Users,
  X,
  type LucideIcon,
} from "lucide-react";

const icon = (Glyph: LucideIcon, size: number) => () => <Glyph size={size} strokeWidth={1.8} aria-hidden="true" />;

export const PlayersIcon = icon(Users, 18);
export const StaffIcon = icon(Briefcase, 18);
export const ClubsIcon = icon(Shield, 18);
/** The neutral silhouette shown where a person has no photo. */
export const SilhouetteIcon = icon(UserRound, 56);
export const VerifyIcon = icon(ShieldCheck, 18);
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
export const CollapseIcon = icon(PanelLeftClose, 16);
export const ChevronDownIcon = icon(ChevronDown, 14);
export const CheckIcon = icon(Check, 14);
export const ChevronIcon = icon(ChevronRight, 14);
/** A clock with an arrow curving back: "recent". */
export const HistoryIcon = icon(History, 14);
export const InfoIcon = icon(Info, 14);
export const TrashIcon = icon(Trash2, 12);
export const BackIcon = icon(ArrowLeft, 16);
export const SettingsIcon = icon(Settings, 18);
