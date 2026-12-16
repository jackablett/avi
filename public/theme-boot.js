(function () {
    try {
        var root = document.documentElement;
        var winParam = new URLSearchParams(window.location.search).get('window') || 'command';
        var isTransparent = winParam === 'orb' || winParam === 'canvas';
        root.classList.toggle('transparent-window', isTransparent);
        root.classList.toggle('opaque-window', !isTransparent);

        var cachedTheme = window.localStorage.getItem('avi.theme') || 'system';
        var prefersDark =
            window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
        var resolved =
            cachedTheme === 'dark' || (cachedTheme !== 'light' && prefersDark) ? 'dark' : 'light';
        root.setAttribute('data-theme', resolved);
        root.style.colorScheme = resolved;

        var rawAccent = (window.localStorage.getItem('avi.accentColor') || '').trim();
        var normAccent = '#0A84FF';
        var six = /^#?([0-9a-fA-F]{6})$/.exec(rawAccent);
        var three = /^#?([0-9a-fA-F]{3})$/.exec(rawAccent);
        if (six && six[1]) {
            normAccent = '#' + six[1].toUpperCase();
        } else if (three && three[1]) {
            var c = three[1].toUpperCase();
            normAccent = '#' + c[0] + c[0] + c[1] + c[1] + c[2] + c[2];
        }

        var r = parseInt(normAccent.slice(1, 3), 16);
        var g = parseInt(normAccent.slice(3, 5), 16);
        var b = parseInt(normAccent.slice(5, 7), 16);
        var hex2 = function (n) {
            return Math.min(255, Math.max(0, Math.round(n)))
                .toString(16)
                .padStart(2, '0')
                .toUpperCase();
        };
        var strongHex =
            '#' +
            hex2(r + (255 - r) * 0.18) +
            hex2(g + (255 - g) * 0.18) +
            hex2(b + (255 - b) * 0.18);
        var luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
        var fgHex = luminance > 0.68 ? '#111114' : '#FFFFFF';

        root.style.setProperty('--avi-accent', normAccent);
        root.style.setProperty('--avi-accent-strong', strongHex);
        root.style.setProperty('--avi-accent-fg', fgHex);
        root.style.setProperty('--avi-accent-soft', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.13)');
        root.style.setProperty('--avi-accent-glow', 'rgba(' + r + ', ' + g + ', ' + b + ', 0.28)');

        window.__AVI_BOOT_THEME__ = resolved;
        window.__AVI_BOOT_ACCENT__ = normAccent;
    } catch (_) {}
})();
