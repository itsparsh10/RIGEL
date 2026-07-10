import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
export default defineConfig({
    plugins: [react()],
    server: {
        port: 5173,
        host: true,
        proxy: {
            '/api': 'http://127.0.0.1:8080',
            '/embedding': 'http://127.0.0.1:8080',
            '/vision': 'http://127.0.0.1:8080',
            '/retrieval': 'http://127.0.0.1:8080',
            '/memory': 'http://127.0.0.1:8080',
            '/tools': 'http://127.0.0.1:8080',
            '/performance': 'http://127.0.0.1:8080',
        }
    },
    build: {
        outDir: 'dist'
    }
});
