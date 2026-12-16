import { useEffect, useRef, useState } from 'react';
import type { GenerativeAction } from '@/api/types';

const SANDBOX_THEME_KEYS = [
    '--avi-text',
    '--avi-text-secondary',
    '--avi-text-muted',
    '--avi-surface',
    '--avi-surface-elevated',
    '--avi-surface-hover',
    '--avi-surface-solid',
    '--avi-border',
    '--avi-border-strong',
    '--avi-accent-soft',
    '--avi-accent-glow',
    '--avi-danger',
    '--avi-success',
    '--avi-warning',
    '--avi-code-bg',
];

const readLiveThemeVars = (accentColor: string): Record<string, string> => {
    const styles = getComputedStyle(document.documentElement);
    const vars: Record<string, string> = {
        '--avi-accent': accentColor || styles.getPropertyValue('--avi-accent').trim() || '#0A84FF',
        'color-scheme':
            document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light',
    };
    for (const key of SANDBOX_THEME_KEYS) {
        const val = styles.getPropertyValue(key).trim();
        if (val) vars[key] = val;
    }
    return vars;
};

const sanitizeHtmlFragment = (raw: string): string =>
    raw
        .replace(/<script\b[^>]*\bsrc\s*=[^>]*>[\s\S]*?<\/script>/gi, '')
        .replace(/<(iframe|object|embed|base)\b[^>]*>([\s\S]*?<\/\1>)?/gi, '')
        .replace(/<meta\b[^>]*http-equiv\s*=[^>]*>/gi, '');

const buildSandboxedSrcDoc = (rawHtml: string, vars: Record<string, string>): string => {
    const clean = sanitizeHtmlFragment(rawHtml);
    const cssEntries = Object.entries(vars)
        .filter(([k]) => k.startsWith('--'))
        .map(([k, v]) => `${k}: ${v};`)
        .join(' ');
    const scheme = vars['color-scheme'] === 'dark' ? 'dark' : 'light';
    return `<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<style id="avi-theme-vars">
:root { color-scheme: ${scheme}; ${cssEntries} }
*, *::before, *::after { box-sizing: border-box; }
html, body {
  margin: 0;
  padding: 0;
  background: transparent;
  color: var(--avi-text);
  font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif;
  font-size: 12.5px;
  line-height: 1.45;
  -webkit-font-smoothing: antialiased;
  overflow-x: auto;
}
button, input, select, textarea {
  font: inherit;
  color: var(--avi-text);
}
button {
  cursor: pointer;
  border: 1px solid var(--avi-border-strong);
  background: var(--avi-surface-elevated);
  border-radius: 7px;
  padding: 5px 10px;
  font-size: 12px;
  font-weight: 500;
  transition: background-color 120ms ease, border-color 120ms ease;
}
button:hover {
  background: var(--avi-surface-hover);
}
input, select, textarea {
  border: 1px solid var(--avi-border);
  background: var(--avi-surface-solid);
  border-radius: 6px;
  padding: 5px 8px;
  font-size: 12px;
}
::-webkit-scrollbar { width: 6px; height: 6px; }
::-webkit-scrollbar-thumb { background: var(--avi-border-strong); border-radius: 3px; }
.avi-panel, .avi-col, .avi-surface {
  border-radius: 8px;
  border: 1px solid var(--avi-border);
  background: var(--avi-surface-elevated);
  padding: 10px;
}
.avi-item {
  border-radius: 6px;
  border: 1px solid var(--avi-border);
  background: var(--avi-surface);
  padding: 8px 10px;
}
.avi-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-radius: 6px;
  border: 1px solid var(--avi-border);
  background: var(--avi-surface);
  padding: 2px 7px;
  font-size: 11px;
  color: var(--avi-text-secondary);
}
</style>
<script>
(function() {
  function post(payload) {
    try { window.parent.postMessage(payload, '*'); } catch (e) {}
  }
  window.avi = {
    ask: function(value) { post({ type: 'avi-ui-action', do: 'ask', value: String(value || '') }); },
    copy: function(value) { post({ type: 'avi-ui-action', do: 'copy', value: String(value || '') }); },
    open: function(value) { post({ type: 'avi-ui-action', do: 'open', value: String(value || '') }); }
  };
  document.addEventListener('click', function(ev) {
    var target = ev.target && ev.target.closest ? ev.target.closest('[data-avi-ask],[data-avi-copy],[data-avi-open]') : null;
    if (!target) return;
    if (target.hasAttribute('data-avi-ask')) {
      ev.preventDefault();
      window.avi.ask(target.getAttribute('data-avi-ask'));
    } else if (target.hasAttribute('data-avi-copy')) {
      ev.preventDefault();
      window.avi.copy(target.getAttribute('data-avi-copy'));
    } else if (target.hasAttribute('data-avi-open')) {
      ev.preventDefault();
      window.avi.open(target.getAttribute('data-avi-open'));
    }
  });
  window.addEventListener('message', function(ev) {
    var d = ev.data;
    if (!d || d.type !== 'avi-theme-sync' || !d.vars) return;
    var root = document.documentElement;
    if (d.vars['color-scheme']) root.style.colorScheme = d.vars['color-scheme'];
    Object.keys(d.vars).forEach(function(key) {
      if (key.indexOf('--') === 0) root.style.setProperty(key, d.vars[key]);
    });
  });
  function reportSize() {
    var rootEl = document.getElementById('avi-root');
    var h = rootEl ? rootEl.scrollHeight : (document.body ? document.body.scrollHeight : 160);
    post({ type: 'avi-ui-resize', height: Math.ceil(h) });
  }
  window.addEventListener('DOMContentLoaded', function() {
    reportSize();
    if (typeof ResizeObserver !== 'undefined') {
      var ro = new ResizeObserver(reportSize);
      ro.observe(document.body);
      var rootEl = document.getElementById('avi-root');
      if (rootEl) ro.observe(rootEl);
    }
  });
  window.addEventListener('load', reportSize);
})();
</script>
</head>
<body><div id="avi-root">${clean}</div></body>
</html>`;
};

export const HtmlBlockView = ({
    html,
    initialHeight,
    accentColor,
    onAction,
}: {
    html: string;
    initialHeight?: number;
    accentColor: string;
    onAction: (action: GenerativeAction) => void;
}) => {
    const iframeRef = useRef<HTMLIFrameElement | null>(null);
    const [frameHeight, setFrameHeight] = useState<number>(() =>
        Math.max(100, Math.min(540, initialHeight ?? 240))
    );
    const [srcDoc] = useState<string>(() =>
        buildSandboxedSrcDoc(html, readLiveThemeVars(accentColor))
    );

    useEffect(() => {
        const pushTheme = () => {
            const targetWin = iframeRef.current?.contentWindow;
            if (!targetWin) return;
            targetWin.postMessage(
                { type: 'avi-theme-sync', vars: readLiveThemeVars(accentColor) },
                '*'
            );
        };
        pushTheme();
        const observer = new MutationObserver(pushTheme);
        observer.observe(document.documentElement, {
            attributes: true,
            attributeFilter: ['data-theme', 'style', 'class'],
        });
        const mq = window.matchMedia('(prefers-color-scheme: dark)');
        mq.addEventListener('change', pushTheme);
        return () => {
            observer.disconnect();
            mq.removeEventListener('change', pushTheme);
        };
    }, [accentColor]);

    useEffect(() => {
        const onMessage = (
            ev: MessageEvent<{ type?: string; height?: number; do?: string; value?: string }>
        ) => {
            if (ev.source !== iframeRef.current?.contentWindow) return;
            const msg = ev.data;
            if (!msg || typeof msg !== 'object') return;
            if (
                msg.type === 'avi-ui-resize' &&
                typeof msg.height === 'number' &&
                Number.isFinite(msg.height)
            ) {
                setFrameHeight(Math.max(72, Math.min(540, msg.height)));
                return;
            }
            if (
                msg.type === 'avi-ui-action' &&
                (msg.do === 'ask' || msg.do === 'copy' || msg.do === 'open') &&
                typeof msg.value === 'string' &&
                msg.value.trim().length > 0
            ) {
                onAction({ do: msg.do, value: msg.value });
            }
        };
        window.addEventListener('message', onMessage);
        return () => window.removeEventListener('message', onMessage);
    }, [onAction]);

    return (
        <iframe
            ref={iframeRef}
            title="Interactive Avi UI"
            sandbox="allow-scripts"
            srcDoc={srcDoc}
            style={{ height: frameHeight }}
            className="w-full border-0 bg-transparent block"
        />
    );
};
