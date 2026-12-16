export type SeasonalThemeId =
    'new_year' | 'valentine' | 'easter' | 'summer' | 'autumn' | 'halloween' | 'cozy' | 'christmas';

export interface PixelAccessorySpec {
    id: SeasonalThemeId;
    rows: readonly string[];
    anchor: 'hat' | 'eyes';
    palette: Record<string, string>;
}

const computeEasterMonthDay = (year: number): { month: number; day: number } => {
    const a = year % 19;
    const b = Math.floor(year / 100);
    const c = year % 100;
    const d = Math.floor(b / 4);
    const e = b % 4;
    const f = Math.floor((b + 8) / 25);
    const g = Math.floor((b - f + 1) / 3);
    const h = (19 * a + b - d - g + 15) % 30;
    const i = Math.floor(c / 4);
    const k = c % 4;
    const l = (32 + 2 * e + 2 * i - h - k) % 7;
    const m = Math.floor((a + 11 * h + 22 * l) / 451);
    const month = Math.floor((h + l - 7 * m + 114) / 31) - 1;
    const day = ((h + l - 7 * m + 114) % 31) + 1;
    return { month, day };
};

export const resolveSeasonalTheme = (date: Date = new Date()): SeasonalThemeId => {
    const year = date.getFullYear();
    const month = date.getMonth();
    const day = date.getDate();

    if (month === 11) return 'christmas';
    if (month === 9) return 'halloween';

    const easter = computeEasterMonthDay(year);
    const easterMs = new Date(year, easter.month, easter.day).getTime();
    const curMs = new Date(year, month, day).getTime();
    const diffDays = Math.round((curMs - easterMs) / 86_400_000);
    if ((diffDays >= -21 && diffDays <= 7) || month === 3) return 'easter';

    if (month === 0) return 'new_year';
    if (month === 1) return 'valentine';
    if (month === 2) return 'easter';
    if (month >= 4 && month <= 7) return 'summer';
    if (month === 8) return 'autumn';
    return 'cozy';
};

export const getPixelAccessoryForDate = (
    date: Date = new Date(),
    accentColor = '#0A84FF'
): PixelAccessorySpec => {
    const id = resolveSeasonalTheme(date);
    switch (id) {
        case 'christmas':
            return {
                id,
                anchor: 'hat',
                palette: {
                    R: '#E11D48',
                    S: '#9F1239',
                    W: '#F8FAFC',
                    C: '#CBD5E1',
                },
                rows: [
                    '.........WW....',
                    '.......RRRRW...',
                    '......RRRRR....',
                    '.....RRRRRRR...',
                    '....RRRRRRRR...',
                    '...RRRRRRRRRR..',
                    '..WWWWWWWWWWWW.',
                    '..CCCCCCCCCCCC.',
                ],
            };
        case 'halloween':
            return {
                id,
                anchor: 'hat',
                palette: {
                    D: '#272038',
                    P: '#5B21B6',
                    G: '#F59E0B',
                },
                rows: [
                    '.........DD....',
                    '.......DDDD....',
                    '......DDPDD....',
                    '.....DDPPPDD...',
                    '....DDPPPPPDD..',
                    '...DDGGGGGGGDD.',
                    '.DDDDDDDDDDDDD.',
                ],
            };
        case 'easter':
            return {
                id,
                anchor: 'hat',
                palette: {
                    W: '#F8FAFC',
                    P: '#F472B6',
                    C: '#E2E8F0',
                },
                rows: [
                    '..WW.......WW..',
                    '.WPWW.....WWPW.',
                    '.WPWW.....WWPW.',
                    '.WPWW.....WWPW.',
                    '.WPWC.....CWPW.',
                    '..WWC.....CWW..',
                ],
            };
        case 'new_year':
            return {
                id,
                anchor: 'hat',
                palette: {
                    G: '#FACC15',
                    A: accentColor,
                    W: '#FFFFFF',
                },
                rows: [
                    '......WW.......',
                    '......GG.......',
                    '.....GAAG......',
                    '....GAAAAG.....',
                    '...GGGGGGGG....',
                    '..WWWWWWWWWW...',
                ],
            };
        case 'valentine':
            return {
                id,
                anchor: 'hat',
                palette: {
                    R: '#F43F5E',
                    P: '#FDA4AF',
                },
                rows: ['..RR.RR..RR.RR.', '.RRRRPR..RPRRR.', '..RRRR....RRR..', '...RR......R...'],
            };
        case 'summer':
            return {
                id,
                anchor: 'eyes',
                palette: {
                    D: '#0F172A',
                    G: '#38BDF8',
                    F: '#1E293B',
                },
                rows: ['DDDDDDFFFDDDDDD', 'DGGGGD...DGGGGD', 'DDDDDD...DDDDDD'],
            };
        case 'autumn':
            return {
                id,
                anchor: 'hat',
                palette: {
                    O: '#EA580C',
                    G: '#F59E0B',
                    B: '#78350F',
                },
                rows: ['.......B.......', '....OOOGOOO....', '...OOGGGGGGO...', '..BBBBBBBBBBBB.'],
            };
        case 'cozy':
            return {
                id,
                anchor: 'hat',
                palette: {
                    A: accentColor,
                    W: '#F1F5F9',
                    D: '#334155',
                },
                rows: [
                    '......WWW......',
                    '.....AAAAA.....',
                    '....AAAAAAA....',
                    '...AAAAAAAAA...',
                    '..WWWWWWWWWWW..',
                ],
            };
    }
};
