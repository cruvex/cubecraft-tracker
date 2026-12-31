import { defineConfig } from 'vite'

export default defineConfig({
  base: '/',
  server: {
    proxy: {
      '/discord': 'https://cubecraftplus.net',
      '/api': 'http://localhost:4000',
    },
  },
})