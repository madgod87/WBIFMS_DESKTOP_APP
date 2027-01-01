import { describe, expect, it } from "vitest";
import {
  ALL_MODULE_CODES,
  VIEWER_FORBIDDEN_MODULES,
  canAccessModule,
  canAccessTab,
  defaultModulesForRole,
  firstAllowedTab,
} from "./modules";
import type { AuthUser } from "../types/wbifms";

function makeUser(role: AuthUser["role"], mods = ALL_MODULE_CODES): AuthUser {
  return {
    user_id: `${role}1`,
    display_name: role,
    role,
    allowed_modules: mods,
    effective_modules: role === "viewer"
      ? mods.filter((m) => !VIEWER_FORBIDDEN_MODULES.includes(m))
      : mods,
    active: true,
    created_at: "",
    updated_at: "",
  };
}

describe("F1-F10 module RBAC helpers", () => {
  it("always blocks hidden modules for viewer accounts", () => {
    const viewer = makeUser("viewer", ALL_MODULE_CODES);
    expect(canAccessTab(viewer, "bill-entry")).toBe(false);
    expect(canAccessTab(viewer, "bills")).toBe(false);
    expect(canAccessTab(viewer, "hoa-master")).toBe(false);
    expect(canAccessTab(viewer, "eb02-scanner")).toBe(false);
    expect(canAccessTab(viewer, "vendors")).toBe(false);

    expect(canAccessTab(viewer, "overview")).toBe(true);
    expect(canAccessTab(viewer, "dashboard")).toBe(true);
    expect(canAccessTab(viewer, "allotments")).toBe(true);
    expect(canAccessTab(viewer, "reports")).toBe(true);
    expect(canAccessTab(viewer, "settings")).toBe(true);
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
