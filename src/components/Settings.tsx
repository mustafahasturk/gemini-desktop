import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { enable, disable, isEnabled } from "@tauri-apps/plugin-autostart";
import { useI18n, Language } from "../i18n/i18nContext";
import geminiLogo from "../assets/gemini.png";

interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface UserSettings {
  shortcut: string;
  toggle_shortcut: string;
  settings_shortcut: string;
  new_chat_shortcut: string;
  ask_clipboard_shortcut: string;
  screenshot_shortcut: string;
  always_on_top_shortcut: string;
  always_on_top: boolean;
  app_always_on_top: boolean;
  close_to_tray: boolean;
  start_at_startup: boolean;
  language: string;
  zoom_level: number;
  mini_position: string;
  esc_to_hide_mini: boolean;
  auto_focus_input: boolean;
  clipboard_prompt_prefix: string;
  active_profile: string;
  profiles: string[];
  app_bounds?: WindowBounds | null;
  mini_bounds?: WindowBounds | null;
}

type EditableSettings = Omit<
  UserSettings,
  "active_profile" | "profiles" | "app_bounds" | "mini_bounds"
>;

interface UpdateCheckResult {
  status: "available" | "up_to_date" | "unconfigured" | "error";
  version?: string | null;
  message: string;
}

interface SettingsProps {
  onClose: () => void;
}

type Section = "shortcuts" | "general" | "language" | "about";
type RecordingType =
  | "main"
  | "toggle"
  | "settings"
  | "new_chat"
  | "ask_clipboard"
  | "screenshot"
  | "always_on_top"
  | null;

const SHORTCUT_DEFAULTS: Record<Exclude<RecordingType, null>, string> = {
  main: "Alt+Space",
  toggle: "Alt+F",
  settings: "Ctrl+.",
  new_chat: "Alt+N",
  ask_clipboard: "Alt+Q",
  screenshot: "Alt+S",
  always_on_top: "Alt+T",
};

const SHORTCUT_KEYS: Record<Exclude<RecordingType, null>, keyof EditableSettings> = {
  main: "shortcut",
  toggle: "toggle_shortcut",
  settings: "settings_shortcut",
  new_chat: "new_chat_shortcut",
  ask_clipboard: "ask_clipboard_shortcut",
  screenshot: "screenshot_shortcut",
  always_on_top: "always_on_top_shortcut",
};

export function Settings({ onClose }: SettingsProps) {
  const { t, setLanguage } = useI18n();
  const [settings, setSettings] = useState<UserSettings | null>(null);
  const [dirtyKeys, setDirtyKeys] = useState<Set<keyof EditableSettings>>(() => new Set());
  const [loading, setLoading] = useState(true);
  const [activeSection, setActiveSection] = useState<Section>("shortcuts");
  const [recordingType, setRecordingType] = useState<RecordingType>(null);
  const [appVersion, setAppVersion] = useState<string>("1.0.0");
  const [newProfileName, setNewProfileName] = useState<string>("");
  const [updateChecking, setUpdateChecking] = useState<boolean>(false);
  const [updateInstalling, setUpdateInstalling] = useState<boolean>(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);

  useEffect(() => {
    import("@tauri-apps/api/app").then(app => app.getVersion()).then(setAppVersion).catch(() => { });
  }, []);

  const updateDraft = <K extends keyof EditableSettings>(
    key: K,
    value: EditableSettings[K]
  ) => {
    setSettings((prev) => (prev ? { ...prev, [key]: value } : prev));
    setDirtyKeys((prev) => {
      const next = new Set(prev);
      next.add(key);
      return next;
    });
  };

  const closeWindow = async () => {
    try {
      await invoke("close_settings_window");
    } catch (e) {
      console.error("Failed to close window:", e);
    }
    onClose();
  };

  useEffect(() => {
    const handleGlobalKeyDown = (e: KeyboardEvent) => {
      if (!recordingType) return;

      e.preventDefault();
      e.stopPropagation();

      // Cancel with Escape
      if (e.key === "Escape") {
        setRecordingType(null);
        return;
      }

      const keys = [];
      if (e.ctrlKey) keys.push("Ctrl");
      if (e.altKey) keys.push("Alt");
      if (e.shiftKey) keys.push("Shift");
      if (e.metaKey) keys.push("Meta");

      if (!["Control", "Alt", "Shift", "Meta"].includes(e.key)) {
        let key = e.key.toUpperCase();
        if (key === " ") key = "Space";
        if (key === ",") key = "Comma";
        if (key === ".") key = "Period";
        if (key.startsWith("ARROW")) key = key.replace("ARROW", "");

        if (keys.length === 0 && !key.startsWith("F") && !["INSERT", "DELETE", "HOME", "END", "PAGEUP", "PAGEDOWN", "PRINTSCREEN", "SCROLLLOCK", "PAUSE"].includes(key)) {
          return;
        }

        keys.push(key);

        const newShortcut = keys.join("+");
        const field = SHORTCUT_KEYS[recordingType];
        updateDraft(field, newShortcut);
        setRecordingType(null);
      }
    };

    if (recordingType) {
      window.addEventListener("keydown", handleGlobalKeyDown, true);
    }

    return () => {
      window.removeEventListener("keydown", handleGlobalKeyDown, true);
    };
  }, [recordingType, settings]);

  useEffect(() => {
    loadSettings();
  }, []);

  const loadSettings = async () => {
    try {
      const s = await invoke<UserSettings>("get_settings");
      const autoStart = await isEnabled().catch(() => false);
      setSettings({ ...s, start_at_startup: autoStart });
      // Set i18n language from settings
      if (s.language) {
        setLanguage(s.language as Language);
      }
    } catch {
      setSettings({
        shortcut: "Alt+Space",
        toggle_shortcut: "Alt+F",
        settings_shortcut: "Ctrl+.",
        new_chat_shortcut: "Alt+N",
        ask_clipboard_shortcut: "Alt+Q",
        screenshot_shortcut: "Alt+S",
        always_on_top_shortcut: "Alt+T",
        always_on_top: false,
        app_always_on_top: false,
        close_to_tray: true,
        start_at_startup: false,
        language: "tr",
        zoom_level: 1.0,
        mini_position: "bottom-right",
        esc_to_hide_mini: true,
        auto_focus_input: true,
        clipboard_prompt_prefix: "",
        active_profile: "default",
        profiles: ["default"],
        app_bounds: null,
        mini_bounds: null,
      });
    } finally {
      setLoading(false);
    }
  };

  const handleSave = async () => {
    if (!settings) return;
    try {
      const patch: Partial<EditableSettings> = {};
      for (const key of dirtyKeys) {
        (patch as Record<keyof EditableSettings, EditableSettings[keyof EditableSettings]>)[key] =
          settings[key];
      }
      const updated = await invoke<UserSettings>("update_settings", { patch });
      setSettings(updated);
      setDirtyKeys(new Set());

      if (dirtyKeys.has("start_at_startup")) {
        if (settings.start_at_startup) await enable();
        else await disable();
      }

      if (settings.language) {
        setLanguage(settings.language as Language);
      }

      closeWindow();
    } catch (e) {
      alert(t("error") + ": " + e);
    }
  };

  const resetShortcut = (type: Exclude<RecordingType, null>) => {
    if (!settings) return;
    const field = SHORTCUT_KEYS[type];
    updateDraft(field, SHORTCUT_DEFAULTS[type]);
    setRecordingType(null);
  };

  const handleSwitchProfile = async (profile: string) => {
    try {
      const updated = await invoke<UserSettings>("switch_profile", { profile });
      setSettings((prev) =>
        prev
          ? {
              ...prev,
              active_profile: updated.active_profile,
              profiles: updated.profiles,
            }
          : updated
      );
    } catch (e) {
      alert(t("error") + ": " + e);
    }
  };

  const handleDeleteProfile = async (profile: string) => {
    if (profile === "default") return;
    try {
      const updated = await invoke<UserSettings>("delete_profile", { profile });
      setSettings((prev) =>
        prev
          ? {
              ...prev,
              active_profile: updated.active_profile,
              profiles: updated.profiles,
            }
          : updated
      );
    } catch (e) {
      alert(t("error") + ": " + e);
    }
  };

  const handleCreateProfile = async () => {
    const trimmed = newProfileName.trim();
    if (!trimmed) return;
    try {
      const updated = await invoke<UserSettings>("create_profile", { profile: trimmed });
      setSettings((prev) =>
        prev
          ? {
              ...prev,
              active_profile: updated.active_profile,
              profiles: updated.profiles,
            }
          : updated
      );
      setNewProfileName("");
    } catch (e) {
      alert(t("error") + ": " + e);
    }
  };

  const handleCheckUpdates = async () => {
    setUpdateChecking(true);
    setUpdateResult(null);
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates");
      setUpdateResult(res);
    } catch (e) {
      setUpdateResult({ status: "error", message: String(e) });
    } finally {
      setUpdateChecking(false);
    }
  };

  const handleInstallUpdate = async () => {
    setUpdateInstalling(true);
    try {
      const installed = await invoke<boolean>("install_update");
      if (!installed) {
        setUpdateResult({ status: "up_to_date", message: t("upToDate") });
      }
    } catch (e) {
      setUpdateResult({ status: "error", message: String(e) });
    } finally {
      setUpdateInstalling(false);
    }
  };

  if (loading || !settings) return <div className="native-container"></div>;

  return (
    <div className="native-container">
      {/* SIDEBAR */}
      <div className="sidebar">
        <div className="sidebar-header">
          <h1>{t("settings")}</h1>
        </div>
        <div
          className={`nav-item ${activeSection === "shortcuts" ? "active" : ""}`}
          onClick={() => setActiveSection("shortcuts")}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><rect width="20" height="14" x="2" y="5" rx="2" /><line x1="6" x2="6.01" y1="10" y2="10" /><line x1="10" x2="10.01" y1="10" y2="10" /><line x1="14" x2="14.01" y1="10" y2="10" /><line x1="18" x2="18.01" y1="10" y2="10" /><line x1="7" x2="7.01" y1="14" y2="14" /><line x1="11" x2="11.01" y1="14" y2="14" /><line x1="15" x2="15.01" y1="14" y2="14" /><line x1="8" x2="16" y1="18" y2="18" /></svg>
          {t("shortcuts")}
        </div>
        <div
          className={`nav-item ${activeSection === "general" ? "active" : ""}`}
          onClick={() => setActiveSection("general")}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" /><circle cx="12" cy="12" r="3" /></svg>
          {t("general")}
        </div>

        <div
          className={`nav-item ${activeSection === "language" ? "active" : ""}`}
          onClick={() => setActiveSection("language")}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="10" /><path d="M12 2v20" /><path d="M2 12h20" /><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z" /></svg>
          {t("language")}
        </div>

        <div style={{ flex: 1 }}></div>

        <div
          className={`nav-item ${activeSection === "about" ? "active" : ""}`}
          onClick={() => setActiveSection("about")}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" /></svg>
          {t("about")}
        </div>

        <div className="sidebar-footer">
          <div className="social-links-row">
            <button className="social-icon-btn" onClick={() => openUrl("https://github.com/mustafahasturk")} title="GitHub">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M9 19c-5 1.5-5-2.5-7-3m14 6v-3.87a3.37 3.37 0 0 0-.94-2.61c3.14-.35 6.44-1.54 6.44-7A5.44 5.44 0 0 0 20 4.77 5.07 5.07 0 0 0 19.91 1S18.73.65 16 2.48a13.38 13.38 0 0 0-7 0C6.27.65 5.09 1 5.09 1A5.07 5.07 0 0 0 5 4.77a5.44 5.44 0 0 0-1.5 3.78c0 5.42 3.3 6.61 6.44 7A3.37 3.37 0 0 0 9 18.13V22"></path></svg>
            </button>
            <button className="social-icon-btn" onClick={() => openUrl("https://x.com/mstfhasturk")} title="X">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M4 4l11.733 16h4.267l-11.733 -16z" /><path d="M4 20l6.768 -6.768m2.46 -2.46l6.772 -6.772" /></svg>
            </button>
            <button className="social-icon-btn" onClick={() => openUrl("https://instagram.com/mstfhasturk")} title="Instagram">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><rect x="2" y="2" width="20" height="20" rx="5" ry="5"></rect><path d="M16 11.37A4 4 0 1 1 12.63 8 4 4 0 0 1 16 11.37z"></path><line x1="17.5" y1="6.5" x2="17.51" y2="6.5"></line></svg>
            </button>
            <button className="social-icon-btn" onClick={() => openUrl("mailto:mustafahasturk@protonmail.com")} title="Email">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M4 4h16c1.1 0 2 .9 2 2v12c0 1.1-.9 2-2 2H4c-1.1 0-2-.9-2-2V6c0-1.1.9-2 2-2z"></path><polyline points="22,6 12,13 2,6"></polyline></svg>
            </button>
          </div>
        </div>
      </div>

      {/* MAIN CONTENT */}
      <div className="main-content">
        {activeSection !== "about" && (
          <div className="content-header">
            <h2>
              {activeSection === "shortcuts" && t("shortcutsTitle")}
              {activeSection === "general" && t("generalTitle")}
              {activeSection === "language" && t("languageTitle")}
            </h2>
          </div>
        )}

        <div className="content-body">
          {activeSection === "shortcuts" && (
            <div className="settings-group">
              <div className="list-item">
                <div className="item-info">
                  <label>{t("mainPencere")}</label>
                  <span>{t("mainPencereDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "main" ? "recording" : ""}`}
                    onClick={() => setRecordingType("main")}
                  >
                    {recordingType === "main" ? t("pressToRecord") : settings.shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("main")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("windowModeToggle")}</label>
                  <span>{t("windowModeToggleDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "toggle" ? "recording" : ""}`}
                    onClick={() => setRecordingType("toggle")}
                  >
                    {recordingType === "toggle" ? t("pressToRecord") : settings.toggle_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("toggle")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("openSettings")}</label>
                  <span>{t("openSettingsDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "settings" ? "recording" : ""}`}
                    onClick={() => setRecordingType("settings")}
                  >
                    {recordingType === "settings" ? t("pressToRecord") : settings.settings_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("settings")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("newChat")}</label>
                  <span>{t("newChatDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "new_chat" ? "recording" : ""}`}
                    onClick={() => setRecordingType("new_chat")}
                  >
                    {recordingType === "new_chat" ? t("pressToRecord") : settings.new_chat_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("new_chat")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("askClipboard")}</label>
                  <span>{t("askClipboardDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "ask_clipboard" ? "recording" : ""}`}
                    onClick={() => setRecordingType("ask_clipboard")}
                  >
                    {recordingType === "ask_clipboard" ? t("pressToRecord") : settings.ask_clipboard_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("ask_clipboard")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("screenshotGemini")}</label>
                  <span>{t("screenshotGeminiDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "screenshot" ? "recording" : ""}`}
                    onClick={() => setRecordingType("screenshot")}
                  >
                    {recordingType === "screenshot" ? t("pressToRecord") : settings.screenshot_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("screenshot")}>{t("resetDefault")}</button>
                </div>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("alwaysOnTopShortcut")}</label>
                  <span>{t("alwaysOnTopShortcutDesc")}</span>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end' }}>
                  <div
                    className={`shortcut-btn ${recordingType === "always_on_top" ? "recording" : ""}`}
                    onClick={() => setRecordingType("always_on_top")}
                  >
                    {recordingType === "always_on_top" ? t("pressToRecord") : settings.always_on_top_shortcut}
                  </div>
                  <button className="reset-small" onClick={() => resetShortcut("always_on_top")}>{t("resetDefault")}</button>
                </div>
              </div>
            </div>
          )}

          {activeSection === "general" && (
            <div className="settings-group">
              <div className="list-item">
                <div className="item-info">
                  <label>{t("runInBackground")}</label>
                  <span>{t("runInBackgroundDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.close_to_tray}
                    onChange={e => updateDraft("close_to_tray", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("startAtStartup")}</label>
                  <span>{t("startAtStartupDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.start_at_startup}
                    onChange={e => updateDraft("start_at_startup", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("miniAlwaysOnTop")}</label>
                  <span>{t("miniAlwaysOnTopDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.always_on_top}
                    onChange={e => updateDraft("always_on_top", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("appAlwaysOnTop")}</label>
                  <span>{t("appAlwaysOnTopDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.app_always_on_top}
                    onChange={e => updateDraft("app_always_on_top", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("escToHideMini")}</label>
                  <span>{t("escToHideMiniDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.esc_to_hide_mini}
                    onChange={e => updateDraft("esc_to_hide_mini", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("autoFocusInput")}</label>
                  <span>{t("autoFocusInputDesc")}</span>
                </div>
                <label className="sys-switch">
                  <input
                    type="checkbox"
                    checked={settings.auto_focus_input}
                    onChange={e => updateDraft("auto_focus_input", e.target.checked)}
                  />
                  <span className="sys-slider"></span>
                </label>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("miniPosition")}</label>
                  <span>{t("miniPositionDesc")}</span>
                </div>
                <select
                  className="sys-select"
                  value={settings.mini_position}
                  onChange={e => updateDraft("mini_position", e.target.value)}
                >
                  <option value="bottom-right">{t("posBottomRight")}</option>
                  <option value="bottom-left">{t("posBottomLeft")}</option>
                  <option value="top-right">{t("posTopRight")}</option>
                  <option value="top-left">{t("posTopLeft")}</option>
                  <option value="center">{t("posCenter")}</option>
                  <option value="remember">{t("posRemember")}</option>
                </select>
              </div>

              <div className="list-item">
                <div className="item-info">
                  <label>{t("zoomLevel")}</label>
                  <span>{t("zoomLevelDesc")}</span>
                </div>
                <div className="zoom-control">
                  <input
                    type="range"
                    min={0.5}
                    max={2.0}
                    step={0.05}
                    value={settings.zoom_level}
                    onChange={e => updateDraft("zoom_level", parseFloat(e.target.value))}
                    className="sys-range"
                  />
                  <span className="zoom-value">{Math.round(settings.zoom_level * 100)}%</span>
                  <button
                    className="reset-small"
                    style={{ marginTop: 0 }}
                    onClick={() => updateDraft("zoom_level", 1.0)}
                  >
                    {t("resetZoom")}
                  </button>
                </div>
              </div>

              <div className="list-item list-item-col">
                <div className="item-info">
                  <label>{t("clipboardPrefix")}</label>
                  <span>{t("clipboardPrefixDesc")}</span>
                </div>
                <div className="prefix-controls">
                  <div className="prefix-presets">
                    {[
                      { label: t("prefixNone"), value: "" },
                      { label: t("prefixSummarize"), value: "Summarize:\n\n" },
                      { label: t("prefixTranslateTr"), value: "Translate to Turkish:\n\n" },
                      { label: t("prefixExplain"), value: "Explain:\n\n" },
                    ].map(preset => (
                      <button
                        key={preset.label}
                        className={`preset-btn ${settings.clipboard_prompt_prefix === preset.value ? "active" : ""}`}
                        onClick={() => updateDraft("clipboard_prompt_prefix", preset.value)}
                      >
                        {preset.label}
                      </button>
                    ))}
                  </div>
                  <input
                    type="text"
                    className="sys-input"
                    placeholder={t("prefixCustomPlaceholder")}
                    value={settings.clipboard_prompt_prefix}
                    onChange={e => updateDraft("clipboard_prompt_prefix", e.target.value)}
                  />
                </div>
              </div>

              <div className="list-item list-item-col">
                <div className="item-info">
                  <label>{t("profilesTitle")}</label>
                  <span>{t("profilesDesc")}</span>
                </div>
                <div className="profiles-container">
                  <div className="profiles-list">
                    {settings.profiles.map(profile => {
                      const isActive = settings.active_profile === profile;
                      return (
                        <div key={profile} className={`profile-chip ${isActive ? "active" : ""}`}>
                          <button
                            className="profile-switch-btn"
                            onClick={() => handleSwitchProfile(profile)}
                          >
                            <span>{profile}</span>
                            {isActive && <span className="profile-badge">{t("activeProfile")}</span>}
                          </button>
                          {profile !== "default" && (
                            <button
                              className="profile-delete-btn"
                              onClick={() => handleDeleteProfile(profile)}
                              title={t("deleteProfile")}
                            >
                              ×
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                  <div className="profile-create-row">
                    <input
                      type="text"
                      className="sys-input"
                      placeholder={t("newProfilePlaceholder")}
                      value={newProfileName}
                      onChange={e => setNewProfileName(e.target.value)}
                      onKeyDown={e => {
                        if (e.key === "Enter") handleCreateProfile();
                      }}
                    />
                    <button className="sys-btn sys-btn-secondary" onClick={handleCreateProfile}>
                      {t("addProfile")}
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}

          {activeSection === "language" && (
            <div className="settings-group">
              <div className="language-grid">
                {(["tr", "az", "en", "de", "es", "fr", "pt", "it", "zh", "ja", "ru", "ko", "ar", "hi", "id", "vi", "th", "nl", "sv", "pl", "uk"] as const).map((lang) => {
                  const names: Record<string, { label: string, info: string }> = {
                    tr: { label: "Türkçe", info: "TR / Türkçe" },
                    az: { label: "Azərbaycan", info: "AZ / Azərbaycan" },
                    en: { label: "English", info: "EN / English" },
                    de: { label: "Deutsch", info: "DE / Deutsch" },
                    es: { label: "Español", info: "ES / Español" },
                    fr: { label: "Français", info: "FR / Français" },
                    pt: { label: "Português", info: "PT / Português" },
                    it: { label: "Italiano", info: "IT / Italiano" },
                    zh: { label: "中文", info: "ZH / 中文" },
                    ja: { label: "日本語", info: "JA / 日本語" },
                    ru: { label: "Русский", info: "RU / Русский" },
                    ko: { label: "한국어", info: "KO / 한국어" },
                    ar: { label: "العربية", info: "AR / العربية" },
                    hi: { label: "हिन्दी", info: "HI / हिन्दी" },
                    id: { label: "Bahasa Indonesia", info: "ID / Indonesia" },
                    vi: { label: "Tiếng Việt", info: "VI / Tiếng Việt" },
                    th: { label: "ไทย", info: "TH / ภาษาไทย" },
                    nl: { label: "Nederlands", info: "NL / Nederlands" },
                    sv: { label: "Svenska", info: "SV / Svenska" },
                    pl: { label: "Polski", info: "PL / Polski" },
                    uk: { label: "Українська", info: "UK / Українська" }
                  };
                  return (
                    <button
                      key={lang}
                      className={`lang-card ${settings.language === lang ? "active" : ""}`}
                      onClick={() => {
                        updateDraft("language", lang);
                        setLanguage(lang);
                      }}
                    >
                      <div className="lang-info">
                        <span className="lang-name">{names[lang].label}</span>
                        <span className="lang-native">{names[lang].info}</span>
                      </div>
                      {settings.language === lang && (
                        <div className="active-indicator">
                          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"><polyline points="20 6 9 17 4 12" /></svg>
                        </div>
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {activeSection === "about" && (
            <div className="about-centered">
              <div className="about-brand">
                <img src={geminiLogo} alt="Gemini" className="about-logo" />
                <h2>Gemini Desktop</h2>
                <div className="about-version">{t("version")} {appVersion}</div>
              </div>

              <div className="about-info-centered">
                <p className="about-text">{t("appDescription")}</p>

                <div className="about-updater">
                  <button
                    className="sys-btn sys-btn-secondary"
                    onClick={handleCheckUpdates}
                    disabled={updateChecking || updateInstalling}
                  >
                    {updateChecking ? t("checkingUpdates") : t("checkUpdates")}
                  </button>

                  {updateResult && (
                    <div className={`update-feedback update-${updateResult.status}`}>
                      {updateResult.status === "available" && (
                        <div className="update-available-row">
                          <span>
                            {t("updateAvailable")}: {updateResult.version}
                          </span>
                          <button
                            className="sys-btn sys-btn-primary"
                            onClick={handleInstallUpdate}
                            disabled={updateInstalling}
                          >
                            {updateInstalling ? t("installingUpdate") : t("installUpdate")}
                          </button>
                        </div>
                      )}
                      {updateResult.status === "up_to_date" && <span>{t("upToDate")}</span>}
                      {updateResult.status === "unconfigured" && <span>{t("updateUnconfigured")}</span>}
                      {updateResult.status === "error" && (
                        <span>{t("updateError")}: {updateResult.message}</span>
                      )}
                    </div>
                  )}
                </div>

                <div className="about-divider"></div>

                <div className="about-credits-centered">
                  <span className="developed-by">Designed & Developed by</span>
                  <div className="dev-name">Mustafa Hastürk</div>

                  <div className="about-links-centered">
                    <button onClick={() => openUrl("https://github.com/mustafahasturk/gemini-desktop")} title="GitHub">
                      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M9 19c-5 1.5-5-2.5-7-3m14 6v-3.87a3.37 3.37 0 0 0-.94-2.61c3.14-.35 6.44-1.54 6.44-7A5.44 5.44 0 0 0 20 4.77 5.07 5.07 0 0 0 19.91 1S18.73.65 16 2.48a13.38 13.38 0 0 0-7 0C6.27.65 5.09 1 5.09 1A5.07 5.07 0 0 0 5 4.77a5.44 5.44 0 0 0-1.5 3.78c0 5.42 3.3 6.61 6.44 7A3.37 3.37 0 0 0 9 18.13V22"></path></svg>
                    </button>
                    <button onClick={() => openUrl("https://x.com/mstfhasturk")} title="X">
                      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M4 4l11.733 16h4.267l-11.733 -16z" /><path d="M4 20l6.768 -6.768m2.46 -2.46l6.772 -6.772" /></svg>
                    </button>
                    <button onClick={() => openUrl("mailto:mustafahasturk@protonmail.com")} title="Email">
                      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M4 4h16c1.1 0 2 .9 2 2v12c0 1.1-.9 2-2 2H4c-1.1 0-2-.9-2-2V6c0-1.1.9-2 2-2z"></path><polyline points="22,6 12,13 2,6"></polyline></svg>
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>

        {activeSection !== "about" && (
          <div className="content-footer">
            <button className="sys-btn sys-btn-secondary" onClick={closeWindow}>{t("cancel")}</button>
            <button className="sys-btn sys-btn-primary" onClick={handleSave}>{t("saveChanges")}</button>
          </div>
        )}
      </div>
    </div>
  );
}
