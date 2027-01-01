import type { AuthUser, ModuleCode, NavTab, UserRole } from "../types/wbifms";

export interface ModuleDefinition {
  code: ModuleCode;
  tab: NavTab;
  label: string;
  shortLabel: string;
  viewerForbidden?: boolean;
}

/** Canonical F1–F10 module registry matching Sidebar.tsx & App.tsx shortcuts. */
export const MODULE_DEFINITIONS: ModuleDefinition[] = [
  { code: "F1", tab: "overview", label: "Dashboard", shortLabel: "Dashboard" },
  { code: "F2", tab: "dashboard", label: "Closing Balance", shortLabel: "Closing Bal." },
  { code: "F3", tab: "allotments", label: "Allotment Importer", shortLabel: "Allotments" },
  { code: "F4", tab: "bill-entry", label: "New Bill Entry", shortLabel: "New Bill", viewerForbidden: true },
  { code: "F5", tab: "bills", label: "Bills Register", shortLabel: "Bills Reg.", viewerForbidden: true },
  { code: "F6", tab: "reports", label: "Reports Center", shortLabel: "Reports" },
  { code: "F7", tab: "hoa-master", label: "HOA Master", shortLabel: "HOA Master", viewerForbidden: true },
  { code: "F8", tab: "eb02-scanner", label: "EB-02 Bill Scanner", shortLabel: "EB-02 Scan", viewerForbidden: true },
  { code: "F9", tab: "settings", label: "Settings & Backup", shortLabel: "Settings" },
  { code: "F10", tab: "vendors", label: "Vendors Directory", shortLabel: "Vendors", viewerForbidden: true },
];

export const VIEWER_FORBIDDEN_MODULES: ModuleCode[] = ["F4", "F5", "F7", "F8", "F10"];
export const VIEWER_DEFAULT_MODULES: ModuleCode[] = ["F1", "F2", "F3", "F6", "F9"];
export const ALL_MODULE_CODES: ModuleCode[] = MODULE_DEFINITIONS.map((m) => m.code);

export function defaultModulesForRole(role: UserRole): ModuleCode[] {
  return role === "viewer" ? [...VIEWER_DEFAULT_MODULES] : [...ALL_MODULE_CODES];
}

export function tabToModuleCode(tab: NavTab): ModuleCode | null {
  return MODULE_DEFINITIONS.find((m) => m.tab === tab)?.code ?? null;
}

export function canAccessModule(user: AuthUser | null | undefined, code: ModuleCode): boolean {
  if (!user) return false;
  if (user.role === "viewer" && VIEWER_FORBIDDEN_MODULES.includes(code)) return false;
  const eff = user.effective_modules ?? user.allowed_modules ?? [];
  return eff.includes(code);
}

export function canAccessTab(user: AuthUser | null | undefined, tab: NavTab): boolean {
  const code = tabToModuleCode(tab);
  if (!code) return false;
  return canAccessModule(user, code);
}

export function firstAllowedTab(user: AuthUser | null | undefined): NavTab | null {
  for (const mod of MODULE_DEFINITIONS) {
    if (canAccessModule(user, mod.code)) return mod.tab;
  }
  return null;
}
