import { useEffect, useState } from "react";
import {
  Lock,
  Pencil,
  Plus,
  Trash2,
  X
} from "lucide-react";
import { translations, type Lang } from "../i18n/translations";
import { api } from "../services/api";
import {
  ButtonSpinner,
  ListSkeletonRows,
  MobileDataCard,
  MobileDataRow
} from "./UiFeedback";
import type {
  Setting,
  SettingCategory
} from "../types/api";

const CATEGORIES: SettingCategory[] = [
  "general",
  "seo",
  "security",
  "mail",
  "notifications",
  "billing"
];

interface SettingsPanelProps {
  lang: Lang;
  activeCategory?: SettingCategory;
  onChangeCategory?: (category: SettingCategory) => void;
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function SettingsPanel({
  lang,
  activeCategory: controlledCategory,
  onChangeCategory,
  onNotice
}: SettingsPanelProps) {
  const t = translations[lang];
  const [localCategory, setLocalCategory] = useState<SettingCategory>("general");
  const activeCategory = controlledCategory ?? localCategory;
  const setActiveCategory = (cat: SettingCategory) => {
    if (onChangeCategory) {
      onChangeCategory(cat);
    } else {
      setLocalCategory(cat);
    }
  };
  const [settings, setSettings] = useState<Setting[]>([]);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // Create form
  const [newTitle, setNewTitle] = useState("");
  const [newKey, setNewKey] = useState("");
  const [newValue, setNewValue] = useState("");

  // Edit state
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState("");
  const [editValue, setEditValue] = useState("");

  const loadSettings = async () => {
    setLoading(true);
    try {
      const res = await api.listSettings();
      setSettings(res.settings);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadSettings();
  }, []);

  const filtered = settings.filter((s) => s.category === activeCategory);

  const handleCreate = async () => {
    setBusyAction("create");
    try {
      await api.createSetting({
        category: activeCategory,
        title: newTitle,
        key: newKey,
        value: newValue || null,
        meta: { requiresRestart: false }
      });
      setNewTitle("");
      setNewKey("");
      setNewValue("");
      onNotice("ok", t.settings.createdMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const startEdit = (s: Setting) => {
    if (s.meta?.readonly === true) return;
    setEditingId(s.id);
    setEditTitle(s.title);
    setEditValue(s.value ?? "");
  };

  const renderValueEditor = (
    s: Setting,
    value: string,
    onChange: (val: string) => void,
    alignCls: string
  ) => {
    const inputType = typeof s.meta?.inputType === "string" ? s.meta.inputType : "text";
    const options = Array.isArray(s.meta?.options)
      ? s.meta.options.filter((opt): opt is string => typeof opt === "string")
      : [];
    const baseCls = `w-full min-w-0 bg-white dark:bg-slate-900 border border-emerald-500/60 dark:border-emerald-500/50 rounded-xl px-3 py-2 text-xs font-mono focus:outline-none focus:border-emerald-500 ${alignCls}`;

    if (inputType === "boolean") {
      const checked = value.trim().toLowerCase() === "true";
      return (
        <button
          type="button"
          dir="ltr"
          onClick={() => onChange(checked ? "false" : "true")}
          className={`w-full min-w-0 flex items-center justify-between px-3 py-2 rounded-xl border border-emerald-500/60 dark:border-emerald-500/50 bg-white dark:bg-slate-900 text-xs font-mono cursor-pointer`}
        >
          <span className={checked ? "text-emerald-600 dark:text-emerald-400 font-semibold" : "text-slate-500"}>
            {checked ? "true" : "false"}
          </span>
          <span
            className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors ${
              checked ? "bg-emerald-600" : "bg-slate-300 dark:bg-slate-700"
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                checked ? "translate-x-4.5" : "translate-x-1"
              }`}
            />
          </span>
        </button>
      );
    }

    if (inputType === "select" && options.length > 0) {
      return (
        <select
          value={value || options[0]}
          onChange={(e) => onChange(e.target.value)}
          dir="ltr"
          className={baseCls}
        >
          {options.map((opt) => (
            <option key={opt} value={opt}>
              {opt}
            </option>
          ))}
        </select>
      );
    }

    if (inputType === "textarea") {
      return (
        <textarea
          rows={2}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={t.settings.emptyValue}
          dir="ltr"
          className={baseCls}
        />
      );
    }

    const htmlType =
      inputType === "number" ? "number" : inputType === "email" ? "email" : "text";

    return (
      <input
        type={htmlType}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={t.settings.emptyValue}
        dir="ltr"
        className={baseCls}
      />
    );
  };

  const handleSaveEdit = async (id: string) => {
    setBusyAction(`save-${id}`);
    try {
      await api.updateSetting(id, {
        title: editTitle,
        value: editValue.trim() ? editValue : null
      });
      setEditingId(null);
      onNotice("ok", t.settings.updatedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDelete = async (id: string) => {
    setBusyAction(`delete-${id}`);
    try {
      await api.deleteSetting(id);
      onNotice("ok", t.settings.deletedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-3.5 sm:p-5";
  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl font-bold">{t.settings.title}</h2>
        <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">{t.settings.subtitle}</p>
      </div>

      {/* Category Tabs */}
      <div className="flex flex-wrap gap-2">
        {CATEGORIES.map((cat) => (
          <button
            key={cat}
            onClick={() => setActiveCategory(cat)}
            className={`px-4 py-2 rounded-xl text-sm font-medium transition cursor-pointer ${
              activeCategory === cat
                ? "bg-emerald-600 text-white shadow-sm"
                : "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:border-emerald-500/50"
            }`}
          >
            {t.settings.categories[cat]}
          </button>
        ))}
      </div>

      {/* Create Setting Form */}
      <div className={`${cardCls} space-y-3`}>
        <div className="flex items-center gap-2 font-semibold text-sm">
          <Plus className="w-4 h-4 text-emerald-500" />
          {t.settings.addTitle}
        </div>
        <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
          <input
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            placeholder={t.settings.titleLabel}
            className={inputCls}
          />
          <input
            value={newKey}
            onChange={(e) => setNewKey(e.target.value)}
            placeholder={t.settings.keyLabel}
            className={`${inputCls} font-mono`}
          />
          <input
            value={newValue}
            onChange={(e) => setNewValue(e.target.value)}
            placeholder={t.settings.valueLabel}
            className={inputCls}
          />
          <button
            onClick={handleCreate}
            disabled={busyAction === "create"}
            className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
          >
            {busyAction === "create" && <ButtonSpinner className="w-4 h-4" />}
            {t.common.create}
          </button>
        </div>
      </div>

      {/* Settings List */}
      <div className={`${cardCls} space-y-3`}>
        <div className="hidden md:flex items-center gap-3 px-3.5 text-xs font-semibold text-slate-500 dark:text-slate-400">
          <div className="flex-1 min-w-0 grid grid-cols-3 gap-3">
            <div className="px-3">{t.settings.titleLabel}</div>
            <div className="px-3">{t.settings.keyLabel}</div>
            <div className="px-3">{t.settings.valueLabel}</div>
          </div>
          <div className="w-44 shrink-0" />
        </div>

        {loading ? (
          <ListSkeletonRows rows={5} />
        ) : (
          filtered.map((s) => {
            const isEditing = editingId === s.id;
            const isReadonly = s.meta?.readonly === true;
            const alignCls = lang === "fa" ? "text-right" : "text-left";
            return (
              <div
                key={s.id}
                className={`flex flex-col md:flex-row md:items-center justify-between gap-3 p-3.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 ${
                  isReadonly ? "opacity-65" : ""
                }`}
              >
                {isEditing ? (
                  <div className="flex-1 min-w-0 grid grid-cols-1 md:grid-cols-3 gap-3 items-start">
                    <input
                      value={editTitle}
                      onChange={(e) => setEditTitle(e.target.value)}
                      placeholder={t.settings.titleLabel}
                      className="w-full min-w-0 bg-white dark:bg-slate-900 border border-emerald-500/60 dark:border-emerald-500/50 rounded-xl px-3 py-2 text-sm focus:outline-none focus:border-emerald-500"
                    />
                    <input
                      value={s.key}
                      disabled
                      dir="ltr"
                      className={`w-full min-w-0 bg-slate-100 dark:bg-slate-900/60 border border-slate-200 dark:border-slate-800 rounded-xl px-3 py-2 text-xs font-mono text-slate-400 opacity-70 cursor-not-allowed ${alignCls}`}
                    />
                    {renderValueEditor(s, editValue, setEditValue, alignCls)}
                  </div>
                ) : (
                  <div className="flex-1 min-w-0 grid grid-cols-1 md:grid-cols-3 gap-3 items-center">
                    <div className="px-3 py-2 text-sm font-medium truncate flex items-center gap-1.5">
                      {isReadonly && <Lock className="w-3.5 h-3.5 text-slate-400 shrink-0" />}
                      <span className="truncate">{s.title}</span>
                    </div>
                    <div
                      dir="ltr"
                      className={`px-3 py-2 text-xs font-mono text-slate-500 dark:text-slate-400 truncate ${alignCls}`}
                    >
                      {s.key}
                    </div>
                    <div
                      dir="ltr"
                      className={`px-3 py-2 text-xs font-mono truncate ${alignCls} ${
                        s.value !== null
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-slate-400 dark:text-slate-500 italic"
                      }`}
                    >
                      {s.value ?? t.settings.emptyValue}
                    </div>
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2 shrink-0 w-full md:w-44">
                  {isEditing ? (
                    <>
                      <button
                        disabled={busyAction === `save-${s.id}`}
                        onClick={() => handleSaveEdit(s.id)}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                      >
                        {busyAction === `save-${s.id}` && <ButtonSpinner className="w-3 h-3" />}
                        {t.settings.save}
                      </button>
                      <button
                        disabled={busyAction === `save-${s.id}`}
                        onClick={() => setEditingId(null)}
                        aria-label={t.settings.cancel}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        onClick={() => startEdit(s)}
                        disabled={isReadonly || busyAction === `delete-${s.id}`}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                        {t.settings.edit}
                      </button>
                      <button
                        onClick={() => handleDelete(s.id)}
                        disabled={isReadonly || busyAction === `delete-${s.id}`}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-700 dark:text-rose-300 text-xs font-medium cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        {busyAction === `delete-${s.id}` ? (
                          <ButtonSpinner className="w-3.5 h-3.5" />
                        ) : (
                          <Trash2 className="w-3.5 h-3.5" />
                        )}
                        {t.settings.delete}
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
