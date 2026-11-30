import { useState, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { enable, disable } from "@tauri-apps/plugin-autostart";
import { Settings } from "./components/Settings";
import { I18nProvider, useI18n } from "./i18n/i18nContext";
import "./App.css";

const appWindow = getCurrentWindow();

function OfflineFallback() {
  const { t } = useI18n();
  const [retrying, setRetrying] = useState(false);

  const handleRetry = async () => {
    setRetrying(true);
    try {
      await invoke<boolean>("retry_gemini_connection");
    } catch {
      window.location.replace("https://gemini.google.com");
    } finally {
      setRetrying(false);
    }
  };

  useEffect(() => {
    const onOnline = () => {
      void handleRetry();
    };
    window.addEventListener("online", onOnline);
    return () => window.removeEventListener("online", onOnline);
  }, []);

  return (
    <div className="glass-container offline-container">
      <div className="offline-card">
        <div className="offline-status-dot" />
        <h2>{t("offlineTitle")}</h2>
        <p>{t("offlineDesc")}</p>
        <button
          className="sys-btn sys-btn-primary"
          onClick={handleRetry}
          disabled={retrying}
        >
          {t("retryConnection")}
        </button>
      </div>
    </div>
  );
}

function App() {
  const [windowLabel, setWindowLabel] = useState<string | null>(null);
  const [initialLanguage, setInitialLanguage] = useState<string>("tr");

  useEffect(() => {
    setWindowLabel(appWindow.label);

    invoke<{ language: string; start_at_startup: boolean }>("get_settings")
      .then((s) => {
        setInitialLanguage(s.language);
        if (s.start_at_startup) enable().catch(console.error);
        else disable().catch(console.error);
      })
      .catch(() => setInitialLanguage("tr"));
  }, []);

  const content =
    windowLabel === "settings" ? (
      <div className="glass-container settings-page">
        <Settings onClose={() => {}} />
      </div>
    ) : (
      <OfflineFallback />
    );

  return (
    <I18nProvider initialLanguage={initialLanguage}>
      {content}
    </I18nProvider>
  );
}

export default App;
