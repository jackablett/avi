export const resolveToneColor = (tone: string | undefined, accentColor: string): string => {
    switch (tone) {
        case 'success':
        case 'lime':
            return '#30D158';
        case 'warning':
        case 'amber':
            return '#FF9F0A';
        case 'danger':
        case 'coral':
        case 'red':
            return '#FF453A';
        case 'lilac':
        case 'purple':
            return '#AF52DE';
        case 'teal':
            return '#30B0C7';
        default:
            return accentColor;
    }
};
