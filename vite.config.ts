import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [sveltekit()],
	
	// Optimize development server
	server: {
		port: 5173,
		host: true,
		strictPort: true,
		hmr: {
			port: 5174
		}
	},
	
	// Build optimizations
	build: {
		sourcemap: true,
		minify: 'esbuild',
		target: 'esnext'
	},
	
	// Development optimizations
	optimizeDeps: {
		include: ['svelte', '@sveltejs/kit']
	},
	
	// CSS processing
	css: {
		devSourcemap: true
	}
});
