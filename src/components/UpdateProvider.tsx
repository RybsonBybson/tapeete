import { createContext, useContext, type ReactNode } from "react";
import { useUpdater, type Updater } from "@/lib/updater";

const UpdateContext = createContext<Updater | null>(null);

export function UpdateProvider({ children }: { children: ReactNode }) {
  const updater = useUpdater();
  return <UpdateContext.Provider value={updater}>{children}</UpdateContext.Provider>;
}

export function useUpdate(): Updater {
  const context = useContext(UpdateContext);
  if (!context) {
    throw new Error("useUpdate must be used inside an UpdateProvider");
  }
  return context;
}
