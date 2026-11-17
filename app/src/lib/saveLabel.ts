/** What names a save on screen: the game's save name, else the manager's name. */
export function saveLabel(scan: { manager_name: string; save_name: string | null }): string {
  const name = scan.save_name?.trim();
  return name ? name : scan.manager_name;
}

/** Whether the save is a Cloud or a Local save, when a scan read it. The game allows one name in each. */
export function saveStorage(scan: { cloud: boolean | null }): "Cloud" | "Local" | null {
  return scan.cloud === null ? null : scan.cloud ? "Cloud" : "Local";
}
