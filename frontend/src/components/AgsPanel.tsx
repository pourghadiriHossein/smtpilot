import { useEffect, useMemo, useState } from "react";
import {
  Check,
  Filter,
  KeyRound,
  Lock,
  Plus,
  Save,
  Search,
  Shield,
  Trash2,
  UserCog,
  Users,
  X
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type { AgsPermission, AgsRole, AgsUser, PaginationMeta } from "../types/api";
import {
  TableActiveFiltersBar,
  TableFilterBar,
  TablePaginationBar,
  type ActiveFilter,
  type FilterFieldOption
} from "./DataTableControls";
import {
  ButtonSpinner,
  CardSkeletonGrid,
  ListSkeletonRows,
  MobileDataCard,
  MobileDataRow,
  TableSkeletonRows
} from "./UiFeedback";

export type AgsSection = "users" | "roles" | "permissions";

interface AgsPanelProps {
  section: AgsSection;
  lang: Lang;
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function AgsPanel({ section, lang, onNotice }: AgsPanelProps) {
  const isFa = lang === "fa";
  const tr = createTranslator(lang);

  // Paginated Users table state
  const [users, setUsers] = useState<AgsUser[]>([]);
  const [usersMeta, setUsersMeta] = useState<PaginationMeta | null>(null);
  const [usersPage, setUsersPage] = useState(1);
  const [userFilterOpen, setUserFilterOpen] = useState(false);
  const [userFilters, setUserFilters] = useState<ActiveFilter[]>([]);

  // Paginated Roles table state
  const [roles, setRoles] = useState<AgsRole[]>([]);
  const [rolesMeta, setRolesMeta] = useState<PaginationMeta | null>(null);
  const [rolesPage, setRolesPage] = useState(1);
  const [roleFilterOpen, setRoleFilterOpen] = useState(false);
  const [roleFilters, setRoleFilters] = useState<ActiveFilter[]>([]);

  // Full reference catalogs for selectors and permissions workspace
  const [allRoles, setAllRoles] = useState<AgsRole[]>([]);
  const [allUsers, setAllUsers] = useState<AgsUser[]>([]);
  const [permissions, setPermissions] = useState<AgsPermission[]>([]);
  const [loading, setLoading] = useState(false);
  const [usersLoading, setUsersLoading] = useState(false);
  const [rolesLoading, setRolesLoading] = useState(false);
  const [permsLoading, setPermsLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // Create User form
  const [newUsername, setNewUsername] = useState("");
  const [newEmail, setNewEmail] = useState("");
  const [newPhone, setNewPhone] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [newUserStatus, setNewUserStatus] = useState<"active" | "inactive">("active");
  const [newUserRoles, setNewUserRoles] = useState<string[]>(["user"]);

  // Toggleable User Access drawer (closed by default)
  const [selectedUserId, setSelectedUserId] = useState<string | null>(null);
  const [editUserRoles, setEditUserRoles] = useState<string[]>([]);
  const [editUserDirectPerms, setEditUserDirectPerms] = useState<string[]>([]);

  // Change Password Modal state
  const [passwordModalUser, setPasswordModalUser] = useState<AgsUser | null>(null);
  const [modalPassword, setModalPassword] = useState("");
  const [modalConfirmPassword, setModalConfirmPassword] = useState("");
  const [modalError, setModalError] = useState<string | null>(null);
  const [modalSaving, setModalSaving] = useState(false);

  // Create / Edit Role form
  const [newRoleKey, setNewRoleKey] = useState("");
  const [newRoleTitle, setNewRoleTitle] = useState("");
  const [editingRoleId, setEditingRoleId] = useState<string | null>(null);
  const [editRoleKey, setEditRoleKey] = useState("");
  const [editRoleTitle, setEditRoleTitle] = useState("");

  // Toggleable Role Permissions drawer (closed by default)
  const [selectedRoleId, setSelectedRoleId] = useState<string | null>(null);
  const [editRolePerms, setEditRolePerms] = useState<string[]>([]);

  // Permissions & Access Granting workspace (independent from table drawers)
  const [grantTargetKind, setGrantTargetKind] = useState<"role" | "user">("role");
  const [workspaceRoleId, setWorkspaceRoleId] = useState<string>("");
  const [workspaceRolePerms, setWorkspaceRolePerms] = useState<string[]>([]);
  const [workspaceUserId, setWorkspaceUserId] = useState<string>("");
  const [workspaceUserRoles, setWorkspaceUserRoles] = useState<string[]>([]);
  const [workspaceUserDirectPerms, setWorkspaceUserDirectPerms] = useState<string[]>([]);
  const [permSearch, setPermSearch] = useState("");

  const userFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "username", label: tr("usernameFilterLabel") },
      { key: "email", label: tr("emailFilterLabel") },
      { key: "phone", label: tr("phoneFilterLabel") }
    ],
    [lang]
  );

  const roleFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "title", label: tr("displayTitle") },
      { key: "key", label: tr("roleKeyFilterLabel") }
    ],
    [lang]
  );

  const toFilterMap = (list: ActiveFilter[]): Record<string, string> => {
    const map: Record<string, string> = {};
    for (const item of list) {
      map[item.field] = item.value;
    }
    return map;
  };

  const loadUsersPage = async (page = usersPage, filters = userFilters) => {
    setUsersLoading(true);
    try {
      const res = await api.listUsers({
        page,
        perPage: 10,
        filters: toFilterMap(filters)
      });
      setUsers(res.users);
      setUsersMeta(res.meta);
    } finally {
      setUsersLoading(false);
    }
  };

  const loadRolesPage = async (page = rolesPage, filters = roleFilters) => {
    setRolesLoading(true);
    try {
      const res = await api.listRoles({
        page,
        perPage: 10,
        filters: toFilterMap(filters)
      });
      setRoles(res.roles);
      setRolesMeta(res.meta);
    } finally {
      setRolesLoading(false);
    }
  };

  const loadCatalogs = async () => {
    setPermsLoading(true);
    try {
      const [rAll, uAll, pRes] = await Promise.all([
        api.listRoles({ page: 1, perPage: 100 }),
        api.listUsers({ page: 1, perPage: 100 }),
        api.listPermissions()
      ]);
      setAllRoles(rAll.roles);
      setAllUsers(uAll.users);
      setPermissions(pRes.permissions);

      if (!workspaceRoleId && rAll.roles.length > 0) {
        setWorkspaceRoleId(rAll.roles[0].id);
        setWorkspaceRolePerms(rAll.roles[0].permissions);
      }
      if (!workspaceUserId && uAll.users.length > 0) {
        setWorkspaceUserId(uAll.users[0].id);
        setWorkspaceUserRoles(uAll.users[0].roles);
        setWorkspaceUserDirectPerms(uAll.users[0].directPermissions);
      }
    } finally {
      setPermsLoading(false);
    }
  };

  const refreshAll = async () => {
    setLoading(true);
    try {
      await Promise.all([
        loadUsersPage(usersPage, userFilters),
        loadRolesPage(rolesPage, roleFilters),
        loadCatalogs()
      ]);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    refreshAll();
  }, []);

  useEffect(() => {
    loadUsersPage(usersPage, userFilters).catch((err) =>
      onNotice("err", (err as Error).message)
    );
  }, [usersPage, userFilters]);

  useEffect(() => {
    loadRolesPage(rolesPage, roleFilters).catch((err) =>
      onNotice("err", (err as Error).message)
    );
  }, [rolesPage, roleFilters]);

  const groupedPermissions = useMemo(() => {
    const q = permSearch.trim().toLowerCase();
    const groups = new Map<string, AgsPermission[]>();
    for (const p of permissions) {
      if (q && !p.key.toLowerCase().includes(q) && !p.title.toLowerCase().includes(q)) {
        continue;
      }
      const groupName = p.key.split(".")[0] || "other";
      const list = groups.get(groupName) ?? [];
      list.push(p);
      groups.set(groupName, list);
    }
    return Array.from(groups.entries()).sort(([a], [b]) => a.localeCompare(b));
  }, [permissions, permSearch]);

  const rolePermissionsMap = useMemo(() => {
    const map = new Map<string, Set<string>>();
    for (const r of allRoles) {
      map.set(r.key, new Set(r.permissions));
    }
    return map;
  }, [allRoles]);

  const toggleUserAccessDrawer = (u: AgsUser) => {
    if (selectedUserId === u.id) {
      setSelectedUserId(null);
      return;
    }
    setSelectedUserId(u.id);
    setEditUserRoles(u.roles);
    setEditUserDirectPerms(u.directPermissions);
  };

  const toggleRolePermsDrawer = (r: AgsRole) => {
    if (selectedRoleId === r.id) {
      setSelectedRoleId(null);
      return;
    }
    setSelectedRoleId(r.id);
    setEditRolePerms(r.permissions);
  };

  const handleApplyUserFilter = (field: FilterFieldOption, value: string) => {
    setUsersPage(1);
    setUserFilters((prev) => {
      const rest = prev.filter((f) => f.field !== field.key);
      return [...rest, { field: field.key, label: field.label, value }];
    });
  };

  const handleRemoveUserFilter = (fieldKey: string) => {
    setUsersPage(1);
    setUserFilters((prev) => prev.filter((f) => f.field !== fieldKey));
  };

  const handleApplyRoleFilter = (field: FilterFieldOption, value: string) => {
    setRolesPage(1);
    setRoleFilters((prev) => {
      const rest = prev.filter((f) => f.field !== field.key);
      return [...rest, { field: field.key, label: field.label, value }];
    });
  };

  const handleRemoveRoleFilter = (fieldKey: string) => {
    setRolesPage(1);
    setRoleFilters((prev) => prev.filter((f) => f.field !== fieldKey));
  };

  const handleCreateUser = async () => {
    setBusyAction("create-user");
    try {
      await api.createUser({
        username: newUsername.trim() || undefined,
        email: newEmail.trim() || undefined,
        phone: newPhone.trim() || undefined,
        password: newPassword,
        status: newUserStatus,
        roles: newUserRoles
      });
      setNewUsername("");
      setNewEmail("");
      setNewPhone("");
      setNewPassword("");
      setNewUserRoles(["user"]);
      setUsersPage(1);
      onNotice("ok", tr("userCreated"));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleToggleUserStatus = async (u: AgsUser) => {
    const nextStatus = u.status === "active" ? "inactive" : "active";
    setBusyAction(`user-status-${u.id}`);
    try {
      await api.updateUser(u.id, { status: nextStatus });
      onNotice("ok", tr("userStatusUpdated", { status: nextStatus }));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteUser = async (id: string) => {
    setBusyAction(`delete-user-${id}`);
    try {
      await api.deleteUser(id);
      onNotice("ok", tr("userDeleted"));
      if (selectedUserId === id) {
        setSelectedUserId(null);
      }
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const openPasswordModal = (u: AgsUser) => {
    setPasswordModalUser(u);
    setModalPassword("");
    setModalConfirmPassword("");
    setModalError(null);
  };

  const handleSubmitPasswordModal = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!passwordModalUser) return;

    if (modalPassword.length < 6) {
      setModalError(tr("passwordMinLength"));
      return;
    }
    if (modalPassword !== modalConfirmPassword) {
      setModalError(tr("passwordAndConfirmMismatch"));
      return;
    }

    setModalSaving(true);
    setModalError(null);
    try {
      await api.updateUser(passwordModalUser.id, { password: modalPassword });
      setPasswordModalUser(null);
      setModalPassword("");
      setModalConfirmPassword("");
      onNotice("ok", tr("userPasswordUpdated"));
    } catch (err) {
      setModalError((err as Error).message);
    } finally {
      setModalSaving(false);
    }
  };

  const handleSaveUserAccess = async (targetId: string, roleKeys: string[], directPerms: string[]) => {
    setBusyAction("save-user-access");
    try {
      const res = await api.syncUserAccess(targetId, {
        roles: roleKeys,
        permissions: directPerms
      });
      if (selectedUserId === targetId) {
        setEditUserRoles(res.user.roles);
        setEditUserDirectPerms(res.user.directPermissions);
      }
      if (workspaceUserId === targetId) {
        setWorkspaceUserRoles(res.user.roles);
        setWorkspaceUserDirectPerms(res.user.directPermissions);
      }
      onNotice("ok", tr("userAccessUpdated"));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateRole = async () => {
    setBusyAction("create-role");
    try {
      await api.createRole({
        key: newRoleKey,
        title: newRoleTitle,
        permissions: []
      });
      setNewRoleKey("");
      setNewRoleTitle("");
      setRolesPage(1);
      onNotice("ok", tr("roleCreated"));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveRoleEdit = async (id: string) => {
    setBusyAction(`save-role-${id}`);
    try {
      await api.updateRole(id, { key: editRoleKey, title: editRoleTitle });
      setEditingRoleId(null);
      onNotice("ok", tr("roleUpdated"));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteRole = async (id: string) => {
    setBusyAction(`delete-role-${id}`);
    try {
      await api.deleteRole(id);
      onNotice("ok", tr("roleDeleted"));
      if (selectedRoleId === id) {
        setSelectedRoleId(null);
      }
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleSaveRolePermissions = async (targetRoleId: string, permKeys: string[]) => {
    setBusyAction("save-role-perms");
    try {
      const res = await api.syncRolePermissions(targetRoleId, permKeys);
      if (selectedRoleId === targetRoleId) {
        setEditRolePerms(res.role.permissions);
      }
      if (workspaceRoleId === targetRoleId) {
        setWorkspaceRolePerms(res.role.permissions);
      }
      onNotice("ok", tr("rolePermissionsUpdated"));
      await refreshAll();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const toggleItem = (list: string[], item: string, setter: (next: string[]) => void) => {
    if (list.includes(item)) {
      setter(list.filter((x) => x !== item));
    } else {
      setter([...list, item]);
    }
  };

  const toggleGroup = (
    current: string[],
    groupPerms: AgsPermission[],
    setter: (next: string[]) => void
  ) => {
    const keys = groupPerms.map((p) => p.key);
    const allSelected = keys.every((k) => current.includes(k));
    if (allSelected) {
      setter(current.filter((k) => !keys.includes(k)));
    } else {
      const merged = new Set([...current, ...keys]);
      setter(Array.from(merged));
    }
  };

  const selectedUser = users.find((u) => u.id === selectedUserId) ?? null;
  const selectedRole = roles.find((r) => r.id === selectedRoleId) ?? null;

  const computeInheritedPerms = (roleKeys: string[]) => {
    const set = new Set<string>();
    for (const rKey of roleKeys) {
      const perms = rolePermissionsMap.get(rKey);
      if (perms) {
        perms.forEach((p) => set.add(p));
      }
    }
    return set;
  };

  const inheritedUserPerms = useMemo(
    () => computeInheritedPerms(editUserRoles),
    [editUserRoles, rolePermissionsMap]
  );

  const inheritedWorkspaceUserPerms = useMemo(
    () => computeInheritedPerms(workspaceUserRoles),
    [workspaceUserRoles, rolePermissionsMap]
  );

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5";
  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";
  const innerCardCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl";

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-2xl font-bold flex items-center gap-2">
            <Lock className="w-6 h-6 text-emerald-500" />
            {section === "users" && tr("agsUsersTitle")}
            {section === "roles" && tr("agsRolesTitle")}
            {section === "permissions" && tr("agsPermissionsTitle")}
          </h2>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
            {tr("agsSubtitle")}
          </p>
        </div>
        {loading && (
          <span className="text-xs text-emerald-600 dark:text-emerald-400">
            {tr("syncing")}
          </span>
        )}
      </div>

      {/* USERS SECTION */}
      {section === "users" && (
        <div className="space-y-4">
          <div className={`${cardCls} space-y-4`}>
            <h3 className="font-semibold text-base flex items-center gap-2">
              <Plus className="w-4 h-4 text-emerald-500" />
              {tr("createNewUser")}
            </h3>
            <div className="grid grid-cols-1 md:grid-cols-5 gap-3">
              <input
                value={newUsername}
                onChange={(e) => setNewUsername(e.target.value)}
                placeholder={tr("usernameFilterLabel")}
                className={inputCls}
              />
              <input
                value={newEmail}
                onChange={(e) => setNewEmail(e.target.value)}
                placeholder={tr("emailFilterLabel")}
                className={inputCls}
              />
              <input
                value={newPhone}
                onChange={(e) => setNewPhone(e.target.value)}
                placeholder={tr("phoneFilterLabel")}
                className={inputCls}
              />
              <input
                type="password"
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                placeholder={tr("passwordMin6Placeholder")}
                className={inputCls}
              />
              <select
                value={newUserStatus}
                onChange={(e) => setNewUserStatus(e.target.value as "active" | "inactive")}
                className={inputCls}
              >
                <option value="active">{tr("activeOption")}</option>
                <option value="inactive">{tr("inactiveOption")}</option>
              </select>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-xs text-slate-500 dark:text-slate-400">
                  {tr("initialRoles")}
                </span>
                {allRoles.map((r) => {
                  const checked = newUserRoles.includes(r.key);
                  return (
                    <button
                      key={r.id}
                      type="button"
                      onClick={() => toggleItem(newUserRoles, r.key, setNewUserRoles)}
                      className={`px-2.5 py-1 rounded-lg text-xs border transition cursor-pointer ${
                        checked
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40"
                          : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-400"
                      }`}
                    >
                      {r.title} ({r.key})
                    </button>
                  );
                })}
              </div>
              <button
                onClick={handleCreateUser}
                disabled={busyAction === "create-user"}
                className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
              >
                {busyAction === "create-user" ? (
                  <ButtonSpinner className="w-4 h-4" />
                ) : (
                  <Plus className="w-4 h-4" />
                )}
                {tr("createUser")}
              </button>
            </div>
          </div>

          {/* Active Filters Box above Table */}
          <TableActiveFiltersBar
            filters={userFilters}
            isFa={isFa}
            lang={lang}
            onRemove={handleRemoveUserFilter}
            onClearAll={() => {
              setUsersPage(1);
              setUserFilters([]);
            }}
          />

          {/* Users Table Card */}
          <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
            <div className="px-5 py-3.5 flex items-center justify-between border-b border-slate-200 dark:border-slate-800">
              <h3 className="font-semibold text-sm flex items-center gap-2">
                <Users className="w-4 h-4 text-emerald-500" />
                {tr("usersList")}
              </h3>
              <button
                type="button"
                onClick={() => setUserFilterOpen((prev) => !prev)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                  userFilterOpen
                    ? "bg-emerald-600 text-white border-emerald-600"
                    : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
                }`}
              >
                <Filter className="w-3.5 h-3.5" />
                {tr("filter")}
              </button>
            </div>

            {/* Filter Bar directly under Table Header */}
            <TableFilterBar
              open={userFilterOpen}
              fields={userFilterFields}
              isFa={isFa}
              lang={lang}
              loading={usersLoading}
              onApply={handleApplyUserFilter}
            />

            <div className="p-3.5 sm:p-5">
              {/* Mobile Card View */}
              <div className="md:hidden space-y-3">
                {usersLoading ? (
                  <ListSkeletonRows rows={4} />
                ) : users.length === 0 ? (
                  <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                    {tr("noUsersFound")}
                  </div>
                ) : (
                  users.map((u) => {
                    const isOpen = selectedUserId === u.id;
                    const statusBusy = busyAction === `user-status-${u.id}`;
                    const deleteBusy = busyAction === `delete-user-${u.id}`;
                    return (
                      <MobileDataCard
                        key={u.id}
                        className={isOpen ? "border-rose-500/40 bg-rose-500/5" : ""}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono text-xs font-semibold truncate">
                            {u.username ?? u.email ?? "—"}
                          </span>
                          <button
                            disabled={statusBusy}
                            onClick={() => handleToggleUserStatus(u)}
                            className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium shrink-0 cursor-pointer disabled:opacity-60 ${
                              u.status === "active"
                                ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                : "bg-slate-200 dark:bg-slate-800 text-slate-600 dark:text-slate-400"
                            }`}
                          >
                            {statusBusy && <ButtonSpinner className="w-3 h-3" />}
                            {u.status}
                          </button>
                        </div>

                        <MobileDataRow label={tr("email")}>
                          <span className="font-mono" dir="ltr">
                            {u.email ?? "—"}
                          </span>
                        </MobileDataRow>

                        <MobileDataRow label={tr("phone")}>
                          <span className="font-mono" dir="ltr">
                            {u.phone ?? "—"}
                          </span>
                        </MobileDataRow>

                        <MobileDataRow label={tr("roles")}>
                          <div className="flex flex-wrap justify-end gap-1">
                            {u.roles.length > 0 ? (
                              u.roles.map((rk) => (
                                <span
                                  key={rk}
                                  className="px-2 py-0.5 rounded-md text-[11px] bg-sky-500/10 text-sky-700 dark:text-sky-300 border border-sky-500/20 font-mono"
                                >
                                  {rk}
                                </span>
                              ))
                            ) : (
                              <span className="text-slate-400">—</span>
                            )}
                          </div>
                        </MobileDataRow>

                        <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center gap-2">
                          <button
                            onClick={() => toggleUserAccessDrawer(u)}
                            className={`flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                              isOpen
                                ? "bg-rose-600 text-white border-rose-500"
                                : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30"
                            }`}
                          >
                            <UserCog className="w-3.5 h-3.5" />
                            {tr("access")}
                          </button>
                          <button
                            onClick={() => openPasswordModal(u)}
                            className="flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-slate-200 dark:bg-slate-800 transition cursor-pointer"
                          >
                            <KeyRound className="w-3.5 h-3.5" />
                            {tr("password")}
                          </button>
                          <button
                            disabled={deleteBusy}
                            onClick={() => handleDeleteUser(u.id)}
                            className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60"
                          >
                            {deleteBusy ? (
                              <ButtonSpinner className="w-4 h-4" />
                            ) : (
                              <Trash2 className="w-4 h-4" />
                            )}
                          </button>
                        </div>
                      </MobileDataCard>
                    );
                  })
                )}
              </div>

              {/* Desktop Table View */}
              <div className="hidden md:block overflow-x-auto">
                <table className="w-full text-sm text-start">
                <thead className="text-xs text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                  <tr>
                    <th className="py-2.5 text-start">{tr("username")}</th>
                    <th className="py-2.5 text-start">{tr("email")}</th>
                    <th className="py-2.5 text-start">{tr("phone")}</th>
                    <th className="py-2.5 text-start">{tr("status")}</th>
                    <th className="py-2.5 text-start">{tr("roles")}</th>
                    <th className="py-2.5 text-end">{tr("actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {usersLoading ? (
                    <TableSkeletonRows rows={6} cols={6} />
                  ) : users.length === 0 ? (
                    <tr>
                      <td
                        colSpan={6}
                        className="py-8 text-center text-xs text-slate-500 dark:text-slate-400"
                      >
                        {tr("noUsersFound")}
                      </td>
                    </tr>
                  ) : (
                    users.map((u) => {
                      const isOpen = selectedUserId === u.id;
                      const statusBusy = busyAction === `user-status-${u.id}`;
                      const deleteBusy = busyAction === `delete-user-${u.id}`;
                      return (
                        <tr key={u.id} className={isOpen ? "bg-rose-500/5" : ""}>
                          <td className="py-3 font-mono text-xs font-semibold">
                            {u.username ?? "—"}
                          </td>
                          <td className="py-3 font-mono text-xs">{u.email ?? "—"}</td>
                          <td className="py-3 font-mono text-xs">{u.phone ?? "—"}</td>
                          <td className="py-3">
                            <button
                              disabled={statusBusy}
                              onClick={() => handleToggleUserStatus(u)}
                              className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed ${
                                u.status === "active"
                                  ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                  : "bg-slate-200 dark:bg-slate-800 text-slate-600 dark:text-slate-400"
                              }`}
                            >
                              {statusBusy && <ButtonSpinner className="w-3 h-3" />}
                              {u.status}
                            </button>
                          </td>
                          <td className="py-3">
                            <div className="flex flex-wrap gap-1">
                              {u.roles.length > 0 ? (
                                u.roles.map((rk) => (
                                  <span
                                    key={rk}
                                    className="px-2 py-0.5 rounded-md text-xs bg-sky-500/10 text-sky-700 dark:text-sky-300 border border-sky-500/20 font-mono"
                                  >
                                    {rk}
                                  </span>
                                ))
                              ) : (
                                <span className="text-xs text-slate-400">—</span>
                              )}
                            </div>
                          </td>
                          <td className="py-3">
                            <div className="flex items-center justify-end gap-2">
                              <button
                                onClick={() => toggleUserAccessDrawer(u)}
                                className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                                  isOpen
                                    ? "bg-rose-600 hover:bg-rose-500 text-white border-rose-500 shadow-sm"
                                    : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30 hover:bg-emerald-500/25"
                                }`}
                              >
                                <UserCog className="w-3.5 h-3.5" />
                                {tr("access")}
                              </button>
                              <button
                                onClick={() => openPasswordModal(u)}
                                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-slate-200 dark:bg-slate-800 hover:bg-slate-300 dark:hover:bg-slate-700 transition cursor-pointer"
                              >
                                <KeyRound className="w-3.5 h-3.5" />
                                {tr("password")}
                              </button>
                              <button
                                disabled={deleteBusy}
                                onClick={() => handleDeleteUser(u.id)}
                                className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                              >
                                {deleteBusy ? (
                                  <ButtonSpinner className="w-4 h-4" />
                                ) : (
                                  <Trash2 className="w-4 h-4" />
                                )}
                              </button>
                            </div>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
              </div>

              <TablePaginationBar
                meta={usersMeta}
                isFa={isFa}
                loading={usersLoading}
                onPageChange={(p) => setUsersPage(p)}
              />
            </div>
          </div>

          {selectedUser && (
            <div className={`${cardCls} space-y-4 border-emerald-500/30`}>
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h3 className="font-semibold text-base flex items-center gap-2">
                    <UserCog className="w-4 h-4 text-emerald-500" />
                    {tr("configureAccessFor")}{" "}
                    <span className="font-mono text-emerald-600 dark:text-emerald-400">
                      {selectedUser.username ?? selectedUser.email ?? selectedUser.phone}
                    </span>
                  </h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                    {tr("roleInheritanceHint")}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    disabled={busyAction === "save-user-access"}
                    onClick={() =>
                      handleSaveUserAccess(selectedUser.id, editUserRoles, editUserDirectPerms)
                    }
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "save-user-access" ? (
                      <ButtonSpinner className="w-4 h-4" />
                    ) : (
                      <Save className="w-4 h-4" />
                    )}
                    {tr("saveUserAccess")}
                  </button>
                  <button
                    onClick={() => setSelectedUserId(null)}
                    className="p-2 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                    aria-label="Close"
                  >
                    <X className="w-4 h-4" />
                  </button>
                </div>
              </div>

              <div className="flex flex-wrap gap-2">
                {allRoles.map((r) => {
                  const active = editUserRoles.includes(r.key);
                  return (
                    <button
                      key={r.id}
                      onClick={() => toggleItem(editUserRoles, r.key, setEditUserRoles)}
                      className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium border cursor-pointer ${
                        active
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/40"
                          : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800"
                      }`}
                    >
                      {active && <Check className="w-3.5 h-3.5" />}
                      {r.title} <span className="font-mono opacity-75">({r.key})</span>
                    </button>
                  );
                })}
              </div>

              {permsLoading ? (
                <CardSkeletonGrid
                  count={6}
                  columnsClass="grid-cols-1 md:grid-cols-2 lg:grid-cols-3"
                />
              ) : (
                <PermissionGrid
                  groupedPermissions={groupedPermissions}
                  selectedKeys={editUserDirectPerms}
                  inheritedKeys={inheritedUserPerms}
                  isFa={isFa}
                  innerCardCls={innerCardCls}
                  onToggleKey={(k) =>
                    toggleItem(editUserDirectPerms, k, setEditUserDirectPerms)
                  }
                  onToggleGroup={(groupPerms) =>
                    toggleGroup(editUserDirectPerms, groupPerms, setEditUserDirectPerms)
                  }
                />
              )}
            </div>
          )}
        </div>
      )}

      {/* ROLES SECTION */}
      {section === "roles" && (
        <div className="space-y-4">
          <div className={`${cardCls} space-y-4`}>
            <h3 className="font-semibold text-base flex items-center gap-2">
              <Plus className="w-4 h-4 text-emerald-500" />
              {tr("createNewRole")}
            </h3>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <input
                value={newRoleTitle}
                onChange={(e) => setNewRoleTitle(e.target.value)}
                placeholder={tr("roleDisplayTitlePlaceholder")}
                className={inputCls}
              />
              <input
                value={newRoleKey}
                onChange={(e) => setNewRoleKey(e.target.value)}
                placeholder={tr("roleKeyPlaceholder")}
                className={inputCls}
              />
              <button
                onClick={handleCreateRole}
                disabled={busyAction === "create-role"}
                className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
              >
                {busyAction === "create-role" ? (
                  <ButtonSpinner className="w-4 h-4" />
                ) : (
                  <Plus className="w-4 h-4" />
                )}
                {tr("createRole")}
              </button>
            </div>
          </div>

          {/* Active Filters Box above Roles Table */}
          <TableActiveFiltersBar
            filters={roleFilters}
            isFa={isFa}
            lang={lang}
            onRemove={handleRemoveRoleFilter}
            onClearAll={() => {
              setRolesPage(1);
              setRoleFilters([]);
            }}
          />

          <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
            <div className="px-5 py-3.5 flex items-center justify-between border-b border-slate-200 dark:border-slate-800">
              <h3 className="font-semibold text-sm flex items-center gap-2">
                <Shield className="w-4 h-4 text-emerald-500" />
                {tr("rolesList")}
              </h3>
              <button
                type="button"
                onClick={() => setRoleFilterOpen((prev) => !prev)}
                className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                  roleFilterOpen
                    ? "bg-emerald-600 text-white border-emerald-600"
                    : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
                }`}
              >
                <Filter className="w-3.5 h-3.5" />
                {tr("filter")}
              </button>
            </div>

            <TableFilterBar
              open={roleFilterOpen}
              fields={roleFilterFields}
              isFa={isFa}
              lang={lang}
              loading={rolesLoading}
              onApply={handleApplyRoleFilter}
            />

            <div className="p-3.5 sm:p-5">
              {/* Mobile Card View */}
              <div className="md:hidden space-y-3">
                {rolesLoading ? (
                  <ListSkeletonRows rows={4} />
                ) : roles.length === 0 ? (
                  <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                    {tr("noRolesFound")}
                  </div>
                ) : (
                  roles.map((r) => {
                    const isOpen = selectedRoleId === r.id;
                    const saveBusy = busyAction === `save-role-${r.id}`;
                    const deleteBusy = busyAction === `delete-role-${r.id}`;
                    return (
                      <MobileDataCard
                        key={r.id}
                        className={isOpen ? "border-rose-500/40 bg-rose-500/5" : ""}
                      >
                        {editingRoleId === r.id ? (
                          <div className="space-y-2.5">
                            <input
                              value={editRoleTitle}
                              onChange={(e) => setEditRoleTitle(e.target.value)}
                              className={`${inputCls} w-full`}
                            />
                            <input
                              value={editRoleKey}
                              onChange={(e) => setEditRoleKey(e.target.value)}
                              className={`${inputCls} w-full font-mono`}
                            />
                            <div className="flex items-center gap-2">
                              <button
                                disabled={saveBusy}
                                onClick={() => handleSaveRoleEdit(r.id)}
                                className="flex-1 inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-semibold cursor-pointer disabled:opacity-60"
                              >
                                {saveBusy && <ButtonSpinner className="w-3 h-3" />}
                                {tr("save")}
                              </button>
                              <button
                                disabled={saveBusy}
                                onClick={() => setEditingRoleId(null)}
                                className="flex-1 inline-flex items-center justify-center px-3 py-1.5 rounded-lg bg-slate-200 dark:bg-slate-800 text-xs cursor-pointer disabled:opacity-60"
                              >
                                {tr("cancel")}
                              </button>
                            </div>
                          </div>
                        ) : (
                          <>
                            <div className="flex items-center justify-between gap-2">
                              <span className="text-xs font-semibold">{r.title}</span>
                              <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                                {r.key}
                              </span>
                            </div>

                            <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center gap-2">
                              <button
                                onClick={() => toggleRolePermsDrawer(r)}
                                className={`flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                                  isOpen
                                    ? "bg-rose-600 text-white border-rose-500"
                                    : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30"
                                }`}
                              >
                                <KeyRound className="w-3.5 h-3.5" />
                                {tr("permissions")}
                              </button>
                              <button
                                onClick={() => {
                                  setEditingRoleId(r.id);
                                  setEditRoleKey(r.key);
                                  setEditRoleTitle(r.title);
                                }}
                                className="flex-1 inline-flex items-center justify-center px-2.5 py-1.5 rounded-lg text-xs bg-slate-200 dark:bg-slate-800 transition cursor-pointer"
                              >
                                {tr("edit")}
                              </button>
                              <button
                                disabled={deleteBusy}
                                onClick={() => handleDeleteRole(r.id)}
                                className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60"
                              >
                                {deleteBusy ? (
                                  <ButtonSpinner className="w-4 h-4" />
                                ) : (
                                  <Trash2 className="w-4 h-4" />
                                )}
                              </button>
                            </div>
                          </>
                        )}
                      </MobileDataCard>
                    );
                  })
                )}
              </div>

              {/* Desktop Table View */}
              <div className="hidden md:block overflow-x-auto">
                <table className="w-full text-sm text-start">
                <thead className="text-xs text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                  <tr>
                    <th className="py-2.5 text-start">{tr("title")}</th>
                    <th className="py-2.5 text-start">{tr("key")}</th>
                    <th className="py-2.5 text-end">{tr("actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {rolesLoading ? (
                    <TableSkeletonRows rows={5} cols={3} />
                  ) : roles.length === 0 ? (
                    <tr>
                      <td
                        colSpan={3}
                        className="py-8 text-center text-xs text-slate-500 dark:text-slate-400"
                      >
                        {tr("noRolesFound")}
                      </td>
                    </tr>
                  ) : (
                    roles.map((r) => {
                      const isOpen = selectedRoleId === r.id;
                      const saveBusy = busyAction === `save-role-${r.id}`;
                      const deleteBusy = busyAction === `delete-role-${r.id}`;
                      return (
                        <tr key={r.id} className={isOpen ? "bg-rose-500/5" : ""}>
                          {editingRoleId === r.id ? (
                            <>
                              <td className="py-2.5 pe-2">
                                <input
                                  value={editRoleTitle}
                                  onChange={(e) => setEditRoleTitle(e.target.value)}
                                  className={`${inputCls} w-full`}
                                />
                              </td>
                              <td className="py-2.5 pe-2">
                                <input
                                  value={editRoleKey}
                                  onChange={(e) => setEditRoleKey(e.target.value)}
                                  className={`${inputCls} w-full font-mono`}
                                />
                              </td>
                              <td className="py-2.5">
                                <div className="flex items-center justify-end gap-2">
                                  <button
                                    disabled={saveBusy}
                                    onClick={() => handleSaveRoleEdit(r.id)}
                                    className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                                  >
                                    {saveBusy && <ButtonSpinner className="w-3 h-3" />}
                                    {tr("save")}
                                  </button>
                                  <button
                                    disabled={saveBusy}
                                    onClick={() => setEditingRoleId(null)}
                                    className="inline-flex items-center px-3 py-1.5 rounded-lg bg-slate-200 dark:bg-slate-800 text-xs cursor-pointer disabled:opacity-60"
                                  >
                                    {tr("cancel")}
                                  </button>
                                </div>
                              </td>
                            </>
                          ) : (
                            <>
                              <td className="py-3 font-semibold">{r.title}</td>
                              <td className="py-3 font-mono text-xs text-slate-600 dark:text-slate-300">
                                {r.key}
                              </td>
                              <td className="py-3">
                                <div className="flex items-center justify-end gap-2">
                                  <button
                                    onClick={() => toggleRolePermsDrawer(r)}
                                    className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                                      isOpen
                                        ? "bg-rose-600 hover:bg-rose-500 text-white border-rose-500 shadow-sm"
                                        : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30 hover:bg-emerald-500/25"
                                    }`}
                                  >
                                    <KeyRound className="w-3.5 h-3.5" />
                                    {tr("permissions")}
                                  </button>
                                  <button
                                    onClick={() => {
                                      setEditingRoleId(r.id);
                                      setEditRoleKey(r.key);
                                      setEditRoleTitle(r.title);
                                    }}
                                    className="inline-flex items-center px-2.5 py-1.5 rounded-lg text-xs bg-slate-200 dark:bg-slate-800 hover:bg-slate-300 dark:hover:bg-slate-700 transition cursor-pointer"
                                  >
                                    {tr("edit")}
                                  </button>
                                  <button
                                    disabled={deleteBusy}
                                    onClick={() => handleDeleteRole(r.id)}
                                    className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                                  >
                                    {deleteBusy ? (
                                      <ButtonSpinner className="w-4 h-4" />
                                    ) : (
                                      <Trash2 className="w-4 h-4" />
                                    )}
                                  </button>
                                </div>
                              </td>
                            </>
                          )}
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
              </div>

              <TablePaginationBar
                meta={rolesMeta}
                isFa={isFa}
                loading={rolesLoading}
                onPageChange={(p) => setRolesPage(p)}
              />
            </div>
          </div>

          {selectedRole && (
            <div className={`${cardCls} space-y-4 border-emerald-500/30`}>
              <div className="flex flex-wrap items-center justify-between gap-3">
                <h3 className="font-semibold text-base flex items-center gap-2">
                  <KeyRound className="w-4 h-4 text-emerald-500" />
                  {tr("permissionsForRole")}{" "}
                  <span className="font-mono text-emerald-600 dark:text-emerald-400">
                    {selectedRole.title} ({selectedRole.key})
                  </span>
                </h3>
                <div className="flex items-center gap-2">
                  <button
                    disabled={busyAction === "save-role-perms"}
                    onClick={() => handleSaveRolePermissions(selectedRole.id, editRolePerms)}
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "save-role-perms" ? (
                      <ButtonSpinner className="w-4 h-4" />
                    ) : (
                      <Save className="w-4 h-4" />
                    )}
                    {tr("saveRolePermissions")}
                  </button>
                  <button
                    onClick={() => setSelectedRoleId(null)}
                    className="p-2 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                    aria-label="Close"
                  >
                    <X className="w-4 h-4" />
                  </button>
                </div>
              </div>

              {permsLoading ? (
                <CardSkeletonGrid
                  count={6}
                  columnsClass="grid-cols-1 md:grid-cols-2 lg:grid-cols-3"
                />
              ) : (
                <PermissionGrid
                  groupedPermissions={groupedPermissions}
                  selectedKeys={editRolePerms}
                  isFa={isFa}
                  innerCardCls={innerCardCls}
                  onToggleKey={(k) => toggleItem(editRolePerms, k, setEditRolePerms)}
                  onToggleGroup={(groupPerms) =>
                    toggleGroup(editRolePerms, groupPerms, setEditRolePerms)
                  }
                />
              )}
            </div>
          )}
        </div>
      )}

      {/* PERMISSIONS & ACCESS GRANTING WORKSPACE */}
      {section === "permissions" && (
        <div className="space-y-6">
          <div className={`${cardCls} space-y-4`}>
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <button
                  onClick={() => setGrantTargetKind("role")}
                  className={`inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold border cursor-pointer ${
                    grantTargetKind === "role"
                      ? "bg-emerald-600 text-white border-emerald-600"
                      : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800"
                  }`}
                >
                  <Shield className="w-3.5 h-3.5" />
                  {tr("grantToRole")}
                </button>
                <button
                  onClick={() => setGrantTargetKind("user")}
                  className={`inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold border cursor-pointer ${
                    grantTargetKind === "user"
                      ? "bg-emerald-600 text-white border-emerald-600"
                      : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800"
                  }`}
                >
                  <Users className="w-3.5 h-3.5" />
                  {tr("grantToUser")}
                </button>
              </div>

              <div className="relative flex-1 max-w-xs">
                <Search className="w-4 h-4 text-slate-400 absolute top-2.5 start-3" />
                <input
                  value={permSearch}
                  onChange={(e) => setPermSearch(e.target.value)}
                  placeholder={tr("searchPermissions")}
                  className={`${inputCls} w-full ps-9`}
                />
              </div>
            </div>

            {grantTargetKind === "role" ? (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <select
                    value={workspaceRoleId}
                    onChange={(e) => {
                      const found = allRoles.find((r) => r.id === e.target.value);
                      if (found) {
                        setWorkspaceRoleId(found.id);
                        setWorkspaceRolePerms(found.permissions);
                      }
                    }}
                    className={inputCls}
                  >
                    {allRoles.map((r) => (
                      <option key={r.id} value={r.id}>
                        {r.title} ({r.key})
                      </option>
                    ))}
                  </select>
                  <button
                    disabled={busyAction === "save-role-perms"}
                    onClick={() =>
                      workspaceRoleId &&
                      handleSaveRolePermissions(workspaceRoleId, workspaceRolePerms)
                    }
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "save-role-perms" ? (
                      <ButtonSpinner className="w-4 h-4" />
                    ) : (
                      <Save className="w-4 h-4" />
                    )}
                    {tr("saveRolePermissions")}
                  </button>
                </div>

                {permsLoading ? (
                  <CardSkeletonGrid
                    count={6}
                    columnsClass="grid-cols-1 md:grid-cols-2 lg:grid-cols-3"
                  />
                ) : (
                  <PermissionGrid
                    groupedPermissions={groupedPermissions}
                    selectedKeys={workspaceRolePerms}
                    isFa={isFa}
                    innerCardCls={innerCardCls}
                    onToggleKey={(k) =>
                      toggleItem(workspaceRolePerms, k, setWorkspaceRolePerms)
                    }
                    onToggleGroup={(groupPerms) =>
                      toggleGroup(workspaceRolePerms, groupPerms, setWorkspaceRolePerms)
                    }
                  />
                )}
              </div>
            ) : (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <select
                    value={workspaceUserId}
                    onChange={(e) => {
                      const found = allUsers.find((u) => u.id === e.target.value);
                      if (found) {
                        setWorkspaceUserId(found.id);
                        setWorkspaceUserRoles(found.roles);
                        setWorkspaceUserDirectPerms(found.directPermissions);
                      }
                    }}
                    className={inputCls}
                  >
                    {allUsers.map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.username ?? u.email ?? u.phone ?? u.id} (
                        {u.roles.join(", ") || "no role"})
                      </option>
                    ))}
                  </select>
                  <button
                    disabled={busyAction === "save-user-access"}
                    onClick={() =>
                      workspaceUserId &&
                      handleSaveUserAccess(
                        workspaceUserId,
                        workspaceUserRoles,
                        workspaceUserDirectPerms
                      )
                    }
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "save-user-access" ? (
                      <ButtonSpinner className="w-4 h-4" />
                    ) : (
                      <Save className="w-4 h-4" />
                    )}
                    {tr("saveUserAccess")}
                  </button>
                </div>

                {permsLoading ? (
                  <CardSkeletonGrid
                    count={6}
                    columnsClass="grid-cols-1 md:grid-cols-2 lg:grid-cols-3"
                  />
                ) : (
                  <PermissionGrid
                    groupedPermissions={groupedPermissions}
                    selectedKeys={workspaceUserDirectPerms}
                    inheritedKeys={inheritedWorkspaceUserPerms}
                    isFa={isFa}
                    innerCardCls={innerCardCls}
                    onToggleKey={(k) =>
                      toggleItem(workspaceUserDirectPerms, k, setWorkspaceUserDirectPerms)
                    }
                    onToggleGroup={(groupPerms) =>
                      toggleGroup(
                        workspaceUserDirectPerms,
                        groupPerms,
                        setWorkspaceUserDirectPerms
                      )
                    }
                  />
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* CHANGE PASSWORD MODAL */}
      {passwordModalUser && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 backdrop-blur-xs p-4"
          onClick={() => !modalSaving && setPasswordModalUser(null)}
        >
          <div
            className="w-full max-w-md bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 shadow-2xl space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-slate-200 dark:border-slate-800 pb-3">
              <div className="flex items-center gap-2">
                <KeyRound className="w-4 h-4 text-emerald-500" />
                <h3 className="font-semibold text-base">
                  {tr("changeUserPassword")}
                </h3>
              </div>
              <button
                type="button"
                disabled={modalSaving}
                onClick={() => setPasswordModalUser(null)}
                className="p-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                aria-label="Close"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="text-xs text-slate-500 dark:text-slate-400">
              {tr("userLabel")}{" "}
              <span className="font-mono font-semibold text-emerald-600 dark:text-emerald-400">
                {passwordModalUser.username ??
                  passwordModalUser.email ??
                  passwordModalUser.phone ??
                  passwordModalUser.id}
              </span>
            </div>

            <form onSubmit={handleSubmitPasswordModal} className="space-y-3">
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("newPassword")}
                </label>
                <input
                  type="password"
                  autoFocus
                  value={modalPassword}
                  onChange={(e) => setModalPassword(e.target.value)}
                  placeholder={tr("atLeast6Chars")}
                  className={`${inputCls} w-full`}
                />
              </div>

              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("confirmNewPassword")}
                </label>
                <input
                  type="password"
                  value={modalConfirmPassword}
                  onChange={(e) => setModalConfirmPassword(e.target.value)}
                  placeholder={tr("repeatPassword")}
                  className={`${inputCls} w-full`}
                />
              </div>

              {modalError && (
                <div className="text-xs text-rose-600 dark:text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
                  {modalError}
                </div>
              )}

              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  disabled={modalSaving}
                  onClick={() => setPasswordModalUser(null)}
                  className="px-4 py-2 rounded-xl text-xs font-medium bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                >
                  {tr("cancel")}
                </button>
                <button
                  type="submit"
                  disabled={modalSaving}
                  className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold bg-emerald-600 hover:bg-emerald-500 text-white disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
                >
                  {modalSaving ? <ButtonSpinner /> : <Save className="w-3.5 h-3.5" />}
                  {modalSaving ? tr("saving") : tr("savePassword")}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}

function PermissionGrid({
  groupedPermissions,
  selectedKeys,
  inheritedKeys,
  isFa,
  innerCardCls,
  onToggleKey,
  onToggleGroup
}: {
  groupedPermissions: [string, AgsPermission[]][];
  selectedKeys: string[];
  inheritedKeys?: Set<string>;
  isFa: boolean;
  innerCardCls: string;
  onToggleKey: (key: string) => void;
  onToggleGroup: (perms: AgsPermission[]) => void;
}) {
  const tr = createTranslator(isFa ? "fa" : "en");
  return (
    <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
      {groupedPermissions.map(([groupName, groupPerms]) => {
        const allSelected = groupPerms.every((p) => selectedKeys.includes(p.key));
        return (
          <div key={groupName} className={`${innerCardCls} p-3.5 space-y-2.5`}>
            <div className="flex items-center justify-between border-b border-slate-200 dark:border-slate-800 pb-2">
              <span className="font-mono text-xs font-bold uppercase text-emerald-600 dark:text-emerald-400">
                {groupName}
              </span>
              <button
                type="button"
                onClick={() => onToggleGroup(groupPerms)}
                className="text-xs text-slate-500 hover:text-emerald-600 dark:hover:text-emerald-400 cursor-pointer"
              >
                {allSelected ? tr("deselectAll") : tr("selectAll")}
              </button>
            </div>
            <div className="space-y-1.5">
              {groupPerms.map((p) => {
                const isDirect = selectedKeys.includes(p.key);
                const isInherited = inheritedKeys?.has(p.key) ?? false;
                return (
                  <label
                    key={p.id}
                    className="flex items-center justify-between gap-2 text-xs cursor-pointer py-0.5"
                  >
                    <span className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={isDirect}
                        onChange={() => onToggleKey(p.key)}
                        className="rounded border-slate-300 text-emerald-600 focus:ring-emerald-500"
                      />
                      <span className="font-mono">{p.key}</span>
                    </span>
                    {isInherited && (
                      <span className="text-[10px] px-1.5 py-0.5 rounded bg-sky-500/10 text-sky-600 dark:text-sky-300">
                        {tr("viaRole")}
                      </span>
                    )}
                  </label>
                );
              })}
            </div>
          </div>
        );
      })}
    </div>
  );
}
