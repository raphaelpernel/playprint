import { useState } from "react";
import { chooseBackupPlace, saveData } from "../api";
import { useTask } from "../ui/useTask";
import { backupName } from "./dataText";

/** Saves where the player says. Used beside "Sauvegarder", and once more before
 *  erasing. */
export function useSave() {
  const task = useTask();
  const [saved, setSaved] = useState("");

  const start = async () => {
    if (task.busy) return;
    const path = await chooseBackupPlace(backupName(new Date()));
    if (!path) return;
    setSaved("");
    void task.run(
      () => saveData(path),
      () => setSaved(path),
    );
  };
  return { busy: task.busy, error: task.error, saved, start, forget: () => setSaved("") };
}
