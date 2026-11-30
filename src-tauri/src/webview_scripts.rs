pub const INIT_SCRIPT: &str = r#"
(function() {
    if (window.top !== window.self) return;
    if (window.__geminiDesktopInit) return;
    window.__geminiDesktopInit = true;

    function findPromptElement() {
        const selectors = [
            'div.ql-editor[contenteditable="true"]',
            'rich-textarea [contenteditable="true"]',
            '[role="textbox"][contenteditable="true"]',
            'textarea'
        ];
        for (const sel of selectors) {
            const el = document.querySelector(sel);
            if (el) return el;
        }
        return null;
    }

    window.__geminiDesktopFocusInput = function() {
        const el = findPromptElement();
        if (!el) return false;
        if (document.activeElement !== el) {
            el.focus({ preventScroll: true });
        }
        return true;
    };

    window.__geminiDesktopNewChat = function() {
        const selectors = [
            'a[href="/app"]',
            '[data-test-id="new-chat-button"]',
            'button[aria-label*="New chat" i]',
            'button[aria-label*="Yeni sohbet" i]'
        ];
        for (const sel of selectors) {
            const btn = document.querySelector(sel);
            if (btn) {
                btn.click();
                setTimeout(() => window.__geminiDesktopFocusInput && window.__geminiDesktopFocusInput(), 150);
                return true;
            }
        }
        window.location.href = 'https://gemini.google.com/app';
        return true;
    };

    window.__geminiDesktopInsertText = function(text) {
        const el = findPromptElement();
        if (!el) return false;
        if (document.activeElement !== el) {
            el.focus({ preventScroll: true });
        }
        if (el.isContentEditable) {
            const before = el.innerText;
            try {
                const dt = new DataTransfer();
                dt.setData('text/plain', text);
                const pasteEvent = new ClipboardEvent('paste', {
                    clipboardData: dt,
                    bubbles: true,
                    cancelable: true
                });
                el.dispatchEvent(pasteEvent);
                if (el.innerText !== before) {
                    return true;
                }
            } catch (_) {}
            try {
                if (document.execCommand && document.execCommand('insertText', false, text)) {
                    return true;
                }
            } catch (_) {}
            return false;
        }
        try {
            el.value = (el.value || '') + text;
            el.dispatchEvent(new InputEvent('input', { bubbles: true, data: text, inputType: 'insertText' }));
            return true;
        } catch (_) {
            return false;
        }
    };

    window.__geminiDesktopPasteImage = function(base64Png) {
        try {
            const binary = atob(base64Png);
            const bytes = new Uint8Array(binary.length);
            for (let i = 0; i < binary.length; i++) {
                bytes[i] = binary.charCodeAt(i);
            }
            const blob = new Blob([bytes], { type: 'image/png' });
            const file = new File([blob], 'screenshot.png', { type: 'image/png' });
            const dt = new DataTransfer();
            dt.items.add(file);

            const el = findPromptElement() || document.body;
            if (el && el.focus) el.focus();

            const pasteEvent = new ClipboardEvent('paste', {
                clipboardData: dt,
                bubbles: true,
                cancelable: true
            });
            el.dispatchEvent(pasteEvent);
            return true;
        } catch (_) {
            return false;
        }
    };

    function safeInvoke(cmd, args) {
        try {
            const invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
            if (typeof invoke === 'function') {
                return invoke(cmd, args);
            }
        } catch (_) {}
        return Promise.resolve();
    }

    window.addEventListener('keydown', function(e) {
        if ((e.ctrlKey && (e.key === 'r' || e.key === 'R')) || e.key === 'F5') {
            e.preventDefault();
            window.location.reload();
            return;
        }
        if (e.altKey && e.key === 'ArrowLeft') {
            e.preventDefault();
            window.history.back();
            return;
        }
        if (e.altKey && e.key === 'ArrowRight') {
            e.preventDefault();
            window.history.forward();
            return;
        }
        if (e.ctrlKey && (e.key === '=' || e.key === '+')) {
            e.preventDefault();
            safeInvoke('adjust_zoom', { delta: 0.1 });
            return;
        }
        if (e.ctrlKey && e.key === '-') {
            e.preventDefault();
            safeInvoke('adjust_zoom', { delta: -0.1 });
            return;
        }
        if (e.ctrlKey && e.key === '0') {
            e.preventDefault();
            safeInvoke('reset_zoom');
            return;
        }
        if (e.key === 'Escape') {
            if (e.defaultPrevented) return;
            const hasPopup = document.querySelector('[role="dialog"], [role="menu"]');
            if (!hasPopup) {
                safeInvoke('hide_if_mini_esc');
            }
        }
    }, false);

    function showOfflineBanner() {
        if (document.getElementById('__gemini_desktop_offline')) return;
        const overlay = document.createElement('div');
        overlay.id = '__gemini_desktop_offline';
        overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647;background:#131314;color:#e3e3e3;display:flex;flex-direction:column;align-items:center;justify-content:center;font-family:system-ui,-apple-system,sans-serif;gap:14px;';
        overlay.innerHTML = '<div style="font-size:18px;font-weight:600;">No Internet Connection</div><div style="font-size:13px;color:#9aa0a6;">Waiting for network to reconnect...</div><button id="__gemini_desktop_retry" style="margin-top:6px;padding:8px 18px;border-radius:999px;border:none;background:#8ab4f8;color:#131314;font-weight:600;cursor:pointer;">Retry</button>';
        document.body.appendChild(overlay);
        const btn = document.getElementById('__gemini_desktop_retry');
        if (btn) btn.addEventListener('click', () => window.location.reload());
    }

    function hideOfflineBanner() {
        const el = document.getElementById('__gemini_desktop_offline');
        if (el) el.remove();
    }

    window.addEventListener('offline', showOfflineBanner);
    window.addEventListener('online', function() {
        hideOfflineBanner();
        window.location.reload();
    });
})();
"#;
