import { describe, expect, it } from "vitest";
import {
  ALL_MODULE_CODES,
  canAccessModule,
  canAccessTab,
  defaultModulesForRole,
  firstAllowedTab,
} from "./modules";
import type { AuthUser, ModuleCode } from "../types/wbifms";

function makeUser(role: AuthUser["role"], mods: ModuleCode[] = ALL_MODULE_CODES): AuthUser {
  return {
    user_id: `${role}1`,
    display_name: role,
    role,
    allowed_modules: mods,
    effective_modules: mods,
    active: true,
    created_at: "",
    updated_at: "",
  };
}

describe("F1-F10 module RBAC helpers", () => {
  it("defaults viewer to F1/F2/F3/F6/F9 while honoring Admin overrides", () => {
    const defaultViewer = makeUser("viewer", defaultModulesForRole("viewer"));
    expect(canAccessTab(defaultViewer, "bill-entry")).toBe(false);
    expect(canAccessTab(defaultViewer, "bills")).toBe(false);
    expect(canAccessTab(defaultViewer, "hoa-master")).toBe(false);
    expect(canAccessTab(defaultViewer, "eb02-scanner")).toBe(false);
    expect(canAccessTab(defaultViewer, "vendors")).toBe(false);
    expect(canAccessTab(defaultViewer, "reports")).toBe(true);

    const grantedViewer = makeUser("viewer", ["F1", "F5", "F6"]);
    expect(canAccessTab(grantedViewer, "bills")).toBe(true);
    expect(canAccessTab(grantedViewer, "dashboard")).toBe(false);
  });

  it("supports granting/revoking arbitrary module subsets for operators", () => {
    const op = makeUser("operator", ["F3", "F6"]);
    expect(canAccessModule(op, "F1")).toBe(false);
    expect(canAccessModule(op, "F3")).toBe(true);
    expect(canAccessModule(op, "F6")).toBe(true);
    expect(firstAllowedTab(op)).toBe("allotments");
    expect(defaultModulesForRole("viewer")).toEqual(["F1", "F2", "F3", "F6", "F9"]);
  });
});
