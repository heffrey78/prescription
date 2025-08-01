import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [sveltekit()],
	
	// Node.js compatibility fixes
	define: {
		global: 'globalThis'
	},
	
	optimizeDeps: {
		exclude: ['crypto'],
		include: []
	},
	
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
	
	// Development optimizations (merged with crypto exclusion above)
	
	// CSS processing
	css: {
		devSourcemap: true
	}
});
