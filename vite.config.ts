import path from 'node:path';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
    plugins: [react(), tailwindcss()],
    resolve: {
        alias: {
            '@': path.resolve(__dirname, 'app'),
        },
    },
    clearScreen: false,
    build: {
        rollupOptions: {
            output: {
                manualChunks: {
                    react: ['react', 'react-dom'],
                    motion: ['motion'],
                    markdown: ['react-markdown', 'remark-gfm', 'highlight.js'],
                },
            },
        },
    },
    server: {
        port: 1420,
        strictPort: true,
        watch: {
            ignored: ['**/desktop/**'],
        },
    },
});
